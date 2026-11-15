//! A list element that can be used to render a large number of differently sized elements
//! efficiently. Clients of this API need to ensure that elements outside of the scrolled
//! area do not change their height for this element to function correctly. If your elements
//! do change height, notify the list element via [`ListState::splice`] or [`ListState::reset`].
//! In order to minimize re-renders, this element's state is stored intrusively
//! on your own views, so that your code can coordinate directly with the list element's cached state.
//!
//! If all of your elements are the same height, see [`crate::UniformList`] for a simpler API

use crate::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, DispatchPhase, Edges, Element, EntityId,
    FocusHandle, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, IntoElement,
    Overflow, Pixels, Point, ScrollEvent, Size, Style, StyleRefinement, Styled, Window, point, px,
    size,
};
use collections::VecDeque;
use refineable::Refineable as _;
use std::{cell::RefCell, ops::Range, rc::Rc};
use sum_tree::{Bias, Dimensions, SumTree};

type RenderItemFn = dyn FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static;

fn list_item_available_space(width: Option<Pixels>, padding: &Edges<Pixels>) -> Size<AvailableSpace> {
    size(
        width.map_or(AvailableSpace::MaxContent, |width| AvailableSpace::Definite((width - padding.left - padding.right).max(px(0.)))),
        AvailableSpace::MinContent,
    )
}

/// Construct a new list element
pub fn list(
    state: ListState,
    render_item: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
) -> List {
    List {
        state,
        render_item: Rc::new(RefCell::new(ListItemRenderer {
            render: Box::new(render_item),
            prepared: Default::default(),
        })),
        layout_session: None,
        style: StyleRefinement::default(),
        sizing_behavior: ListSizingBehavior::default(),
    }
}

/// A list element
pub struct List {
    state: ListState,
    render_item: Rc<RefCell<ListItemRenderer>>,
    layout_session: Option<Rc<RefCell<ListLayoutSession>>>,
    style: StyleRefinement,
    sizing_behavior: ListSizingBehavior,
}

impl List {
    /// Bind a current-frame preparation handle to this list element.
    pub fn track_layout(mut self, handle: &ListLayoutHandle) -> Self {
        let session = Rc::new(RefCell::new(ListLayoutSession {
            state: self.state.clone(),
            renderer: self.render_item.clone(),
            style: self.style.clone(),
            layout: None,
            context: None,
            prepainted: false,
            target_indices: Vec::new(),
        }));
        *handle.0.borrow_mut() = Rc::downgrade(&session);
        self.layout_session = Some(session);
        self
    }
    /// Set the sizing behavior for the list.
    pub fn with_sizing_behavior(mut self, behavior: ListSizingBehavior) -> Self {
        self.sizing_behavior = behavior;
        self
    }
}

/// A descendant inside a list item to measure before the list's first prepaint.
#[derive(Clone)]
pub struct ListLayoutTarget {
    /// Index in the caller-owned list projection.
    pub index: usize,
    /// Registered by the item's existing layout wrapper during request_layout.
    pub layout: Rc<std::cell::Cell<Option<crate::LayoutId>>>,
}

/// Current-frame geometry prepared using the list's existing size model.
#[derive(Clone, Copy, Debug)]
pub struct PreparedListLayout {
    /// Viewport in element coordinates, including the current element offset.
    pub viewport: Bounds<Pixels>,
    /// Accepted logical scroll offset; negative means scrolled down.
    pub offset: Point<Pixels>,
    /// Maximum logical scroll offset using measured heights and explicit hints.
    pub maximum: Point<Pixels>,
    /// Unscrolled descendant bounds in the viewport's coordinate space.
    pub target: Option<Bounds<Pixels>>,
}

impl PreparedListLayout {
    /// Compute a reveal goal without applying it to the live scroll owner.
    pub fn reveal_offset(&self, strategy: crate::ScrollStrategy, padding: Edges<Pixels>) -> Point<Pixels> {
        let target = self.target.expect("list reveal requires a prepared descendant target");
        point(px(0.), crate::elements::div::scroll_strategy_offset(
            strategy, target.top(), target.bottom(), self.viewport.top() + padding.top,
            self.viewport.bottom() - padding.bottom, self.offset.y,
        ).clamp(-self.maximum.y, px(0.)))
    }
}

/// A weak binding to one mounted list element's layout session.
///
/// Factories and unpainted elements live on the element, never in ListState.
/// Preparation is valid after request_layout and before the first prepaint.
#[derive(Clone, Default)]
pub struct ListLayoutHandle(Rc<RefCell<std::rc::Weak<RefCell<ListLayoutSession>>>>);

struct ListItemRenderer {
    render: Box<RenderItemFn>,
    prepared: std::collections::HashMap<usize, AnyElement>,
}
impl ListItemRenderer {
    fn take(&mut self, index: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        self.prepared
            .remove(&index)
            .unwrap_or_else(|| (self.render)(index, window, cx))
    }
    fn retain(&mut self, response: LayoutItemsResponse) {
        for item in response.item_layouts {
            assert!(
                self.prepared.insert(item.index, item.element).is_none(),
                "list item was prepared twice without consumption"
            );
        }
    }
}

struct ListLayoutContext {
    ids: crate::window::ElementIdStack,
    text: Vec<crate::TextStyleRefinement>,
    contexts: crate::window::ElementContextSnapshot,
    owners: crate::window::A11yOwnerSnapshot,
    views: Vec<EntityId>,
    rem_size: Pixels,
}
impl ListLayoutContext {
    fn capture(window: &Window) -> Self {
        Self {
            ids: window.element_id_stack.clone(),
            text: window.text_style_stack.clone(),
            contexts: window.element_contexts.clone(),
            owners: window.a11y_owners.clone(),
            views: window.rendered_entity_stack.clone(),
            rem_size: window.rem_size(),
        }
    }
    fn enter<R>(&self, window: &mut Window, run: impl FnOnce(&mut Window) -> R) -> R {
        let ids = std::mem::replace(&mut window.element_id_stack, self.ids.clone());
        let text = std::mem::replace(&mut window.text_style_stack, self.text.clone());
        let contexts = std::mem::replace(&mut window.element_contexts, self.contexts.clone());
        let owners = std::mem::replace(&mut window.a11y_owners, self.owners.clone());
        let views = std::mem::replace(&mut window.rendered_entity_stack, self.views.clone());
        let result = window.with_rem_size(Some(self.rem_size), run);
        window.element_id_stack = ids;
        window.text_style_stack = text;
        window.element_contexts = contexts;
        window.a11y_owners = owners;
        window.rendered_entity_stack = views;
        result
    }
}
struct ListLayoutSession {
    state: ListState,
    renderer: Rc<RefCell<ListItemRenderer>>,
    style: StyleRefinement,
    layout: Option<crate::LayoutId>,
    context: Option<ListLayoutContext>,
    prepainted: bool,
    target_indices: Vec<usize>,
}
impl ListLayoutHandle {
    /// Measure the viewport and an optional target without temporarily scrolling.
    /// Repeated preparations reuse unprepainted elements from this same session.
    pub fn prepare(
        &self,
        target: Option<&ListLayoutTarget>,
        window: &mut Window,
        cx: &mut App,
    ) -> PreparedListLayout {
        let session = self
            .0
            .borrow()
            .upgrade()
            .expect("list layout handle has no mounted element");
        let mut session = session.borrow_mut();
        if let Some(target) = target {
            if !session.target_indices.contains(&target.index) { session.target_indices.push(target.index); }
        }
        assert!(
            !session.prepainted,
            "list layout preparation must precede child prepaint"
        );
        let layout = session
            .layout
            .expect("list layout preparation requires request_layout");
        let context = session
            .context
            .as_ref()
            .expect("list layout context must be registered");
        let viewport = window.layout_bounds(layout);
        let mut style = Style::default();
        style.refine(&session.style);
        let padding = style
            .padding
            .to_pixels(viewport.size.into(), window.rem_size());
        context.enter(window, |window| {
            let mut state = session.state.0.borrow_mut();
            state.prepare_geometry(viewport, padding);
            let renderer = session.renderer.clone();
            let mut render = move |index, window: &mut Window, cx: &mut App| {
                renderer.borrow_mut().take(index, window, cx)
            };
            let response = state.layout_items(
                Some(viewport.size.width),
                viewport.size.height,
                &padding,
                &mut render,
                window,
                cx,
            );
            session.renderer.borrow_mut().retain(response);
            let target = target.map(|target| {
                assert!(
                    target.index < state.items.summary().count,
                    "list layout target index is out of range: {}",
                    target.index
                );
                let mut element = session.renderer.borrow_mut().take(target.index, window, cx);
                let measured = element.layout_as_root(
                    list_item_available_space(Some(viewport.size.width), &padding),
                    window,
                    cx,
                );
                let layout = target
                    .layout
                    .get()
                    .expect("list target descendant was not registered by its factory");
                let local = window.with_absolute_element_offset(Point::default(), |window| window.layout_bounds(layout));
                let mut cursor = state.items.cursor::<Count>(());
                let mut items = cursor.slice(&Count(target.index), Bias::Right);
                let focus_handle = cursor.item().and_then(ListItem::focus_handle);
                cursor.seek_forward(&Count(target.index + 1), Bias::Right);
                items.extend(
                    [ListItem::Measured {
                        size: measured,
                        focus_handle,
                    }],
                    (),
                );
                items.append(cursor.suffix(), ());
                drop(cursor);
                state.items = items;
                let origin = viewport.origin
                    + point(
                        padding.left,
                        padding.top
                            + state.scroll_top(&ListOffset {
                                item_ix: target.index,
                                offset_in_item: px(0.),
                            }),
                    );
                session
                    .renderer
                    .borrow_mut()
                    .prepared
                    .insert(target.index, element);
                Bounds::new(origin + local.origin, local.size)
            });
            PreparedListLayout {
                viewport,
                offset: point(px(0.), -state.scroll_top(&state.logical_scroll_top())),
                maximum: point(px(0.), state.max_scroll_offset()),
                target,
            }
        })
    }
}

/// The list state that views must hold on behalf of the list element.
#[derive(Clone)]
pub struct ListState(Rc<RefCell<StateInner>>);

impl std::fmt::Debug for ListState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ListState")
    }
}

struct StateInner {
    scroll: crate::ScrollHandle,
    last_layout_bounds: Option<Bounds<Pixels>>,
    last_padding: Option<Edges<Pixels>>,
    items: SumTree<ListItem>,
    logical_scroll_top: Option<ListOffset>,
    alignment: ListAlignment,
    overdraw: Pixels,
    reset: bool,
    #[allow(clippy::type_complexity)]
    scroll_handler: Option<Box<dyn FnMut(&ListScrollEvent, &mut Window, &mut App)>>,
    scrollbar_drag_start_height: Option<Pixels>,
    measuring_behavior: ListMeasuringBehavior,
    uniform_item_height: Option<Pixels>,
    pending_scroll: Option<PendingScroll>,
    follow_state: FollowState,
}

/// Deferred scroll adjustment applied after the scroll-top item has been remeasured.
///
/// An absolute pending scroll preserves the same pixel offset into the item, which keeps
/// visible text stable while content is appended to or removed from that item. A
/// proportional pending scroll preserves the same fractional position within the item,
/// which is useful when the whole list is being resized and each item scales similarly.
#[derive(Clone)]
enum PendingScroll {
    /// Preserve the same pixel offset into the item after it is remeasured.
    Absolute { item_ix: usize, offset: Pixels },
    /// Preserve the same fractional offset into the item after it is remeasured.
    Proportional(PendingScrollFraction),
}

/// Keeps track of a fractional scroll position within an item for restoration
/// after remeasurement.
#[derive(Clone)]
struct PendingScrollFraction {
    /// The index of the item to scroll within.
    item_ix: usize,
    /// Fractional offset (0.0 to 1.0) within the item's height.
    fraction: f32,
}

/// Determines how remeasurement preserves the scroll position when the scroll-top item
/// changes height.
enum ScrollAnchor {
    /// Preserve the same pixel offset into the scroll-top item.
    Absolute,
    /// Preserve the same fractional position within the scroll-top item.
    Proportional,
}

/// Controls whether the list automatically follows new content at the end.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FollowMode {
    /// Normal scrolling — no automatic following.
    #[default]
    Normal,
    /// The list should auto-scroll along with the tail, when scrolled to bottom.
    Tail,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum FollowState {
    #[default]
    Normal,
    Tail {
        is_following: bool,
    },
}

impl FollowState {
    fn is_following(&self) -> bool {
        matches!(self, FollowState::Tail { is_following: true })
    }

    fn has_stopped_following(&self) -> bool {
        matches!(
            self,
            FollowState::Tail {
                is_following: false
            }
        )
    }

    fn start_following(&mut self) {
        if let FollowState::Tail {
            is_following: false,
        } = self
        {
            *self = FollowState::Tail { is_following: true };
        }
    }

    fn stop_following(&mut self) {
        if let FollowState::Tail { is_following: true } = self {
            *self = FollowState::Tail {
                is_following: false,
            };
        }
    }
}

/// Whether the list is scrolling from top to bottom or bottom to top.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ListAlignment {
    /// The list is scrolling from top to bottom, like most lists.
    Top,
    /// The list is scrolling from bottom to top, like a chat log.
    Bottom,
}

/// A scroll event that has been converted to be in terms of the list's items.
pub struct ListScrollEvent {
    /// The range of items currently visible in the list, after applying the scroll event.
    pub visible_range: Range<usize>,

    /// The number of items that are currently visible in the list, after applying the scroll event.
    pub count: usize,

    /// Whether the list has been scrolled.
    pub is_scrolled: bool,

    /// Whether the list is currently in follow-tail mode (auto-scrolling to end).
    pub is_following_tail: bool,
}

/// The sizing behavior to apply during layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ListSizingBehavior {
    /// The list should calculate its size based on the size of its items.
    Infer,
    /// The list should not calculate a fixed size.
    #[default]
    Auto,
}

/// The measuring behavior to apply during layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ListMeasuringBehavior {
    /// Measure all items in the list.
    /// Note: This can be expensive for the first frame in a large list.
    Measure(bool),
    /// Only measure visible items
    #[default]
    Visible,
}

impl ListMeasuringBehavior {
    fn reset(&mut self) {
        match self {
            ListMeasuringBehavior::Measure(has_measured) => *has_measured = false,
            ListMeasuringBehavior::Visible => {}
        }
    }
}

/// The horizontal sizing behavior to apply during layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ListHorizontalSizingBehavior {
    /// List items' width can never exceed the width of the list.
    #[default]
    FitList,
    /// List items' width may go over the width of the list, if any item is wider.
    Unconstrained,
}

struct LayoutItemsResponse {
    max_item_width: Pixels,
    scroll_top: ListOffset,
    item_layouts: VecDeque<ItemLayout>,
}

struct ItemLayout {
    index: usize,
    element: AnyElement,
    size: Size<Pixels>,
}

/// Frame state used by the [List] element after layout.
pub struct ListPrepaintState {
    hitbox: Hitbox,
    layout: LayoutItemsResponse,
}

#[derive(Clone)]
enum ListItem {
    Unmeasured {
        size_hint: Option<Size<Pixels>>,
        focus_handle: Option<FocusHandle>,
    },
    Measured {
        size: Size<Pixels>,
        focus_handle: Option<FocusHandle>,
    },
}

impl ListItem {
    fn size(&self) -> Option<Size<Pixels>> {
        if let ListItem::Measured { size, .. } = self {
            Some(*size)
        } else {
            None
        }
    }

    fn size_hint(&self) -> Option<Size<Pixels>> {
        match self {
            ListItem::Measured { size, .. } => Some(*size),
            ListItem::Unmeasured { size_hint, .. } => *size_hint,
        }
    }

    fn focus_handle(&self) -> Option<FocusHandle> {
        match self {
            ListItem::Unmeasured { focus_handle, .. } | ListItem::Measured { focus_handle, .. } => {
                focus_handle.clone()
            }
        }
    }

