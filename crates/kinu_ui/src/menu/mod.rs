mod presentation;
use presentation::RowData;
pub use presentation::{
    MenuAppearance, MenuGroupLabelState, MenuIndicatorKind, MenuIndicatorPlacement,
    MenuRowAppearance, MenuRowKind, MenuRowState, MenuSurfaceKind,
    MenuIconPresentation, MenuListLayers, MenuListPresentation, MenuPartsPresentation, MenuRowPresentation,
};

use crate::{
    Button, DisabledFocus, Pressable,
    collection::{CollectionItem, CollectionNavigation, Typeahead, navigation_target},
    popup::{
        CorridorDecision, PointerCorridor, PopupAlign, PopupAxisCollision, PopupDismissReason,
        PopupExit, PopupFocusOptions, PopupFocusPolicy, PopupFocusTarget, PopupHandle,
        PopupModality, PopupMotion, PopupMotionAxes, PopupPositionOptions, PopupSide, PopupVisibility,
    },
    scroll_area::{MeasuredLayout, ScrollViewport},
};
use gpui::{
    App, Bounds, Context, Div, ElementId, FocusHandle, Global, InteractiveElement, IntoElement,
    KeyBinding, ParentElement, Pixels, Point, Refineable, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, WeakFocusHandle, Window, div, point, px,
    size,
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
    time::{Duration, Instant},
};

/// Presentation facts for one command row. These do not own invocation or focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuItemState {
    pub highlighted: bool,
    pub disabled: bool,
}

/// A command's payload, accessible/search label, and optional visual row content.
pub struct MenuItem<T> {
    id: ElementId,
    value: T,
    label: SharedString,
    data: RowData,
    content: Option<Div>,
    disabled: bool,
    state_style: Option<Rc<dyn Fn(MenuItemState) -> StyleRefinement>>,
}
impl<T> MenuItem<T> {
    pub fn new(id: impl Into<ElementId>, value: T, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value,
            label: label.into(),
            data: RowData::default(),
            content: None,
            disabled: false,
            state_style: None,
        }
    }
    /// Refines source-owned parts while retaining native input and row ownership.
    pub fn row_appearance(
        mut self,
        appearance: impl Fn(MenuRowState, MenuRowAppearance) -> MenuRowAppearance + 'static,
    ) -> Self {
        self.data.appearance = Some(Rc::new(appearance));
        self
    }
    pub fn inset(mut self, inset: bool) -> Self {
        self.data.inset = inset;
        self
    }
    pub fn shortcut(mut self, text: impl Into<SharedString>) -> Self {
        self.data.shortcut = Some(text.into());
        self
    }
    pub fn icon<E: IntoElement + Styled + 'static>(
        mut self,
        render: impl Fn() -> E + 'static,
    ) -> Self {
        self.data.icon(render);
        self
    }
    pub fn icon_with_state(
        mut self,
        render: impl Fn(&MenuIconPresentation, &mut Window, &mut App) -> gpui::AnyElement + 'static,
    ) -> Self {
        self.data.icon_with_state = Some(Rc::new(render));
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.content = Some(content);
        self
    }
    /// Disabled commands remain discoverable by keyboard but cannot be invoked.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(MenuItemState) -> StyleRefinement + 'static,
    ) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
}

/// Presentation facts for one submenu entry. Accepted path data owns expansion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuSubmenuState {
    pub highlighted: bool,
    pub disabled: bool,
    pub open: bool,
}

/// A nested command branch with caller-owned row and surface appearance.
pub struct MenuSubmenu<T> {
    id: ElementId,
    label: SharedString,
    data: RowData,
    row: Option<Div>,
    content: Div,
    entries: Vec<Entry<T>>,
    disabled: bool,
    state_style: Option<Rc<dyn Fn(MenuSubmenuState) -> StyleRefinement>>,
    position: PopupPositionOptions,
    motion: Option<PopupMotion>,
}
impl<T> MenuSubmenu<T> {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, content: Div) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            data: RowData::default(),
            row: None,
            content,
            entries: Vec::new(),
            disabled: false,
            state_style: None,
            motion: None,
            position: PopupPositionOptions {
                min_anchor_width: None,
                side: PopupSide::Right,
                align: PopupAlign::Start,
                side_offset: px(0.),
                align_offset: px(0.),
                collision_padding: gpui::Edges::all(px(0.)),
                side_collision: PopupAxisCollision::Flip,
                align_collision: PopupAxisCollision::Shift,
            },
        }
    }
    pub fn row_appearance(
        mut self,
        appearance: impl Fn(MenuRowState, MenuRowAppearance) -> MenuRowAppearance + 'static,
    ) -> Self {
        self.data.appearance = Some(Rc::new(appearance));
        self
    }
    pub fn inset(mut self, inset: bool) -> Self {
        self.data.inset = inset;
        self
    }
    pub fn shortcut(mut self, text: impl Into<SharedString>) -> Self {
        self.data.shortcut = Some(text.into());
        self
    }
    pub fn icon<E: IntoElement + Styled + 'static>(
        mut self,
        render: impl Fn() -> E + 'static,
    ) -> Self {
        self.data.icon(render);
        self
    }
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.motion = Some(motion);
        self
    }
    /// Replaces visible row content while preserving the explicit label.
    pub fn icon_with_state(
        mut self,
        render: impl Fn(&MenuIconPresentation, &mut Window, &mut App) -> gpui::AnyElement + 'static,
    ) -> Self {
        self.data.icon_with_state = Some(Rc::new(render));
        self
    }
    pub fn trigger_content(mut self, row: Div) -> Self {
        self.row = Some(row);
        self
    }
    pub fn group(mut self, group: MenuGroup<T>) -> Self {
        self.entries.push(Entry::Group(group));
        self
    }
    pub fn item(mut self, item: MenuItem<T>) -> Self {
        self.entries.push(Entry::Command(item));
        self
    }
    pub fn submenu(mut self, submenu: MenuSubmenu<T>) -> Self {
        self.entries.push(Entry::Submenu(submenu));
        self
    }
    pub fn choices<V: Clone + PartialEq + 'static>(mut self, choices: MenuChoices<V>) -> Self {
        self.entries.push(Entry::Choices(choices.into_group()));
        self
    }
    pub fn separator(mut self, content: Div) -> Self {
        self.entries.push(Entry::Separator(content));
        self
    }
    /// Keeps the row discoverable while preventing input from opening it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(MenuSubmenuState) -> StyleRefinement + 'static,
    ) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.position.side_offset = offset;
        self
    }
    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.position.align_offset = offset;
        self
    }
}

/// Immutable presentation facts for a menu setting row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuChoiceState {
    pub checked: bool,
    pub highlighted: bool,
    pub disabled: bool,
}

/// One typed setting value and its caller-owned row appearance.
pub struct MenuChoice<V> {
    id: ElementId,
    value: V,
    label: SharedString,
    data: RowData,
    content: Option<Box<dyn FnOnce(MenuChoiceState) -> Div>>,
    style: Option<Rc<dyn Fn(MenuChoiceState) -> StyleRefinement>>,
    disabled: bool,
    close_on_activate: bool,
}
impl<V> MenuChoice<V> {
    pub fn new(id: impl Into<ElementId>, value: V, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value,
            label: label.into(),
            data: RowData::default(),
            content: None,
            style: None,
            disabled: false,
            close_on_activate: false,
        }
    }
    /// Refines source-owned parts while retaining native input and row ownership.
    pub fn row_appearance(
        mut self,
        appearance: impl Fn(MenuRowState, MenuRowAppearance) -> MenuRowAppearance + 'static,
    ) -> Self {
        self.data.appearance = Some(Rc::new(appearance));
        self
    }
    pub fn inset(mut self, inset: bool) -> Self {
        self.data.inset = inset;
        self
    }
    pub fn shortcut(mut self, text: impl Into<SharedString>) -> Self {
        self.data.shortcut = Some(text.into());
        self
    }
    pub fn icon<E: IntoElement + Styled + 'static>(
        mut self,
        render: impl Fn() -> E + 'static,
    ) -> Self {
        self.data.icon(render);
        self
    }
    pub fn icon_with_state(
        mut self,
        render: impl Fn(&MenuIconPresentation, &mut Window, &mut App) -> gpui::AnyElement + 'static,
    ) -> Self {
        self.data.icon_with_state = Some(Rc::new(render));
        self
    }
    pub fn content_with_state(
        mut self,
        content: impl FnOnce(MenuChoiceState) -> Div + 'static,
    ) -> Self {
        self.content = Some(Box::new(content));
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(MenuChoiceState) -> StyleRefinement + 'static,
    ) -> Self {
        self.style = Some(Rc::new(style));
        self
    }
    /// Keeps the row discoverable while preventing activation.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Requests whole-menu closure after activation, independently of value acceptance.
    /// The default keeps the menu open.
    pub fn close_on_activate(mut self, close: bool) -> Self {
        self.close_on_activate = close;
        self
    }
}

type ChoiceChange<V> = Rc<dyn Fn(&crate::Selection<V>, &mut Window, &mut App)>;

/// Caller-controlled settings within the current menu's ordinary navigation level.
/// Single selection produces radio rows; multiple selection produces checkbox rows.
/// Neither mode changes values merely because keyboard focus moved.
pub struct MenuChoices<V: Clone + PartialEq + 'static> {
    id: ElementId,
    accepted: crate::Selection<V>,
    label: Option<SharedString>,
    disabled: bool,
    items: Vec<MenuChoice<V>>,
    change: Option<ChoiceChange<V>>,
}
impl<V: Clone + PartialEq + 'static> MenuChoices<V> {
    pub fn new(id: impl Into<ElementId>, accepted: crate::Selection<V>) -> Self {
        Self {
            id: id.into(),
            accepted,
            label: None,
            disabled: false,
            items: Vec::new(),
            change: None,
        }
    }
    /// Supplies the semantic group name without extracting it from visual contents.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn item(mut self, item: MenuChoice<V>) -> Self {
        self.items.push(item);
        self
    }
    /// Requests the proposed value without accepting it internally.
    /// Re-activating a selected radio requests its registered value again; it never clears it.
    pub fn on_value_change(
        mut self,
        change: impl Fn(&crate::Selection<V>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    fn into_group(self) -> ChoiceGroup {
        for (position, item) in self.items.iter().enumerate() {
            if let Some((previous, other)) = self.items[..position]
                .iter()
                .enumerate()
                .find(|(_, previous)| previous.value == item.value)
            {
                panic!(
                    "menu choices {}: row {} at position {} duplicates the value of row {} at position {}",
                    self.id, item.id, position, other.id, previous
                );
            }
        }
        let kind = match &self.accepted {
            crate::Selection::Single(_) => ChoiceKind::Radio,
            crate::Selection::Multiple(_) => ChoiceKind::Checkbox,
        };
        let accepted = Rc::new(self.accepted);
        let items = self
            .items
            .into_iter()
            .map(|item| {
                let checked = accepted.contains(&item.value);
                let request = self.change.clone().map(|change| {
                    let accepted = accepted.clone();
                    let value = item.value;
                    Rc::new(move |window: &mut Window, cx: &mut App| {
                        let proposed = match accepted.as_ref() {
                            crate::Selection::Single(_) => {
                                crate::Selection::Single(Some(value.clone()))
                            }
                            crate::Selection::Multiple(_) => accepted.toggled(&value),
                        };
                        change(&proposed, window, cx);
                    }) as ChoiceRequest
                });
                ChoiceRow {
                    id: item.id,
                    label: item.label,
                    data: item.data,
                    disabled: self.disabled || item.disabled,
                    behavior: ChoiceBehavior {
                        kind,
                        checked,
                        request,
                        close_on_activate: item.close_on_activate,
                    },
                    content: item.content,
                    style: item.style,
                }
            })
            .collect();
        ChoiceGroup {
            id: self.id,
            label: self.label,
            disabled: self.disabled,
            items,
        }
    }
}

#[derive(Clone, Copy)]
enum ChoiceKind {
    Checkbox,
    Radio,
}
impl ChoiceKind {
    fn role(self) -> Role {
        match self {
            Self::Checkbox => Role::MenuItemCheckBox,
            Self::Radio => Role::MenuItemRadio,
        }
    }
}
type ChoiceRequest = Rc<dyn Fn(&mut Window, &mut App)>;
#[derive(Clone)]
struct ChoiceBehavior {
    kind: ChoiceKind,
    checked: bool,
    request: Option<ChoiceRequest>,
    close_on_activate: bool,
}
struct ChoiceRow {
    id: ElementId,
    label: SharedString,
    data: RowData,
    disabled: bool,
    behavior: ChoiceBehavior,
    content: Option<Box<dyn FnOnce(MenuChoiceState) -> Div>>,
    style: Option<Rc<dyn Fn(MenuChoiceState) -> StyleRefinement>>,
}
struct ChoiceGroup {
    id: ElementId,
    label: Option<SharedString>,
    disabled: bool,
    items: Vec<ChoiceRow>,
}

/// A static accessible grouping that does not add focus stops or path segments.
pub struct MenuGroup<T> {
    id: ElementId,
    element: Div,
    label: Option<SharedString>,
    label_inset: bool,
    label_style: StyleRefinement,
    entries: Vec<Entry<T>>,
}
impl<T> MenuGroup<T> {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            element: div().flex().flex_col(),
            label: None,
            label_inset: false,
            label_style: StyleRefinement::default(),
            entries: Vec::new(),
        }
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn label_inset(mut self, inset: bool) -> Self {
        self.label_inset = inset;
        self
    }
    pub fn label_style(mut self, style: StyleRefinement) -> Self {
        self.label_style = style;
        self
    }
    pub fn item(mut self, item: MenuItem<T>) -> Self {
        self.entries.push(Entry::Command(item));
        self
    }
    pub fn submenu(mut self, submenu: MenuSubmenu<T>) -> Self {
        self.entries.push(Entry::Submenu(submenu));
        self
    }
    pub fn choices<V: Clone + PartialEq + 'static>(mut self, choices: MenuChoices<V>) -> Self {
        self.entries.push(Entry::Choices(choices.into_group()));
        self
    }
    pub fn separator(mut self, content: Div) -> Self {
        self.entries.push(Entry::Separator(content));
        self
    }
    pub fn group(mut self, group: MenuGroup<T>) -> Self {
        self.entries.push(Entry::Group(group));
        self
    }
}
impl<T> Styled for MenuGroup<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

enum Entry<T> {
    Group(MenuGroup<T>),
    Command(MenuItem<T>),
    Submenu(MenuSubmenu<T>),
    Choices(ChoiceGroup),
    Separator(Div),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuOpenChangeReason {
    TriggerPress,
    Hover,
    Keyboard,
    Dismiss(PopupDismissReason),
}
type OpenChange = Rc<dyn Fn(bool, MenuOpenChangeReason, &mut Window, &mut App)>;
type OpenPathChange = Rc<dyn Fn(&[ElementId], MenuOpenChangeReason, &mut Window, &mut App)>;
type Invoke<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;
struct Item<T> {
    id: ElementId,
    kind: ItemKind<T>,
    label: SharedString,
    disabled: bool,
    focus: FocusHandle,
    layout: Rc<Cell<Option<gpui::LayoutId>>>,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}
pub(crate) type NativeContextObserver = Box<dyn Fn(Bounds<Pixels>, &mut Window, &mut App)>;
enum ContextRegion {
    Wrapped(Div),
    Native { element: Stateful<Div>, focus: FocusHandle, context: gpui::KeyContext },
}
enum MenuTrigger {
    Button(Button),
    ContextRegion(ContextRegion),
}
#[derive(Clone, Copy)]
enum ContextAnchor {
    Region,
    Pointer(Point<Pixels>),
}
struct ContextState {
    anchor: ContextAnchor,
    restore: Option<WeakFocusHandle>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuInputPart {
    Trigger,
    Popup,
}
#[derive(Clone)]
pub(super) struct MenuBarHost {
    pub focus: FocusHandle,
    pub tab_stop: bool,
    pub initial: Option<CollectionNavigation>,
    pub region: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub input: Rc<dyn Fn(Stateful<Div>, &FocusHandle, MenuInputPart) -> Stateful<Div>>,
    pub hover: Rc<dyn Fn(&mut Window, &mut App)>,
}
#[derive(Default)]
struct RootHover {
    enabled: bool,
    trigger_bounds: Option<Bounds<Pixels>>,
    last_pointer: Option<Point<Pixels>>,
    hovered: bool,
    passive: bool,
    close_requested: bool,
    pending: Option<gpui::Task<()>>,
    corridor: Option<PointerCorridor>,
    corridor_task: Option<gpui::Task<()>>,
}
struct Runtime<T> {
    root_hover: RootHover,
    owner_id: ElementId,
    presentation_rows: Rc<[MenuRowPresentation]>,
    parts: Rc<MenuPartsPresentation>,
    layers: MenuListLayers,
    viewport_presentation: Option<MenuViewportPresentation>,
    decorative_active_id: Option<ElementId>,
    pointer_position: Option<Point<Pixels>>,
    measured_offset: Point<Pixels>,
    measured_session: u64,
    viewport_bounds: Option<Bounds<Pixels>>,
    open_session: u64,
    initially_checked: Rc<[ElementId]>,
    appearance: Option<MenuAppearance>,
    motion: Option<PopupMotion>,
    motion_axes: PopupMotionAxes,
    bar: Option<MenuBarHost>,
    context: Option<ContextState>,
    open: bool,
    disabled: bool,
    active: Option<usize>,
    initial: Option<CollectionNavigation>,
    focus: FocusHandle,
    items: Vec<Item<T>>,
    query: Typeahead,
    origin: Instant,
    change: Option<OpenChange>,
    invoke: Option<Invoke<T>>,
    popup: Option<PopupHandle>,
    owner: LevelOwner<T>,
    accepted_path: Rc<[ElementId]>,
    root_open: bool,
    path_change: Option<OpenPathChange>,
    children: HashMap<ElementId, gpui::WeakEntity<Runtime<T>>>,
    pending_branch: Option<ElementId>,
    hover_open_request: Option<ElementId>,
    branch_activation: Option<BranchActivation>,
    hovered: Option<ElementId>,
    hover_task: Option<gpui::Task<()>>,
    corridor: Option<PointerCorridor>,
    corridor_task: Option<gpui::Task<()>>,
    geometry: Rc<Cell<Option<crate::popup::PopupGeometry>>>,
    scroll: gpui::ScrollHandle,
    pending_reveal: Option<ElementId>,
}
impl<T: Clone + 'static> Runtime<T> {
    fn promote_root_hover(&mut self, cx: &mut Context<Self>) {
        if self.root_hover.passive {
            if let LevelOwner::Child { root, .. } = &self.owner {
                if let Some(root) = root.upgrade() {
                    root.update(cx, |root, cx| root.promote_root_hover(cx));
                }
            }
            self.root_hover.passive = false;
            self.root_hover.pending = None;
            self.root_hover.corridor = None;
            self.root_hover.corridor_task = None;
            cx.notify();
        }
    }
    fn close_root_hover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.root_hover.pending = None;
        self.root_hover.corridor = None;
        self.root_hover.corridor_task = None;
        if self.open && self.root_hover.passive && !self.root_hover.close_requested {
            self.root_hover.close_requested = true;
            self.request(false, MenuOpenChangeReason::Hover, window, cx);
        }
    }
    fn root_hover_pointer(&mut self, point: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.root_hover.enabled || self.disabled { return; }
        let moved = self.root_hover.last_pointer != Some(point);
        self.root_hover.last_pointer = Some(point);
        let inside = self.root_hover.trigger_bounds.is_some_and(|bounds| bounds.contains(&point));
        let entered = inside && !self.root_hover.hovered;
        self.root_hover.hovered = inside;
        if inside {
            self.root_hover.corridor = None;
            self.root_hover.corridor_task = None;
            self.root_hover.close_requested = false;
            if !self.open && (entered || (moved && self.root_hover.pending.is_some())) {
                self.root_hover.pending = Some(cx.spawn_in(window, async move |state, cx| {
                    cx.background_executor().timer(Duration::from_millis(100)).await;
                    let _ = state.update_in(cx, |state, window, cx| {
                        state.root_hover.pending = None;
                        if state.root_hover.enabled && state.root_hover.hovered && !state.disabled && !state.open {
                            state.root_hover.passive = true;
                            state.initial = None;
                            state.request(true, MenuOpenChangeReason::Hover, window, cx);
                        }
                    });
                }));
            }
            return;
        }
        self.root_hover.pending = None;
        if !self.open {
            self.root_hover.passive = false;
            return;
        }
        if !self.root_hover.passive { return; }
        let Some(geometry) = self.geometry.get() else { return; };
        if self.root_hover.trigger_bounds != Some(geometry.anchor) { return; }
        if self.family_contains_point(point, cx) {
            if let Some(corridor) = self.root_hover.corridor {
                self.root_hover.corridor = Some(corridor.landed());
            }
            self.root_hover.corridor_task = None;
            self.root_hover.close_requested = false;
            return;
        }
        let corridor = self.root_hover.corridor.unwrap_or_else(|| PointerCorridor::new(
            geometry.anchor, geometry.position.bounds, geometry.position.side, point,
        )).with_geometry(geometry.anchor, geometry.position.bounds, geometry.position.side);
        let now = self.origin.elapsed();
        let (next, decision) = corridor.sample(point, now);
        self.root_hover.corridor = Some(next);
        self.root_hover.corridor_task = None;
        match decision {
            CorridorDecision::Keep => {}
            CorridorDecision::Close => self.close_root_hover(window, cx),
            CorridorDecision::KeepUntil(deadline) => {
                self.root_hover.corridor_task = Some(cx.spawn_in(window, async move |state, cx| {
                    cx.background_executor().timer(deadline.saturating_sub(now)).await;
                    let _ = state.update_in(cx, |state, window, cx| {
                        state.root_hover.corridor_task = None;
                        state.root_hover_pointer(window.mouse_position(), window, cx);
                    });
                }));
            }
        }
    }
    fn request(&self, open: bool, reason: MenuOpenChangeReason, window: &mut Window, cx: &mut App) {
        if open != self.open
            && (!open || !self.disabled)
            && let Some(change) = &self.change
        {
            change(open, reason, window, cx);
        }
    }
    fn open_context(&mut self, anchor: ContextAnchor, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let context = self
            .context
            .as_mut()
            .expect("Context menu requires a region owner");
        context.anchor = anchor;
        if !self.open {
            context.restore = window.focused(cx).map(|focus| focus.downgrade());
            self.initial = match anchor {
                ContextAnchor::Region => Some(CollectionNavigation::First),
                ContextAnchor::Pointer(_) => None,
            };
            self.request(
                true,
                match anchor {
                    ContextAnchor::Region => MenuOpenChangeReason::Keyboard,
                    ContextAnchor::Pointer(_) => MenuOpenChangeReason::TriggerPress,
                },
                window,
                cx,
            );
        } else {
            window.refresh();
            cx.notify();
        }
    }
    fn entries(&self) -> Vec<CollectionItem<'_>> {
        self.items
            .iter()
            .map(|item| CollectionItem {
                text: &item.label,
                enabled: true,
            })
            .collect()
    }
    fn item_state(&self, index: usize, window: &Window) -> MenuItemState {
        let item = &self.items[index];
        MenuItemState {
            highlighted: self.active == Some(index) && item.focus.is_focused(window),
            disabled: self.disabled || item.disabled,
        }
    }
    fn choice_state(&self, index: usize, window: &Window) -> MenuChoiceState {
        let ItemKind::Choice(choice) = &self.items[index].kind else {
            panic!("menu row {} is not a choice", self.items[index].id);
        };
        let state = self.item_state(index, window);
        MenuChoiceState {
            checked: choice.checked,
            highlighted: state.highlighted,
            disabled: state.disabled,
        }
    }
    fn focused_index(&self, window: &Window) -> Option<usize> {
        self.items
            .iter()
            .position(|item| item.focus.is_focused(window))
    }
    fn owns_input(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
            || self.focused_index(window).is_some()
            || self
                .popup
                .as_ref()
                .is_some_and(|p| p.focus_handle().is_focused(window))
    }
    fn navigate(
        &mut self,
        direction: CollectionNavigation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled || !self.owns_input(window) {
            cx.propagate();
            return;
        }
        if !self.open {
            self.initial = Some(match direction {
                CollectionNavigation::Previous | CollectionNavigation::Last => {
                    CollectionNavigation::Last
                }
                _ => CollectionNavigation::First,
            });
            self.request(true, MenuOpenChangeReason::Keyboard, window, cx);
            return;
        }
        self.promote_root_hover(cx);
        self.hover_task = None;
        self.corridor_task = None;
        self.corridor = None;
        self.close_descendants(MenuOpenChangeReason::Keyboard, window, cx);
        let target = navigation_target(&self.entries(), self.focused_index(window), direction);
        self.active = target;
        if let Some(index) = target {
            self.pending_reveal = Some(self.items[index].id.clone());
            self.items[index].focus.focus(window, cx);
        }
        cx.notify();
    }
    fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open || self.disabled || !self.owns_input(window) {
            cx.propagate();
            return;
        }
        self.promote_root_hover(cx);
        self.hover_task = None;
        self.corridor_task = None;
        self.corridor = None;
        self.close_descendants(MenuOpenChangeReason::Keyboard, window, cx);
        let result = self.query.search_text(
            &self.entries(),
            None,
            self.focused_index(window),
            text,
            self.origin.elapsed(),
            Duration::from_millis(500),
        );
        self.query = result.state;
        if let Some(index) = result.matched {
            self.active = Some(index);
            self.pending_reveal = Some(self.items[index].id.clone());
            self.items[index].focus.focus(window, cx);
        }
        cx.notify();
    }
    fn activate(&mut self, space: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || !self.owns_input(window) {
            cx.propagate();
            return;
        }
        if !self.open {
            self.initial = Some(CollectionNavigation::First);
            self.request(true, MenuOpenChangeReason::Keyboard, window, cx);
            return;
        }
        self.promote_root_hover(cx);
        if space
            && self
                .query
                .is_typing(self.origin.elapsed(), Duration::from_millis(500))
        {
            self.type_text(" ", window, cx);
            return;
        }
        let Some(index) = self.focused_index(window) else {
            return;
        };
        match self.items[index].kind {
            ItemKind::Command(_) | ItemKind::Choice(_) => self.invoke_item(index, window, cx),
            ItemKind::Submenu(_) => {
                self.request_branch(index, BranchInput::KeyboardActivation, window, cx)
            }
        }
    }
    fn invoke_item(&self, index: usize, window: &mut Window, cx: &mut App) {
        if !self.open || self.disabled || self.items[index].disabled || !self.owns_family(cx) {
            return;
        }
        let close = match &self.items[index].kind {
            ItemKind::Command(value) => {
                if let Some(invoke) = &self.invoke {
                    invoke(value, window, cx);
                }
                true
            }
            ItemKind::Choice(choice) => {
                if let Some(request) = &choice.request {
                    request(window, cx);
                }
                choice.close_on_activate
            }
            ItemKind::Submenu(_) => panic!(
                "menu item {} opens a submenu rather than invoking a value",
                self.items[index].id
            ),
        };
        if close && let Some(popup) = self.root_popup(cx) {
            popup.dismiss_family(PopupDismissReason::Selection, window, cx);
        }
    }
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Navigate {
    direction: CollectionNavigation,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Activate {
    space: bool,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct TypeText {
    text: String,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Dismiss {
    backward: Option<bool>,
}
fn request_root_close(
    accepted_path: &[ElementId],
    path_change: Option<&OpenPathChange>,
    change: Option<&OpenChange>,
    reason: PopupDismissReason,
    window: &mut Window,
    cx: &mut App,
) {
    let reason = MenuOpenChangeReason::Dismiss(reason);
    if !accepted_path.is_empty()
        && let Some(change) = path_change
    {
        change(&[], reason, window, cx);
    }
    if let Some(change) = change {
        change(false, reason, window, cx);
    }
}

fn text_action(text: &str) -> Option<TypeText> {
    let mut chars = text.chars();
    let ch = chars.next()?;
    (chars.next().is_none() && !ch.is_control() && ch != ' ').then(|| TypeText {
        text: text.to_owned(),
    })
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct OpenContext;
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Descend;
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Ascend;
struct Bindings;
impl Global for Bindings {}
fn ensure_bindings(cx: &mut App) {
    if cx.has_global::<Bindings>() {
        return;
    }
    cx.bind_keys([
        KeyBinding::new("right", Descend, Some("KinuMenuSubmenu")),
        KeyBinding::new("left", Ascend, Some("KinuMenuNested")),
        KeyBinding::new("shift-f10", OpenContext, Some("KinuContextMenuRegion")),
        KeyBinding::new("menu", OpenContext, Some("KinuContextMenuRegion")),
        KeyBinding::new(
            "down",
            Navigate {
                direction: CollectionNavigation::Next,
            },
            Some("KinuMenu"),
        ),
        KeyBinding::new(
            "up",
            Navigate {
                direction: CollectionNavigation::Previous,
            },
            Some("KinuMenu"),
        ),
        KeyBinding::new(
            "home",
            Navigate {
                direction: CollectionNavigation::First,
            },
            Some("KinuMenuOpen && !KinuMenubarTrigger"),
        ),
        KeyBinding::new(
            "end",
            Navigate {
                direction: CollectionNavigation::Last,
            },
            Some("KinuMenuOpen && !KinuMenubarTrigger"),
        ),
        KeyBinding::new(
            "enter",
            Activate { space: false },
            Some("KinuMenu && !KinuMenuTrigger"),
        ),
        KeyBinding::new(
            "space",
            Activate { space: true },
            Some("KinuMenu && !KinuMenuTrigger"),
        ),
        KeyBinding::new("escape", Dismiss { backward: None }, Some("KinuMenuOpen")),
        KeyBinding::new(
            "tab",
            Dismiss {
                backward: Some(false),
            },
            Some("KinuMenuOpen"),
        ),
        KeyBinding::new(
            "shift-tab",
            Dismiss {
                backward: Some(true),
            },
            Some("KinuMenuOpen"),
        ),
    ]);
    cx.set_global(Bindings);
}
fn with_input<T: Clone + 'static>(
    mut element: Stateful<Div>,
    state: &gpui::Entity<Runtime<T>>,
    owner: &FocusHandle,
    part: MenuInputPart,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    if !owner.is_focused(window) {
        return element;
    }
    let open = state.read(cx).open;
    let disabled = state.read(cx).disabled;
    let base_context = match (disabled, open) {
        (false, false) => "KinuMenu",
        (false, true) => "KinuMenu KinuMenuOpen",
        (true, true) => "KinuMenuOpen",
        (true, false) => return element,
    };
    let mut context = base_context.to_owned();
    if part == MenuInputPart::Trigger {
        context.push_str(" KinuMenuTrigger");
    }
    if open {
        let runtime = state.read(cx);
        if !matches!(runtime.owner, LevelOwner::Root) {
            context.push_str(" KinuMenuNested");
        }
        if !disabled
            && runtime
                .focused_index(window)
                .is_some_and(|index| matches!(runtime.items[index].kind, ItemKind::Submenu(_)))
        {
            context.push_str(" KinuMenuSubmenu");
        }
    }
    let bar = state.read(cx).bar.clone();
    element = if bar.is_some() && !disabled {
        let context = format!(
            "{context} {}",
            match part {
                MenuInputPart::Trigger => "KinuMenubarTrigger",
                MenuInputPart::Popup => "KinuMenubarPopup",
            }
        );
        element.key_context(context.as_str())
    } else {
        element.key_context(context.as_str())
    };
    if !disabled && let Some(bar) = bar {
        element = (bar.input)(element, owner, part);
    }
    if !disabled {
        let nav = state.downgrade();
        let activate = state.downgrade();
        element = element
            .on_action(move |action: &Navigate, window, cx| {
                if let Some(state) = nav.upgrade() {
                    state.update(cx, |state, cx| state.navigate(action.direction, window, cx));
                }
            })
            .on_action(move |action: &Activate, window, cx| {
                if let Some(state) = activate.upgrade() {
                    state.update(cx, |state, cx| state.activate(action.space, window, cx));
                }
            });
    }
    if open {
        let left = state.downgrade();
        let right = state.downgrade();
        element = element
            .on_action(move |_: &Ascend, window, cx| {
                if let Some(state) = left.upgrade() {
                    state.update(cx, |state, cx| state.ascend(window, cx));
                }
            })
            .on_action(move |_: &Descend, window, cx| {
                if let Some(state) = right.upgrade() {
                    state.update(cx, |state, cx| state.descend(window, cx));
                }
            });
        let dismiss = state.downgrade();
        element = element.on_action(move |action: &Dismiss, window, cx| {
            let Some(state) = dismiss.upgrade() else {
                return;
            };
            let popup = {
                let state = state.read(cx);
                match action.backward {
                    None => Some(state.top_popup(cx)),
                    Some(_) => state.root_popup(cx),
                }
            };
            if let Some(popup) = popup {
                match action.backward {
                    None => popup.dismiss(PopupDismissReason::EscapeKey, window, cx),
                    Some(false) => popup.dismiss_family(PopupDismissReason::TabForward, window, cx),
                    Some(true) => popup.dismiss_family(PopupDismissReason::TabBackward, window, cx),
                }
            }
        });
        if !disabled {
            let typed = state.downgrade();
            element = element.key_text_action(text_action).on_action(
                move |action: &TypeText, window, cx| {
                    if let Some(state) = typed.upgrade() {
                        state.update(cx, |state, cx| state.type_text(&action.text, window, cx));
                    }
                },
            );
        }
    }
    element
}

type MenuViewportPresentation = Rc<dyn Fn(crate::scroll_area::ScrollViewportPresentation, &Window, &App) -> crate::scroll_area::ScrollViewportPresentation>;

/// An application-controlled command menu built from a trigger and row data.
#[derive(IntoElement)]
pub struct Menu<T: Clone + 'static> {
    prefer_anchor_width: bool,
    focus_first: bool,
    open_on_hover: bool,
    parts: Rc<MenuPartsPresentation>,
    layers: MenuListLayers,
    viewport_presentation: Option<MenuViewportPresentation>,
    appearance: Option<MenuAppearance>,
    bar: Option<MenuBarHost>,
    id: ElementId,
    open: bool,
    disabled: bool,
    trigger: Option<MenuTrigger>,
    trigger_presentation: Option<Box<dyn FnOnce(Button, &mut Window, &mut App) -> gpui::AnyElement>>,
    content: Option<Div>,
    entries: Vec<Entry<T>>,
    motion: Option<PopupMotion>,
    motion_axes: PopupMotionAxes,
    position: PopupPositionOptions,
    modality: PopupModality,
    change: Option<OpenChange>,
    invoke: Option<Invoke<T>>,
    open_path: Vec<ElementId>,
    path_change: Option<OpenPathChange>,
}
impl<T: Clone + 'static> Menu<T> {
    /// Opens a standalone trigger after the mouse rests for 100ms without moving focus.
    pub fn open_on_hover(mut self, enabled: bool) -> Self {
        self.open_on_hover = enabled;
        self
    }
    /// Focuses the first enabled item on a pointer open as well as a keyboard open.
    pub fn focus_first_item(mut self) -> Self {
        self.focus_first = true;
        self
    }
    pub fn parts_presentation(mut self, parts: MenuPartsPresentation) -> Self {
        self.parts = Rc::new(parts);
        self
    }
    pub fn list_layers(mut self, layers: MenuListLayers) -> Self {
        self.layers = layers;
        self
    }
    pub fn viewport_presentation(
        mut self,
        render: impl Fn(crate::scroll_area::ScrollViewportPresentation, &Window, &App)
            -> crate::scroll_area::ScrollViewportPresentation + 'static,
    ) -> Self {
        self.viewport_presentation = Some(Rc::new(render));
        self
    }
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            prefer_anchor_width: false,
            focus_first: false,
            open_on_hover: false,
            parts: Rc::new(MenuPartsPresentation::new()),
            layers: MenuListLayers::new(),
            viewport_presentation: None,
            appearance: None,
            bar: None,
            id: id.into(),
            open,
            disabled: false,
            trigger: None,
            trigger_presentation: None,
            content: None,
            entries: Vec::new(),
            motion: None,
            motion_axes: PopupMotionAxes::Both,
            position: PopupPositionOptions {
                min_anchor_width: None,
                side: PopupSide::Bottom,
                align: PopupAlign::Start,
                side_offset: px(0.),
                align_offset: px(0.),
                collision_padding: gpui::Edges::all(px(0.)),
                side_collision: PopupAxisCollision::Flip,
                align_collision: PopupAxisCollision::Shift,
            },
            modality: PopupModality::Modal,
            change: None,
            invoke: None,
            open_path: Vec::new(),
            path_change: None,
        }
    }
    pub fn appearance(mut self, appearance: MenuAppearance) -> Self {
        self.appearance = Some(appearance);
        self
    }
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.motion = Some(motion);
        self
    }
    /// Chooses the popup scale axes; submenu layers inherit the same setting.
    pub fn motion_axes(mut self, axes: PopupMotionAxes) -> Self {
        self.motion_axes = axes;
        self
    }
    pub fn match_anchor_width(self) -> Self {
        self.match_anchor_width_with_offset(px(0.))
    }
    /// Matches the popup's preferred width to its anchor plus an explicit offset.
    pub fn match_anchor_width_with_offset(mut self, offset: Pixels) -> Self {
        assert!(f32::from(offset).is_finite(), "Menu anchor width offset must be finite: {offset:?}");
        self.position.min_anchor_width = Some(offset);
        self.prefer_anchor_width = true;
        self
    }
    /// Keeps the source-owned preferred width while enforcing the anchor's minimum width.
    pub fn min_anchor_width(mut self, offset: Pixels) -> Self {
        self.position.min_anchor_width = Some(offset);
        self.prefer_anchor_width = false;
        self
    }
    /// Supplies the accepted root-to-child branch IDs. Root visibility remains independent.
    pub fn open_path(mut self, path: Vec<ElementId>) -> Self {
        self.open_path = path;
        self
    }
    /// Requests a branch path without changing the accepted path internally.
    /// A whole-tree dismissal requests an empty path before requesting root closure.
    pub fn on_open_path_change(
        mut self,
        change: impl Fn(&[ElementId], MenuOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.path_change = Some(Rc::new(change));
        self
    }
    pub fn submenu(mut self, submenu: MenuSubmenu<T>) -> Self {
        self.entries.push(Entry::Submenu(submenu));
        self
    }
    pub fn choices<V: Clone + PartialEq + 'static>(mut self, choices: MenuChoices<V>) -> Self {
        self.entries.push(Entry::Choices(choices.into_group()));
        self
    }
    pub(super) fn in_menubar(mut self, open: bool, bar: MenuBarHost) -> Self {
        self.open = open;
        self.bar = Some(bar);
        self
    }
    /// Decorates the prepared standalone trigger without duplicating its input or focus owner.
    /// The decorator must render the supplied button exactly once.
    pub fn trigger_presentation(
        mut self,
        render: impl FnOnce(Button, &mut Window, &mut App) -> gpui::AnyElement + 'static,
    ) -> Self {
        self.trigger_presentation = Some(Box::new(render));
        self
    }
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.trigger = Some(MenuTrigger::Button(trigger));
        self
    }
    /// Adds context commands to an existing native input without changing its layout owner.
    pub(crate) fn native_context_region(mut self, element: Stateful<Div>, focus: &FocusHandle, context: gpui::KeyContext) -> Self {
        self.trigger = Some(MenuTrigger::ContextRegion(ContextRegion::Native { element, focus: focus.clone(), context }));
        self
    }
    pub(crate) fn render_native_root(self, window: &mut Window, cx: &mut App) -> (Stateful<Div>, NativeContextObserver) {
        assert!(matches!(&self.trigger, Some(MenuTrigger::ContextRegion(ContextRegion::Native { .. }))));
        assert!(!self.open_on_hover, "A native context region cannot be a hover menu");
        let (root, _, observer) = self.render_root(window, cx);
        (root, observer.expect("A native context region requires its bounds observer"))
    }
    pub(crate) fn context_region(mut self, region: Div) -> Self {
        self.trigger = Some(MenuTrigger::ContextRegion(ContextRegion::Wrapped(region)));
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.content = Some(content);
        self
    }
    pub fn group(mut self, group: MenuGroup<T>) -> Self {
        self.entries.push(Entry::Group(group));
        self
    }
    pub fn item(mut self, item: MenuItem<T>) -> Self {
        self.entries.push(Entry::Command(item));
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem<T>>) -> Self {
        self.entries.extend(items.into_iter().map(Entry::Command));
        self
    }
    pub fn separator(mut self, content: Div) -> Self {
        self.entries.push(Entry::Separator(content));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn modality(mut self, modality: PopupModality) -> Self {
        self.modality = modality;
        self
    }
    pub fn side(mut self, side: PopupSide) -> Self {
        self.position.side = side;
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.position.align = align;
        self
    }
    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.position.side_offset = offset;
        self
    }
    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.position.align_offset = offset;
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, MenuOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    pub fn on_invoke(mut self, invoke: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.invoke = Some(Rc::new(invoke));
        self
    }
}
impl<T: Clone + 'static> Menu<T> {
    fn render_root(mut self, window: &mut Window, cx: &mut App) -> (Stateful<Div>, Option<gpui::WeakEntity<Runtime<T>>>, Option<NativeContextObserver>) {
        ensure_bindings(cx);
        let trigger = self
            .trigger
            .take()
            .expect("Menu requires a trigger or context region");
        let context_region = matches!(&trigger, MenuTrigger::ContextRegion(_));
        assert!(
            self.trigger_presentation.is_none() || (!context_region && self.bar.is_none()),
            "Menu trigger presentation requires a standalone button trigger"
        );
        assert!(!self.open_on_hover || (!context_region && self.bar.is_none()),
            "Hover opening requires a standalone menu button trigger");
        validate_entry_ids(&self.entries, &[]);
        entries_at_path(&self.entries, &self.open_path);
        let state = window.use_keyed_state((self.id.clone(), "menu-state"), cx, |_, cx| {
            Runtime::new(cx)
        });
        let focus = match &self.bar {
            Some(bar) => bar.focus.clone(),
            None => match &trigger {
                MenuTrigger::Button(trigger) => trigger
                    .control
                    .focus
                    .clone()
                    .unwrap_or_else(|| state.read(cx).focus.clone()),
                MenuTrigger::ContextRegion(ContextRegion::Native { focus, .. }) => focus.clone(),
                MenuTrigger::ContextRegion(ContextRegion::Wrapped(_)) => state.read(cx).focus.clone(),
            },
        };
        let disabled = self.disabled || crate::fieldset::controls_disabled(window);
        let trigger_disabled = disabled
            || match &trigger {
                MenuTrigger::Button(trigger) => trigger.control.disabled,
                MenuTrigger::ContextRegion(_) => false,
            };
        let popup = PopupHandle::for_element((self.id.clone(), "menu-popup").into(), window, cx);
        let initial = state.update(cx, |state, cx| {
            state.root_hover.enabled = self.open_on_hover && !trigger_disabled;
            if !state.root_hover.enabled {
                state.root_hover = RootHover::default();
            } else if !self.open && state.open {
                state.root_hover.passive = false;
                state.root_hover.pending = None;
                state.root_hover.corridor = None;
                state.root_hover.corridor_task = None;
            }
            let restore = state.reconcile_items(&self.entries, window, cx);
            if self.open && !state.root_hover.passive
                && let Some(focus) = restore
            {
                focus.focus(window, cx);
            }
            if self.open != state.open || disabled {
                state.hover_task = None;
                state.hovered = None;
            }
            if self.open != state.open
                || self.open_path.as_slice() != state.accepted_path.as_ref()
                || disabled
            {
                state.corridor_task = None;
                state.corridor = None;
            }
            state.root_open = self.open;
            state.accepted_path = self.open_path.clone().into();
            state.path_change = self.path_change.clone();
            if state
                .pending_branch
                .as_ref()
                .is_some_and(|branch| state.accepted_path.first() != Some(branch))
            {
                state.pending_branch = None;
            }
            if context_region {
                state.context.get_or_insert(ContextState {
                    anchor: ContextAnchor::Region,
                    restore: None,
                });
            } else {
                state.context = None;
            }
            state.bar = self.bar.clone();
            let opened = self.open && !state.open;
            if opened {
                state.scroll.set_offset(point(px(0.), px(0.)));
            }
            if !self.open || disabled {
                state.pending_reveal = None;
            }
            if opened && !state.root_hover.passive && state.initial.is_none() {
                state.initial = self.bar.as_ref().and_then(|bar| bar.initial)
                    .or_else(|| self.focus_first.then_some(CollectionNavigation::First));
            }
            if opened {
                if let Some(context) = &mut state.context {
                    if context.restore.is_none() {
                        context.restore = window.focused(cx).map(|focus| focus.downgrade());
                    }
                }
            }
            if self.open != state.open {
                state.query = state.query.reset();
                state.active = None;
            }
            state.parts = self.parts.clone();
            state.layers = self.layers.clone();
            state.viewport_presentation = self.viewport_presentation.clone();
            state.synchronize_visual_lifetime(opened, self.open && !disabled);
            state.appearance = self.appearance.clone();
            state.motion = self.motion.clone();
            state.motion_axes = self.motion_axes;
            state.open = self.open;
            state.disabled = disabled;
            state.focus = focus.clone();
            state.change = self.change.clone();
            state.invoke = self.invoke.clone();
            state.popup = Some(popup.clone());
            state.reconcile_branch_activation();
            if opened {
                state
                    .initial
                    .take()
                    .and_then(|direction| navigation_target(&state.entries(), None, direction))
                    .map(|index| {
                        state.active = Some(index);
                        state.pending_reveal = Some(state.items[index].id.clone());
                        state.items[index].focus.clone()
                    })
            } else {
                None
            }
        });
        let restored = state
            .read(cx)
            .context
            .as_ref()
            .and_then(|context| context.restore.as_ref())
            .and_then(WeakFocusHandle::upgrade);
        let final_target = if trigger_disabled || (context_region && restored.is_none()) {
            PopupFocusTarget::None
        } else {
            PopupFocusTarget::Default
        };
        let popup_origin_focus = match restored {
            Some(origin) => origin,
            None => focus.clone(),
        };
        let change = self.change.clone();
        let path_change = self.path_change.clone();
        let accepted_path = self.open_path.clone();
        let exit = configure_menu_motion(&popup, self.motion.clone(), self.motion_axes, window, cx);
        if self.prefer_anchor_width {
            popup.prefer_anchor_width();
        }
        let passive = state.read(cx).root_hover.passive;
        popup.synchronize_with_focus(
            if self.open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            exit,
            if passive { PopupModality::NonModal } else { self.modality },
            PopupFocusOptions {
                policy: if passive { PopupFocusPolicy::Passive } else { PopupFocusPolicy::Composite },
                initial: if passive { PopupFocusTarget::None } else { PopupFocusTarget::Default },
                final_target: if passive { PopupFocusTarget::None } else { final_target },
            },
            popup_origin_focus,
            Rc::new(move |reason, window, cx| {
                request_root_close(
                    &accepted_path,
                    path_change.as_ref(),
                    change.as_ref(),
                    reason,
                    window,
                    cx,
                );
            }),
            None,
            window,
            cx,
        );
        schedule_item_focus(&state, initial, &popup, window);
        let menu_id: SharedString = format!("menu-{:?}", state.entity_id()).into();
        let trigger_id: SharedString = format!("menu-{:?}-trigger", state.entity_id()).into();
        let mut native_root = None;
        let mut native_observer: Option<NativeContextObserver> = None;
        let trigger = match trigger {
            MenuTrigger::Button(mut trigger) => {
                if let Some(bar) = &self.bar {
                    trigger = trigger.tab_stop(bar.tab_stop);
                    let hover = bar.hover.clone();
                    trigger.control.element =
                        trigger
                            .control
                            .element
                            .on_hover(move |hovered, window, cx| {
                                if *hovered && !trigger_disabled {
                                    hover(window, cx);
                                }
                            });
                }
                let activation = trigger.control.activation.take();
                let pressed = state.downgrade();
                trigger.control = trigger
                    .control
                    .disabled(trigger_disabled)
                    .track_focus(&focus)
                    .on_click(move |event, window, cx| {
                        if let Some(activation) = &activation {
                            activation(event, window, cx);
                        }
                        if window.default_prevented() {
                            return;
                        }
                        if let Some(state) = pressed.upgrade() {
                            state.update(cx, |state, cx| {
                                if state.root_hover.passive {
                                    state.promote_root_hover(cx);
                                } else if state.open {
                                    state.popup.as_ref().unwrap().dismiss_family(
                                        PopupDismissReason::TriggerPress,
                                        window,
                                        cx,
                                    );
                                } else {
                                    let reason = if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                        state.initial = Some(CollectionNavigation::First);
                                        MenuOpenChangeReason::Keyboard
                                    } else {
                                        MenuOpenChangeReason::TriggerPress
                                    };
                                    state.request(true, reason, window, cx);
                                }
                            });
                        }
                    });
                let measured = popup.clone();
                trigger.control.element = trigger
                    .control
                    .element
                    .accessibility_id(trigger_id.clone())
                    .aria_has_popup(Some(gpui::accesskit::HasPopup::Menu))
                    .aria_expanded(self.open)
                    .aria_controls(menu_id.clone());
                if !trigger_disabled {
                    trigger.control.element = with_input(
                        trigger.control.element,
                        &state,
                        &focus,
                        MenuInputPart::Trigger,
                        window,
                        cx,
                    );
                }
                let rendered = if let Some(presentation) = self.trigger_presentation {
                    presentation(trigger, window, cx)
                } else if self.bar.is_some() {
                    trigger
                        .render_with_role(Role::MenuItem, window, cx)
                        .into_any_element()
                } else {
                    trigger.into_any_element()
                };
                let hover = state.downgrade();
                Some(crate::popup::ObserveBounds::new(rendered, move |bounds, window, cx| {
                    measured.measure_trigger(bounds, window);
                    if let Some(state) = hover.upgrade() {
                        state.update(cx, |state, _| state.root_hover.trigger_bounds = Some(window.element_to_window(bounds)));
                    }
                }).into_any_element())
            }
            MenuTrigger::ContextRegion(region) => {
                let measured = popup.clone();
                let geometry = state.downgrade();
                let right = state.downgrade();
                let left = popup.clone();
                let measure = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                        measured.measure_trigger(bounds, window);
                        if let Some(state) = geometry.upgrade() {
                            let anchor = match state
                                .read(cx)
                                .context
                                .as_ref()
                                .expect("Context region must have an anchor")
                                .anchor
                            {
                                ContextAnchor::Pointer(point) => point,
                                ContextAnchor::Region => {
                                    let bounds = window.element_to_window(bounds);
                                    point(bounds.left(), bounds.bottom())
                                }
                            };
                            measured.set_window_anchor(Bounds::new(anchor, size(px(0.), px(0.))));
                        }
                    };
                let right_click = move |event: &gpui::MouseDownEvent, window: &mut Window, cx: &mut App| {
                        if let Some(state) = right.upgrade() {
                            if state.read(cx).disabled {
                                return;
                            }
                            window.prevent_default();
                            cx.stop_propagation();
                            state.update(cx, |state, cx| {
                                state.open_context(
                                    ContextAnchor::Pointer(event.position),
                                    window,
                                    cx,
                                )
                            });
                        }
                    };
                let capture = move |event: &gpui::MouseDownEvent, window: &mut Window, cx: &mut App| {
                        if event.button == gpui::MouseButton::Left
                            && left.presence().is_interactive()
                        {
                            left.dismiss_family(PopupDismissReason::OutsidePress, window, cx);
                        }
                    };
                let (mut owner, context, native) = match region {
                    ContextRegion::Wrapped(region) => {
                        let region = region.on_prepainted(measure)
                            .on_mouse_down(gpui::MouseButton::Right, right_click)
                            .capture_any_mouse_down(capture);
                        (div().id("context-region-owner")
                            .track_focus(&focus.clone().tab_stop(false))
                            .role(Role::Group).accessibility_id(trigger_id.clone())
                            .aria_has_popup(Some(gpui::accesskit::HasPopup::Menu))
                            .aria_expanded(self.open).aria_disabled(trigger_disabled)
                            .aria_controls(menu_id.clone()).child(region),
                            gpui::KeyContext::parse("KinuContextMenuRegion").expect("Context menu key context"), false)
                    }
                    ContextRegion::Native { element, mut context, .. } => {
                        context.add("KinuContextMenuRegion");
                        native_observer = Some(Box::new(measure));
                        let element = element.on_mouse_down(gpui::MouseButton::Right, right_click)
                            .capture_any_mouse_down(capture);
                        // Preserve the input's role, ID, focus and closed-state provider relations.
                        let element = if self.open {
                            element.aria_has_popup(Some(gpui::accesskit::HasPopup::Menu))
                                .aria_expanded(true).aria_controls(menu_id.clone())
                        } else { element };
                        (element, context, true)
                    }
                };
                if !trigger_disabled {
                    let keyboard = state.downgrade();
                    let origin = focus.clone();
                    owner = owner.key_context(context).on_action(
                        move |_: &OpenContext, window, cx| {
                            if !origin.contains_focused(window, cx) {
                                cx.propagate();
                                return;
                            }
                            if let Some(state) = keyboard.upgrade() {
                                state.update(cx, |state, cx| {
                                    state.open_context(ContextAnchor::Region, window, cx)
                                });
                            }
                        },
                    );
                }
                if native { native_root = Some(owner); None }
                else { Some(owner.into_any_element()) }
            }
        };
        let mut root = match native_root {
            Some(root) => root,
            None => div().id(self.id).child(trigger.expect("A wrapped menu requires a trigger")),
        };
        if popup.presence().is_present() {
            let mut surface = self
                .content
                .take()
                .expect("Menu requires content")
                .id("menu-content")
                .flex()
                .flex_col()
                .role(Role::Menu)
                .occlude()
                .accessibility_id(menu_id);
            if !context_region {
                surface = surface.aria_labelled_by(trigger_id);
            }
            surface = present_surface(surface, self.appearance.as_ref(), MenuSurfaceKind::Root);
            let surface = MenuSurface {
                child: render_surface(surface, self.entries, &state, window, cx),
                state: state.downgrade(),
                geometry: state.read(cx).geometry.clone(),
            };
            root = root.child(match self.bar {
                Some(bar) => popup.positioned_in_region(self.position, bar.region, surface),
                None => popup.positioned(self.position, surface),
            });
        }
        (root, self.open_on_hover.then(|| state.downgrade()), native_observer)
    }
}
impl<T: Clone + 'static> RenderOnce for Menu<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (root, hover, observer) = self.render_root(window, cx);
        let root = match observer {
            Some(observer) => crate::popup::ObserveBounds::new(root, observer).into_any_element(),
            None => root.into_any_element(),
        };
        match hover {
            Some(state) => RootHoverObserver { child: root, state }.into_any_element(),
            None => root,
        }
    }
}
#[derive(Clone)]
enum LevelOwner<T> {
    Root,
    Child {
        parent: gpui::WeakEntity<Runtime<T>>,
        root: gpui::WeakEntity<Runtime<T>>,
        path: Rc<[ElementId]>,
    },
}
impl<T> LevelOwner<T> {
    fn path(&self) -> &[ElementId] {
        match self {
            Self::Root => &[],
            Self::Child { path, .. } => path,
        }
    }
}
#[derive(Clone)]
enum ItemKind<T> {
    Command(T),
    Submenu(ElementId),
    Choice(ChoiceBehavior),
}
#[derive(Clone, Copy)]
enum BranchInput {
    KeyboardActivation,
    KeyboardNavigation,
    Accessibility,
    Touch,
    Mouse,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum BranchActivationSource {
    Hover,
    Press,
}
struct BranchActivation {
    branch: ElementId,
    source: BranchActivationSource,
}

impl<T: Clone + 'static> Runtime<T> {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            root_hover: RootHover::default(),
            owner_id: ElementId::View(cx.entity_id()),
            presentation_rows: Rc::from([]),
            parts: Rc::new(MenuPartsPresentation::new()),
            layers: MenuListLayers::new(),
            viewport_presentation: None,
            decorative_active_id: None,
            pointer_position: None,
            measured_offset: Point::default(),
            measured_session: 0,
            viewport_bounds: None,
            open_session: 0,
            initially_checked: Rc::from([]),
            appearance: None,
            motion: None,
            motion_axes: PopupMotionAxes::Both,
            bar: None,
            context: None,
            open: false,
            disabled: false,
            active: None,
            initial: None,
            focus: cx.focus_handle(),
            items: Vec::new(),
            query: Typeahead::new(),
            origin: Instant::now(),
            change: None,
            invoke: None,
            popup: None,
            owner: LevelOwner::Root,
            accepted_path: Rc::from([]),
            root_open: false,
            path_change: None,
            children: HashMap::new(),
            pending_branch: None,
            hover_open_request: None,
            branch_activation: None,
            hovered: None,
            hover_task: None,
            corridor: None,
            corridor_task: None,
            geometry: Rc::new(Cell::new(None)),
            scroll: gpui::ScrollHandle::new(),
            pending_reveal: None,
        }
    }
    fn synchronize_visual_lifetime(&mut self, opened: bool, interactive: bool) {
        if opened {
            self.open_session = self.open_session.checked_add(1).expect("Menu open session overflow");
            self.measured_session = 0;
            self.initially_checked = self.items.iter().filter_map(|item| match &item.kind {
                ItemKind::Choice(choice) if choice.checked => Some(item.id.clone()),
                _ => None,
            }).collect::<Vec<_>>().into();
            self.viewport_bounds = None;
            for item in &self.items { item.bounds.set(None); }
        }
        if opened || !interactive || self.measured_offset != self.scroll.offset() {
            self.decorative_active_id = None;
            self.pointer_position = None;
        }
    }
    fn row_kind(&self, index: usize) -> MenuRowKind {
        match &self.items[index].kind {
            ItemKind::Command(_) => MenuRowKind::Command,
            ItemKind::Submenu(id) => MenuRowKind::Submenu {
                open: self.open && self.accepted_path.get(self.owner.path().len()) == Some(id),
            },
            ItemKind::Choice(choice) => match choice.kind {
                ChoiceKind::Checkbox => MenuRowKind::Checkbox { checked: choice.checked },
                ChoiceKind::Radio => MenuRowKind::Radio { checked: choice.checked },
            },
        }
    }
    fn refresh_presentation_rows(&mut self) {
        let unchanged = self.items.len() == self.presentation_rows.len()
            && self.items.iter().zip(self.presentation_rows.iter()).enumerate().all(|(index, (item, row))| {
                row.id == item.id && row.bounds == item.bounds.get()
                    && row.kind == self.row_kind(index)
                    && row.enabled == (!self.disabled && !item.disabled)
            });
        if !unchanged {
            self.presentation_rows = self.items.iter().enumerate().map(|(index, item)| MenuRowPresentation {
                id: item.id.clone(), bounds: item.bounds.get(), kind: self.row_kind(index),
                enabled: !self.disabled && !item.disabled,
            }).collect::<Vec<_>>().into();
        }
    }
    fn presentation_snapshot(&self, window: &Window) -> MenuListPresentation {
        MenuListPresentation {
            owner_id: self.owner_id.clone(),
            rows: self.presentation_rows.clone(),
            decorative_active_id: self.decorative_active_id.clone(),
            focused: self.focused_index(window).map(|index| self.items[index].id.clone()),
            keyboard_focused: window.last_input_was_keyboard().then(|| self.focused_index(window))
                .flatten().map(|index| self.items[index].id.clone()),
            keyboard_origin: window.last_input_was_keyboard(),
            pointer_position: (!window.last_input_was_keyboard()).then_some(self.pointer_position).flatten()
                .filter(|point| self.viewport_bounds.is_some_and(|bounds| bounds.contains(point))),
            viewport_bounds: self.viewport_bounds.unwrap_or_default(),
            open: self.open && !self.disabled,
            open_session: self.open_session,
        }
    }
    fn project_decoration(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(project) = &self.parts.decorative_active_row else { return; };
        let facts = self.presentation_snapshot(window);
        let ready = facts.open && self.measured_session == self.open_session
            && self.measured_offset == self.scroll.offset()
            && facts.rows.iter().all(|row| row.bounds.is_some());
        let active = if ready {
            facts.rows.iter().find(|row| matches!(row.kind, MenuRowKind::Submenu { open: true }))
                .map(|row| row.id.clone()).or_else(|| project(&facts))
        } else { None };
        assert!(active.as_ref().is_none_or(|id| facts.rows.iter().any(|row| &row.id == id && row.enabled)),
            "Menu decorative projection must reference an enabled registered row: {active:?}");
        if self.decorative_active_id != active {
            self.decorative_active_id = active;
            cx.notify();
        }
    }
    fn reconcile_items(
        &mut self,
        entries: &[Entry<T>],
        window: &Window,
        cx: &mut App,
    ) -> Option<FocusHandle> {
        let previous: HashMap<_, _> = self
            .items
            .iter()
            .map(|item| (item.id.clone(), (item.focus.clone(), item.layout.clone(), item.bounds.clone())))
            .collect();
        let mut items = Vec::new();
        let mut push = |id: &ElementId, label: &SharedString, disabled: bool, kind: ItemKind<T>| {
            items.push(Item {
                id: id.clone(),
                kind,
                label: label.clone(),
                disabled,
                focus: previous
                    .get(id)
                    .map(|(focus, _, _)| focus.clone())
                    .unwrap_or_else(|| cx.focus_handle()),
                layout: previous
                    .get(id)
                    .map(|(_, layout, _)| layout.clone())
                    .unwrap_or_default(),
                bounds: previous.get(id).map(|(_, _, bounds)| bounds.clone()).unwrap_or_default(),
            });
        };
        for entry in level_entries(entries) {
            match entry {
                Entry::Command(item) => push(
                    &item.id,
                    &item.label,
                    item.disabled,
                    ItemKind::Command(item.value.clone()),
                ),
                Entry::Submenu(branch) => push(
                    &branch.id,
                    &branch.label,
                    branch.disabled,
                    ItemKind::Submenu(branch.id.clone()),
                ),
                Entry::Choices(group) => {
                    for item in &group.items {
                        push(
                            &item.id,
                            &item.label,
                            item.disabled,
                            ItemKind::Choice(item.behavior.clone()),
                        );
                    }
                }
                Entry::Separator(_) | Entry::Group(_) => {}
            }
        }
        let current_ids: HashSet<_> = items.iter().map(|item| item.id.clone()).collect();
        let removed_focus = self.open
            && self.items.iter().any(|previous| {
                !current_ids.contains(&previous.id) && previous.focus.contains_focused(window, cx)
            });
        self.items = items;
        if self.hovered.as_ref().is_some_and(|id| {
            !self.items.iter().any(|item| item.id == *id && !item.disabled)
        }) {
            self.hovered = None;
            self.hover_task = None;
        }
        if self
            .pending_reveal
            .as_ref()
            .is_some_and(|id| !current_ids.contains(id))
        {
            self.pending_reveal = None;
        }
        self.children
            .retain(|id, child| current_ids.contains(id) && child.upgrade().is_some());
        removed_focus.then(|| {
            self.popup
                .as_ref()
                .expect("an open menu with a removed focused row must have its popup owner")
                .focus_handle()
        })
    }
    fn top_popup(&self, cx: &App) -> PopupHandle {
        if let Some(child) = self.expanded_child(cx) {
            return child.read(cx).top_popup(cx);
        }
        self.popup
            .clone()
            .expect("mounted menu level requires a popup")
    }
    fn root_popup(&self, cx: &App) -> Option<PopupHandle> {
        match &self.owner {
            LevelOwner::Root => self.popup.clone(),
            LevelOwner::Child { root, .. } => {
                root.upgrade().and_then(|root| root.read(cx).popup.clone())
            }
        }
    }
    fn owns_family(&self, cx: &App) -> bool {
        self.root_popup(cx)
            .is_some_and(|popup| popup.owns_top_family())
    }
    fn change_path(
        &self,
        path: &[ElementId],
        reason: MenuOpenChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if path != self.accepted_path.as_ref()
            && let Some(change) = &self.path_change
        {
            change(path, reason, window, cx);
        }
    }
    fn close_descendants(&self, reason: MenuOpenChangeReason, window: &mut Window, cx: &mut App) {
        self.change_path(self.owner.path(), reason, window, cx);
    }
    fn close_level(&self, reason: MenuOpenChangeReason, window: &mut Window, cx: &mut App) {
        let path = self.owner.path();
        assert!(!path.is_empty(), "the root menu has no parent level");
        self.change_path(&path[..path.len() - 1], reason, window, cx);
    }
    fn focus_child(&self, branch: &ElementId, window: &mut Window, cx: &mut App) {
        let Some(child) = self
            .children
            .get(branch)
            .and_then(gpui::WeakEntity::upgrade)
        else {
            return;
        };
        let child = child.read(cx);
        if child.open && child.root_open {
            let focus = match child.items.first() {
                Some(item) => item.focus.clone(),
                None => child
                    .popup
                    .as_ref()
                    .expect("mounted menu level requires a popup")
                    .focus_handle(),
            };
            focus.focus(window, cx);
        }
    }
    fn reconcile_branch_activation(&mut self) {
        let current = self
            .open
            .then(|| self.accepted_path.get(self.owner.path().len()))
            .flatten();
        if let Some(branch) = current.filter(|_| self.root_open) {
            if self
                .branch_activation
                .as_ref()
                .is_none_or(|activation| activation.branch != *branch)
            {
                let item = self
                    .items
                    .iter()
                    .find(|item| item.id == *branch)
                    .expect("accepted menu branch must identify a current row");
                let source = if self.hover_open_request.as_ref() == Some(branch)
                    && !self.disabled
                    && !item.disabled
                {
                    BranchActivationSource::Hover
                } else {
                    BranchActivationSource::Press
                };
                self.branch_activation = Some(BranchActivation {
                    branch: branch.clone(),
                    source,
                });
            }
        } else {
            self.branch_activation = None;
        }
        self.hover_open_request = None;
    }
    fn request_branch(
        &mut self,
        index: usize,
        input: BranchInput,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.disabled || self.items[index].disabled || !self.open || !self.owns_family(cx) {
            return;
        }
        let ItemKind::Submenu(branch) = &self.items[index].kind else {
            panic!("menu item {} is not a submenu", self.items[index].id);
        };
        if matches!(input, BranchInput::Mouse) {
            return;
        }
        self.hover_task = None;
        self.corridor_task = None;
        self.corridor = None;
        let expanded = self.accepted_path.get(self.owner.path().len()) == Some(branch);
        let reason = match input {
            BranchInput::KeyboardActivation | BranchInput::KeyboardNavigation => {
                MenuOpenChangeReason::Keyboard
            }
            BranchInput::Accessibility | BranchInput::Touch => MenuOpenChangeReason::TriggerPress,
            BranchInput::Mouse => unreachable!("physical pointer activation is owned by hover"),
        };
        if expanded && !matches!(input, BranchInput::KeyboardNavigation) {
            let activation = self
                .branch_activation
                .as_mut()
                .expect("an accepted expanded branch must have activation provenance");
            assert!(
                activation.branch == *branch,
                "activation provenance must identify the accepted branch"
            );
            if activation.source == BranchActivationSource::Hover {
                activation.source = BranchActivationSource::Press;
                self.pending_branch = None;
                return;
            }
            self.close_descendants(reason, window, cx);
            return;
        }
        self.pending_branch = Some(branch.clone());
        if expanded {
            self.focus_child(branch, window, cx);
            return;
        }
        let mut path = self.owner.path().to_vec();
        path.push(branch.clone());
        self.change_path(&path, reason, window, cx);
    }
    fn ancestor_contains_point(&self, point: Point<Pixels>, cx: &App) -> bool {
        let LevelOwner::Child { parent, .. } = &self.owner else {
            return false;
        };
        let Some(parent) = parent.upgrade() else {
            return false;
        };
        let parent = parent.read(cx);
        parent
            .popup
            .as_ref()
            .is_some_and(|popup| popup.contains_input(point))
            || parent.ancestor_contains_point(point, cx)
    }
    fn ancestor_contains_focus(&self, window: &Window, cx: &App) -> bool {
        let LevelOwner::Child { parent, .. } = &self.owner else {
            return false;
        };
        let Some(parent) = parent.upgrade() else {
            return false;
        };
        let parent = parent.read(cx);
        parent
            .popup
            .as_ref()
            .is_some_and(|popup| popup.focus_handle().contains_focused(window, cx))
            || parent.ancestor_contains_focus(window, cx)
    }
    fn request_dismiss(&self, reason: PopupDismissReason, window: &mut Window, cx: &mut App) {
        if matches!(self.owner, LevelOwner::Root) {
            request_root_close(
                &self.accepted_path,
                self.path_change.as_ref(),
                self.change.as_ref(),
                reason,
                window,
                cx,
            );
            return;
        }
        let local = reason == PopupDismissReason::EscapeKey
            || (reason == PopupDismissReason::OutsidePress
                && self.ancestor_contains_point(window.mouse_position(), cx))
            || (reason == PopupDismissReason::FocusOut && self.ancestor_contains_focus(window, cx));
        if local {
            self.close_level(MenuOpenChangeReason::Dismiss(reason), window, cx);
        } else if let Some(root) = self.root_popup(cx) {
            root.dismiss_family(reason, window, cx);
        }
    }
    fn descend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.owns_input(window) || self.disabled || !self.open {
            cx.propagate();
            return;
        }
        let Some(index) = self.focused_index(window) else {
            cx.propagate();
            return;
        };
        if !matches!(self.items[index].kind, ItemKind::Submenu(_)) {
            cx.propagate();
            return;
        }
        self.request_branch(index, BranchInput::KeyboardNavigation, window, cx);
    }
    fn ascend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.owns_input(window) || !self.open || matches!(self.owner, LevelOwner::Root) {
            cx.propagate();
            return;
        }
        self.close_level(MenuOpenChangeReason::Keyboard, window, cx);
    }
    fn family_contains_point(&self, point: Point<Pixels>, cx: &App) -> bool {
        self.open
            && (self
                .geometry
                .get()
                .is_some_and(|geometry| geometry.position.bounds.contains(&point))
                || self
                    .children
                    .values()
                    .filter_map(gpui::WeakEntity::upgrade)
                    .any(|child| child.read(cx).family_contains_point(point, cx)))
    }
    fn expanded_child(&self, cx: &App) -> Option<gpui::Entity<Runtime<T>>> {
        self.accepted_path
            .get(self.owner.path().len())
            .and_then(|branch| self.children.get(branch))
            .and_then(gpui::WeakEntity::upgrade)
            .filter(|child| child.read(cx).open)
    }
    fn row_hover(
        &mut self,
        index: usize,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open || self.disabled || !self.owns_family(cx) {
            return;
        }
        if hovered {
            let returning_to_trigger = matches!(&self.items[index].kind, ItemKind::Submenu(branch)
                if self.accepted_path.get(self.owner.path().len()) == Some(branch));
            if returning_to_trigger {
                self.corridor = None;
                self.corridor_task = None;
            } else {
                self.pointer_move(window.mouse_position(), window, cx);
                if self.corridor.is_some() {
                    return;
                }
            }
            self.hovered = Some(self.items[index].id.clone());
            self.hover_task = None;
            self.active = Some(index);
            if !self.root_hover.passive {
                self.items[index].focus.focus(window, cx);
            }
            if let ItemKind::Submenu(branch) = &self.items[index].kind {
                if !self.items[index].disabled
                    && self.accepted_path.get(self.owner.path().len()) != Some(branch)
                {
                    let branch = branch.clone();
                    self.hover_task = Some(cx.spawn_in(window, async move |state, cx| {
                        cx.background_executor().timer(Duration::from_millis(100)).await;
                        let _ = state.update_in(cx, |state, window, cx| {
                            state.hover_task = None;
                            if state.open && !state.disabled && state.hovered.as_ref() == Some(&branch)
                                && state.owns_family(cx)
                                && state.items.iter().any(|item| item.id == branch && !item.disabled
                                    && matches!(&item.kind, ItemKind::Submenu(id) if id == &branch)) {
                                state.pending_branch = None;
                                state.hover_open_request = Some(branch.clone());
                                let mut path = state.owner.path().to_vec();
                                path.push(branch);
                                state.change_path(&path, MenuOpenChangeReason::Hover, window, cx);
                            }
                        });
                    }));
                }
            } else {
                self.close_descendants(MenuOpenChangeReason::Hover, window, cx);
            }
            cx.notify();
            return;
        }
        if self.hovered.as_ref() == Some(&self.items[index].id) {
            self.hovered = None;
            self.hover_task = None;
        }
        if window.last_input_was_keyboard() {
            return;
        }
        let child = self.expanded_child(cx);
        let geometry = child
            .as_ref()
            .and_then(|child| child.read(cx).geometry.get());
        if let Some(geometry) = geometry
            && matches!(&self.items[index].kind, ItemKind::Submenu(id)
                if self.accepted_path.get(self.owner.path().len()) == Some(id))
        {
            self.corridor = Some(PointerCorridor::new(
                geometry.anchor,
                geometry.position.bounds,
                geometry.position.side,
                window.mouse_position(),
            ));
            self.pointer_move(window.mouse_position(), window, cx);
        } else if self.active == Some(index) {
            self.active = None;
            if self.items[index].focus.is_focused(window) {
                self.popup
                    .as_ref()
                    .expect("mounted menu level requires a popup")
                    .focus_handle()
                    .focus(window, cx);
            }
            cx.notify();
        }
    }
    fn pointer_move(&mut self, point: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(corridor) = self.corridor else {
            return;
        };
        if !self.open || self.disabled || !self.owns_family(cx) {
            self.corridor = None;
            self.corridor_task = None;
            return;
        }
        self.corridor_task = None;
        let Some(child) = self.expanded_child(cx) else {
            self.corridor = None;
            return;
        };
        let child = child.read(cx);
        if child.family_contains_point(point, cx) {
            self.corridor = Some(corridor.landed());
            return;
        }
        let Some(geometry) = child.geometry.get() else {
            self.corridor = None;
            return;
        };
        let corridor = corridor.with_geometry(
            geometry.anchor,
            geometry.position.bounds,
            geometry.position.side,
        );
        let now = self.origin.elapsed();
        let (next, decision) = corridor.sample(point, now);
        match decision {
            CorridorDecision::Keep => self.corridor = Some(next),
            CorridorDecision::KeepUntil(deadline) => {
                self.corridor = Some(next);
                self.corridor_task = Some(cx.spawn_in(window, async move |state, cx| {
                    cx.background_executor().timer(deadline - now).await;
                    let _ = state.update_in(cx, |state, window, cx| {
                        state.corridor_task = None;
                        if state.corridor.is_some() && state.open && state.owns_family(cx) {
                            state.corridor = None;
                            state.close_descendants(MenuOpenChangeReason::Hover, window, cx);
                        }
                    });
                }));
            }
            CorridorDecision::Close => {
                self.corridor = None;
                self.close_descendants(MenuOpenChangeReason::Hover, window, cx);
            }
        }
    }
}