    fn contains_focused(&self, window: &Window, cx: &App) -> bool {
        match self {
            ListItem::Unmeasured { focus_handle, .. } | ListItem::Measured { focus_handle, .. } => {
                focus_handle
                    .as_ref()
                    .is_some_and(|handle| handle.contains_focused(window, cx))
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct ListItemSummary {
    count: usize,
    rendered_count: usize,
    unrendered_count: usize,
    height: Pixels,
    has_focus_handles: bool,
    has_unknown_height: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Count(usize);

#[derive(Clone, Debug, Default)]
struct Height(Pixels);

impl ListState {
    /// Construct a new list state, for storage on a view.
    ///
    /// The overdraw parameter controls how much extra space is rendered
    /// above and below the visible area. Elements within this area will
    /// be measured even though they are not visible. This can help ensure
    /// that the list doesn't flicker or pop in when scrolling.
    pub fn new(item_count: usize, alignment: ListAlignment, overdraw: Pixels) -> Self {
        let this = Self(Rc::new(RefCell::new(StateInner {
            scroll: crate::ScrollHandle::new(),
            last_layout_bounds: None,
            last_padding: None,
            items: SumTree::default(),
            logical_scroll_top: None,
            alignment,
            overdraw,
            scroll_handler: None,
            reset: false,
            scrollbar_drag_start_height: None,
            measuring_behavior: ListMeasuringBehavior::default(),
            uniform_item_height: None,
            pending_scroll: None,
            follow_state: FollowState::default(),
        })));
        this.splice(0..0, item_count);
        this
    }

    /// Set the list to measure all items in the list in the first layout phase.
    ///
    /// This is useful for ensuring that the scrollbar size is correct instead of based on only rendered elements.
    pub fn measure_all(self) -> Self {
        self.0.borrow_mut().measuring_behavior = ListMeasuringBehavior::Measure(false);
        self
    }

    /// Pre-populate every unmeasured item with a uniform height hint so the scrollbar thumb
    /// is correctly sized from the first frame, without measuring all items up front.
    ///
    /// As items are actually rendered their real heights replace the hint, so the scrollbar
    /// converges to the exact size over time. This is a cheaper alternative to [`Self::measure_all`]
    /// for lists where items have roughly uniform heights (e.g. table rows).
    pub fn with_uniform_item_height(self, height: Pixels) -> Self {
        self.apply_uniform_item_height(height);
        self
    }

    /// Reset this instantiation of the list state.
    ///
    /// Note that this will cause scroll events to be dropped until the next paint.
    pub fn reset(&self, element_count: usize) {
        let old_count = {
            let state = &mut *self.0.borrow_mut();
            state.reset = true;
            state.measuring_behavior.reset();
            state.uniform_item_height = None;
            state.logical_scroll_top = None;
            state.pending_scroll = None;
            state.scrollbar_drag_start_height = None;
            state.items.summary().count
        };

        self.splice(0..old_count, element_count);
    }

    /// Reset the list to `element_count` items, pre-populating every item with a
    /// uniform height hint so the scrollbar thumb is correctly sized from the first
    /// frame even for off-screen items.
    pub fn reset_with_uniform_height(&self, element_count: usize, height: Pixels) {
        self.reset(element_count);
        self.apply_uniform_item_height(height);
    }

    fn apply_uniform_item_height(&self, height: Pixels) {
        let size_hint = Size {
            width: px(0.),
            height,
        };
        let mut state = self.0.borrow_mut();
        state.uniform_item_height = Some(height);
        let new_items = state
            .items
            .iter()
            .map(|item| ListItem::Unmeasured {
                size_hint: Some(item.size().unwrap_or(size_hint)),
                focus_handle: item.focus_handle(),
            })
            .collect::<Vec<_>>();
        let mut tree = SumTree::default();
        tree.extend(new_items, ());
        state.items = tree;
    }

    /// Remeasure all items while preserving proportional scroll position.
    ///
    /// Use this when item heights may have changed (e.g., font size changes)
    /// but the number and identity of items remains the same.
    pub fn remeasure(&self) {
        let count = self.item_count();
        self.remeasure_items_with_scroll_anchor(0..count, ScrollAnchor::Proportional);
    }

    /// Mark items in `range` as needing remeasurement while preserving
    /// the current scroll position. Unlike [`Self::splice`], this does
    /// not change the number of items or blow away `logical_scroll_top`.
    ///
    /// Use this when an item's content has changed and its rendered
    /// height may be different (e.g., streaming text, tool results
    /// loading), but the item itself still exists at the same index.
    pub fn remeasure_items(&self, range: Range<usize>) {
        self.remeasure_items_with_scroll_anchor(range, ScrollAnchor::Absolute);
    }

    fn remeasure_items_with_scroll_anchor(&self, range: Range<usize>, scroll_anchor: ScrollAnchor) {
        let state = &mut *self.0.borrow_mut();

        if let Some(scroll_top) = state.logical_scroll_top {
            if range.contains(&scroll_top.item_ix) {
                state.pending_scroll = match scroll_anchor {
                    ScrollAnchor::Absolute => Some(PendingScroll::Absolute {
                        item_ix: scroll_top.item_ix,
                        offset: scroll_top.offset_in_item,
                    }),
                    ScrollAnchor::Proportional => {
                        // If the scroll-top item falls within the remeasured range,
                        // store a fractional offset so the layout can restore the
                        // proportional scroll position after the item is re-rendered
                        // at its new height.
                        let mut cursor = state.items.cursor::<Count>(());
                        cursor.seek(&Count(scroll_top.item_ix), Bias::Right);

                        cursor
                            .item()
                            .and_then(|item| {
                                item.size().map(|size| {
                                    let fraction = if size.height.0 > 0.0 {
                                        (scroll_top.offset_in_item.0 / size.height.0)
                                            .clamp(0.0, 1.0)
                                    } else {
                                        0.0
                                    };

                                    PendingScroll::Proportional(PendingScrollFraction {
                                        item_ix: scroll_top.item_ix,
                                        fraction,
                                    })
                                })
                            })
                            .or_else(|| state.pending_scroll.clone())
                    }
                };
            }
        }

        // Rebuild the tree, replacing items in the range with
        // Unmeasured copies that keep their focus handles.
        let new_items = {
            let mut cursor = state.items.cursor::<Count>(());
            let mut new_items = cursor.slice(&Count(range.start), Bias::Right);
            let invalidated = cursor.slice(&Count(range.end), Bias::Right);
            new_items.extend(
                invalidated.iter().map(|item| ListItem::Unmeasured {
                    size_hint: item.size_hint(),
                    focus_handle: item.focus_handle(),
                }),
                (),
            );
            new_items.append(cursor.suffix(), ());
            new_items
        };
        state.items = new_items;
        state.measuring_behavior.reset();
    }

    /// The number of items in this list.
    pub fn item_count(&self) -> usize {
        self.0.borrow().items.summary().count
    }

    /// Whether the list is scrolled to the end, or `None` if the list is
    /// not scrollable or the total content height is not yet known.
    pub fn is_scrolled_to_end(&self) -> Option<bool> {
        let state = self.0.borrow();
        let bounds = state.last_layout_bounds?;
        let summary = state.items.summary();
        if summary.has_unknown_height {
            return None;
        }
        let padding = state.last_padding.unwrap_or_default();
        let content_height = summary.height + padding.top + padding.bottom;
        let scroll_max = (content_height - bounds.size.height).max(px(0.));
        if scroll_max <= px(0.) {
            return None;
        }
        let scroll_top = state.scroll_top(&state.logical_scroll_top());
        Some(scroll_top >= scroll_max)
    }

    /// Inform the list state that the items in `old_range` have been replaced
    /// by `count` new items that must be recalculated.
    pub fn splice(&self, old_range: Range<usize>, count: usize) {
        self.splice_focusable(old_range, (0..count).map(|_| None))
    }

    /// Register with the list state that the items in `old_range` have been replaced
    /// by new items. As opposed to [`Self::splice`], this method allows an iterator of optional focus handles
    /// to be supplied to properly integrate with items in the list that can be focused. If a focused item
    /// is scrolled out of view, the list will continue to render it to allow keyboard interaction.
    pub fn splice_focusable(
        &self,
        old_range: Range<usize>,
        focus_handles: impl IntoIterator<Item = Option<FocusHandle>>,
    ) {
        let state = &mut *self.0.borrow_mut();

        let size_hint = state.uniform_item_height.map(|height|size(Pixels::ZERO,height));
        let mut old_items = state.items.cursor::<Count>(());
        let mut new_items = old_items.slice(&Count(old_range.start), Bias::Right);
        old_items.seek_forward(&Count(old_range.end), Bias::Right);

        let mut spliced_count = 0;
        new_items.extend(
            focus_handles.into_iter().map(|focus_handle| {
                spliced_count += 1;
                ListItem::Unmeasured {
                    size_hint,
                    focus_handle,
                }
            }),
            (),
        );
        new_items.append(old_items.suffix(), ());
        drop(old_items);
        state.items = new_items;

        if let Some(ListOffset {
            item_ix,
            offset_in_item,
        }) = state.logical_scroll_top.as_mut()
        {
            if old_range.contains(item_ix) {
                *item_ix = old_range.start;
                *offset_in_item = px(0.);
            } else if old_range.end <= *item_ix {
                *item_ix = *item_ix - (old_range.end - old_range.start) + spliced_count;
            }
        }
    }

    /// Set a handler that will be called when the list is scrolled.
    pub fn set_scroll_handler(
        &self,
        handler: impl FnMut(&ListScrollEvent, &mut Window, &mut App) + 'static,
    ) {
        self.0.borrow_mut().scroll_handler = Some(Box::new(handler))
    }

    /// Get the current scroll offset, in terms of the list's items.
    pub fn logical_scroll_top(&self) -> ListOffset {
        self.0.borrow().logical_scroll_top()
    }

    /// Scroll the list by the given offset
    pub fn scroll_by(&self, distance: Pixels) {
        if distance == px(0.) {
            return;
        }

        let current_offset = self.logical_scroll_top();
        let state = &mut *self.0.borrow_mut();

        if distance < px(0.) {
            state.follow_state.stop_following();
        }

        let mut cursor = state.items.cursor::<ListItemSummary>(());
        cursor.seek(&Count(current_offset.item_ix), Bias::Right);

        let start_pixel_offset = cursor.start().height + current_offset.offset_in_item;
        let new_pixel_offset = (start_pixel_offset + distance).max(px(0.));
        if new_pixel_offset > start_pixel_offset {
            cursor.seek_forward(&Height(new_pixel_offset), Bias::Right);
        } else {
            cursor.seek(&Height(new_pixel_offset), Bias::Right);
        }

        let scroll_top = ListOffset {
            item_ix: cursor.start().count,
            offset_in_item: new_pixel_offset - cursor.start().height,
        };
        drop(cursor);
        state.rebase_pending_scroll(scroll_top);
        state.logical_scroll_top = Some(scroll_top);
    }

    /// Scroll the list to the very end (past the last item).
    ///
    /// Unlike [`scroll_to_reveal_item`], this uses the total item count as the
    /// anchor, so the list's layout pass will walk backwards from the end and
    /// always show the bottom of the last item — even when that item is still
    /// growing (e.g. during streaming).
    pub fn scroll_to_end(&self) {
        let state = &mut *self.0.borrow_mut();
        let item_count = state.items.summary().count;
        state.pending_scroll = None;
        state.logical_scroll_top = Some(ListOffset {
            item_ix: item_count,
            offset_in_item: px(0.),
        });
    }

    /// Set the follow mode for the list. In `Tail` mode, the list
    /// will auto-scroll to the end and re-engage after the user
    /// scrolls back to the bottom. In `Normal` mode, no automatic
    /// following occurs.
    pub fn set_follow_mode(&self, mode: FollowMode) {
        let state = &mut *self.0.borrow_mut();

        match mode {
            FollowMode::Normal => {
                state.follow_state = FollowState::Normal;
            }
            FollowMode::Tail => {
                state.follow_state = FollowState::Tail { is_following: true };
                if matches!(mode, FollowMode::Tail) {
                    let item_count = state.items.summary().count;
                    state.logical_scroll_top = Some(ListOffset {
                        item_ix: item_count,
                        offset_in_item: px(0.),
                    });
                }
            }
        }
    }

    /// Pause tail-following, freezing the list at its current scroll
    /// position. Unlike [`Self::set_follow_mode`] with [`FollowMode::Normal`],
    /// this keeps the list in `Tail` mode, so it will resume following
    /// automatically once the view returns to the bottom. No-op when the list
    /// isn't currently following.
    ///
    /// Useful when something other than the user grows an item (e.g. zooming a
    /// diagram) and the current position should stay put rather than snapping
    /// to the end.
    pub fn pause_following_tail(&self) {
        self.0.borrow_mut().follow_state.stop_following();
    }

    /// Returns whether the list is currently actively following the
    /// tail (snapping to the end on each layout).
    pub fn is_following_tail(&self) -> bool {
        matches!(
            self.0.borrow().follow_state,
            FollowState::Tail { is_following: true }
        )
    }

    /// Scroll the list to the given offset
    pub fn scroll_to(&self, mut scroll_top: ListOffset) {
        let state = &mut *self.0.borrow_mut();
        let item_count = state.items.summary().count;
        if scroll_top.item_ix >= item_count {
            scroll_top.item_ix = item_count;
            scroll_top.offset_in_item = px(0.);
        }

        if scroll_top.item_ix < item_count {
            state.follow_state.stop_following();
        }

        state.rebase_pending_scroll(scroll_top);
        state.logical_scroll_top = Some(scroll_top);
    }

    /// Scroll the list to the given item, such that the item is fully visible.
    pub fn scroll_to_reveal_item(&self, ix: usize) {
        let state = &mut *self.0.borrow_mut();

        let mut scroll_top = state.logical_scroll_top();
        let height = state
            .last_layout_bounds
            .map_or(px(0.), |bounds| bounds.size.height);
        let padding = state.last_padding.unwrap_or_default();

        if ix <= scroll_top.item_ix {
            scroll_top.item_ix = ix;
            scroll_top.offset_in_item = px(0.);
        } else {
            let mut cursor = state.items.cursor::<ListItemSummary>(());
            cursor.seek(&Count(ix + 1), Bias::Right);
            let bottom = cursor.start().height + padding.top;
            let goal_top = px(0.).max(bottom - height + padding.bottom);

            cursor.seek(&Height(goal_top), Bias::Left);
            let start_ix = cursor.start().count;
            let start_item_top = cursor.start().height;

            if start_ix >= scroll_top.item_ix {
                scroll_top.item_ix = start_ix;
                scroll_top.offset_in_item = goal_top - start_item_top;
            }
        }

        state.rebase_pending_scroll(scroll_top);
        state.logical_scroll_top = Some(scroll_top);
    }

    /// Get the bounds for the given item in window coordinates, if it's
    /// been rendered.
    pub fn bounds_for_item(&self, ix: usize) -> Option<Bounds<Pixels>> {
        let state = &*self.0.borrow();

        let bounds = state.last_layout_bounds.unwrap_or_default();
        let scroll_top = state.logical_scroll_top();
        let mut cursor = state.items.cursor::<Dimensions<Count, Height>>(());
        cursor.seek(&Count(scroll_top.item_ix), Bias::Right);

        let scroll_top = cursor.start().1.0 + scroll_top.offset_in_item;

        cursor.seek(&Count(ix), Bias::Right);
        if let Some(&ListItem::Measured { size, .. }) = cursor.item() {
            let &Dimensions(Count(count), Height(top), _) = cursor.start();
            if count == ix {
                let top = bounds.top() + state.last_padding.unwrap_or_default().top + top - scroll_top;
                return Some(Bounds::new(
                    point(bounds.left() + state.last_padding.unwrap_or_default().left, top),
                    size,
                ));
            }
        }
        None
    }

    /// Call this method when the user starts dragging the scrollbar.
    ///
    /// This will prevent the height reported to the scrollbar from changing during the drag
    /// as items in the overdraw get measured, and help offset scroll position changes accordingly.
    pub fn scrollbar_drag_started(&self) {
        let mut state = self.0.borrow_mut();
        state.scrollbar_drag_start_height = Some(state.items.summary().height);
    }

    /// Called when the user stops dragging the scrollbar.
    ///
    /// See `scrollbar_drag_started`.
    pub fn scrollbar_drag_ended(&self) {
        self.0.borrow_mut().scrollbar_drag_start_height.take();
    }

    /// Returns `true` if the scrollbar is currently being dragged.
    ///
    /// This is set between [`scrollbar_drag_started`](Self::scrollbar_drag_started)
    /// and [`scrollbar_drag_ended`](Self::scrollbar_drag_ended) calls. Useful for
    /// consumers that need to distinguish scrollbar drags from wheel/trackpad scrolls,
    /// e.g. to suppress auto-scroll behavior during manual positioning.
    pub fn is_scrollbar_dragging(&self) -> bool {
        self.0.borrow().scrollbar_drag_start_height.is_some()
    }

    /// Set the offset from the scrollbar
    pub fn set_offset_from_scrollbar(&self, point: Point<Pixels>) {
        self.0.borrow_mut().set_offset_from_scrollbar(point);
    }

    /// Returns the maximum scroll offset according to the items we have measured.
    /// This value remains constant while dragging to prevent the scrollbar from moving away unexpectedly.
    pub fn max_offset_for_scrollbar(&self) -> Point<Pixels> {
        let state = self.0.borrow();
        point(Pixels::ZERO, state.max_scroll_offset())
    }

    /// Returns the current scroll offset adjusted for the scrollbar.
    ///
    /// The returned offset has a negative `y` component representing
    /// how far the content has scrolled.
    pub fn scroll_px_offset_for_scrollbar(&self) -> Point<Pixels> {
        let state = &self.0.borrow();

        if state.logical_scroll_top.is_none() && state.alignment == ListAlignment::Bottom {
            return Point::new(px(0.), -state.max_scroll_offset());
        }

        let logical_scroll_top = state.logical_scroll_top();

        let mut cursor = state.items.cursor::<ListItemSummary>(());
        let summary: ListItemSummary =
            cursor.summary(&Count(logical_scroll_top.item_ix), Bias::Right);
        let offset = summary.height + logical_scroll_top.offset_in_item;

        Point::new(px(0.), -offset)
    }

    /// Return the bounds of the viewport in pixels.
    pub fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.borrow().last_layout_bounds.unwrap_or_default()
    }

    /// Returns whether the item is entirely above the viewport, or `None` if
    /// the list has not measured enough layout to know.
    ///
    /// A zero-height viewport still yields a definitive answer: callers may
    /// size sibling UI based on this query (potentially squeezing the list
    /// itself to zero height), so returning `None` in that case would make
    /// the answer oscillate from frame to frame.
    pub fn item_is_above_viewport(&self, ix: usize) -> Option<bool> {
        let viewport_bounds = self.0.borrow().last_layout_bounds?;

        let scroll_top = self.logical_scroll_top();
        if ix < scroll_top.item_ix {
            // Rows before the logical scroll top have no item bounds, but
            // their position relative to the viewport is known from scroll state.
            return Some(true);
        }

        let item_bounds = self.bounds_for_item(ix)?;
        Some(item_bounds.bottom() <= viewport_bounds.top())
    }

    /// Returns whether the item is entirely below the viewport, or `None` if
    /// the list has not measured enough layout to know.
    ///
    /// See [`Self::item_is_above_viewport`] for why a zero-height viewport
    /// still yields a definitive answer.
    pub fn item_is_below_viewport(&self, ix: usize) -> Option<bool> {
        let viewport_bounds = self.0.borrow().last_layout_bounds?;

        let scroll_top = self.logical_scroll_top();
        if ix < scroll_top.item_ix {
            // Rows before the logical scroll top have no item bounds, but
            // their position relative to the viewport is known from scroll state.
            return Some(false);
        }

        let item_bounds = self.bounds_for_item(ix)?;
        Some(item_bounds.top() >= viewport_bounds.bottom())
    }
}

impl StateInner {
    fn prepare_geometry(&mut self, bounds: Bounds<Pixels>, padding: Edges<Pixels>) {
        if self.last_layout_bounds.is_none_or(|previous| {
            previous.size.width != bounds.size.width
                || self.last_padding.is_none_or(|previous_padding| {
                    previous_padding.left + previous_padding.right != padding.left + padding.right
                })
        })
        {
            let size_hint = self
                .uniform_item_height
                .map(|height| size(Pixels::ZERO, height));
            self.items = SumTree::from_iter(
                self.items.iter().map(|item| ListItem::Unmeasured {
                    size_hint,
                    focus_handle: item.focus_handle(),
                }),
                (),
            );
            self.measuring_behavior.reset();
        }
        self.last_layout_bounds = Some(bounds);
        self.last_padding = Some(padding);
    }
    /// Re-anchor a pending scroll adjustment from a remeasure onto a newly set
    /// scroll position, so it clamps to the remeasured item's new height on
    /// the next layout instead of reverting the scroll.
    fn rebase_pending_scroll(&mut self, scroll_top: ListOffset) {
        let Some(pending) = self.pending_scroll.take() else {
            return;
        };
        if scroll_top.item_ix >= self.items.summary().count {
            return;
        }

        self.pending_scroll = match pending {
            PendingScroll::Absolute { .. } => Some(PendingScroll::Absolute {
                item_ix: scroll_top.item_ix,
                offset: scroll_top.offset_in_item,
            }),
            PendingScroll::Proportional(_) => {
                let mut cursor = self.items.cursor::<Count>(());
                cursor.seek(&Count(scroll_top.item_ix), Bias::Right);
                cursor
                    .item()
                    .and_then(|item| item.size_hint())
                    .filter(|size| size.height.0 > 0.0)
                    .map(|size| {
                        PendingScroll::Proportional(PendingScrollFraction {
                            item_ix: scroll_top.item_ix,
                            fraction: (scroll_top.offset_in_item.0 / size.height.0).clamp(0.0, 1.0),
                        })
                    })
            }
        };
    }

    fn max_scroll_offset(&self) -> Pixels {
        let bounds = self.last_layout_bounds.unwrap_or_default();
        let height = self
            .scrollbar_drag_start_height
            .unwrap_or_else(|| self.items.summary().height);
        let padding = self.last_padding.unwrap_or_default();
        (height + padding.top + padding.bottom - bounds.size.height).max(px(0.))
    }

    fn visible_range(
        items: &SumTree<ListItem>,
        height: Pixels,
        scroll_top: &ListOffset,
    ) -> Range<usize> {
        let mut cursor = items.cursor::<ListItemSummary>(());
        cursor.seek(&Count(scroll_top.item_ix), Bias::Right);
        let start_y = cursor.start().height + scroll_top.offset_in_item;
        cursor.seek_forward(&Height(start_y + height), Bias::Left);
        scroll_top.item_ix..cursor.start().count + 1
    }

    fn scroll(
        &mut self,
        scroll_top: &ListOffset,
        height: Pixels,
        delta: Point<Pixels>,
        current_view: EntityId,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Drop scroll events after a reset, since we can't calculate
        // the new logical scroll top without the item heights
        if self.reset {
            return;
        }

        let padding = self.last_padding.unwrap_or_default();
        let scroll_max =
            (self.items.summary().height + padding.top + padding.bottom - height).max(px(0.));
        let new_scroll_top = (self.scroll_top(scroll_top) - delta.y)
            .max(px(0.))
            .min(scroll_max);

        if self.alignment == ListAlignment::Bottom && new_scroll_top == scroll_max {
            self.pending_scroll = None;
            self.logical_scroll_top = None;
        } else {
            let (start, ..) =
                self.items
                    .find::<ListItemSummary, _>((), &Height(new_scroll_top), Bias::Right);
            let scroll_top = ListOffset {
                item_ix: start.count,
                offset_in_item: new_scroll_top - start.height,
            };
            // The user's scroll supersedes the position stashed by a
            // remeasure; re-anchor the pending adjustment so it doesn't revert
            // this scroll on the next layout.
            self.rebase_pending_scroll(scroll_top);
            self.logical_scroll_top = Some(scroll_top);
        }

        if delta.y > px(0.) {
            self.follow_state.stop_following();
        }

        if let Some(handler) = self.scroll_handler.as_mut() {
            let visible_range = Self::visible_range(&self.items, height, scroll_top);
            handler(
                &ListScrollEvent {
                    visible_range,
                    count: self.items.summary().count,
                    is_scrolled: self.logical_scroll_top.is_some(),
                    is_following_tail: matches!(
                        self.follow_state,
                        FollowState::Tail { is_following: true }
                    ),
                },
                window,
                cx,
            );
        }

        cx.notify(current_view);
    }

    fn logical_scroll_top(&self) -> ListOffset {
        self.logical_scroll_top
            .unwrap_or_else(|| match self.alignment {
                ListAlignment::Top => ListOffset {
                    item_ix: 0,
                    offset_in_item: px(0.),
                },
                ListAlignment::Bottom => ListOffset {
                    item_ix: self.items.summary().count,
                    offset_in_item: px(0.),
                },
            })
    }

    fn scroll_top(&self, logical_scroll_top: &ListOffset) -> Pixels {
        let (start, ..) = self.items.find::<ListItemSummary, _>(
            (),
            &Count(logical_scroll_top.item_ix),
            Bias::Right,
        );
        start.height + logical_scroll_top.offset_in_item
    }

    fn layout_all_items(
        &mut self,
        available_width: Pixels,
        render_item: &mut RenderItemFn,
        window: &mut Window,
        cx: &mut App,
    ) {
        match &mut self.measuring_behavior {
            ListMeasuringBehavior::Visible => {
                return;
            }
            ListMeasuringBehavior::Measure(has_measured) => {
                if *has_measured {
                    return;
                }
                *has_measured = true;
            }
        }

        let mut cursor = self.items.cursor::<Count>(());
        let available_item_space = size(
            AvailableSpace::Definite(available_width),
            AvailableSpace::MinContent,
        );

        let mut measured_items = Vec::default();

        for (ix, item) in cursor.enumerate() {
            let size = item.size().unwrap_or_else(|| {
                let mut element = render_item(ix, window, cx);
                element.layout_as_root(available_item_space, window, cx)
            });

            measured_items.push(ListItem::Measured {
                size,
                focus_handle: item.focus_handle(),
            });
        }

        self.items = SumTree::from_iter(measured_items, ());
    }

    fn layout_items(
        &mut self,
        available_width: Option<Pixels>,
        available_height: Pixels,
        padding: &Edges<Pixels>,
        render_item: &mut RenderItemFn,
        window: &mut Window,
        cx: &mut App,
    ) -> LayoutItemsResponse {
        let old_items = self.items.clone();
        let mut measured_items = VecDeque::new();
        let mut item_layouts = VecDeque::new();
        let mut rendered_height = padding.top;
        let mut max_item_width = px(0.);
        let mut scroll_top = self.logical_scroll_top();

        if self.follow_state.is_following() {
            scroll_top = ListOffset {
                item_ix: self.items.summary().count,
                offset_in_item: px(0.),
            };
            self.logical_scroll_top = Some(scroll_top);
        }

        let mut rendered_focused_item = false;

        let available_item_space = list_item_available_space(available_width, padding);

        let mut cursor = old_items.cursor::<Count>(());

        // Render items after the scroll top, including those in the trailing overdraw
        cursor.seek(&Count(scroll_top.item_ix), Bias::Right);
        for (ix, item) in cursor.by_ref().enumerate() {
            let visible_height = rendered_height - scroll_top.offset_in_item;
            if visible_height >= available_height + self.overdraw {
                break;
            }

            // Use the previously cached height and focus handle if available
            let mut size = item.size();

            // If we're within the visible area or the height wasn't cached, render and measure the item's element
            if visible_height < available_height || size.is_none() {
                let item_index = scroll_top.item_ix + ix;
                let mut element = render_item(item_index, window, cx);
                let element_size = element.layout_as_root(available_item_space, window, cx);
                size = Some(element_size);

                // If there's a pending scroll adjustment for the scroll-top
                // item, apply it.
                if ix == 0 {
                    if let Some(pending_scroll) = self.pending_scroll.take() {
                        match pending_scroll {
                            PendingScroll::Absolute { item_ix, offset }
                                if item_ix == scroll_top.item_ix =>
                            {
                                scroll_top.offset_in_item = offset.min(element_size.height);
                                self.logical_scroll_top = Some(scroll_top);
                            }
                            PendingScroll::Proportional(pending_scroll)
                                if pending_scroll.item_ix == scroll_top.item_ix =>
                            {
                                // Ensuring proportional scroll position is
                                // maintained after re-measuring.
                                scroll_top.offset_in_item =
                                    Pixels(pending_scroll.fraction * element_size.height.0);
                                self.logical_scroll_top = Some(scroll_top);
                            }
                            _ => {}
                        }
                    }
                }

                if visible_height < available_height {
                    item_layouts.push_back(ItemLayout {
                        index: item_index,
                        element,
                        size: element_size,
                    });
                    if item.contains_focused(window, cx) {
                        rendered_focused_item = true;
                    }
                }
            }

            let size = size.unwrap();
            rendered_height += size.height;
            max_item_width = max_item_width.max(size.width);
            measured_items.push_back(ListItem::Measured {
                size,
                focus_handle: item.focus_handle(),
            });
        }
        rendered_height += padding.bottom;

        // Prepare to start walking upward from the item at the scroll top.
        cursor.seek(&Count(scroll_top.item_ix), Bias::Right);

        // If the rendered items do not fill the visible region, then adjust
        // the scroll top upward.
        if rendered_height - scroll_top.offset_in_item < available_height {
            while rendered_height < available_height {
                cursor.prev();
                if let Some(item) = cursor.item() {
                    let item_index = cursor.start().0;
                    let mut element = render_item(item_index, window, cx);
                    let element_size = element.layout_as_root(available_item_space, window, cx);
                    let focus_handle = item.focus_handle();
                    rendered_height += element_size.height;
                    measured_items.push_front(ListItem::Measured {
                        size: element_size,
                        focus_handle,
                    });
                    item_layouts.push_front(ItemLayout {
                        index: item_index,
                        element,
                        size: element_size,
                    });
                    if item.contains_focused(window, cx) {
                        rendered_focused_item = true;
                    }
                } else {
                    break;
                }
            }

            scroll_top = ListOffset {
                item_ix: cursor.start().0,
                offset_in_item: rendered_height - available_height,
            };

            match self.alignment {
                ListAlignment::Top => {
                    scroll_top.offset_in_item = scroll_top.offset_in_item.max(px(0.));
                    self.logical_scroll_top = Some(scroll_top);
                }
                ListAlignment::Bottom => {
                    scroll_top = ListOffset {
                        item_ix: cursor.start().0,
                        offset_in_item: rendered_height - available_height,
                    };
                    self.logical_scroll_top = None;
                }
            };
        }

        // Measure items in the leading overdraw
        let mut leading_overdraw = scroll_top.offset_in_item;
        while leading_overdraw < self.overdraw {
            cursor.prev();
            if let Some(item) = cursor.item() {
                let size = if let ListItem::Measured { size, .. } = item {
                    *size
                } else {
                    let mut element = render_item(cursor.start().0, window, cx);
                    element.layout_as_root(available_item_space, window, cx)
                };

                leading_overdraw += size.height;
                measured_items.push_front(ListItem::Measured {
                    size,
                    focus_handle: item.focus_handle(),
                });
            } else {
                break;
            }
        }

        let measured_range = cursor.start().0..(cursor.start().0 + measured_items.len());
        let mut cursor = old_items.cursor::<Count>(());
        let mut new_items = cursor.slice(&Count(measured_range.start), Bias::Right);
        new_items.extend(measured_items, ());
        cursor.seek(&Count(measured_range.end), Bias::Right);
        new_items.append(cursor.suffix(), ());
        self.items = new_items;

        // If follow_tail mode is on but the user scrolled away
        // (is_following is false), check whether the current scroll
        // position has returned to the bottom.
        if self.follow_state.has_stopped_following() {
            let padding = self.last_padding.unwrap_or_default();
            let total_height = self.items.summary().height + padding.top + padding.bottom;
            let scroll_offset = self.scroll_top(&scroll_top);
            if scroll_offset + available_height >= total_height - px(1.0) {
                self.follow_state.start_following();
            }
        }

        // If none of the visible items are focused, check if an off-screen item is focused
        // and include it to be rendered after the visible items so keyboard interaction continues
        // to work for it.
        if !rendered_focused_item {
            let mut cursor = self
                .items
                .filter::<_, Count>((), |summary| summary.has_focus_handles);
            cursor.next();
            while let Some(item) = cursor.item() {
                if item.contains_focused(window, cx) {
                    let item_index = cursor.start().0;
                    let mut element = render_item(cursor.start().0, window, cx);
                    let size = element.layout_as_root(available_item_space, window, cx);
                    item_layouts.push_back(ItemLayout {
                        index: item_index,
                        element,
                        size,
                    });
                    break;
                }
                cursor.next();
            }
        }

        LayoutItemsResponse {
            max_item_width,
            scroll_top,
            item_layouts,
        }
    }

    fn prepaint_items(
        &mut self,
        bounds: Bounds<Pixels>,
        padding: Edges<Pixels>,
        autoscroll: bool,
        retained_targets: &[usize],
        render_item: &mut RenderItemFn,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<LayoutItemsResponse, ListOffset> {
        window.transact(|window| {
            match self.measuring_behavior {
                ListMeasuringBehavior::Measure(has_measured) if !has_measured => {
                    self.layout_all_items((bounds.size.width - padding.left - padding.right).max(px(0.)), render_item, window, cx);
                }
                _ => {}
            }

            let mut layout_response = self.layout_items(
                Some(bounds.size.width),
                bounds.size.height,
                &padding,
                render_item,
                window,
                cx,
            );

            let max = (self.items.summary().height + padding.top + padding.bottom
                - bounds.size.height)
                .max(px(0.));
            let logical = point(px(0.), -self.scroll_top(&layout_response.scroll_top));
            self.scroll
                .sync_virtual_viewport(bounds, point(px(0.), max), logical);
            let scroll = self.scroll.clone();
            let elastic = scroll.elastic_scroll().prepaint(
                &scroll,
                bounds,
                crate::ScrollAxes::Vertical,
                window,
                cx,
            );
            if elastic.y.abs() > self.overdraw {
                let overdraw = self.overdraw;
                self.overdraw = elastic.y.abs();
                layout_response = self.layout_items(
                    Some(bounds.size.width),
                    bounds.size.height,
                    &padding,
                    render_item,
                    window,
                    cx,
                );
                self.overdraw = overdraw;
            }

            for &index in retained_targets {
                if !layout_response.item_layouts.iter().any(|item| item.index == index) {
                    let mut element = render_item(index, window, cx);
                    let size = element.layout_as_root(list_item_available_space(Some(bounds.size.width), &padding), window, cx);
                    layout_response.item_layouts.push_back(ItemLayout { index, element, size });
                }
            }

            // Avoid honoring autoscroll requests from elements other than our children.
            window.take_autoscroll();

            // Only paint the visible items, if there is actually any space for them (taking padding into account)
            if bounds.size.height > padding.top + padding.bottom {
                let mut item_origin = bounds.origin + Point::new(padding.left, padding.top) + elastic;
                item_origin.y -= layout_response.scroll_top.offset_in_item;
                let logical_scroll_top = self.scroll_top(&layout_response.scroll_top);
                let mut next_item_index = layout_response.scroll_top.item_ix;
                for item in &mut layout_response.item_layouts {
                    if item.index != next_item_index {
                        // Focused off-screen items are appended for input and accessibility
                        // registration, not as consecutive visible content.
                        let logical_item_top = self.scroll_top(&ListOffset {
                            item_ix: item.index,
                            offset_in_item: Pixels::ZERO,
                        });
                        item_origin.y = bounds.top() + padding.top + elastic.y + logical_item_top
                            - logical_scroll_top;
                    }
                    next_item_index = item.index + 1;
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        item.element.prepaint_at(item_origin, window, cx);
                    });

                    if let Some(autoscroll_bounds) = window.take_autoscroll()
                        && autoscroll
                    {
                        if autoscroll_bounds.top() < bounds.top() {
                            let mut item_ix = item.index;
                            let mut offset_in_item = autoscroll_bounds.top() - item_origin.y;

                            // The requested top can sit above this item's own
                            // top. Walk into earlier items so the offset stays
                            // non-negative and no blank space appears above the
                            // list.
                            if offset_in_item < Pixels::ZERO {
                                let mut cursor = self.items.cursor::<Count>(());
                                cursor.seek(&Count(item_ix), Bias::Right);
                                while offset_in_item < Pixels::ZERO {
                                    cursor.prev();
                                    let Some(prev_item) = cursor.item() else {
                                        offset_in_item = Pixels::ZERO;
                                        break;
                                    };
                                    let size = prev_item.size().unwrap_or_else(|| {
                                        let mut element = render_item(cursor.start().0, window, cx);
                                        let item_available_size = list_item_available_space(Some(bounds.size.width), &padding);
                                        element.layout_as_root(item_available_size, window, cx)
                                    });
                                    item_ix = cursor.start().0;
                                    offset_in_item += size.height;
                                }
                            }

                            return Err(ListOffset {
                                item_ix,
                                offset_in_item,
                            });
                        } else if autoscroll_bounds.bottom() > bounds.bottom() {
                            let mut cursor = self.items.cursor::<Count>(());
                            cursor.seek(&Count(item.index), Bias::Right);
                            let mut height = bounds.size.height - padding.top - padding.bottom;

                            // Account for the height of the element down until the autoscroll bottom.
                            height -= autoscroll_bounds.bottom() - item_origin.y;

                            // Keep decreasing the scroll top until we fill all the available space.
                            while height > Pixels::ZERO {
                                cursor.prev();
                                let Some(item) = cursor.item() else { break };

                                let size = item.size().unwrap_or_else(|| {
                                    let mut item = render_item(cursor.start().0, window, cx);
                                    let item_available_size =
                                        list_item_available_space(Some(bounds.size.width), &padding);
                                    item.layout_as_root(item_available_size, window, cx)
                                });
                                height -= size.height;
                            }

                            return Err(ListOffset {
                                item_ix: cursor.start().0,
                                offset_in_item: if height < Pixels::ZERO {
                                    -height
                                } else {
                                    Pixels::ZERO
                                },
                            });
                        }
                    }

                    item_origin.y += item.size.height;
                }
            } else {
                layout_response.item_layouts.clear();
            }

            Ok(layout_response)
        })
    }

    // Scrollbar support

    fn set_offset_from_scrollbar(&mut self, point: Point<Pixels>) {
        let Some(bounds) = self.last_layout_bounds else {
            return;
        };
        let height = bounds.size.height;

        let padding = self.last_padding.unwrap_or_default();
        // Scrollbar drag positions are computed from the content height
        // captured at drag start, so map them back using the same height.
        let content_height = self
            .scrollbar_drag_start_height
            .unwrap_or_else(|| self.items.summary().height);
        let scroll_max = (content_height + padding.top + padding.bottom - height).max(px(0.));
        let new_scroll_top = (-point.y).max(px(0.)).min(scroll_max);

        // If content grew during the drag, the frozen bottom is below the
        // live bottom. Treat dragging to the frozen end as resuming tail follow.
        let dragged_to_end =
            scroll_max > px(0.) && new_scroll_top >= (scroll_max - px(1.0)).max(px(0.));
        if dragged_to_end && matches!(self.follow_state, FollowState::Tail { .. }) {
            self.follow_state = FollowState::Tail { is_following: true };
            let item_count = self.items.summary().count;
            self.pending_scroll = None;
            self.logical_scroll_top = Some(ListOffset {
                item_ix: item_count,
                offset_in_item: px(0.),
            });
            return;
        }

        self.follow_state.stop_following();

        if self.alignment == ListAlignment::Bottom && new_scroll_top == scroll_max {
            self.pending_scroll = None;
            self.logical_scroll_top = None;
        } else {
            let (start, _, _) =
                self.items
                    .find::<ListItemSummary, _>((), &Height(new_scroll_top), Bias::Right);

            let scroll_top = ListOffset {
                item_ix: start.count,
                offset_in_item: new_scroll_top - start.height,
            };
            self.rebase_pending_scroll(scroll_top);
            self.logical_scroll_top = Some(scroll_top);
        }
    }
}

impl std::fmt::Debug for ListItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unmeasured { .. } => write!(f, "Unrendered"),
            Self::Measured { size, .. } => f.debug_struct("Rendered").field("size", size).finish(),
        }
    }
}

/// An offset into the list's items, in terms of the item index and the number
/// of pixels off the top left of the item.
#[derive(Debug, Clone, Copy, Default)]
pub struct ListOffset {
    /// The index of an item in the list
    pub item_ix: usize,
    /// The number of pixels to offset from the item index.
    pub offset_in_item: Pixels,
}

impl Element for List {
    type RequestLayoutState = ();
    type PrepaintState = ListPrepaintState;

    fn id(&self) -> Option<crate::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (crate::LayoutId, Self::RequestLayoutState) {
        let layout_id = match self.sizing_behavior {
            ListSizingBehavior::Infer => {
                let mut style = Style::default();
                style.overflow.y = Overflow::Scroll;
                style.refine(&self.style);
                window.with_text_style(style.text_style().cloned(), |window| {
                    let state = &mut *self.state.0.borrow_mut();

                    let available_height = if let Some(last_bounds) = state.last_layout_bounds {
                        last_bounds.size.height
                    } else {
                        // If we don't have the last layout bounds (first render),
                        // we might just use the overdraw value as the available height to layout enough items.
                        state.overdraw
                    };
                    let padding = style.padding.to_pixels(
                        state.last_layout_bounds.unwrap_or_default().size.into(),
                        window.rem_size(),
                    );

                    let renderer = self.render_item.clone();
                    let mut render = move |index, window: &mut Window, cx: &mut App| {
                        renderer.borrow_mut().take(index, window, cx)
                    };
                    let layout_response = state.layout_items(
                        None,
                        available_height,
                        &padding,
                        &mut render,
                        window,
                        cx,
                    );
                    let max_element_width = layout_response.max_item_width;

                    let summary = state.items.summary();
                    let total_height = summary.height;

                    window.request_measured_layout(
                        style,
                        move |known_dimensions, available_space, _window, _cx| {
                            let width =
                                known_dimensions
                                    .width
                                    .unwrap_or(match available_space.width {
                                        AvailableSpace::Definite(x) => max_element_width.min(x),
                                        AvailableSpace::MinContent | AvailableSpace::MaxContent => {
                                            max_element_width
                                        }
                                    });
                            let height = match available_space.height {
                                AvailableSpace::Definite(height) => total_height.min(height),
                                AvailableSpace::MinContent | AvailableSpace::MaxContent => {
                                    total_height
                                }
                            };
                            size(width, height)
                        },
                    )
                })
            }
            ListSizingBehavior::Auto => {
                let mut style = Style::default();
                style.refine(&self.style);
                window.with_text_style(style.text_style().cloned(), |window| {
                    window.request_layout(style, None, cx)
                })
            }
        };
        if let Some(session) = &self.layout_session {
            let mut session = session.borrow_mut();
            session.layout = Some(layout_id);
            session.style = self.style.clone();
            session.context = Some(ListLayoutContext::capture(window));
        }
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> ListPrepaintState {
        let state = &mut *self.state.0.borrow_mut();
        state.reset = false;

        let mut style = Style::default();
        style.refine(&self.style);

        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);

        let padding = style
            .padding
            .to_pixels(bounds.size.into(), window.rem_size());
        state.prepare_geometry(bounds, padding);
        if let Some(session) = &self.layout_session {
            session.borrow_mut().prepainted = true;
        }
        let renderer = self.render_item.clone();
        let mut render = move |index, window: &mut Window, cx: &mut App| {
            renderer.borrow_mut().take(index, window, cx)
        };
        let retained_targets = self.layout_session.as_ref().map(|session| session.borrow().target_indices.clone()).unwrap_or_default();
        let layout = match state.prepaint_items(bounds, padding, true, &retained_targets, &mut render, window, cx) {
            Ok(layout) => layout,
            Err(autoscroll_request) => {
                state.logical_scroll_top = Some(autoscroll_request);
                state
                    .prepaint_items(bounds, padding, false, &retained_targets, &mut render, window, cx)
                    .unwrap()
            }
        };

        state.last_layout_bounds = Some(bounds);
        state.last_padding = Some(padding);
        ListPrepaintState { hitbox, layout }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<crate::Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let current_view = window.current_view();

        // Register the scroll listener before painting children so that, in
        // the bubble phase (which runs in reverse registration order),
        // children's scroll-wheel handlers run first and can stop propagation
        // to prevent the list from scrolling. This matches the ordering of
        // div-based scroll containers.
        let list_state = self.state.clone();
        let height = bounds.size.height;
        let scroll_top = prepaint.layout.scroll_top;
        let hitbox = prepaint.hitbox.clone();
        let scroll = self.state.0.borrow().scroll.clone();
        let elastic = scroll.elastic_scroll();
        let mut accumulated = Point::<Pixels>::default();
        let mut filtered = Point::<Pixels>::default();
        let restrict_scroll_to_axis = self.style.restrict_scroll_to_axis.unwrap_or(true);
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                filtered = if hitbox.should_handle_scroll(window)
                    && restrict_scroll_to_axis
                    && event.is_continuous()
                {
                    scroll.filter_scroll_delta(event, px(20.))
                } else {
                    event.delta.pixel_delta(px(20.))
                };
                elastic.scroll_event(
                    &scroll,
                    &hitbox,
                    crate::ScrollAxes::Vertical,
                    event,
                    filtered,
                    current_view,
                    window,
                    cx,
                );
            } else if hitbox.should_handle_scroll(window) && window.accepts_scroll_gesture(&scroll)
            {
                accumulated += filtered;
                let before = list_state.scroll_px_offset_for_scrollbar();
                list_state.0.borrow_mut().scroll(
                    &scroll_top,
                    height,
                    accumulated,
                    current_view,
                    window,
                    cx,
                );
                let after = list_state.scroll_px_offset_for_scrollbar();
                scroll.set_offset(after);
                if after != before && event.is_continuous() {
                    window.claim_scroll_gesture(&scroll);
                }
                if after != before || (event.is_continuous() && window.owns_scroll_gesture(&scroll)) {
                    cx.stop_propagation();
                }
            }
        });

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for item in &mut prepaint.layout.item_layouts {
                item.element.paint(window, cx);
            }
        });
    }
}