enum RowStyle {
    Command(Rc<dyn Fn(MenuItemState) -> StyleRefinement>),
    Submenu {
        open: bool,
        style: Rc<dyn Fn(MenuSubmenuState) -> StyleRefinement>,
    },
}
struct RowPresentation {
    id: ElementId,
    label: SharedString,
    data: RowData,
    content: Option<Div>,
    style: Option<RowStyle>,
}

fn render_row<T: Clone + 'static>(
    row: RowPresentation,
    index: usize,
    state: &gpui::Entity<Runtime<T>>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let (focus, presentation, submenu, choice) = {
        let state = state.read(cx);
        let item = &state.items[index];
        let choice = match &item.kind {
            ItemKind::Choice(choice) => Some((choice.kind, choice.checked)),
            _ => None,
        };
        (
            item.focus.clone(),
            state.item_state(index, window),
            matches!(item.kind, ItemKind::Submenu(_)),
            choice,
        )
    };
    let MenuItemState {
        highlighted,
        disabled,
    } = presentation;
    let appearance = state.read(cx).appearance.clone();
    let kind = match choice {
        Some((ChoiceKind::Checkbox, checked)) => MenuRowKind::Checkbox { checked },
        Some((ChoiceKind::Radio, checked)) => MenuRowKind::Radio { checked },
        None if submenu => MenuRowKind::Submenu {
            open: {
                let state = state.read(cx);
                state.root_open
                    && state.open
                    && state.accepted_path.get(state.owner.path().len()) == Some(&row.id)
            },
        },
        None => MenuRowKind::Command,
    };
    let facts = MenuRowState {
        kind,
        highlighted,
        disabled,
        inset: row.data.inset,
    };
    let parts = state.read(cx).parts.clone();
    let icon_facts = MenuIconPresentation {
        owner_id: state.read(cx).owner_id.clone(),
        id: row.id.clone(), kind, disabled,
        decorative_active: state.read(cx).decorative_active_id.as_ref() == Some(&row.id),
        initially_checked: state.read(cx).initially_checked.contains(&row.id),
        open_session: state.read(cx).open_session,
    };
    let mut presentation = row.data.presentation(facts, appearance.as_ref());
    if let Some(refine) = &parts.row {
        presentation = Some(refine(&icon_facts, presentation.unwrap_or_default()));
    }
    let mut element = match row.content {
        Some(content) => content,
        None => build_row_content(
            &row.label,
            &row.data,
            facts,
            presentation.as_ref(),
            appearance.as_ref(),
            &parts,
            &icon_facts,
            window,
            cx,
        ),
    };
    if let Some(presentation) = &presentation {
        let caller = element.style().clone();
        element.style().refine(&presentation.row);
        element.style().refine(&caller);
    }
    if let Some(style) = row.style {
        let style = match style {
            RowStyle::Command(style) => style(MenuItemState {
                highlighted,
                disabled,
            }),
            RowStyle::Submenu { open, style } => style(MenuSubmenuState {
                highlighted,
                disabled,
                open,
            }),
        };
        element.style().refine(&style);
    }
    let invoked = state.downgrade();
    let hovered = state.downgrade();
    let mut control = Pressable::new(row.id.clone())
        .track_focus(&focus)
        .tab_stop(false)
        .disabled(disabled)
        .on_click(move |event, window, cx| {
            let Some(state) = invoked.upgrade() else {
                return;
            };
            state.update(cx, |state, cx| match &state.items[index].kind {
                ItemKind::Command(_) | ItemKind::Choice(_) => state.invoke_item(index, window, cx),
                ItemKind::Submenu(_) => {
                    let input = match event {
                        gpui::ClickEvent::Keyboard(_) => BranchInput::KeyboardActivation,
                        gpui::ClickEvent::Mouse(_) => BranchInput::Mouse,
                        gpui::ClickEvent::Touch(_) => BranchInput::Touch,
                    };
                    state.request_branch(index, input, window, cx);
                }
            });
        });
    control.element = element
        .id(row.id)
        .role(match choice {
            Some((kind, _)) => kind.role(),
            None => Role::MenuItem,
        })
        .aria_label(row.label)
        .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
        .on_hover(move |hovered_now, window, cx| {
            if let Some(state) = hovered.upgrade() {
                state.update(cx, |state, cx| {
                    state.row_hover(index, *hovered_now, window, cx)
                });
            }
        });
    if let Some((_, checked)) = choice {
        control.element = control.element.aria_toggled(if checked {
            gpui::accesskit::Toggled::True
        } else {
            gpui::accesskit::Toggled::False
        });
    }
    if submenu {
        let accessible = state.downgrade();
        control.element = control
            .element
            .aria_has_popup(Some(gpui::accesskit::HasPopup::Menu))
            .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, cx| {
                if let Some(state) = accessible.upgrade() {
                    state.update(cx, |state, cx| {
                        state.request_branch(index, BranchInput::Accessibility, window, cx)
                    });
                }
            });
    }
    if let Some(transition) = &parts.row_transition {
        control.element = control.element.transition(transition.clone());
    }
    let element = control.render(DisabledFocus::Focusable, window, cx);
    with_input(element, state, &focus, MenuInputPart::Popup, window, cx)
}