impl IntoElement for List {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Styled for List {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl sum_tree::Item for ListItem {
    type Summary = ListItemSummary;

    fn summary(&self, _: ()) -> Self::Summary {
        match self {
            ListItem::Unmeasured {
                size_hint,
                focus_handle,
            } => ListItemSummary {
                count: 1,
                rendered_count: 0,
                unrendered_count: 1,
                height: if let Some(size) = size_hint {
                    size.height
                } else {
                    px(0.)
                },
                has_focus_handles: focus_handle.is_some(),
                has_unknown_height: size_hint.is_none(),
            },
            ListItem::Measured {
                size, focus_handle, ..
            } => ListItemSummary {
                count: 1,
                rendered_count: 1,
                unrendered_count: 0,
                height: size.height,
                has_focus_handles: focus_handle.is_some(),
                has_unknown_height: false,
            },
        }
    }
}

impl sum_tree::ContextLessSummary for ListItemSummary {
    fn zero() -> Self {
        Default::default()
    }

    fn add_summary(&mut self, summary: &Self) {
        self.count += summary.count;
        self.rendered_count += summary.rendered_count;
        self.unrendered_count += summary.unrendered_count;
        self.height += summary.height;
        self.has_focus_handles |= summary.has_focus_handles;
        self.has_unknown_height |= summary.has_unknown_height;
    }
}

impl<'a> sum_tree::Dimension<'a, ListItemSummary> for Count {
    fn zero(_cx: ()) -> Self {
        Default::default()
    }

    fn add_summary(&mut self, summary: &'a ListItemSummary, _: ()) {
        self.0 += summary.count;
    }
}

impl<'a> sum_tree::Dimension<'a, ListItemSummary> for Height {
    fn zero(_cx: ()) -> Self {
        Default::default()
    }

    fn add_summary(&mut self, summary: &'a ListItemSummary, _: ()) {
        self.0 += summary.height;
    }
}

impl sum_tree::SeekTarget<'_, ListItemSummary, ListItemSummary> for Count {
    fn cmp(&self, other: &ListItemSummary, _: ()) -> std::cmp::Ordering {
        self.0.partial_cmp(&other.count).unwrap()
    }
}

impl sum_tree::SeekTarget<'_, ListItemSummary, ListItemSummary> for Height {
    fn cmp(&self, other: &ListItemSummary, _: ()) -> std::cmp::Ordering {
        self.0.partial_cmp(&other.height).unwrap()
    }
}

#[cfg(test)]
mod test {

    use gpui::{ScrollDelta, ScrollEvent};
    use std::cell::Cell;
    use std::rc::Rc;

    use crate::{
        self as gpui, AppContext, Bounds, Context, Element, FollowMode, InteractiveElement,
        IntoElement, ListState, Render, StatefulInteractiveElement, Styled, TestAppContext, Window, canvas, div, list, point,
        px, size,
    };

    #[gpui::test]
    fn independent_precise_wheel_switches_between_div_and_list(
        cx: &mut TestAppContext,
    ) {
        use crate::{ParentElement, ScrollHandle, ScrollSource, TouchPhase};

        struct TwoViewports {
            sidebar: ScrollHandle,
            document: ListState,
        }
        impl Render for TwoViewports {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .gap(px(20.))
                    .child(
                        div()
                            .id("gesture-sidebar")
                            .w(px(100.))
                            .h(px(100.))
                            .overflow_y_scroll()
                            .track_scroll(&self.sidebar)
                            .child(div().h(px(800.)).flex_none()),
                    )
                    .child(
                        list(self.document.clone(), |_, _, _| {
                            div().h(px(20.)).into_any_element()
                        })
                        .with_sizing_behavior(crate::ListSizingBehavior::Auto)
                        .w(px(100.))
                        .h(px(100.)),
                    )
            }
        }

        let sidebar = ScrollHandle::new();
        let document = ListState::new(40, crate::ListAlignment::Top, px(0.)).measure_all();
        let (_, cx) = cx.add_window_view(|_, _| TwoViewports {
            sidebar: sidebar.clone(),
            document: document.clone(),
        });
        cx.simulate_resize(size(px(240.), px(120.)));
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let sidebar_before = sidebar.offset().y;
        cx.simulate_event(ScrollEvent {
            position: point(px(50.), px(50.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-20.))),
            modifiers: Default::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::DiscretePointer,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(sidebar.offset().y < sidebar_before, "The sidebar must actually scroll");

        let document_before = document.scroll_px_offset_for_scrollbar().y;
        cx.simulate_event(ScrollEvent {
            position: point(px(170.), px(50.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-20.))),
            modifiers: Default::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::DiscretePointer,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let document_after_moved = document.scroll_px_offset_for_scrollbar().y;
        assert!(
            document_after_moved < document_before,
            "An independent precise wheel must scroll the list after the sidebar",
        );
        cx.update(|window, _| {
            assert!(window.accepts_scroll_gesture(&sidebar));
        });
    }

    #[gpui::test]
    fn nested_contact_and_momentum_keep_the_child_viewport_owner(cx: &mut TestAppContext) {
        use crate::{ParentElement, ScrollHandle, ScrollSource, TouchPhase};
        struct NestedViewports {
            child: ScrollHandle,
            outer: ListState,
        }
        impl Render for NestedViewports {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let child = self.child.clone();
                list(self.outer.clone(), move |index, _, _| {
                    if index == 0 {
                        div()
                            .h(px(100.))
                            .child(
                                div()
                                    .id("nested-gesture-child")
                                    .w(px(100.))
                                    .h(px(100.))
                                    .overflow_y_scroll()
                                    .track_scroll(&child)
                                    .child(div().h(px(400.)).flex_none()),
                            )
                            .into_any_element()
                    } else {
                        div().h(px(100.)).into_any_element()
                    }
                })
                .with_sizing_behavior(crate::ListSizingBehavior::Auto)
                .w(px(120.))
                .h(px(120.))
            }
        }
        let child = ScrollHandle::new();
        let outer = ListState::new(10, crate::ListAlignment::Top, px(0.)).measure_all();
        let (_, cx) = cx.add_window_view(|_, _| NestedViewports {
            child: child.clone(),
            outer: outer.clone(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let outer_before = outer.scroll_px_offset_for_scrollbar();
        for (delta, touch_phase) in [
            (-20., TouchPhase::Started),
            (-1000., TouchPhase::Moved),
            (0., TouchPhase::Ended),
            (-40., TouchPhase::Moved),
        ] {
            cx.simulate_event(ScrollEvent {
                position: point(px(50.), px(50.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(delta))),
                modifiers: Default::default(),
                touch_phase,
                source: ScrollSource::Pointer,
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(outer.scroll_px_offset_for_scrollbar(), outer_before);
            cx.update(|window, _| {
                assert!(window.owns_scroll_gesture(&child));
            });
        }
        assert!(child.offset().y < px(0.), "The child must actually scroll");
    }

    #[gpui::test]
    fn unrelated_scroll_does_not_lock_list_axis(cx: &mut TestAppContext) {
        use crate::TouchPhase;
        struct AxisList(ListState);
        impl Render for AxisList {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(20.)).into_any_element()
                })
                .with_sizing_behavior(crate::ListSizingBehavior::Auto)
                .w(px(100.))
                .h(px(100.))
            }
        }
        let state = ListState::new(20, crate::ListAlignment::Top, px(10.)).measure_all();
        state.scroll_to(crate::ListOffset {
            item_ix: 2,
            offset_in_item: px(0.),
        });
        let (_, cx) = cx.add_window_view(|_, _| AxisList(state.clone()));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let before = state.scroll_px_offset_for_scrollbar().y;
        for (position, delta, touch_phase) in [
            (
                point(px(150.), px(150.)),
                point(px(40.), px(0.)),
                TouchPhase::Started,
            ),
            (
                point(px(50.), px(50.)),
                point(px(0.), px(-4.)),
                TouchPhase::Moved,
            ),
        ] {
            cx.simulate_event(ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(delta),
                modifiers: Default::default(),
                touch_phase,
                source: crate::ScrollSource::Pointer,
            });
        }
        assert_eq!(
            state.scroll_px_offset_for_scrollbar().y,
            before - px(4.),
            "An outside gesture must not suppress the list's next vertical input"
        );
    }