fn schedule_item_focus<T: Clone + 'static>(
    state: &gpui::Entity<Runtime<T>>,
    focus: Option<FocusHandle>,
    popup: &PopupHandle,
    window: &Window,
) {
    let Some(focus) = focus else {
        return;
    };
    let mounted = state.downgrade();
    let popup = popup.clone();
    window.on_next_frame(move |window, cx| {
        if mounted.upgrade().is_some_and(|state| state.read(cx).open)
            && popup.is_topmost_interactive()
            && window
                .first_in_focus_order(std::slice::from_ref(&focus))
                .is_some()
        {
            focus.focus(window, cx);
        }
    });
}
fn measure_row<T: Clone + 'static>(
    child: impl IntoElement,
    index: usize,
    state: &gpui::Entity<Runtime<T>>,
    cx: &App,
) -> MeasuredLayout {
    let row = &state.read(cx).items[index];
    MeasuredLayout::new(child, row.layout.clone()).bounds(row.bounds.clone())
}

fn render_surface<T: Clone + 'static>(
    surface: Stateful<Div>, entries: Vec<Entry<T>>, state: &gpui::Entity<Runtime<T>>,
    window: &mut Window, cx: &mut App,
) -> gpui::AnyElement {
    let (popup, list_style) = {
        let owner = state.read(cx);
        (owner.popup.clone().expect("mounted menu requires its popup owner"), owner.parts.list_style.clone())
    };
    if let Some(list_style) = list_style {
        let mut list = div().id("menu-list").flex().flex_col().min_h_0();
        list.style().refine(&list_style);
        let list = render_entries(list, entries, state, window, cx);
        let viewport = scroll_surface(list, state, window, cx);
        let surface = popup.decorate_popup(surface.child(viewport));
        with_input(surface, state, &popup.focus_handle(), MenuInputPart::Popup, window, cx)
            .into_any_element()
    } else {
        let surface = render_entries(surface, entries, state, window, cx);
        let surface = popup.decorate_popup(surface);
        let surface = with_input(surface, state, &popup.focus_handle(), MenuInputPart::Popup, window, cx);
        scroll_surface(surface, state, window, cx)
    }
}