    #[gpui::test]
    fn bottom_bounce_keeps_a_focused_first_item_at_its_logical_position(cx: &mut TestAppContext) {
        use crate::{FocusHandle, ListAlignment, ScrollSource, TouchPhase};
        struct FocusedList {
            state: ListState,
            first: FocusHandle,
        }
        impl Render for FocusedList {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let first = self.first.clone();
                list(self.state.clone(), move |index, _, _| {
                    let mut row = div()
                        .id(index)
                        .w_full()
                        .h(px(80. + (index % 3) as f32 * 10.));
                    if index == 0 {
                        row = row
                            .track_focus(&first)
                            .bg(crate::red())
                            .debug_selector(|| "offscreen-focused-first".into());
                    }
                    row.into_any_element()
                })
                .w(px(200.))
                .h(px(120.))
                .into_any_element()
            }
        }
        let state = ListState::new(0, ListAlignment::Top, px(10.)).measure_all();
        let (view, cx) = cx.add_window_view(|_, cx| {
            let first = cx.focus_handle();
            state.splice_focusable(
                0..0,
                (0..20).map(|index| {
                    if index == 0 {
                        Some(first.clone())
                    } else {
                        None
                    }
                }),
            );
            FocusedList {
                state: state.clone(),
                first,
            }
        });
        cx.update(|window, cx| {
            view.read(cx).first.clone().focus(window, cx);
            window.draw(cx).clear(cx);
        });
        state.scroll_to_end();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let viewport = state.0.borrow().last_layout_bounds.unwrap();
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(-120.))),
            modifiers: Default::default(),
            touch_phase: TouchPhase::Started,
            source: ScrollSource::Pointer,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let first = cx
            .debug_bounds("offscreen-focused-first")
            .expect("focused item remains registered");
        let scroll = state.0.borrow().scroll.clone();
        assert!(
            scroll.overscroll_offset().y < px(0.),
            "the fixture must exercise bottom overscroll"
        );
        assert!(
            first.bottom() < viewport.top(),
            "offscreen focused item must retain its logical position: first={first:?}, viewport={viewport:?}, elastic={:?}",
            scroll.overscroll_offset()
        );
        cx.update(|window, _| {
            assert!(
                !window
                    .painted_quads()
                    .iter()
                    .any(|quad| quad.background.as_solid() == Some(crate::red())
                        && !quad.bounds.intersect(&quad.content_mask.bounds).is_empty()),
                "the focused first row must not paint into the bottom bounce gap"
            );
        });
    }

    #[gpui::test]
    fn top_bounce_keeps_a_focused_last_item_at_its_logical_position(cx: &mut TestAppContext) {
        use crate::{FocusHandle, ListAlignment, ListOffset, Pixels, ScrollSource, TouchPhase};
        struct FocusedTail {
            state: ListState,
            tail: FocusHandle,
        }
        impl Render for FocusedTail {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let tail = self.tail.clone();
                list(self.state.clone(), move |index, _, _| {
                    let mut row = div()
                        .id(index)
                        .w_full()
                        .h(px(80. + (index % 3) as f32 * 10.));
                    if index == 19 {
                        row = row
                            .track_focus(&tail)
                            .debug_selector(|| "offscreen-focused-last".into());
                    }
                    row.into_any_element()
                })
                .w(px(200.))
                .h(px(120.))
                .into_any_element()
            }
        }
        let state = ListState::new(0, ListAlignment::Top, px(10.)).measure_all();
        let (view, cx) = cx.add_window_view(|_, cx| {
            let tail = cx.focus_handle();
            state.splice_focusable(
                0..0,
                (0..20).map(|index| {
                    if index == 19 {
                        Some(tail.clone())
                    } else {
                        None
                    }
                }),
            );
            FocusedTail {
                state: state.clone(),
                tail,
            }
        });
        cx.update(|window, cx| {
            view.read(cx).tail.clone().focus(window, cx);
            window.draw(cx).clear(cx);
        });
        state.scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: Pixels::ZERO,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let viewport = state.0.borrow().last_layout_bounds.unwrap();
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(120.))),
            modifiers: Default::default(),
            touch_phase: TouchPhase::Started,
            source: ScrollSource::Pointer,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let tail = cx
            .debug_bounds("offscreen-focused-last")
            .expect("focused tail remains registered");
        let scroll = state.0.borrow().scroll.clone();
        assert!(
            scroll.overscroll_offset().y > px(0.),
            "the fixture must exercise top overscroll"
        );
        let logical_tail_top = (0..19).fold(Pixels::ZERO, |height, index| {
            height + px(80. + (index % 3) as f32 * 10.)
        });
        assert_eq!(
            tail.top(),
            viewport.top() + logical_tail_top + scroll.overscroll_offset().y
        );
        assert!(
            tail.top() > viewport.bottom(),
            "focused tail must stay below the viewport"
        );
    }

    #[gpui::test]
    fn list_bounce_preserves_viewport_and_moves_hitboxes(cx: &mut TestAppContext) {
        use crate::{ParentElement, ScrollSource, StatefulInteractiveElement, TouchPhase};
        struct BounceList {
            state: ListState,
            clicks: Rc<Cell<usize>>,
        }
        impl Render for BounceList {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let clicks = self.clicks.clone();
                div()
                    .w(px(200.))
                    .h(px(140.))
                    .child(div().h(px(20.)).debug_selector(|| "fixed-header".into()))
                    .child(
                        list(self.state.clone(), move |ix, _, _| {
                            let clicks = clicks.clone();
                            div()
                                .id(ix)
                                .h(px(80.))
                                .w_full()
                                .child(
                                    div()
                                        .id(("target", ix))
                                        .w(px(40.))
                                        .h(px(12.))
                                        .debug_selector(move || format!("list-target-{ix}"))
                                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                                )
                                .into_any_element()
                        })
                        .with_sizing_behavior(crate::ListSizingBehavior::Auto)
                        .w(px(200.))
                        .h(px(120.)),
                    )
            }
        }
        let state = ListState::new(20, crate::ListAlignment::Top, px(10.)).measure_all();
        let clicks = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view(|_, _| BounceList {
            state: state.clone(),
            clicks: clicks.clone(),
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let viewport = state.0.borrow().last_layout_bounds.unwrap();
        let header = cx.debug_bounds("fixed-header").unwrap();
        let target = cx.debug_bounds("list-target-0").unwrap();
        let scroll = state.0.borrow().scroll.clone();
        for (phase, delta) in [
            (TouchPhase::Started, point(px(40.), px(0.))),
            (TouchPhase::Moved, point(px(10.), px(1.))),
        ] {
            cx.simulate_event(ScrollEvent {
                position: viewport.center(),
                delta: ScrollDelta::Pixels(delta),
                modifiers: Default::default(),
                touch_phase: phase,
                source: ScrollSource::Pointer,
            });
        }
        assert_eq!(scroll.offset(), point(px(0.), px(0.)));
        assert_eq!(
            scroll.overscroll_offset(),
            point(px(0.), px(0.)),
            "Horizontal input must not bounce a vertical list"
        );
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(90.))),
            modifiers: Default::default(),
            touch_phase: TouchPhase::Started,
            source: ScrollSource::Pointer,
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let moved = cx.debug_bounds("list-target-0").unwrap();
        assert!(moved.top() > target.bottom());
        assert_eq!(state.0.borrow().last_layout_bounds.unwrap(), viewport);
        assert_eq!(cx.debug_bounds("fixed-header").unwrap(), header);
        assert_eq!(scroll.offset(), point(px(0.), px(0.)));
        assert!((moved.top() - target.top() - scroll.overscroll_offset().y).abs() < px(0.5));
        cx.simulate_click(target.center(), Default::default());
        assert_eq!(
            clicks.get(),
            0,
            "Old hitbox must leave the exposed viewport background"
        );
        cx.simulate_click(moved.center(), Default::default());
        assert_eq!(clicks.get(), 1);
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(0.))),
            modifiers: Default::default(),
            touch_phase: TouchPhase::Ended,
            source: ScrollSource::Pointer,
        });
        // ElasticScroll samples the monotonic clock, independently of the test executor.
        std::thread::sleep(std::time::Duration::from_secs(2));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        assert_eq!(scroll.overscroll_offset(), point(px(0.), px(0.)));
        assert_eq!(cx.debug_bounds("list-target-0").unwrap(), target);
    }

    #[gpui::test]
    fn test_autoscroll_above_item_top_renders_items_above(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(5, crate::ListAlignment::Top, px(10.));
        state.scroll_to(gpui::ListOffset {
            item_ix: 2,
            offset_in_item: px(0.),
        });

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |ix, _, _| {
                    if ix == 2 {
                        // Request an autoscroll whose top sits 30px above item 2's
                        // own top, mimicking a scroll-margin overshoot.
                        canvas(
                            |bounds, window, _| {
                                window.request_autoscroll(Bounds::from_corners(
                                    point(bounds.left(), bounds.top() - px(30.)),
                                    point(bounds.right(), bounds.top() + px(5.)),
                                ));
                            },
                            |_, _, _, _| {},
                        )
                        .h(px(20.))
                        .w_full()
                        .into_any()
                    } else {
                        div().h(px(20.)).w_full().into_any()
                    }
                })
                .w_full()
                .h_full()
            }
        }

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(60.)), |_, cx| {
            cx.new(|_| TestView(state.clone())).into_any_element()
        });

        // 30px above item 2's top, with 20px items, lands 10px into item 0.
        let scroll_top = state.logical_scroll_top();
        assert!(
            scroll_top.offset_in_item >= px(0.),
            "offset_in_item must never be negative (would leave blank space above), got {:?}",
            scroll_top.offset_in_item,
        );
        assert_eq!(scroll_top.item_ix, 0);
        assert_eq!(scroll_top.offset_in_item, px(10.));
    }

    #[gpui::test]
    fn test_reset_after_paint_before_scroll(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(5, crate::ListAlignment::Top, px(10.));

        // Ensure that the list is scrolled to the top
        state.scroll_to(gpui::ListOffset {
            item_ix: 0,
            offset_in_item: px(0.0),
        });

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(10.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        // Paint
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(20.)), |_, cx| {
            cx.new(|_| TestView(state.clone())).into_any_element()
        });

        // Reset
        state.reset(5);

        // And then receive a scroll event _before_ the next paint
        cx.simulate_event(ScrollEvent {
            position: point(px(1.), px(1.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-500.))),
            ..Default::default()
        });

        // Scroll position should stay at the top of the list
        assert_eq!(state.logical_scroll_top().item_ix, 0);
        assert_eq!(state.logical_scroll_top().offset_in_item, px(0.));
    }

    #[gpui::test]
    fn test_scroll_by_positive_and_negative_distance(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(5, crate::ListAlignment::Top, px(10.));

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(20.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        // Paint
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(100.)), |_, cx| {
            cx.new(|_| TestView(state.clone())).into_any_element()
        });

        // Test positive distance: start at item 1, move down 30px
        state.scroll_by(px(30.));

        // Should move to item 2
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 1);
        assert_eq!(offset.offset_in_item, px(10.));

        // Test negative distance: start at item 2, move up 30px
        state.scroll_by(px(-30.));

        // Should move back to item 1
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 0);
        assert_eq!(offset.offset_in_item, px(0.));

        // Test zero distance
        state.scroll_by(px(0.));
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 0);
        assert_eq!(offset.offset_in_item, px(0.));
    }

    #[gpui::test]
    fn test_child_scroll_handler_can_stop_list_scroll(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(5, crate::ListAlignment::Top, px(10.));
        let child_saw_event = Rc::new(Cell::new(false));

        struct TestView {
            state: ListState,
            child_saw_event: Rc<Cell<bool>>,
        }
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let child_saw_event = self.child_saw_event.clone();
                list(self.state.clone(), move |_, _, _| {
                    let child_saw_event = child_saw_event.clone();
                    div()
                        .h(px(20.))
                        .w_full()
                        .on_scroll(move |_, _, cx| {
                            child_saw_event.set(true);
                            cx.stop_propagation();
                        })
                        .into_any()
                })
                .w_full()
                .h_full()
            }
        }

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(100.)), |_, cx| {
            cx.new(|_| TestView {
                state: state.clone(),
                child_saw_event: child_saw_event.clone(),
            })
            .into_any_element()
        });

        cx.simulate_event(ScrollEvent {
            position: point(px(50.), px(10.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-30.))),
            ..Default::default()
        });

        assert!(
            child_saw_event.get(),
            "the child's scroll-wheel handler should run"
        );
        // The child stopped propagation, so the list must not have scrolled.
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 0);
        assert_eq!(offset.offset_in_item, px(0.));
    }

    struct TestListView(ListState);
    impl Render for TestListView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            list(self.0.clone(), |_, _, _| {
                div().h(px(20.)).w_full().into_any()
            })
            .w_full()
            .h_full()
        }
    }

    #[gpui::test]
    fn test_item_viewport_queries_return_none_before_layout(_cx: &mut TestAppContext) {
        let state = ListState::new(5, crate::ListAlignment::Top, px(10.)).measure_all();

        assert_eq!(state.item_is_above_viewport(0), None);
        assert_eq!(state.item_is_below_viewport(0), None);
    }

    #[gpui::test]
    fn test_item_viewport_queries_before_logical_scroll_top(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(5, crate::ListAlignment::Top, px(10.)).measure_all();

        state.scroll_to(gpui::ListOffset {
            item_ix: 2,
            offset_in_item: px(0.),
        });
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(20.)), |_, cx| {
            cx.new(|_| TestListView(state.clone())).into_any_element()
        });

        assert_eq!(state.item_is_above_viewport(1), Some(true));
        assert_eq!(state.item_is_below_viewport(1), Some(false));
    }

    #[gpui::test]
    fn test_item_viewport_queries_measured_item_inside_viewport(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(5, crate::ListAlignment::Top, px(10.)).measure_all();

        state.scroll_to(gpui::ListOffset {
            item_ix: 2,
            offset_in_item: px(0.),
        });
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(20.)), |_, cx| {
            cx.new(|_| TestListView(state.clone())).into_any_element()
        });

        assert_eq!(state.item_is_above_viewport(2), Some(false));
        assert_eq!(state.item_is_below_viewport(2), Some(false));
    }

    #[gpui::test]
    fn test_item_viewport_queries_measured_item_above_viewport(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(5, crate::ListAlignment::Top, px(10.)).measure_all();

        state.scroll_to(gpui::ListOffset {
            item_ix: 2,
            offset_in_item: px(20.),
        });
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(20.)), |_, cx| {
            cx.new(|_| TestListView(state.clone())).into_any_element()
        });

        assert_eq!(state.item_is_above_viewport(2), Some(true));
        assert_eq!(state.item_is_below_viewport(2), Some(false));
    }

    #[gpui::test]
    fn test_item_viewport_queries_measured_item_below_viewport(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(5, crate::ListAlignment::Top, px(10.)).measure_all();

        state.scroll_to(gpui::ListOffset {
            item_ix: 2,
            offset_in_item: px(0.),
        });
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(20.)), |_, cx| {
            cx.new(|_| TestListView(state.clone())).into_any_element()
        });

        assert_eq!(state.item_is_above_viewport(3), Some(false));
        assert_eq!(state.item_is_below_viewport(3), Some(true));
    }

    #[gpui::test]
    fn test_item_viewport_queries_remain_stable_with_zero_height_viewport(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(5, crate::ListAlignment::Top, px(10.)).measure_all();

        state.scroll_to(gpui::ListOffset {
            item_ix: 2,
            offset_in_item: px(0.),
        });
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(20.)), |_, cx| {
            cx.new(|_| TestListView(state.clone())).into_any_element()
        });

        assert_eq!(state.item_is_above_viewport(3), Some(false));
        assert_eq!(state.item_is_below_viewport(3), Some(true));

        // Squeeze the list to zero height, e.g. because a sibling element
        // (sized based on the queries above) consumed all the space. The
        // answers must remain definitive rather than becoming `None`,
        // otherwise the sibling's size can oscillate between frames.
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(0.)), |_, cx| {
            cx.new(|_| TestListView(state.clone())).into_any_element()
        });

        assert_eq!(state.item_is_above_viewport(1), Some(true));
        assert_eq!(state.item_is_below_viewport(1), Some(false));
        assert_eq!(state.item_is_above_viewport(3), Some(false));
        assert_eq!(state.item_is_below_viewport(3), Some(true));
    }

    #[gpui::test]
    fn test_item_viewport_queries_after_scroll_to_end_before_layout(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(5, crate::ListAlignment::Top, px(10.)).measure_all();

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(20.)), |_, cx| {
            cx.new(|_| TestListView(state.clone())).into_any_element()
        });

        state.scroll_to_end();

        assert_eq!(state.logical_scroll_top().item_ix, state.item_count());
        assert_eq!(state.item_is_above_viewport(0), Some(true));
        assert_eq!(state.item_is_below_viewport(0), Some(false));
    }

    #[gpui::test]
    fn test_measure_all_after_width_change(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(10, crate::ListAlignment::Top, px(0.)).measure_all();

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(50.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = cx.update(|_, cx| cx.new(|_| TestView(state.clone())));

        // First draw at width 100: all 10 items measured (total 500px).
        // Viewport is 200px, so max scroll offset should be 300px.
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        assert_eq!(state.max_offset_for_scrollbar().y, px(300.));

        // Second draw at a different width: items get invalidated.
        // Without the fix, max_offset would drop because unmeasured items
        // contribute 0 height.
        cx.draw(point(px(0.), px(0.)), size(px(200.), px(200.)), |_, _| {
            view.into_any_element()
        });
        assert_eq!(state.max_offset_for_scrollbar().y, px(300.));
    }

    #[gpui::test]
    fn test_remeasure(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        // Create a list with 10 items, each 100px tall. We'll keep a reference
        // to the item height so we can later change the height and assert how
        // `ListState` handles it.
        let item_height = Rc::new(Cell::new(100usize));
        let state = ListState::new(10, crate::ListAlignment::Top, px(10.));

        struct TestView {
            state: ListState,
            item_height: Rc<Cell<usize>>,
        }

        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let height = self.item_height.get();
                list(self.state.clone(), move |_, _, _| {
                    div().h(px(height as f32)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let state_clone = state.clone();
        let item_height_clone = item_height.clone();
        let view = cx.update(|_, cx| {
            cx.new(|_| TestView {
                state: state_clone,
                item_height: item_height_clone,
            })
        });

        // Simulate scrolling 40px inside the element with index 2. Since the
        // original item height is 100px, this equates to 40% inside the item.
        state.scroll_to(gpui::ListOffset {
            item_ix: 2,
            offset_in_item: px(40.),
        });

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });

        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 2);
        assert_eq!(offset.offset_in_item, px(40.));

        // Update the `item_height` to be 50px instead of 100px so we can assert
        // that the scroll position is proportionally preserved, that is,
        // instead of 40px from the top of item 2, it should be 20px, since the
        // item's height has been halved.
        item_height.set(50);
        state.remeasure();

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });

        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 2);
        assert_eq!(offset.offset_in_item, px(20.));
    }

    #[gpui::test]
    fn test_remeasure_item_preserves_scroll_offset(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let item_height = Rc::new(Cell::new(100usize));
        let state = ListState::new(20, crate::ListAlignment::Top, px(10.));

        struct TestView {
            state: ListState,
            item_height: Rc<Cell<usize>>,
        }

        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let height = self.item_height.get();
                list(self.state.clone(), move |index, _, _| {
                    let height = if index == 5 { height } else { 100 };
                    div().h(px(height as f32)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let state_clone = state.clone();
        let item_height_clone = item_height.clone();
        let view = cx.update(|_, cx| {
            cx.new(|_| TestView {
                state: state_clone,
                item_height: item_height_clone,
            })
        });

        state.scroll_to(gpui::ListOffset {
            item_ix: 5,
            offset_in_item: px(40.),
        });

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });

        item_height.set(200);
        state.remeasure_items(5..6);

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });

        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 5);
        assert_eq!(offset.offset_in_item, px(40.));
    }

    #[gpui::test]
    fn test_remeasure_then_scroll_does_not_revert_scroll_position(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let state = ListState::new(20, crate::ListAlignment::Top, px(10.));

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(100.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = {
            let state = state.clone();
            cx.update(|_, cx| cx.new(|_| TestView(state)))
        };

        state.scroll_to(gpui::ListOffset {
            item_ix: 5,
            offset_in_item: px(40.),
        });

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });

        state.remeasure_items(5..6);

        cx.simulate_event(ScrollEvent {
            position: point(px(50.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-30.))),
            ..Default::default()
        });

        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 5);
        assert_eq!(offset.offset_in_item, px(70.));

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });

        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 5);
        assert_eq!(
            offset.offset_in_item,
            px(70.),
            "scrolling after a remeasure should not be reverted by the stale pending scroll"
        );
    }

    #[gpui::test]
    fn test_scroll_after_remeasure_clamps_to_shrunk_item_height(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let item_height = Rc::new(Cell::new(100usize));
        let state = ListState::new(20, crate::ListAlignment::Top, px(10.));

        struct TestView {
            state: ListState,
            item_height: Rc<Cell<usize>>,
        }

        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let height = self.item_height.get();
                list(self.state.clone(), move |index, _, _| {
                    let height = if index == 5 { height } else { 100 };
                    div().h(px(height as f32)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = {
            let state = state.clone();
            let item_height = item_height.clone();
            cx.update(|_, cx| cx.new(|_| TestView { state, item_height }))
        };

        state.scroll_to(gpui::ListOffset {
            item_ix: 5,
            offset_in_item: px(40.),
        });

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });

        // Item 5 shrinks from 100px to 50px and is remeasured...
        item_height.set(50);
        state.remeasure_items(5..6);

        // ...and then the user scrolls down by 30px before the next frame,
        // landing at offset 70.
        cx.simulate_event(ScrollEvent {
            position: point(px(50.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-30.))),
            ..Default::default()
        });

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });

        // The rebased pending scroll clamps the user's offset to the item's
        // new height instead of leaving it pointing past the end of the item.
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 5);
        assert_eq!(offset.offset_in_item, px(50.));
    }

    #[gpui::test]
    fn test_follow_tail_stays_at_bottom_as_items_grow(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        // 10 items, each 50px tall → 500px total content, 200px viewport.
        // With follow-tail on, the list should always show the bottom.
        let item_height = Rc::new(Cell::new(50usize));
        let state = ListState::new(10, crate::ListAlignment::Top, px(0.));

        struct TestView {
            state: ListState,
            item_height: Rc<Cell<usize>>,
        }
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let height = self.item_height.get();
                list(self.state.clone(), move |_, _, _| {
                    div().h(px(height as f32)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let state_clone = state.clone();
        let item_height_clone = item_height.clone();
        let view = cx.update(|_, cx| {
            cx.new(|_| TestView {
                state: state_clone,
                item_height: item_height_clone,
            })
        });

        state.set_follow_mode(FollowMode::Tail);

        // First paint — items are 50px, total 500px, viewport 200px.
        // Follow-tail should anchor to the end.
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });

        // The scroll should be at the bottom: the last visible items fill the
        // 200px viewport from the end of 500px of content (offset 300px).
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 6);
        assert_eq!(offset.offset_in_item, px(0.));
        assert!(state.is_following_tail());

        // Simulate items growing (e.g. streaming content makes each item taller).
        // 10 items × 80px = 800px total.
        item_height.set(80);
        state.remeasure();

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });

        // After growth, follow-tail should have re-anchored to the new end.
        // 800px total − 200px viewport = 600px offset → item 7 at offset 40px,
        // but follow-tail anchors to item_count (10), and layout walks back to
        // fill 200px, landing at item 7 (7 × 80 = 560, 800 − 560 = 240 > 200,
        // so item 8: 8 × 80 = 640, 800 − 640 = 160 < 200 → keeps walking →
        // item 7: offset = 800 − 200 = 600, item_ix = 600/80 = 7, remainder 40).
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 7);
        assert_eq!(offset.offset_in_item, px(40.));
        assert!(state.is_following_tail());
    }

    #[gpui::test]
    fn test_pause_following_tail_reengages_when_still_at_bottom(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        // 10 items × 50px = 500px total, 200px viewport.
        let state = ListState::new(10, crate::ListAlignment::Top, px(0.));

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(50.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = cx.update(|_, cx| cx.new(|_| TestView(state.clone())));
        state.set_follow_mode(FollowMode::Tail);

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        assert!(state.is_following_tail());

        // Pausing while the view is still at the bottom (e.g. a no-op zoom)
        // must not strand follow-tail: the next layout has to re-engage so the
        // invariant "at the bottom + new content => visible" is preserved.
        state.pause_following_tail();
        assert!(!state.is_following_tail());

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });
        assert!(
            state.is_following_tail(),
            "pausing while at the bottom must re-engage follow-tail on the next layout"
        );
    }

    #[gpui::test]
    fn test_pause_following_tail_freezes_off_bottom(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        // 10 items, 200px viewport. Item height is adjustable to simulate a
        // diagram block growing/shrinking on zoom.
        let item_height = Rc::new(Cell::new(50usize));
        let state = ListState::new(10, crate::ListAlignment::Top, px(0.));

        struct TestView {
            state: ListState,
            item_height: Rc<Cell<usize>>,
        }
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let height = self.item_height.get();
                list(self.state.clone(), move |_, _, _| {
                    div().h(px(height as f32)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = cx.update(|_, cx| {
            cx.new(|_| TestView {
                state: state.clone(),
                item_height: item_height.clone(),
            })
        });
        state.set_follow_mode(FollowMode::Tail);

        // At the bottom: 500px content, 200px viewport → top at item 6.
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        assert_eq!(state.logical_scroll_top().item_ix, 6);
        assert!(state.is_following_tail());

        // Pause, then grow items (a zoom-in that pushes content below the fold).
        // The frozen top must stay put rather than snapping to the new end, and
        // following stays paused since we're no longer at the bottom.
        state.pause_following_tail();
        item_height.set(80);
        state.remeasure();
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 6);
        assert_eq!(offset.offset_in_item, px(0.));
        assert!(
            !state.is_following_tail(),
            "a paused list must not re-engage while the frozen top is off the bottom"
        );

        // Shrink back (zoom-out) so the frozen top once again reaches the
        // bottom: follow-tail must re-engage on its own.
        item_height.set(50);
        state.remeasure();
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });
        assert!(
            state.is_following_tail(),
            "returning to the bottom must restore follow-tail"
        );
    }

    #[gpui::test]
    fn test_follow_tail_disengages_on_user_scroll(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        // 10 items × 50px = 500px total, 200px viewport.
        let state = ListState::new(10, crate::ListAlignment::Top, px(0.));

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(50.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        state.set_follow_mode(FollowMode::Tail);

        // Paint with follow-tail — scroll anchored to the bottom.
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, cx| {
            cx.new(|_| TestView(state.clone())).into_any_element()
        });
        assert!(state.is_following_tail());

        // Simulate the user scrolling up.
        // This should disengage follow-tail.
        cx.simulate_event(ScrollEvent {
            position: point(px(50.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(100.))),
            ..Default::default()
        });

        assert!(
            !state.is_following_tail(),
            "follow-tail should disengage when the user scrolls toward the start"
        );
    }

    #[gpui::test]
    fn test_follow_tail_disengages_on_scrollbar_reposition(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        // 10 items × 50px = 500px total, 200px viewport.
        let state = ListState::new(10, crate::ListAlignment::Top, px(0.)).measure_all();

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(50.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = cx.update(|_, cx| cx.new(|_| TestView(state.clone())));

        state.set_follow_mode(FollowMode::Tail);

        // Paint with follow-tail — scroll anchored to the bottom.
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        assert!(state.is_following_tail());

        // Simulate the scrollbar moving the viewport to the middle.
        state.set_offset_from_scrollbar(point(px(0.), px(-150.)));

        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 3);
        assert_eq!(offset.offset_in_item, px(0.));
        assert!(
            !state.is_following_tail(),
            "follow-tail should disengage when the scrollbar manually repositions the list"
        );

        // A subsequent draw should preserve the user's manual position instead
        // of snapping back to the end.
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });

        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 3);
        assert_eq!(offset.offset_in_item, px(0.));
    }

    #[gpui::test]
    fn test_scrollbar_drag_with_growing_content(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        let last_item_height = Rc::new(Cell::new(50usize));
        let state = ListState::new(10, crate::ListAlignment::Top, px(0.)).measure_all();

        struct TestView {
            state: ListState,
            last_item_height: Rc<Cell<usize>>,
        }
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let last_item_height = self.last_item_height.clone();
                list(self.state.clone(), move |index, _, _| {
                    let height = if index == 9 {
                        last_item_height.get()
                    } else {
                        50
                    };
                    div().h(px(height as f32)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = cx.update(|_, cx| {
            cx.new(|_| TestView {
                state: state.clone(),
                last_item_height: last_item_height.clone(),
            })
        });

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });

        state.scrollbar_drag_started();

        state.set_offset_from_scrollbar(point(px(0.), px(-150.)));
        let scrollbar_offset_before_growth = state.scroll_px_offset_for_scrollbar();

        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 3);
        assert_eq!(offset.offset_in_item, px(0.));

        last_item_height.set(550);
        state.remeasure_items(9..10);
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });

        assert_eq!(state.max_offset_for_scrollbar().y, px(300.));
        assert_eq!(
            state.scroll_px_offset_for_scrollbar(),
            scrollbar_offset_before_growth
        );

        state.set_offset_from_scrollbar(point(px(0.), px(-150.)));
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 3);
        assert_eq!(offset.offset_in_item, px(0.));
    }

    #[gpui::test]
    fn test_set_follow_tail_snaps_to_bottom(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        // 10 items × 50px = 500px total, 200px viewport.
        let state = ListState::new(10, crate::ListAlignment::Top, px(0.));

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(50.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = cx.update(|_, cx| cx.new(|_| TestView(state.clone())));

        // Scroll to the middle of the list (item 3).
        state.scroll_to(gpui::ListOffset {
            item_ix: 3,
            offset_in_item: px(0.),
        });

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });

        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 3);
        assert_eq!(offset.offset_in_item, px(0.));
        assert!(!state.is_following_tail());

        // Enable follow-tail — this should immediately snap the scroll anchor
        // to the end, like the user just sent a prompt.
        state.set_follow_mode(FollowMode::Tail);

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });

        // After paint, scroll should be at the bottom.
        // 500px total − 200px viewport = 300px offset → item 6, offset 0.
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 6);
        assert_eq!(offset.offset_in_item, px(0.));
        assert!(state.is_following_tail());
    }

    #[gpui::test]
    fn test_bottom_aligned_scrollbar_offset_at_end(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        const ITEMS: usize = 10;
        const ITEM_SIZE: f32 = 50.0;

        let state = ListState::new(
            ITEMS,
            crate::ListAlignment::Bottom,
            px(ITEMS as f32 * ITEM_SIZE),
        );

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(ITEM_SIZE)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(100.)), |_, cx| {
            cx.new(|_| TestView(state.clone())).into_any_element()
        });

        // Bottom-aligned lists start pinned to the end: logical_scroll_top returns
        // item_ix == item_count, meaning no explicit scroll position has been set.
        assert_eq!(state.logical_scroll_top().item_ix, ITEMS);

        let max_offset = state.max_offset_for_scrollbar();
        let scroll_offset = state.scroll_px_offset_for_scrollbar();

        assert_eq!(
            -scroll_offset.y, max_offset.y,
            "scrollbar offset ({}) should equal max offset ({}) when list is pinned to bottom",
            -scroll_offset.y, max_offset.y,
        );
    }

    /// When the user scrolls away from the bottom during follow_tail,
    /// follow_tail suspends. If they scroll back to the bottom, the
    /// next paint should re-engage follow_tail using fresh measurements.
    #[gpui::test]
    fn test_follow_tail_reengages_when_scrolled_back_to_bottom(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        // 10 items × 50px = 500px total, 200px viewport.
        let state = ListState::new(10, crate::ListAlignment::Top, px(0.));

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(50.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = cx.update(|_, cx| cx.new(|_| TestView(state.clone())));

        state.set_follow_mode(FollowMode::Tail);

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        assert!(state.is_following_tail());

        // Scroll up — follow_tail should suspend (not fully disengage).
        cx.simulate_event(ScrollEvent {
            position: point(px(50.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(50.))),
            ..Default::default()
        });
        assert!(!state.is_following_tail());

        // Scroll back down to the bottom.
        cx.simulate_event(ScrollEvent {
            position: point(px(50.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-10000.))),
            ..Default::default()
        });

        // After a paint, follow_tail should re-engage because the
        // layout confirmed we're at the true bottom.
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        assert!(
            state.is_following_tail(),
            "follow_tail should re-engage after scrolling back to the bottom"
        );
    }

    /// When an item is spliced to unmeasured (0px) while follow_tail
    /// is suspended, the re-engagement check should still work correctly
    #[gpui::test]
    fn test_follow_tail_reengagement_not_fooled_by_unmeasured_items(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        // 20 items × 50px = 1000px total, 200px viewport, 1000px
        // overdraw so all items get measured during the follow_tail
        // paint (matching realistic production settings).
        let state = ListState::new(20, crate::ListAlignment::Top, px(1000.));

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(50.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = cx.update(|_, cx| cx.new(|_| TestView(state.clone())));

        state.set_follow_mode(FollowMode::Tail);

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        assert!(state.is_following_tail());

        // Scroll up a meaningful amount — suspends follow_tail.
        // 20 items × 50px = 1000px. viewport 200px. scroll_max = 800px.
        // Scrolling up 200px puts us at 600px, clearly not at bottom.
        cx.simulate_event(ScrollEvent {
            position: point(px(50.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(200.))),
            ..Default::default()
        });
        assert!(!state.is_following_tail());

        // Invalidate the last item (simulates EntryUpdated calling
        // remeasure_items). This makes items.summary().height
        // temporarily wrong (0px for the invalidated item).
        state.remeasure_items(19..20);

        // Paint — layout re-measures the invalidated item with its true
        // height. The re-engagement check uses these fresh measurements.
        // Since we scrolled 200px up from the 800px max, we're at
        // ~600px — NOT at the bottom, so follow_tail should NOT
        // re-engage.
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        assert!(
            !state.is_following_tail(),
            "follow_tail should not falsely re-engage due to an unmeasured item \
             reducing items.summary().height"
        );
    }

    #[gpui::test]
    fn test_follow_tail_reengages_after_scrollbar_disengagement(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();

        // 10 items × 50px = 500px total, 200px viewport, scroll_max = 300px.
        let state = ListState::new(10, crate::ListAlignment::Top, px(0.)).measure_all();

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(50.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = cx.update(|_, cx| cx.new(|_| TestView(state.clone())));

        state.set_follow_mode(FollowMode::Tail);
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        assert!(state.is_following_tail());

        // Drag the scrollbar up to the middle — follow_tail should suspend.
        state.set_offset_from_scrollbar(point(px(0.), px(-150.)));
        assert!(!state.is_following_tail());

        // Drag the scrollbar back to the bottom — follow_tail should re-engage
        // on the next paint.
        state.set_offset_from_scrollbar(point(px(0.), px(-300.)));
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });
        assert!(
            state.is_following_tail(),
            "follow_tail should re-engage after scrolling back to the bottom via the scrollbar"
        );
    }

    #[gpui::test]
    fn test_follow_tail_reengages_after_scrollbar_drag_to_bottom_while_growing(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();

        let state = ListState::new(10, crate::ListAlignment::Top, px(0.)).measure_all();

        struct TestView(ListState);
        impl Render for TestView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().h(px(50.)).w_full().into_any()
                })
                .w_full()
                .h_full()
            }
        }

        let view = cx.update(|_, cx| cx.new(|_| TestView(state.clone())));

        state.set_follow_mode(FollowMode::Tail);
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });
        assert!(state.is_following_tail());

        state.scrollbar_drag_started();

        state.splice(10..10, 10);
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.clone().into_any_element()
        });

        state.set_offset_from_scrollbar(point(px(0.), px(-300.)));
        state.scrollbar_drag_ended();

        cx.draw(point(px(0.), px(0.)), size(px(100.), px(200.)), |_, _| {
            view.into_any_element()
        });

        assert!(
            state.is_following_tail(),
            "follow_tail should re-engage when the user drags the scrollbar to \
             the bottom of its track, even when content has grown during the drag \
             (so frozen_bottom < live_bottom)"
        );
    }
}
#[cfg(test)]
mod uniform_height_estimate_tests {
    use super::*;
    use crate::{AppContext, Context, Render, TestAppContext, div, px};
    use std::cell::Cell;
    struct Fixture {
        state: ListState,
        width: Pixels,
        first_height: Rc<Cell<Pixels>>,
        calls: Rc<Cell<usize>>,
        padding: Pixels,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let calls = self.calls.clone();
            let first_height = self.first_height.clone();
            list(self.state.clone(), move |index, _, _| {
                calls.set(calls.get() + 1);
                div()
                    .w_full()
                    .h(if index == 0 {
                        first_height.get()
                    } else {
                        px(20.)
                    })
                    .into_any_element()
            })
            .with_sizing_behavior(ListSizingBehavior::Auto)
            .w(self.width)
            .h(px(100.))
            .px(self.padding)
        }
    }
    #[crate::test]
    fn explicit_uniform_estimate_survives_the_first_viewport_width_without_measuring_all_rows(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        let state =
            ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.));
        let calls = Rc::new(Cell::new(0));
        let view = cx.new(|_| Fixture {
            state: state.clone(),
            width: px(200.),
            first_height: Rc::new(Cell::new(px(20.))),
            calls: calls.clone(),
            padding: px(0.),
        });
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| {
            view.clone().into_any_element()
        });
        assert_eq!(state.viewport_bounds().size, size(px(200.), px(100.)));
        assert_eq!(state.max_offset_for_scrollbar().y, px(19900.));
        assert!(
            calls.get() < 40,
            "A uniform estimate must not trigger an eager scan: {}",
            calls.get()
        );
        let before = calls.get();
        state.splice(1000..1000, 1000);
        assert_eq!(state.max_offset_for_scrollbar().y, px(39900.));
        assert_eq!(
            calls.get(),
            before,
            "Appending estimated metadata must not construct Elements"
        );
    }
    #[crate::test]
    fn viewport_width_change_discards_measured_heights_but_keeps_explicit_uniform_estimate(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        let state =
            ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.));
        let calls = Rc::new(Cell::new(0));
        let first_height = Rc::new(Cell::new(px(40.)));
        let view = cx.new(|_| Fixture {
            state: state.clone(),
            width: px(200.),
            first_height: first_height.clone(),
            calls: calls.clone(),
            padding: px(0.),
        });
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| {
            view.clone().into_any_element()
        });
        assert_eq!(state.max_offset_for_scrollbar().y, px(19920.));
        state.scroll_to(ListOffset {
            item_ix: 500,
            offset_in_item: px(0.),
        });
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| {
            view.clone().into_any_element()
        });
        first_height.set(px(60.));
        calls.set(0);
        view.update(cx, |view, cx| {
            view.width = px(100.);
            cx.notify();
        });
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| {
            view.clone().into_any_element()
        });
        assert_eq!(state.viewport_bounds().size.width, px(100.));
        assert_eq!(
            state.max_offset_for_scrollbar().y,
            px(19900.),
            "Offscreen measured height40 is width-dependent and must revert to explicit estimate20 until measured again"
        );
        assert!(
            calls.get() < 40,
            "Resizing must not measure every row: {}",
            calls.get()
        );
        state.scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: px(0.),
        });
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| {
            view.into_any_element()
        });
        assert_eq!(
            state.max_offset_for_scrollbar().y,
            px(19940.),
            "A visible row's actual height60 must replace its estimate20"
        );
    }
    #[crate::test]
    fn horizontal_padding_change_invalidates_width_dependent_offscreen_measurements(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let state = ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.));
        let view = cx.new(|_| Fixture { state: state.clone(), width: px(200.), first_height: Rc::new(Cell::new(px(40.))), calls: Rc::default(), padding: px(0.) });
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| view.clone().into_any_element());
        assert_eq!(state.max_offset_for_scrollbar().y, px(19920.));
        state.scroll_to(ListOffset { item_ix: 500, offset_in_item: px(0.) });
        view.update(cx, |_, cx| cx.notify());
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| view.clone().into_any_element());
        view.update(cx, |view, cx| { view.padding = px(10.); cx.notify(); });
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| view.into_any_element());
        assert_eq!(state.viewport_bounds().size.width, px(200.));
        assert_eq!(state.max_offset_for_scrollbar().y, px(19900.), "Changing the content width must discard offscreen measured heights even when outer width stays unchanged");
        assert_eq!(state.bounds_for_item(500).unwrap().size.width, px(180.));
    }

}
#[cfg(test)]
mod scrollbar_padding_tests {
    use super::*;
    use crate::{Context, InteractiveElement, Render, TestAppContext, div, px};
    struct Fixture {
        state: ListState,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            list(self.state.clone(), |index, _, _| {
                div()
                    .id(index)
                    .h(px(20.))
                    .w_full()
                    .debug_selector(move || format!("padded-list-row-{index}"))
                    .into_any_element()
            })
            .with_sizing_behavior(ListSizingBehavior::Auto)
            .w(px(200.))
            .h(px(100.))
            .py(px(4.))
            .pl(px(7.))
            .pr(px(11.))
        }
    }
    #[crate::test]
    fn scrollbar_range_includes_viewport_padding_and_reaches_the_whole_last_row(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| Fixture {
            state: ListState::new(100, ListAlignment::Top, px(0.))
                .with_uniform_item_height(px(20.)),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let state = view.read_with(cx, |view, _| view.state.clone());
        let viewport = state.viewport_bounds();
        assert_eq!(viewport.size, size(px(200.), px(100.)));
        assert_eq!(
            state.max_offset_for_scrollbar().y,
            px(1908.),
            "The native list's two 4px padding edges are part of its scrollable extent"
        );
        state.set_offset_from_scrollbar(point(px(0.), -state.max_offset_for_scrollbar().y));
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        let last = cx
            .debug_bounds("padded-list-row-99")
            .expect("The last row must be rendered at the scrollbar endpoint");
        assert_eq!(state.scroll_px_offset_for_scrollbar().y, px(-1908.));
        let reported = state.bounds_for_item(99).expect("The measured endpoint row must have bounds");
        assert_eq!(reported, last, "List bounds must include the same leading padding as actual prepaint");
        assert!(state.bounds_for_item(100).is_none(), "Out-of-range rows have no bounds");
        assert_eq!(
            last.bottom(),
            viewport.bottom() - px(4.),
            "The entire last row and the trailing padding must fit the viewport"
        );
        assert!(last.top() >= viewport.top());
        assert_eq!(last.left(), viewport.left() + px(7.));
        assert_eq!(last.right(), viewport.right() - px(11.));
        assert_eq!(last.size.width, px(182.));
    }
}