fn scroll_surface<T: Clone + 'static>(
    surface: Stateful<Div>,
    state: &gpui::Entity<Runtime<T>>,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyElement {
    let (scroll, reveal) = state.update(cx, |state, _| {
        let reveal = state.pending_reveal.take().map(|id| {
            state
                .items
                .iter()
                .find(|item| item.id == id)
                .expect("pending menu reveal must identify a current row")
                .layout
                .clone()
        });
        (state.scroll.clone(), reveal)
    });
    let mut viewport = ScrollViewport::new(
        ("menu-viewport", state.entity_id()).into(),
        scroll,
        window,
        cx,
    );
    if let Some(target) = reveal {
        viewport = viewport.reveal(target, gpui::ScrollStrategy::Nearest);
    }
    let native = viewport.clone().element(surface, cx).into_any_element();
    let (layers, parts, decorate) = {
        let owner = state.read(cx);
        (owner.layers.clone(), owner.parts.clone(), owner.viewport_presentation.clone())
    };
    let native = if layers.behind.is_some() || layers.above.is_some() || parts.decorative_active_row.is_some() {
        let owner = state.clone();
        crate::popup::PresentationLayers {
        clip: crate::popup::PresentationLayerClip::Viewport,
            child: native, behind: layers.behind, above: layers.above,
            snapshot: Rc::new(move |bounds, window, cx| {
                owner.update(cx, |owner, cx| {
                    owner.viewport_bounds = Some(bounds);
                    owner.measured_offset = owner.scroll.offset();
                    owner.measured_session = owner.open_session;
                    owner.refresh_presentation_rows();
                    let facts = owner.presentation_snapshot(window);
                    owner.project_decoration(window, cx);
                    facts
                })
            }),
        }.into_any_element()
    } else { native };
    match decorate {
        Some(decorate) => decorate(viewport.presentation(native), window, cx).into_any_element(),
        None => native,
    }
}