#[cfg(test)]
mod prepared_layout_tests {
    use super::*;
    use crate::{AppContext, Context, InteractiveElement, ParentElement, Render, TestAppContext, div};
    use std::cell::Cell;

    struct Descendant {
        child: AnyElement,
        layout: Rc<Cell<Option<crate::LayoutId>>>,
    }
    impl IntoElement for Descendant {
        type Element = Self;
        fn into_element(self) -> Self {
            self
        }
    }
    impl Element for Descendant {
        type RequestLayoutState = ();
        type PrepaintState = ();
        fn id(&self) -> Option<crate::ElementId> {
            None
        }
        fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
            None
        }
        fn request_layout(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (crate::LayoutId, ()) {
            let layout = self.child.request_layout(window, cx);
            self.layout.set(Some(layout));
            (layout, ())
        }
        fn prepaint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            self.child.prepaint(window, cx);
        }
        fn paint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            self.child.paint(window, cx);
        }
    }
    struct PrepareBeforeChild {
        child: AnyElement,
        handle: ListLayoutHandle,
        target: ListLayoutTarget,
        snapshots: Rc<RefCell<Vec<PreparedListLayout>>>,
        calls: Rc<Cell<usize>>,
    }
    impl IntoElement for PrepareBeforeChild {
        type Element = Self;
        fn into_element(self) -> Self {
            self
        }
    }
    impl Element for PrepareBeforeChild {
        type RequestLayoutState = ();
        type PrepaintState = ();
        fn id(&self) -> Option<crate::ElementId> {
            None
        }
        fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
            None
        }
        fn request_layout(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (crate::LayoutId, ()) {
            (self.child.request_layout(window, cx), ())
        }
        fn prepaint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            let first = self.handle.prepare(Some(&self.target), window, cx);
            let calls = self.calls.get();
            let second = self.handle.prepare(Some(&self.target), window, cx);
            assert_eq!(
                self.calls.get(),
                calls,
                "Repeated preparation must reuse unprepainted Elements"
            );
            assert_eq!(first.target, second.target);
            assert_eq!(first.offset, second.offset, "Repeated preparation must preserve normalized scroll position");
            assert_eq!(first.maximum, second.maximum);
            self.snapshots.borrow_mut().push(second);
            self.child.prepaint(window, cx);
        }
        fn paint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            self.child.paint(window, cx);
        }
    }
    struct Fixture {
        state: ListState,
        width: Pixels,
        snapshots: Rc<RefCell<Vec<PreparedListLayout>>>,
        calls: Rc<Cell<usize>>,
        target_index: usize,
        autoscroll: bool,
        actual: Rc<Cell<Option<Bounds<Pixels>>>>,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let handle = ListLayoutHandle::default();
            let target = ListLayoutTarget {
                index: self.target_index,
                layout: Rc::default(),
            };
            let target_layout = target.layout.clone();
            let calls = self.calls.clone();
            let target_index = self.target_index;
            let autoscroll = self.autoscroll;
            let actual = self.actual.clone();
            let child = list(self.state.clone(), move |index, _, _| {
                calls.set(calls.get() + 1);
                let mut row = div().id(index).flex().flex_col().w_full();
                if index == target_index {
                    row = row.child(div().h(px(10.))).child(Descendant {
                        child: div().h(px(20.)).w_full().on_prepainted({
                            let actual = actual.clone();
                            move |bounds, _, _| actual.set(Some(bounds))
                        }).into_any_element(),
                        layout: target_layout.clone(),
                    });
                } else {
                    row = row.h(px(20.));
                }
                if autoscroll && index == target_index {
                    row = row.on_prepainted(|bounds, window, _| window.request_autoscroll(Bounds::from_corners(
                        point(bounds.left(), bounds.top() - px(30.)), point(bounds.right(), bounds.top() + px(5.)),
                    )));
                }
                row.into_any_element()
            })
            .track_layout(&handle)
            .pl(px(7.))
            .w(self.width)
            .h(px(100.))
            .into_any_element();
            PrepareBeforeChild {
                child,
                handle,
                target,
                snapshots: self.snapshots.clone(),
                calls: self.calls.clone(),
            }
        }
    }
    #[crate::test]
    fn prepare_measures_actual_descendant_without_scrolling_and_reuses_elements(
        cx: &mut TestAppContext,
    ) {
        let cx = cx.add_empty_window();
        let state =
            ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.));
        let snapshots = Rc::new(RefCell::new(Vec::new()));
        let calls = Rc::new(Cell::new(0));
        let view = cx.new(|_| Fixture {
            state: state.clone(),
            width: px(200.),
            snapshots: snapshots.clone(),
            calls: calls.clone(),
            target_index: 500,
            autoscroll: false,
            actual: Rc::default(),
        });
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| {
            view.clone().into_any_element()
        });
        let metrics = snapshots.borrow()[0];
        assert_eq!(metrics.target.unwrap().top(), px(10010.));
        assert_eq!(metrics.target.unwrap().size.height, px(20.));
        assert_eq!(metrics.offset.y, px(0.));
        assert_eq!(state.scroll_px_offset_for_scrollbar().y, px(0.));
        assert_eq!(metrics.maximum.y, px(19910.));
        assert!(
            calls.get() < 20,
            "Target preparation must not scan all rows: {}",
            calls.get()
        );
        view.update(cx, |view, cx| {
            view.width = px(120.);
            cx.notify();
        });
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| {
            view.into_any_element()
        });
        assert_eq!(snapshots.borrow()[1].target.unwrap().size.width, px(113.));
    }
    #[crate::test]
    fn prepared_target_survives_existing_autoscroll_retry(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let state = ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.));
        state.scroll_to(ListOffset { item_ix: 2, offset_in_item: px(0.) });
        let view = cx.new(|_| Fixture { state: state.clone(), width: px(200.), snapshots: Rc::default(), calls: Rc::default(), target_index: 2, autoscroll: true, actual: Rc::default() });
        cx.draw(point(px(0.), px(0.)), size(px(200.), px(100.)), |_, _| view.into_any_element());
        let offset = state.logical_scroll_top();
        assert_eq!(offset.item_ix, 0);
        assert_eq!(offset.offset_in_item, px(10.));
    }
    #[crate::test]
    fn prepared_sessions_do_not_share_targets_or_namespaces(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let snapshots_a = Rc::new(RefCell::new(Vec::new()));
        let snapshots_b = Rc::new(RefCell::new(Vec::new()));
        let a = cx.new(|_| Fixture { state: ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.)), width: px(120.), snapshots: snapshots_a.clone(), calls: Rc::default(), target_index: 100, autoscroll: false, actual: Rc::default() });
        let b = cx.new(|_| Fixture { state: ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.)), width: px(180.), snapshots: snapshots_b.clone(), calls: Rc::default(), target_index: 300, autoscroll: false, actual: Rc::default() });
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(100.)), |_, _| div().flex().child(a).child(b).into_any_element());
        assert_eq!(snapshots_a.borrow()[0].target.unwrap().top(), px(2010.));
        assert_eq!(snapshots_a.borrow()[0].target.unwrap().size.width, px(113.));
        assert_eq!(snapshots_b.borrow()[0].target.unwrap().top(), px(6010.));
        assert_eq!(snapshots_b.borrow()[0].target.unwrap().size.width, px(173.));
    }

    #[crate::test]
    fn prepared_descendant_matches_actual_prepaint_under_a_translated_parent(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let state = ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.));
        let snapshots = Rc::new(RefCell::new(Vec::new()));
        let actual = Rc::new(Cell::new(None));
        let view = cx.new(|_| Fixture {
            state, width: px(200.), snapshots: snapshots.clone(), calls: Rc::default(),
            target_index: 500, autoscroll: false, actual: actual.clone(),
        });
        cx.draw(point(px(17.), px(23.)), size(px(300.), px(100.)), |_, _| view.into_any_element());
        let prepared = snapshots.borrow()[0];
        let expected = prepared.target.unwrap();
        let actual = actual.get().expect("Explicit offscreen target must be prepainted once for AX ownership");
        assert_eq!(prepared.viewport.origin, point(px(17.), px(23.)));
        assert_eq!(expected.origin + prepared.offset, actual.origin);
        assert_eq!(expected.size, actual.size);
    }

    struct TwoTargetFixture {
        state: ListState,
        painted: Rc<RefCell<Vec<usize>>>,
    }
    impl Render for TwoTargetFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let handle = ListLayoutHandle::default();
            let first = ListLayoutTarget { index: 2, layout: Rc::default() };
            let second = ListLayoutTarget { index: 500, layout: Rc::default() };
            let first_layout = first.layout.clone();
            let second_layout = second.layout.clone();
            let painted = self.painted.clone();
            let calls = Rc::new(Cell::new(0));
            let factory_calls = calls.clone();
            let child = list(self.state.clone(), move |index, _, _| {
                factory_calls.set(factory_calls.get() + 1);
                let child = div().id(index).h(px(20.)).w_full().on_prepainted({
                    let painted = painted.clone();
                    move |_, _, _| { if index == 2 || index == 500 { painted.borrow_mut().push(index); } }
                });
                match index {
                    2 => Descendant { child: child.into_any_element(), layout: first_layout.clone() }.into_any_element(),
                    500 => Descendant { child: child.into_any_element(), layout: second_layout.clone() }.into_any_element(),
                    _ => child.into_any_element(),
                }
            }).track_layout(&handle).w(px(200.)).h(px(100.));
            let inner = PrepareBeforeChild { child: child.into_any_element(), handle: handle.clone(), target: second, snapshots: Rc::default(), calls: calls.clone() };
            PrepareBeforeChild { child: inner.into_any_element(), handle, target: first, snapshots: Rc::default(), calls }
        }
    }
    #[crate::test]
    fn independent_alignment_and_reveal_targets_keep_their_real_subtrees_alive(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let painted = Rc::new(RefCell::new(Vec::new()));
        let view = cx.new(|_| TwoTargetFixture { state: ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.)), painted: painted.clone() });
        cx.draw(point(px(0.), px(0.)), size(px(200.), px(100.)), |_, _| view.into_any_element());
        assert_eq!(painted.borrow().iter().filter(|&&index| index == 2).count(), 1);
        assert_eq!(painted.borrow().iter().filter(|&&index| index == 500).count(), 1);
    }

    #[crate::test]
    fn measured_row_before_logical_top_matches_its_real_retained_prepaint_bounds(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let state = ListState::new(1000, ListAlignment::Top, px(100.)).with_uniform_item_height(px(20.));
        state.scroll_to(ListOffset { item_ix: 501, offset_in_item: px(0.) });
        let actual = Rc::new(Cell::new(None));
        let view = cx.new(|_| Fixture { state: state.clone(), width: px(200.), snapshots: Rc::default(), calls: Rc::default(), target_index: 500, autoscroll: false, actual: actual.clone() });
        cx.draw(point(px(13.), px(17.)), size(px(200.), px(100.)), |_, _| view.into_any_element());
        let actual = actual.get().expect("The explicit previous target must be prepainted");
        let reported = state.bounds_for_item(500).expect("Measured leading-overdraw row must retain its known bounds");
        assert_eq!(reported.top() + px(10.), actual.top());
        assert_eq!(reported.left(), actual.left());
        assert_eq!(reported.size.height, px(30.));
        assert!(state.bounds_for_item(900).is_none(), "A height estimate must not become fabricated actual bounds");
        let current = state.bounds_for_item(state.logical_scroll_top().item_ix).unwrap();
        assert!(current.top() >= state.viewport_bounds().top() - px(20.));
    }

    #[crate::test]
    fn preparation_consumes_existing_pending_remeasurement_once_without_target_jumps(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let state = ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.));
        state.scroll_to(ListOffset { item_ix: 501, offset_in_item: px(5.) });
        let view = cx.new(|_| Fixture { state: state.clone(), width: px(200.), snapshots: Rc::default(), calls: Rc::default(), target_index: 500, autoscroll: false, actual: Rc::default() });
        cx.draw(point(px(0.), px(0.)), size(px(200.), px(100.)), |_, _| view.clone().into_any_element());
        state.remeasure_items(501..502);
        assert!(state.0.borrow().pending_scroll.is_some());
        view.update(cx, |_, cx| cx.notify());
        cx.draw(point(px(0.), px(0.)), size(px(200.), px(100.)), |_, _| view.into_any_element());
        assert!(state.0.borrow().pending_scroll.is_none(), "Preparation consumes the ordinary layout remeasurement exactly once");
        assert_eq!(state.logical_scroll_top().item_ix, 501);
        assert_eq!(state.logical_scroll_top().offset_in_item, px(5.));
    }
    #[crate::test]
    fn preparation_preserves_the_existing_pause_and_reengage_follow_tail_policy(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let state = ListState::new(1000, ListAlignment::Top, px(0.)).with_uniform_item_height(px(20.));
        state.set_follow_mode(FollowMode::Tail);
        let view = cx.new(|_| Fixture { state: state.clone(), width: px(200.), snapshots: Rc::default(), calls: Rc::default(), target_index: 500, autoscroll: false, actual: Rc::default() });
        cx.draw(point(px(0.), px(0.)), size(px(200.), px(100.)), |_, _| view.clone().into_any_element());
        assert!(state.is_following_tail());
        state.pause_following_tail();
        state.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.) });
        view.update(cx, |_, cx| cx.notify());
        cx.draw(point(px(0.), px(0.)), size(px(200.), px(100.)), |_, _| view.clone().into_any_element());
        assert!(!state.is_following_tail(), "A distant prepared target must not resume paused tail following");
        state.scroll_to_end();
        view.update(cx, |_, cx| cx.notify());
        cx.draw(point(px(0.), px(0.)), size(px(200.), px(100.)), |_, _| view.into_any_element());
        assert!(state.is_following_tail(), "Ordinary list layout resumes following when the accepted position reaches the tail");
    }

}

#[cfg(test)]
mod inferred_width_tests {
    use super::*;
    use crate::{Context, InteractiveElement, ParentElement, Render, TestAppContext, div};
    struct Fixture {
        parent_width: Option<Pixels>,
        row_width: Pixels,
        state: ListState,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row_width = self.row_width;
            let child = list(self.state.clone(), move |index, _, _| {
                div().id(index).flex().w_full().child(div().w(row_width).h(px(20.))).into_any_element()
            }).with_sizing_behavior(ListSizingBehavior::Infer).w_full().flex_1().min_h_0();
            let mut parent = div().id("inferred-popup").debug_selector(|| "inferred-popup".to_owned())
                .absolute().flex().flex_col().min_w(px(160.)).max_h(px(100.)).child(child);
            if let Some(width) = self.parent_width { parent = parent.w(width); }
            div().size_full().child(parent)
        }
    }
    #[crate::test]
    fn inferred_list_uses_intrinsic_width_inside_a_shrink_to_content_popup(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Fixture {
            parent_width: None, row_width: px(72.), state: ListState::new(1000, ListAlignment::Top, px(400.)).with_uniform_item_height(px(20.)),
        });
        cx.simulate_resize(size(px(1000.), px(600.)));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(cx.debug_bounds("inferred-popup").unwrap().size.width, px(160.));
        view.update(cx, |view, cx| { view.row_width = px(240.); view.state.remeasure(); cx.notify(); });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(cx.debug_bounds("inferred-popup").unwrap().size.width, px(240.));
        view.update(cx, |view, cx| { view.parent_width = Some(px(300.)); cx.notify(); });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(cx.debug_bounds("inferred-popup").unwrap().size.width, px(300.));
    }
}