fn render_entries<T: Clone + 'static>(
    surface: Stateful<Div>,
    entries: Vec<Entry<T>>,
    state: &gpui::Entity<Runtime<T>>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let mut index = 0;
    render_entry_list(surface, entries, state, &mut index, window, cx)
}
fn render_entry_list<T: Clone + 'static>(
    mut surface: Stateful<Div>,
    entries: Vec<Entry<T>>,
    state: &gpui::Entity<Runtime<T>>,
    index: &mut usize,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    for (entry_index, entry) in entries.into_iter().enumerate() {
        match entry {
            Entry::Group(group) => {
                let appearance = state.read(cx).appearance.clone();
                let owner: SharedString =
                    format!("kinu-menu-{:?}-group-{}", state.entity_id(), group.id).into();
                let mut content = group
                    .element
                    .id(group.id.clone())
                    .role(Role::Group)
                    .accessibility_id(owner);
                if let Some(appearance) = &appearance {
                    let caller = content.style().clone();
                    content.style().refine(&appearance.group);
                    content.style().refine(&caller);
                }
                if let Some(label) = group.label {
                    content = content.aria_label(label.clone());
                    let mut visual = div().id((group.id, "label")).child(label);
                    if let Some(appearance) = &appearance {
                        visual
                            .style()
                            .refine(&(appearance.group_label)(MenuGroupLabelState {
                                inset: group.label_inset,
                            }));
                    }
                    visual.style().refine(&group.label_style);
                    content = content.child(presentation::GroupLabel(visual.into_any_element()));
                }
                surface = surface.child(render_entry_list(
                    content,
                    group.entries,
                    state,
                    index,
                    window,
                    cx,
                ));
            }
            Entry::Separator(mut content) => {
                if let Some(appearance) = &state.read(cx).appearance {
                    let caller = content.style().clone();
                    content.style().refine(&appearance.separator);
                    content.style().refine(&caller);
                }
                surface = surface.child(
                    content
                        .id(("menu-separator", entry_index))
                        .role(Role::Splitter)
                        .aria_orientation(gpui::Orientation::Horizontal)
                        .flex_none(),
                );
            }
            Entry::Choices(group) => {
                let mut content = div()
                    .id(group.id)
                    .flex()
                    .flex_col()
                    .role(Role::Group)
                    .flex_none()
                    .aria_disabled(group.disabled || state.read(cx).disabled);
                if let Some(label) = group.label {
                    content = content.aria_label(label);
                }
                for item in group.items {
                    let facts = state.read(cx).choice_state(*index, window);
                    let row = RowPresentation {
                        id: item.id,
                        label: item.label,
                        data: item.data,
                        content: item.content.map(|content| content(facts)),
                        style: item
                            .style
                            .map(|style| RowStyle::Command(Rc::new(move |_| style(facts)))),
                    };
                    let row = render_row(row, *index, state, window, cx);
                    content = content.child(measure_row(
                        gpui::ElementContextScope::new(facts, row.flex_none()),
                        *index,
                        state,
                        cx,
                    ));
                    *index += 1;
                }
                surface = surface.child(content);
            }
            Entry::Command(item) => {
                let row = RowPresentation {
                    id: item.id,
                    label: item.label,
                    data: item.data,
                    content: item.content,
                    style: item.state_style.map(RowStyle::Command),
                };
                let row = render_row(row, *index, state, window, cx).flex_none();
                surface = surface.child(measure_row(row, *index, state, cx));
                *index += 1;
            }
            Entry::Submenu(branch) => {
                let row = render_branch(branch, *index, state, window, cx).flex_none();
                surface = surface.child(measure_row(row, *index, state, cx));
                *index += 1;
            }
        }
    }
    surface
}
fn render_branch<T: Clone + 'static>(
    branch: MenuSubmenu<T>,
    index: usize,
    parent: &gpui::Entity<Runtime<T>>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let parent_popup = parent
        .read(cx)
        .popup
        .clone()
        .expect("mounted parent menu requires a popup");
    let namespace: ElementId = (
        ElementId::from(&parent_popup.focus_handle()),
        "menu-child-owner",
    )
        .into();
    window.with_element_namespace(namespace, |window| {
        let state = window.use_keyed_state((branch.id.clone(), "menu-level-state"), cx, |_, cx| Runtime::new(cx));
        let popup = PopupHandle::child_for_element((branch.id.clone(), "submenu-popup").into(), &parent_popup, window, cx);
        let (root, path, root_open, accepted_path, disabled, path_change, invoke, focus, pending) = {
            let owner = parent.read(cx);
            let root = match &owner.owner {
                LevelOwner::Root => parent.downgrade(),
                LevelOwner::Child { root, .. } => root.clone(),
            };
            let mut path = owner.owner.path().to_vec();
            path.push(branch.id.clone());
            (root, path, owner.root_open, owner.accepted_path.clone(), owner.disabled,
                owner.path_change.clone(), owner.invoke.clone(), owner.items[index].focus.clone(),
                owner.pending_branch.as_ref() == Some(&branch.id))
        };
        let open = root_open && accepted_path.starts_with(&path);
        let passive = root.upgrade().is_some_and(|root| root.read(cx).root_hover.passive);
        let initial = state.update(cx, |state, cx| {
            state.root_hover.passive = passive;
            let opened = open && !state.open;
            if opened {
                state.scroll.set_offset(point(px(0.), px(0.)));
            }
            if !open || disabled {
                state.pending_reveal = None;
            }
            let restore = state.reconcile_items(&branch.entries, window, cx);
            if open && !passive && let Some(focus) = restore {
                focus.focus(window, cx);
            }
            if open != state.open || disabled {
                state.hover_task = None;
                state.hovered = None;
            }
            if open != state.open || accepted_path != state.accepted_path || disabled {
                state.query = state.query.reset();
                state.corridor_task = None;
                state.corridor = None;
            }
            state.parts = parent.read(cx).parts.clone();
            state.layers = parent.read(cx).layers.clone();
            state.viewport_presentation = parent.read(cx).viewport_presentation.clone();
            state.synchronize_visual_lifetime(opened, open && !disabled);
            state.appearance = parent.read(cx).appearance.clone();
            state.motion = branch.motion.clone().or_else(|| parent.read(cx).motion.clone());
            state.motion_axes = parent.read(cx).motion_axes;
            state.bar = parent.read(cx).bar.clone();
            state.owner = LevelOwner::Child { parent: parent.downgrade(), root, path: path.into() };
            state.open = open;
            state.root_open = root_open;
            state.accepted_path = accepted_path;
            if state.pending_branch.as_ref().is_some_and(|branch|
                state.accepted_path.get(state.owner.path().len()) != Some(branch)) {
                state.pending_branch = None;
            }
            state.disabled = disabled;
            state.focus = focus.clone();
            state.path_change = path_change;
            state.invoke = invoke;
            state.popup = Some(popup.clone());
            state.reconcile_branch_activation();
            if opened && pending && !passive {
                state.active = (!state.items.is_empty()).then_some(0);
                state.pending_reveal = state.items.first().map(|item| item.id.clone());
                state.items.first().map(|item| item.focus.clone())
            } else { None }
        });
        parent.update(cx, |parent, _| {
            parent.children.insert(branch.id.clone(), state.downgrade());
            if open && pending { parent.pending_branch = None; }
        });
        let dismissed = state.downgrade();
        let motion = state.read(cx).motion.clone();
        let exit = configure_menu_motion(&popup, motion, state.read(cx).motion_axes, window, cx);
        popup.synchronize_with_focus(
            if open { PopupVisibility::Visible } else { PopupVisibility::Hidden },
            exit, PopupModality::NonModal,
            PopupFocusOptions {
                policy: if passive { PopupFocusPolicy::Passive } else { PopupFocusPolicy::Composite },
                initial: if pending && !passive { PopupFocusTarget::Default } else { PopupFocusTarget::None },
                final_target: if passive || disabled || branch.disabled { PopupFocusTarget::None } else { PopupFocusTarget::Default },
            }, focus, Rc::new(move |reason, window, cx| {
                if let Some(state) = dismissed.upgrade() {
                    state.update(cx, |state, cx| state.request_dismiss(reason, window, cx));
                }
            }), None, window, cx,
        );
        schedule_item_focus(&state, initial, &popup, window);
        let menu_id: SharedString = format!("menu-{:?}", state.entity_id()).into();
        let trigger_id: SharedString = format!("menu-{:?}-trigger", state.entity_id()).into();
        let row = RowPresentation {
            id: branch.id, label: branch.label, data: branch.data, content: branch.row,
            style: branch.state_style.map(|style| RowStyle::Submenu { open, style }),
        };
        let measured = popup.clone();
        let mut row = render_row(row, index, parent, window, cx)
            .accessibility_id(trigger_id.clone()).aria_expanded(open).aria_controls(menu_id.clone())
            .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window));
        if popup.presence().is_present() {
            let content = branch.content.id("menu-content").flex().flex_col().role(Role::Menu)
                .occlude().accessibility_id(menu_id).aria_labelled_by(trigger_id);
            let appearance = state.read(cx).appearance.clone();
            let content = present_surface(content, appearance.as_ref(), MenuSurfaceKind::Submenu);
            let surface = MenuSurface {
                child: render_surface(content, branch.entries, &state, window, cx),
                state: state.downgrade(), geometry: state.read(cx).geometry.clone(),
            };
            row = row.child(popup.positioned(branch.position, surface));
        }
        row
    })
}

struct MenuSurface<T> {
    child: gpui::AnyElement,
    state: gpui::WeakEntity<Runtime<T>>,
    geometry: Rc<Cell<Option<crate::popup::PopupGeometry>>>,
}
impl<T: Clone + 'static> IntoElement for MenuSurface<T> {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl<T: Clone + 'static> gpui::Element for MenuSurface<T> {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.geometry.set(Some(
            *window
                .element_context::<crate::popup::PopupGeometry>()
                .expect("menu surface must be prepainted by its positioner"),
        ));
        self.child.prepaint(window, cx);
        if let Some(state) = self.state.upgrade() {
            state.update(cx, |state, cx| state.root_hover_pointer(window.mouse_position(), window, cx));
        }
    }
    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if phase == gpui::DispatchPhase::Capture
                && let Some(state) = state.upgrade()
            {
                state.update(cx, |state, cx| {
                    let next = state.viewport_bounds.filter(|bounds| bounds.contains(&event.position))
                        .map(|_| event.position);
                    if state.pointer_position != next { state.pointer_position = next; }
                    state.root_hover_pointer(event.position, window, cx);
                    state.pointer_move(event.position, window, cx);
                    state.project_decoration(window, cx)
                });
            }
        });
        self.child.paint(window, cx);
    }
}

/// Checks only the declared tree, without changing accepted expansion data.
fn entries_at_path<'a, T>(entries: &'a [Entry<T>], path: &[ElementId]) -> &'a [Entry<T>] {
    let mut current = entries;
    for (depth, id) in path.iter().enumerate() {
        let branch = level_entries(current)
            .into_iter()
            .find_map(|entry| match entry {
                Entry::Submenu(branch) if &branch.id == id => Some(branch),
                _ => None,
            });
        current = &branch
            .unwrap_or_else(|| {
                panic!(
                    "menu open path {:?}: no submenu {} at depth {}",
                    path, id, depth
                )
            })
            .entries;
    }
    current
}

/// Sibling IDs identify focus and expansion within one level only.
fn validate_entry_ids<T>(entries: &[Entry<T>], path: &[ElementId]) {
    let mut ids = HashSet::new();
    for id in level_entries(entries).into_iter().flat_map(|entry| {
        let (id, choices) = match entry {
            Entry::Command(item) => (Some(&item.id), None),
            Entry::Submenu(branch) => (Some(&branch.id), None),
            Entry::Choices(group) => (Some(&group.id), Some(group.items.as_slice())),
            Entry::Separator(_) => (None, None),
            Entry::Group(group) => (Some(&group.id), None),
        };
        id.into_iter()
            .chain(choices.into_iter().flatten().map(|item| &item.id))
    }) {
        assert!(
            ids.insert(id),
            "menu level {:?}: duplicate item ID {}",
            path,
            id
        );
    }
    for entry in level_entries(entries) {
        if let Entry::Submenu(branch) = entry {
            let mut child_path = path.to_vec();
            child_path.push(branch.id.clone());
            validate_entry_ids(&branch.entries, &child_path);
        }
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;

fn configure_menu_motion(
    popup: &PopupHandle,
    motion: Option<PopupMotion>,
    axes: PopupMotionAxes,
    window: &mut Window,
    cx: &mut App,
) -> PopupExit {
    let exit = motion.as_ref().map_or(PopupExit::Immediate, |motion| {
        if cx.reduce_motion() {
            PopupExit::Immediate
        } else {
            PopupExit::Timed(motion.exit.duration)
        }
    });
    popup.configure_motion_axes(axes);
    popup.configure_presentation(motion, None, window, cx);
    exit
}

fn level_entries<T>(entries: &[Entry<T>]) -> Vec<&Entry<T>> {
    let mut level = Vec::new();
    for entry in entries {
        level.push(entry);
        if let Entry::Group(group) = entry {
            level.extend(level_entries(&group.entries));
        }
    }
    level
}

fn present_surface(
    mut surface: Stateful<Div>,
    appearance: Option<&MenuAppearance>,
    kind: MenuSurfaceKind,
) -> Stateful<Div> {
    if let Some(appearance) = appearance {
        let caller = surface.style().clone();
        surface.style().refine(&(appearance.surface)(kind));
        surface.style().refine(&caller);
    }
    surface
}
fn row_part(child: impl IntoElement, style: &StyleRefinement) -> Div {
    let mut part = div().child(child);
    part.style().refine(style);
    part
}
fn build_row_content(
    label: &SharedString,
    data: &RowData,
    facts: MenuRowState,
    presentation: Option<&MenuRowAppearance>,
    appearance: Option<&MenuAppearance>,
    parts: &MenuPartsPresentation,
    icon_facts: &MenuIconPresentation,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let Some(presentation) = presentation else {
        let mut row = div();
        if let Some(icon) = &data.icon_with_state {
            row = row.child(crate::popup::InertContent { child: icon(icon_facts, window, cx) });
        } else if let Some(icon) = &data.icon {
            row = row.child(icon(&StyleRefinement::default()));
        }
        row = row.child(label.clone());
        if let Some(shortcut) = &data.shortcut {
            row = row.child(shortcut.clone());
        }
        return row;
    };
    let indicator = match facts.kind {
        MenuRowKind::Command => None,
        MenuRowKind::Checkbox { checked } => Some((MenuIndicatorKind::Checkbox, checked)),
        MenuRowKind::Radio { checked } => Some((MenuIndicatorKind::Radio, checked)),
        MenuRowKind::Submenu { .. } => Some((MenuIndicatorKind::Submenu, true)),
    }
    .map(|(kind, visible)| {
        let mut slot = div();
        slot.style().refine(&presentation.indicator);
        if let Some(render) = &parts.indicator {
            slot = slot.child(crate::popup::InertContent { child: render(icon_facts, window, cx) });
        } else if visible
            && let Some(render) = appearance.and_then(|appearance| appearance.indicator.as_ref())
        {
            slot = slot.child(render(kind));
        }
        slot
    });
    let mut row = div();
    let mut leading = None;
    let mut trailing = None;
    match presentation.indicator_placement {
        MenuIndicatorPlacement::Leading => leading = indicator,
        MenuIndicatorPlacement::Trailing => trailing = indicator,
    }
    if let Some(indicator) = leading {
        row = row.child(indicator);
    }
    if let Some(icon) = &data.icon_with_state {
        row = row.child(div().flex_none().child(crate::popup::InertContent { child: icon(icon_facts, window, cx) }));
    } else if let Some(icon) = &data.icon {
        row = row.child(div().flex_none().child(icon(&presentation.icon)));
    }
    let label = row_part(label.clone(), &presentation.label);
    row = if let Some(transition) = &parts.label_transition {
        row.child(label.id((icon_facts.id.clone(), "label")).transition(transition.clone()))
    } else {
        row.child(label)
    };
    if let Some(shortcut) = &data.shortcut {
        row = row.child(row_part(shortcut.clone(), &presentation.shortcut));
    }
    if let Some(indicator) = trailing {
        row = row.child(indicator);
    }
    row
}

/// Observes the existing trigger and popup family without adding a hitbox.
struct RootHoverObserver<T> {
    child: gpui::AnyElement,
    state: gpui::WeakEntity<Runtime<T>>,
}
impl<T: Clone + 'static> IntoElement for RootHoverObserver<T> {
    type Element = Self;
    fn into_element(self) -> Self { self }
}
impl<T: Clone + 'static> gpui::Element for RootHoverObserver<T> {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window, cx: &mut App) -> (gpui::LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        self.child.prepaint(window, cx);
        if let Some(state) = self.state.upgrade() {
            state.update(cx, |state, cx| state.root_hover_pointer(window.mouse_position(), window, cx));
        }
    }
    fn paint(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if phase == gpui::DispatchPhase::Capture && let Some(state) = state.upgrade() {
                state.update(cx, |state, cx| state.root_hover_pointer(event.position, window, cx));
            }
        });
        let state = self.state.clone();
        window.on_mouse_event(move |_: &gpui::MouseExitEvent, phase, window, cx| {
            if phase == gpui::DispatchPhase::Bubble && let Some(state) = state.upgrade() {
                state.update(cx, |state, cx| {
                    state.root_hover.hovered = false;
                    state.close_root_hover(window, cx);
                });
            }
        });
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, _window, cx| {
            if phase == gpui::DispatchPhase::Capture && let Some(state) = state.upgrade() {
                state.update(cx, |state, cx| {
                    if state.family_contains_point(event.position, cx) { state.promote_root_hover(cx); }
                });
            }
        });
        self.child.paint(window, cx);
    }
}
