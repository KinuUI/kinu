pub use crate::Direction as ScrollAreaDirection;
pub use gpui::ScrollAxes as ScrollAreaAxes;
use gpui::{
    Along, AnyElement, App, AvailableSpace, Axis, Bounds, Context, Div, Element, ElementId, Entity,
    FocusHandle, GlobalElementId, HitboxBehavior, HitboxId, InspectorElementId, InteractiveElement,
    IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Point, Refineable, RenderOnce, Role, ScrollHandle, SharedString, Size,
    Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Task, Visibility, Window,
    canvas, div, point, px, size,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

/// Distances from each logical edge required before its overflow indicator is set.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollAreaEdges {
    pub x_start: Pixels,
    pub x_end: Pixels,
    pub y_start: Pixels,
    pub y_end: Pixels,
}
impl ScrollAreaEdges {
    pub fn new(x_start: Pixels, x_end: Pixels, y_start: Pixels, y_end: Pixels) -> Self {
        assert!(
            [x_start, x_end, y_start, y_end]
                .iter()
                .all(|v| f32::from(*v).is_finite()),
            "ScrollArea: overflow thresholds must be finite"
        );
        Self {
            x_start: x_start.max(px(0.)),
            x_end: x_end.max(px(0.)),
            y_start: y_start.max(px(0.)),
            y_end: y_end.max(px(0.)),
        }
    }
    pub fn all(distance: Pixels) -> Self {
        Self::new(distance, distance, distance, distance)
    }
}
/// Logical positions increase away from the inline/block start. RTL starts at
/// the right edge. The attached GPUI ScrollHandle retains physical negative offsets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollAreaState {
    pub position: Point<Pixels>,
    pub max_position: Point<Pixels>,
    pub viewport: Size<Pixels>,
    pub has_overflow_x: bool,
    pub has_overflow_y: bool,
    pub corner_hidden: bool,
    pub overflow_x_start: bool,
    pub overflow_x_end: bool,
    pub overflow_y_start: bool,
    pub overflow_y_end: bool,
    pub hovering: bool,
    pub scrolling_x: bool,
    pub scrolling_y: bool,
    pub dragging: Option<Axis>,
}
impl Default for ScrollAreaState {
    fn default() -> Self {
        Self {
            position: Point::default(),
            max_position: Point::default(),
            viewport: Size::default(),
            has_overflow_x: false,
            has_overflow_y: false,
            corner_hidden: true,
            overflow_x_start: false,
            overflow_x_end: false,
            overflow_y_start: false,
            overflow_y_end: false,
            hovering: false,
            scrolling_x: false,
            scrolling_y: false,
            dragging: None,
        }
    }
}
impl ScrollAreaState {
    pub fn scrolling(self) -> bool {
        self.scrolling_x || self.scrolling_y
    }
    /// Pixel distances from the four logical viewport edges, before thresholds.
    pub fn overflow_distances(self) -> ScrollAreaEdges {
        ScrollAreaEdges::new(
            self.position.x,
            self.max_position.x - self.position.x,
            self.position.y,
            self.max_position.y - self.position.y,
        )
    }
}
/// A scroll-aware alpha fade for either axis of a viewport.
///
/// Apply it to the content viewport, keeping the surrounding surface and its
/// scrollbars outside the mask. The supplied state must belong to that same
/// viewport. Length is caller-owned presentation, independent of a theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollFade {
    axis: Axis,
    length: Pixels,
    ramp: ScrollFadeRamp,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum ScrollFadeRamp {
    Opacity,
    Extent,
}
impl ScrollFade {
    /// Keeps a fixed band and changes its edge alpha from opaque to transparent
    /// over `length` pixels of scroll distance, as in the scroll-fade utility.
    pub fn new(axis: Axis, length: Pixels) -> Self {
        assert!(
            f32::from(length).is_finite() && length > px(0.),
            "ScrollFade length must be finite and positive"
        );
        Self {
            axis,
            length,
            ramp: ScrollFadeRamp::Opacity,
        }
    }

    /// Keeps the outer edge transparent and grows the fade's extent from zero
    /// to `length` as content moves past it, as in the Base UI scroll-area demo.
    pub fn overflow_extent(axis: Axis, length: Pixels) -> Self {
        Self {
            ramp: ScrollFadeRamp::Extent,
            ..Self::new(axis, length)
        }
    }

    fn bands(self, extent: Pixels, state: &ScrollAreaState) -> [(Pixels, Pixels, f32, f32); 3] {
        let overflow = state.overflow_distances();
        let (start, end) = match self.axis {
            Axis::Vertical => (overflow.y_start, overflow.y_end),
            Axis::Horizontal => (overflow.x_start, overflow.x_end),
        };
        let band = self.length.min(extent / 2.);
        if self.ramp == ScrollFadeRamp::Extent {
            let start = start.min(band);
            let end = end.min(band);
            return [
                (px(0.), start, 0., 1.),
                (start, extent - start - end, 1., 1.),
                (extent - end, end, 1., 0.),
            ];
        }
        let opacity =
            |distance: Pixels| 1. - (f32::from(distance) / f32::from(self.length)).clamp(0., 1.);
        [
            (px(0.), band, opacity(start), 1.),
            (band, extent - band * 2., 1., 1.),
            (extent - band, band, 1., opacity(end)),
        ]
    }

    /// Paints alpha for an existing scroll runtime's viewport mask.
    ///
    /// This is mask content, not a foreground overlay. Call it from the
    /// viewport's `mask` callback so transparent edges reveal the real surface.
    pub fn paint(self, bounds: Bounds<Pixels>, state: &ScrollAreaState, window: &mut Window) {
        let (extent, angle) = match self.axis {
            Axis::Vertical => (bounds.size.height, 180.),
            Axis::Horizontal => (bounds.size.width, 90.),
        };
        for (offset, length, start, end) in self.bands(extent, state) {
            if length <= px(0.) {
                continue;
            }
            let band = match self.axis {
                Axis::Vertical => Bounds::new(
                    bounds.origin + point(px(0.), offset),
                    size(bounds.size.width, length),
                ),
                Axis::Horizontal => Bounds::new(
                    bounds.origin + point(offset, px(0.)),
                    size(length, bounds.size.height),
                ),
            };
            window.paint_quad(gpui::fill(
                band,
                gpui::linear_gradient(
                    angle,
                    gpui::linear_color_stop(gpui::white().opacity(start), 0.),
                    gpui::linear_color_stop(gpui::white().opacity(end), 1.),
                ),
            ));
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollAreaScrollbarState {
    pub area: ScrollAreaState,
    pub orientation: Axis,
    /// Whether the pointer is over this scrollbar track.
    pub hovered: bool,
}
impl ScrollAreaScrollbarState {
    pub fn scrolling(self) -> bool {
        match self.orientation {
            Axis::Horizontal => self.area.scrolling_x,
            Axis::Vertical => self.area.scrolling_y,
        }
    }
}
type AreaStyle = Rc<dyn Fn(&ScrollAreaState) -> StyleRefinement>;
type ViewportMask = Rc<dyn Fn(Bounds<Pixels>, &ScrollAreaState, &mut Window)>;
type StateHandler = Rc<dyn Fn(&ScrollAreaState, &mut Window, &mut App)>;
type StateStyle = Rc<dyn Fn(&ScrollAreaScrollbarState) -> StyleRefinement>;
type PartInput = Rc<dyn Fn(&ScrollAreaScrollbarState) -> bool>;

/// The content layout is caller-owned; its measured extent determines overflow.
#[derive(IntoElement)]
pub struct ScrollAreaContent {
    element: Div,
    state_style: Option<AreaStyle>,
}
impl ScrollAreaContent {
    pub fn new() -> Self {
        Self {
            element: div(),
            state_style: None,
        }
    }
    pub fn state_style(
        mut self,
        style: impl Fn(&ScrollAreaState) -> StyleRefinement + 'static,
    ) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
}
impl Default for ScrollAreaContent {
    fn default() -> Self {
        Self::new()
    }
}
impl Styled for ScrollAreaContent {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for ScrollAreaContent {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children)
    }
}
impl RenderOnce for ScrollAreaContent {
    fn render(mut self, window: &mut Window, _: &mut App) -> impl IntoElement {
        if let Some(style) = self.state_style {
            let state = window
                .element_context::<ScrollAreaState>()
                .expect("ScrollAreaContent::state_style requires a ScrollArea viewport");
            self.element.style().refine(&style(state));
        }
        self.element
    }
}

/// The scrollable, keyboard-focusable part. It fills the root's content box;
/// borders, padding, focus presentation, and child layout remain caller styles.
pub struct ScrollAreaViewport {
    element: Div,
    label: Option<SharedString>,
    focus: Option<FocusHandle>,
    axes: ScrollAreaAxes,
    transition: Option<gpui::StyleTransition>,
    state_style: Option<AreaStyle>,
    mask: Option<ViewportMask>,
}
impl ScrollAreaViewport {
    pub fn new() -> Self {
        Self {
            element: div(),
            label: None,
            focus: None,
            axes: ScrollAreaAxes::Both,
            transition: None,
            state_style: None,
            mask: None,
        }
    }
    pub fn state_style(
        mut self,
        style: impl Fn(&ScrollAreaState) -> StyleRefinement + 'static,
    ) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
    /// Composites the viewport through caller-painted alpha. The mask affects
    /// presentation; pointer hit testing and scrollbar painting remain independent.
    pub fn mask(
        mut self,
        paint: impl Fn(Bounds<Pixels>, &ScrollAreaState, &mut Window) + 'static,
    ) -> Self {
        self.mask = Some(Rc::new(paint));
        self
    }
    /// Fades this viewport's contents according to its own scroll position.
    /// Keep background, border and shadow on the enclosing scroll-area root.
    pub fn scroll_fade(self, fade: ScrollFade) -> Self {
        self.mask(move |bounds, state, window| fade.paint(bounds, state, window))
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    pub fn axes(mut self, axes: ScrollAreaAxes) -> Self {
        self.axes = axes;
        self
    }
    /// Animates presentation changes on the keyed viewport element.
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.transition = Some(transition);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.element = self.element.focus_visible(style);
        self
    }
}
impl Default for ScrollAreaViewport {
    fn default() -> Self {
        Self::new()
    }
}
impl Styled for ScrollAreaViewport {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for ScrollAreaViewport {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children)
    }
}

/// A caller-styled thumb. Its length and translation are supplied by its scrollbar.
pub struct ScrollAreaThumb {
    element: Div,
    state_style: Option<StateStyle>,
    transition: Option<gpui::StyleTransition>,
}
impl ScrollAreaThumb {
    pub fn new() -> Self {
        Self {
            element: div(),
            state_style: None,
            transition: None,
        }
    }
    /// Animates presentation changes on the keyed thumb element.
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.transition = Some(transition);
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(&ScrollAreaScrollbarState) -> StyleRefinement + 'static,
    ) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
}
impl Default for ScrollAreaThumb {
    fn default() -> Self {
        Self::new()
    }
}
impl ParentElement for ScrollAreaThumb {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children)
    }
}
impl Styled for ScrollAreaThumb {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

/// A pointer-only track. Assign its cross-axis width/height through styles.
/// Insets position it inside the root; track padding reduces thumb travel.
pub struct ScrollAreaScrollbar {
    element: Div,
    thumb: ScrollAreaThumb,
    orientation: Axis,
    inset: Pixels,
    minimum_thumb: Pixels,
    state_style: Option<StateStyle>,
    keep_mounted: bool,
    transition: Option<gpui::StyleTransition>,
    interactive: Option<PartInput>,
    state_transition: Option<Rc<dyn Fn(&ScrollAreaScrollbarState) -> gpui::StyleTransition>>,
}
impl ScrollAreaScrollbar {
    pub fn new(orientation: Axis, thumb: ScrollAreaThumb) -> Self {
        Self {
            element: div(),
            thumb,
            orientation,
            inset: px(0.),
            minimum_thumb: px(16.),
            state_style: None,
            keep_mounted: false,
            transition: None,
            interactive: None,
            state_transition: None,
        }
    }
    /// Animates presentation changes on the keyed scrollbar element.
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.transition = Some(transition);
        self
    }
    /// Resolves the animation from the current scrollbar facts.
    pub fn state_transition(
        mut self,
        transition: impl Fn(&ScrollAreaScrollbarState) -> gpui::StyleTransition + 'static,
    ) -> Self {
        self.state_transition = Some(Rc::new(transition));
        self
    }
    pub fn inset(mut self, inset: Pixels) -> Self {
        assert!(
            f32::from(inset).is_finite() && inset >= px(0.),
            "ScrollAreaScrollbar: inset must be finite and nonnegative"
        );
        self.inset = inset;
        self
    }
    pub fn minimum_thumb_size(mut self, length: Pixels) -> Self {
        assert!(
            f32::from(length).is_finite() && length > px(0.),
            "ScrollAreaScrollbar: minimum thumb size must be finite and positive"
        );
        self.minimum_thumb = length;
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(&ScrollAreaScrollbarState) -> StyleRefinement + 'static,
    ) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
    pub fn keep_mounted(mut self, keep_mounted: bool) -> Self {
        self.keep_mounted = keep_mounted;
        self
    }
    /// Controls pointer participation separately from visual opacity, for fading tracks.
    pub fn interactive_when(
        mut self,
        interactive: impl Fn(&ScrollAreaScrollbarState) -> bool + 'static,
    ) -> Self {
        self.interactive = Some(Rc::new(interactive));
        self
    }
}
impl Styled for ScrollAreaScrollbar {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
/// Painted only when both tracks exist and overflow on both axes.
pub struct ScrollAreaCorner {
    element: Div,
}
impl ScrollAreaCorner {
    pub fn new() -> Self {
        Self { element: div() }
    }
}
impl Default for ScrollAreaCorner {
    fn default() -> Self {
        Self::new()
    }
}
impl ParentElement for ScrollAreaCorner {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(children)
    }
}
impl Styled for ScrollAreaCorner {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    element: Stateful<Div>,
    viewport: ScrollAreaViewport,
    bars: Vec<ScrollAreaScrollbar>,
    corner: Option<ScrollAreaCorner>,
    handle: Option<ScrollHandle>,
    direction: ScrollAreaDirection,
    threshold: ScrollAreaEdges,
    change: Option<StateHandler>,
    state_style: Option<AreaStyle>,
}
impl ScrollArea {
    pub fn new(id: impl Into<ElementId>, viewport: ScrollAreaViewport) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            viewport,
            bars: Vec::new(),
            corner: None,
            handle: None,
            direction: ScrollAreaDirection::Ltr,
            threshold: ScrollAreaEdges::default(),
            change: None,
            state_style: None,
        }
    }
    pub fn state_style(
        mut self,
        style: impl Fn(&ScrollAreaState) -> StyleRefinement + 'static,
    ) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
    pub fn scrollbar(mut self, bar: ScrollAreaScrollbar) -> Self {
        assert!(
            !self.bars.iter().any(|b| b.orientation == bar.orientation),
            "ScrollArea: only one scrollbar per orientation is supported"
        );
        self.bars.push(bar);
        self
    }
    pub fn corner(mut self, corner: ScrollAreaCorner) -> Self {
        self.corner = Some(corner);
        self
    }
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }
    pub fn direction(mut self, direction: ScrollAreaDirection) -> Self {
        self.direction = direction;
        self
    }
    pub fn overflow_edge_threshold(mut self, threshold: ScrollAreaEdges) -> Self {
        self.threshold = ScrollAreaEdges::new(
            threshold.x_start,
            threshold.x_end,
            threshold.y_start,
            threshold.y_end,
        );
        self
    }
    pub fn on_state_change(
        mut self,
        change: impl Fn(&ScrollAreaState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}
impl Styled for ScrollArea {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
#[derive(Clone, Copy)]
struct Drag {
    axis: Axis,
    grab: Pixels,
    capture: HitboxId,
}
#[derive(Clone, Copy, Debug)]
struct TrackGeometry {
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    travel: Pixels,
    max: Pixels,
}
#[derive(Clone, Copy, Default)]
enum ScrollSession {
    #[default]
    Idle,
    Contact {
        claimed: bool,
    },
    Momentum {
        claimed: bool,
    },
}
impl ScrollSession {
    fn advance(self, event: &gpui::ScrollEvent, moved: bool, scrolling: bool) -> Self {
        if !event.is_continuous() {
            return Self::Idle;
        }
        match event.touch_phase {
            gpui::TouchPhase::Started => Self::Contact { claimed: moved },
            gpui::TouchPhase::Cancelled => Self::Idle,
            gpui::TouchPhase::Ended => match self {
                Self::Contact { claimed } => Self::Momentum {
                    claimed: claimed || moved,
                },
                _ => self,
            },
            gpui::TouchPhase::Moved => match self {
                Self::Contact { claimed } => Self::Contact {
                    claimed: claimed || moved,
                },
                Self::Momentum { claimed } if scrolling => Self::Momentum {
                    claimed: claimed || moved,
                },
                _ => Self::Idle,
            },
        }
    }
    fn claimed(self) -> bool {
        matches!(
            self,
            Self::Contact { claimed: true } | Self::Momentum { claimed: true }
        )
    }
}
/// The existing viewport remains the only owner of its logical scroll position.
#[derive(Clone)]
enum ScrollOwner {
    Native(ScrollHandle),
    List(gpui::ListState),
}
impl ScrollOwner {
    fn native(&self) -> Option<&ScrollHandle> {
        match self {
            Self::Native(handle) => Some(handle),
            Self::List(_) => None,
        }
    }
    fn offset(&self) -> Point<Pixels> {
        match self {
            Self::Native(handle) => handle.offset(),
            Self::List(state) => state.scroll_px_offset_for_scrollbar(),
        }
    }
    fn set_offset(&self, offset: Point<Pixels>) {
        match self {
            Self::Native(handle) => handle.set_offset(offset),
            Self::List(state) => {
                if state.scroll_px_offset_for_scrollbar() != offset {
                    state.set_offset_from_scrollbar(offset);
                }
            }
        }
    }
    fn bounds(&self) -> Bounds<Pixels> {
        match self {
            Self::Native(handle) => handle.bounds(),
            Self::List(state) => state.viewport_bounds(),
        }
    }
    fn max_offset(&self) -> Point<Pixels> {
        match self {
            Self::Native(handle) => handle.max_offset(),
            Self::List(state) => state.max_offset_for_scrollbar(),
        }
    }
    fn thumb_elasticity(&self, axis: Axis) -> ThumbElasticity {
        match self {
            Self::Native(handle) => {
                ThumbElasticity::Displaced(handle.overscroll_offset().along(axis))
            }
            Self::List(_) => ThumbElasticity::Logical,
        }
    }
    fn begin_drag(&self) {
        if let Self::List(state) = self {
            state.scrollbar_drag_started();
        }
    }
    fn end_drag(&self) {
        if let Self::List(state) = self {
            state.scrollbar_drag_ended();
        }
    }
    fn claim_gesture(&self, window: &mut Window) {
        if let Self::Native(handle) = self {
            window.claim_scroll_gesture(handle);
        }
    }
    fn release_gesture(&self, window: &mut Window) {
        if let Self::Native(handle) = self {
            window.release_scroll_gesture(handle);
        }
    }
}
struct Runtime {
    scroll: ScrollOwner,
    focus: FocusHandle,
    axes: ScrollAreaAxes,
    direction: Option<ScrollAreaDirection>,
    threshold: ScrollAreaEdges,
    state: ScrollAreaState,
    published: Option<ScrollAreaState>,
    last_focus: Option<FocusHandle>,
    last_offset: Point<Pixels>,
    scroll_revision: u64,
    scroll_session: ScrollSession,
    tracks: [Option<TrackGeometry>; 2],
    hovered_tracks: [bool; 2],
    drag: Option<Drag>,
    timers: [Option<Task<()>>; 2],
    change: Option<StateHandler>,
    arrow_timer: Option<Task<()>>,
    arrow_direction: Option<ScrollDirection>,
    arrow_items: Vec<Bounds<Pixels>>,
    arrow_heights: [Pixels; 2],
    arrow_pointer: Point<Pixels>,
    _activation: gpui::Subscription,
}
fn axis_index(axis: Axis) -> usize {
    match axis {
        Axis::Horizontal => 0,
        Axis::Vertical => 1,
    }
}
fn bounded(offset: Point<Pixels>, max: Point<Pixels>) -> Point<Pixels> {
    point(
        offset.x.clamp(-max.x, px(0.)),
        offset.y.clamp(-max.y, px(0.)),
    )
}
fn enabled_max(handle: &ScrollOwner, axes: ScrollAreaAxes) -> Point<Pixels> {
    let max = handle.max_offset();
    point(
        if axes.contains(Axis::Horizontal) {
            max.x
        } else {
            px(0.)
        },
        if axes.contains(Axis::Vertical) {
            max.y
        } else {
            px(0.)
        },
    )
}
impl Runtime {
    fn mark_scroll_request(&mut self) {
        self.scroll_revision = self
            .scroll_revision
            .checked_add(1)
            .expect("scroll request revision overflow");
    }
    fn physical_max(&self) -> Point<Pixels> {
        enabled_max(&self.scroll, self.axes)
    }
    fn release_capture(&mut self, window: &mut Window) {
        if let Some(drag) = self.drag.take() {
            self.scroll.end_drag();
            if window.captured_hitbox() == Some(drag.capture) {
                window.release_pointer();
            }
        }
    }
    fn finish_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(drag) = self.drag {
            self.timers[axis_index(drag.axis)] = None;
            match drag.axis {
                Axis::Horizontal => self.state.scrolling_x = false,
                Axis::Vertical => self.state.scrolling_y = false,
            }
        }
        self.release_capture(window);
        window.defer(cx, |window, _| window.refresh());
        cx.notify();
    }
    fn start_scrolling(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) {
        match axis {
            Axis::Horizontal => self.state.scrolling_x = true,
            Axis::Vertical => self.state.scrolling_y = true,
        }
        self.timers[axis_index(axis)] = Some(cx.spawn_in(window, async move |runtime, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            if runtime.upgrade().is_none() {
                return;
            }
            runtime
                .update_in(cx, |runtime, window, cx| {
                    runtime.timers[axis_index(axis)] = None;
                    match axis {
                        Axis::Horizontal => runtime.state.scrolling_x = false,
                        Axis::Vertical => runtime.state.scrolling_y = false,
                    }
                    if !runtime.state.scrolling()
                        && matches!(runtime.scroll_session, ScrollSession::Momentum { .. })
                    {
                        runtime.scroll_session = ScrollSession::Idle;
                        runtime.scroll.release_gesture(window);
                    }
                    cx.notify();
                })
                .expect("mounted ScrollArea's window remains alive");
        }));
    }
    fn user_offset(
        &mut self,
        offset: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let offset = bounded(offset, self.physical_max());
        let old = self.last_offset;
        self.scroll.set_offset(offset);
        self.last_offset = offset;
        for axis in [Axis::Horizontal, Axis::Vertical] {
            if offset.along(axis) != old.along(axis) {
                self.start_scrolling(axis, window, cx);
            }
        }
        if offset != old {
            self.mark_scroll_request();
            cx.notify();
            true
        } else {
            false
        }
    }
    fn scroll_event(
        &mut self,
        event: &gpui::ScrollEvent,
        offset: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let changed = self.user_offset(offset, window, cx);
        self.scroll_session = self
            .scroll_session
            .advance(event, changed, self.state.scrolling());
        let claimed = self.scroll_session.claimed();
        if claimed {
            self.scroll.claim_gesture(window);
            // Contact owns the viewport through release and momentum. Its existing
            // scrolling timer closes an idle stream; a new contact resets ownership.
            let delta = event.delta.pixel_delta(window.line_height());
            for axis in [Axis::Horizontal, Axis::Vertical] {
                if delta.along(axis) != px(0.) && self.physical_max().along(axis) > px(0.) {
                    self.start_scrolling(axis, window, cx);
                }
            }
        }
        if !claimed {
            self.scroll.release_gesture(window);
        }
        changed || claimed
    }
    fn measure(
        &mut self,
        direction: ScrollAreaDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let max = self.physical_max();
        let mut offset = bounded(self.scroll.offset(), max);
        if self.direction != Some(direction) {
            let logical = if self.direction.is_some() {
                self.state.position.x.min(max.x)
            } else if offset.x == px(0.) {
                px(0.)
            } else {
                -offset.x
            };
            offset.x = if direction == ScrollAreaDirection::Rtl {
                logical - max.x
            } else {
                -logical
            };
            if offset != self.scroll.offset() {
                self.scroll.set_offset(offset);
                let owner = cx.entity().downgrade();
                window.defer(cx, move |window, _| {
                    if owner.upgrade().is_some() {
                        window.refresh();
                    }
                });
            }
            self.direction = Some(direction);
        }
        if matches!(self.scroll, ScrollOwner::List(_)) && offset.y != self.last_offset.y {
            self.mark_scroll_request();
            self.start_scrolling(Axis::Vertical, window, cx);
        }
        self.last_offset = offset;
        self.scroll.set_offset(offset);
        let position = point(
            if direction == ScrollAreaDirection::Rtl {
                max.x + offset.x
            } else {
                -offset.x
            },
            -offset.y,
        );
        self.state.position = position;
        self.state.max_position = max;
        self.state.viewport = self.scroll.bounds().size;
        self.state.has_overflow_x = max.x > px(0.);
        self.state.has_overflow_y = max.y > px(0.);
        self.state.corner_hidden = !self.state.has_overflow_x || !self.state.has_overflow_y;
        self.state.overflow_x_start = position.x > self.threshold.x_start;
        self.state.overflow_x_end = max.x - position.x > self.threshold.x_end;
        self.state.overflow_y_start = position.y > self.threshold.y_start;
        self.state.overflow_y_end = max.y - position.y > self.threshold.y_end;
        self.state.dragging = self.drag.map(|drag| drag.axis);
    }
    fn publish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.dragging = self.drag.map(|drag| drag.axis);
        if self.published == Some(self.state) {
            return;
        }
        self.published = Some(self.state);
        let state = self.state;
        let change = self.change.clone();
        let owner = cx.entity_id();
        window.defer(cx, move |window, cx| {
            cx.notify(owner);
            if let Some(change) = change {
                change(&state, window, cx);
            }
        });
    }
}
pub(crate) fn reveal_delta(
    start: Pixels,
    end: Pixels,
    viewport_start: Pixels,
    viewport_end: Pixels,
) -> Pixels {
    if start < viewport_start {
        viewport_start - start
    } else if end > viewport_end {
        viewport_end - end
    } else {
        px(0.)
    }
}
/// ListState exposes logical scrollbar geometry but not its elastic paint displacement.
#[derive(Clone, Copy)]
enum ThumbElasticity {
    Logical,
    Displaced(Pixels),
}
impl From<Pixels> for ThumbElasticity {
    fn from(displacement: Pixels) -> Self {
        Self::Displaced(displacement)
    }
}
fn thumb_geometry(
    track: Bounds<Pixels>,
    axis: Axis,
    viewport: Pixels,
    max: Pixels,
    position: Pixels,
    elastic: impl Into<ThumbElasticity>,
    minimum: Pixels,
) -> TrackGeometry {
    let elastic = elastic.into();
    let length = track.size.along(axis).max(px(0.));
    let content = viewport + max;
    let base = if content > px(0.) {
        length * (f32::from(viewport) / f32::from(content))
    } else {
        length
    };
    let base = base.max(minimum).min(length);
    let travel = (length - base).max(px(0.));
    let extent = match elastic {
        ThumbElasticity::Displaced(displacement) if content > px(0.) => {
            base * (f32::from(content) / f32::from(content + displacement.abs()))
        }
        ThumbElasticity::Logical | ThumbElasticity::Displaced(_) => base,
    };
    let extent = extent.max(minimum).min(length);
    let fraction = if max > px(0.) {
        f32::from(position.clamp(px(0.), max)) / f32::from(max)
    } else {
        0.
    };
    let offset = travel * fraction
        + match elastic {
            ThumbElasticity::Displaced(displacement) if displacement < px(0.) => base - extent,
            ThumbElasticity::Logical | ThumbElasticity::Displaced(_) => px(0.),
        };
    let origin = track.origin.apply_along(axis, |v| v + offset);
    TrackGeometry {
        track,
        thumb: Bounds::new(origin, track.size.apply_along(axis, |_| extent)),
        travel,
        max,
    }
}
fn style_for(
    base: &StyleRefinement,
    refinement: &Option<StateStyle>,
    state: &ScrollAreaScrollbarState,
) -> StyleRefinement {
    let mut style = base.clone();
    if let Some(refine) = refinement {
        style.refine(&refine(state));
    }
    style
}
fn set_style(element: &mut Div, style: &StyleRefinement) {
    *element.style() = style.clone();
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScrollCommand {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Space,
    Home,
    End,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct ScrollKeyAction {
    command: ScrollCommand,
    modifiers: gpui::Modifiers,
}
struct ScrollKeyboardBindings;
impl gpui::Global for ScrollKeyboardBindings {}
fn ensure_scroll_keyboard_bindings(cx: &mut App) {
    if cx.has_global::<ScrollKeyboardBindings>() {
        return;
    }
    for function in [false, true] {
        for shift in [false, true] {
            let modifiers = gpui::Modifiers {
                shift,
                function,
                ..Default::default()
            };
            let prefix = format!(
                "{}{}",
                if function { "fn-" } else { "" },
                if shift { "shift-" } else { "" }
            );
            for (key, command) in [
                ("up", ScrollCommand::Up),
                ("down", ScrollCommand::Down),
                ("left", ScrollCommand::Left),
                ("right", ScrollCommand::Right),
                ("pageup", ScrollCommand::PageUp),
                ("pagedown", ScrollCommand::PageDown),
                ("space", ScrollCommand::Space),
            ] {
                cx.bind_keys([gpui::KeyBinding::new(
                    &format!("{prefix}{key}"),
                    ScrollKeyAction { command, modifiers },
                    Some("KinuScrollViewport"),
                )]);
            }
            for (control, platform, prefix) in [
                (false, false, prefix.to_string()),
                (true, false, format!("ctrl-{prefix}")),
                (false, true, format!("cmd-{prefix}")),
                (true, true, format!("ctrl-cmd-{prefix}")),
            ] {
                let modifiers = gpui::Modifiers {
                    control,
                    platform,
                    shift,
                    function,
                    ..Default::default()
                };
                for (key, command) in [("home", ScrollCommand::Home), ("end", ScrollCommand::End)] {
                    cx.bind_keys([gpui::KeyBinding::new(
                        &format!("{prefix}{key}"),
                        ScrollKeyAction { command, modifiers },
                        Some("KinuScrollViewport"),
                    )]);
                }
            }
        }
    }
    cx.set_global(ScrollKeyboardBindings);
}

fn request_scroll_command(
    runtime: &Entity<Runtime>,
    request: ScrollCommand,
    modifiers: gpui::Modifiers,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    runtime.update(cx, |runtime, cx| {
        if modifiers.alt {
            return false;
        }
        let max = runtime.physical_max();
        if max.y > px(0.) && matches!(request, ScrollCommand::Home | ScrollCommand::End)
            && let ScrollOwner::List(list) = &runtime.scroll
        {
            let list = list.clone();
            let current = list.logical_scroll_top();
            let changed = match request {
                ScrollCommand::Home => current.item_ix != 0 || current.offset_in_item != px(0.),
                ScrollCommand::End => list.is_scrolled_to_end() != Some(true),
                _ => unreachable!("Only list endpoint commands enter this branch"),
            };
            if !changed { return false; }
            match request {
                ScrollCommand::Home => list.scroll_to(gpui::ListOffset { item_ix: 0, offset_in_item: px(0.) }),
                ScrollCommand::End => list.scroll_to_end(),
                _ => unreachable!("Only list endpoint commands enter this branch"),
            }
            runtime.start_scrolling(Axis::Vertical, window, cx);
            runtime.mark_scroll_request();
            window.refresh();
            cx.notify();
            return true;
        }
        let mut offset = bounded(runtime.scroll.offset(), max);
        let page = runtime.scroll.bounds().size.height * 0.9;
        let command = modifiers.control || modifiers.platform;
        if command && !matches!(request, ScrollCommand::Home | ScrollCommand::End) {
            return false;
        }
        match request {
            ScrollCommand::Up => offset.y += px(40.),
            ScrollCommand::Down => offset.y -= px(40.),
            ScrollCommand::Left => offset.x += px(40.),
            ScrollCommand::Right => offset.x -= px(40.),
            ScrollCommand::PageUp => offset.y += page,
            ScrollCommand::PageDown => offset.y -= page,
            ScrollCommand::Space => offset.y += if modifiers.shift { page } else { -page },
            ScrollCommand::Home | ScrollCommand::End => {
                let end = request == ScrollCommand::End;
                if command || max.y == px(0.) {
                    offset.x = if end != (runtime.direction == Some(ScrollAreaDirection::Rtl)) {
                        -max.x
                    } else {
                        px(0.)
                    };
                }
                if command || max.y > px(0.) {
                    offset.y = if end { -max.y } else { px(0.) };
                }
            }
        }
        runtime.user_offset(offset, window, cx)
    })
}
fn track_size(
    bar: &mut ScrollAreaScrollbar,
    state: &ScrollAreaScrollbarState,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Size<Pixels> {
    let style = style_for(bar.element.style(), &bar.state_style, state);
    let mut element = div();
    set_style(&mut element, &style);
    let extent = (bounds.size.along(bar.orientation) - bar.inset * 2.).max(px(0.));
    let (element, available) = match bar.orientation {
        Axis::Vertical => (
            element.h(extent),
            size(AvailableSpace::MinContent, AvailableSpace::Definite(extent)),
        ),
        Axis::Horizontal => (
            element.w(extent),
            size(AvailableSpace::Definite(extent), AvailableSpace::MinContent),
        ),
    };
    element
        .into_any_element()
        .layout_as_root(available, window, cx)
}
fn prepare_track(
    mut bar: ScrollAreaScrollbar,
    runtime: Entity<Runtime>,
    mut state: ScrollAreaScrollbarState,
    bounds: Bounds<Pixels>,
    dimensions: Size<Pixels>,
    corner: Size<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let axis = bar.orientation;
    let id = match axis {
        Axis::Vertical => "vertical-scrollbar",
        Axis::Horizontal => "horizontal-scrollbar",
    };
    let direction = runtime
        .read(cx)
        .direction
        .unwrap_or(ScrollAreaDirection::Ltr);
    let main = (bounds.size.along(axis) - bar.inset * 2. - corner.along(axis)).max(px(0.));
    let origin = match axis {
        Axis::Vertical => point(
            if direction == ScrollAreaDirection::Rtl {
                bounds.left() + bar.inset
            } else {
                bounds.right() - dimensions.width - bar.inset
            },
            bounds.top() + bar.inset,
        ),
        Axis::Horizontal => point(
            bounds.left()
                + bar.inset
                + if direction == ScrollAreaDirection::Rtl {
                    corner.width
                } else {
                    px(0.)
                },
            bounds.bottom() - dimensions.height - bar.inset,
        ),
    };
    let track_bounds = Bounds::new(
        origin,
        match axis {
            Axis::Vertical => size(dimensions.width, main),
            Axis::Horizontal => size(main, dimensions.height),
        },
    );
    let pointer_left = !window
        .element_to_window(track_bounds)
        .contains(&window.mouse_position());
    if state.hovered && pointer_left {
        state.hovered = false;
        runtime.update(cx, |runtime, cx| {
            runtime.hovered_tracks[axis_index(axis)] = false;
            cx.notify();
        });
    }
    let style = style_for(bar.element.style(), &bar.state_style, &state);
    set_style(&mut bar.element, &style);
    let thumb_style = style_for(bar.thumb.element.style(), &bar.thumb.state_style, &state);
    set_style(&mut bar.thumb.element, &thumb_style);
    let hidden =
        style.visibility == Some(Visibility::Hidden) || style.display == Some(gpui::Display::None);
    let input_enabled = bar
        .interactive
        .as_ref()
        .is_none_or(|interactive| interactive(&state));
    let minimum = bar.minimum_thumb;
    if hidden || !input_enabled {
        runtime.update(cx, |runtime, cx| {
            if runtime.hovered_tracks[axis_index(axis)] {
                runtime.hovered_tracks[axis_index(axis)] = false;
                cx.notify();
            }
        });
    }
    let prepaint_runtime = runtime.clone();
    let hover_runtime = runtime.clone();
    let track = bar
        .element
        .id(id)
        .on_hover(move |hovered, _, cx| {
            hover_runtime.update(cx, |runtime, cx| {
                let hovered = *hovered && !hidden && input_enabled;
                let previous = &mut runtime.hovered_tracks[axis_index(axis)];
                if *previous != hovered {
                    *previous = hovered;
                    cx.notify();
                }
            });
        })
        .child(
            canvas(
                move |track, window, cx| {
                    let (mut geometry, capture) = prepaint_runtime.update(cx, |runtime, _| {
                        let max = runtime.physical_max().along(axis);
                        let position = -runtime.scroll.offset().along(axis);
                        let geometry = thumb_geometry(
                            track,
                            axis,
                            runtime.scroll.bounds().size.along(axis),
                            max,
                            position,
                            runtime.scroll.thumb_elasticity(axis),
                            minimum,
                        );
                        runtime.tracks[axis_index(axis)] = Some(geometry);
                        let capture = runtime.drag.filter(|drag| drag.axis == axis);
                        (geometry, capture)
                    });
                    let thumb = match axis {
                        Axis::Vertical => bar.thumb.element.h(geometry.thumb.size.height),
                        Axis::Horizontal => bar.thumb.element.w(geometry.thumb.size.width),
                    };
                    let thumb = thumb.id("thumb");
                    let mut thumb = match bar.thumb.transition {
                        Some(transition) => thumb.transition(transition),
                        None => thumb,
                    }
                    .into_any_element();
                    let dimensions = window.with_inert_content(|window| {
                        thumb.layout_as_root(
                            size(
                                AvailableSpace::Definite(geometry.thumb.size.width),
                                AvailableSpace::Definite(geometry.thumb.size.height),
                            ),
                            window,
                            cx,
                        )
                    });
                    geometry.thumb.size = dimensions;
                    geometry.thumb.origin =
                        geometry.thumb.origin.apply_along(axis.invert(), |_| {
                            track.center().along(axis.invert())
                                - dimensions.along(axis.invert()) / 2.
                        });
                    prepaint_runtime.update(cx, |runtime, _| {
                        runtime.tracks[axis_index(axis)] = Some(geometry)
                    });
                    window.with_inert_content(|window| {
                        thumb.prepaint_at(geometry.thumb.origin, window, cx);
                    });
                    let hitbox = if hidden
                        || !input_enabled
                        || track.size.width <= px(0.)
                        || track.size.height <= px(0.)
                    {
                        None
                    } else {
                        Some(window.insert_hitbox(track, HitboxBehavior::Normal))
                    };
                    if capture.is_some() && hitbox.is_none() {
                        prepaint_runtime.update(cx, |runtime, cx| runtime.finish_drag(window, cx));
                    }
                    if let (Some(drag), Some(hitbox)) = (capture, hitbox.as_ref()) {
                        if window.captured_hitbox() == Some(drag.capture) {
                            window.capture_pointer(hitbox.id);
                            prepaint_runtime.update(cx, |runtime, _| {
                                if let Some(drag) = runtime.drag.as_mut() {
                                    drag.capture = hitbox.id;
                                }
                            });
                        }
                    }
                    (thumb, hitbox, geometry)
                },
                move |_, (mut thumb, hitbox, geometry), window, cx| {
                    window.with_inert_content(|window| thumb.paint(window, cx));
                    let Some(hitbox) = hitbox else {
                        return;
                    };
                    let input = runtime.clone();
                    let down_hitbox = hitbox.clone();
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                        if !phase.bubble() || !down_hitbox.is_hovered(window) {
                            return;
                        }
                        window.prevent_default();
                        cx.stop_propagation();
                        if event.button != MouseButton::Left || geometry.travel <= px(0.) {
                            return;
                        }
                        input.update(cx, |runtime, cx| {
                            if runtime
                                .drag
                                .is_some_and(|drag| window.captured_hitbox() == Some(drag.capture))
                            {
                                return;
                            }
                            runtime.release_capture(window);
                            let pointer = event.position.along(axis);
                            let in_thumb = geometry.thumb.contains(&event.position);
                            let grab = if in_thumb {
                                pointer - geometry.thumb.origin.along(axis)
                            } else {
                                geometry.thumb.size.along(axis) / 2.
                            };
                            runtime.drag = Some(Drag {
                                axis,
                                grab,
                                capture: down_hitbox.id,
                            });
                            runtime.scroll.begin_drag();
                            window.capture_pointer(down_hitbox.id);
                            if !in_thumb {
                                let ratio =
                                    f32::from(pointer - geometry.track.origin.along(axis) - grab)
                                        / f32::from(geometry.travel);
                                let offset = runtime
                                    .scroll
                                    .offset()
                                    .apply_along(axis, |_| -geometry.max * ratio.clamp(0., 1.));
                                runtime.user_offset(offset, window, cx);
                            }
                            window.refresh();
                            cx.notify();
                        });
                    });
                    window.on_mouse_event(move |event: &gpui::ScrollEvent, phase, window, cx| {
                        if !phase.bubble()
                            || !hitbox.should_handle_scroll(window)
                            || event.modifiers.control
                            || event.modifiers.platform
                        {
                            return;
                        }
                        let Some(native) = runtime.read(cx).scroll.native().cloned() else {
                            return;
                        };
                        let delta = native
                            .filter_scroll_delta(event, window.line_height())
                            .along(axis);
                        if delta == px(0.) {
                            return;
                        }
                        let consumed = runtime.update(cx, |runtime, cx| {
                            runtime.scroll_event(
                                event,
                                runtime.scroll.offset().apply_along(axis, |v| v + delta),
                                window,
                                cx,
                            )
                        });
                        if consumed {
                            cx.stop_propagation();
                        }
                    });
                },
            )
            .size_full(),
        );
    let track = match axis {
        Axis::Vertical => track.w(dimensions.width).h(main),
        Axis::Horizontal => track.w(main).h(dimensions.height),
    };
    let transition = bar
        .state_transition
        .as_ref()
        .map(|resolve| resolve(&state))
        .or(bar.transition);
    let track = match transition {
        Some(transition) => track.transition(transition),
        None => track,
    };
    let mut track = track.into_any_element();
    track.layout_as_root(
        size(
            AvailableSpace::Definite(dimensions.width.max(if axis == Axis::Horizontal {
                main
            } else {
                px(0.)
            })),
            AvailableSpace::Definite(dimensions.height.max(if axis == Axis::Vertical {
                main
            } else {
                px(0.)
            })),
        ),
        window,
        cx,
    );
    track.prepaint_at(origin, window, cx);
    track
}
fn scroll_runtime(
    id: ElementId,
    axes: ScrollAreaAxes,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Runtime> {
    scroll_runtime_with_owner(
        id,
        axes,
        || ScrollOwner::Native(ScrollHandle::new()),
        window,
        cx,
    )
}
fn scroll_runtime_with_owner(
    id: ElementId,
    axes: ScrollAreaAxes,
    owner: impl FnOnce() -> ScrollOwner,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Runtime> {
    window.use_keyed_state((id, "scroll-area-runtime"), cx, |window, cx| {
        cx.on_release_in(window, |runtime: &mut Runtime, window, _| {
            runtime.release_capture(window);
            runtime.scroll.release_gesture(window);
        })
        .detach();
        Runtime {
            scroll: owner(),
            focus: cx.focus_handle(),
            axes,
            direction: None,
            threshold: ScrollAreaEdges::default(),
            state: ScrollAreaState::default(),
            published: None,
            last_focus: None,
            last_offset: Point::default(),
            scroll_revision: 0,
            scroll_session: ScrollSession::Idle,
            tracks: [None, None],
            hovered_tracks: [false; 2],
            drag: None,
            timers: [None, None],
            change: None,
            arrow_timer: None,
            arrow_direction: None,
            arrow_items: Vec::new(),
            arrow_heights: [px(0.); 2],
            arrow_pointer: window.mouse_position(),
            _activation: cx.observe_window_activation(
                window,
                |runtime: &mut Runtime, window, cx| {
                    if !window.is_window_active() {
                        runtime.finish_drag(window, cx);
                        if runtime.hovered_tracks != [false; 2] {
                            runtime.hovered_tracks = [false; 2];
                            cx.notify();
                        }
                        runtime.arrow_timer = None;
                        runtime.arrow_direction = None;
                    }
                },
            ),
        }
    })
}

fn wire_viewport(element: Stateful<Div>, runtime: &Entity<Runtime>, cx: &App) -> Stateful<Div> {
    let wheel = runtime.clone();
    let handle = runtime
        .read(cx)
        .scroll
        .native()
        .expect("Div scroll viewport requires a native scroll owner")
        .clone();
    let mut element = element
        .track_scroll(&handle)
        .on_scroll(move |event, window, cx| {
            wheel.update(cx, |runtime, cx| {
                if event.modifiers.control || event.modifiers.platform {
                    runtime.scroll.set_offset(runtime.last_offset);
                    return;
                }
                if runtime.scroll_event(event, runtime.scroll.offset(), window, cx) {
                    cx.stop_propagation();
                }
            });
        });
    for (action, command) in [
        (gpui::accesskit::Action::ScrollUp, ScrollCommand::PageUp),
        (gpui::accesskit::Action::ScrollDown, ScrollCommand::PageDown),
        (gpui::accesskit::Action::ScrollLeft, ScrollCommand::Left),
        (gpui::accesskit::Action::ScrollRight, ScrollCommand::Right),
    ] {
        let runtime = runtime.clone();
        element = element.on_a11y_action(action, move |_, window, cx| {
            request_scroll_command(&runtime, command, gpui::Modifiers::default(), window, cx);
        });
    }
    element
}

fn wire_keyboard_viewport(mut element: Stateful<Div>, runtime: &Entity<Runtime>, focus: &FocusHandle, window: &Window, cx: &mut App) -> Stateful<Div> {
    ensure_scroll_keyboard_bindings(cx);
    let runtime = runtime.clone();
    let focus = focus.clone();
    if focus.is_focused(window) {
            element = element.key_context("KinuScrollViewport").on_action(
                move |action: &ScrollKeyAction, window, cx| {
                    if focus.is_focused(window)
                        && request_scroll_command(
                            &runtime,
                            action.command,
                            action.modifiers,
                            window,
                            cx,
                        )
                    {
                        window.prevent_default();
                        cx.stop_propagation();
                    } else {
                        cx.propagate();
                    }
                },
            );
        }
    element
}

/// A normal-layout viewport using the same input, range, and state controller
/// as ScrollArea. Its caller owns semantics and explicit descendant reveal.
/// Matches the clipping inset applied by GPUI's overflow mask.
fn scroll_clip_inset(refinement: &StyleRefinement) -> gpui::Edges<gpui::AbsoluteLength> {
    let mut style = gpui::Style::default();
    style.refine(refinement);
    if style
        .border_color
        .is_some_and(|color| !color.is_transparent())
    {
        style.border_widths
    } else {
        gpui::Edges::all(px(0.).into())
    }
}

#[derive(Clone, Copy)]
enum ScrollRevealTransition {
    Instant,
    Spring,
}
struct ScrollRevealSpring {
    state: gpui::SpringState,
    target: Pixels,
    last_offset: Pixels,
    tick: Instant,
}
#[derive(Default)]
struct ScrollRevealMotion {
    phase: Option<ScrollRevealSpring>,
}
impl ScrollRevealMotion {
    fn advance(
        &mut self,
        current: Pixels,
        request: Option<(Pixels, ScrollRevealTransition)>,
        maximum: Pixels,
        config: gpui::SpringConfig,
        now: Instant,
        reduced: bool,
    ) -> (Pixels, bool) {
        if let Some((target, ScrollRevealTransition::Instant)) = request {
            self.phase = None;
            return (target.clamp(-maximum, px(0.)), false);
        }
        if self
            .phase
            .as_ref()
            .is_some_and(|phase| phase.last_offset != current)
        {
            self.phase = None;
        }
        if let Some(phase) = self.phase.as_mut() {
            phase.state = config.step(
                phase.state,
                f32::from(phase.target),
                now.saturating_duration_since(phase.tick).as_secs_f32(),
            );
            phase.tick = now;
        }
        if let Some((target, ScrollRevealTransition::Spring)) = request {
            let target = target.clamp(-maximum, px(0.));
            match self.phase.as_mut() {
                Some(phase) => phase.target = target,
                None => {
                    self.phase = Some(ScrollRevealSpring {
                        state: gpui::SpringState {
                            position: f32::from(current),
                            velocity: 0.,
                        },
                        target,
                        last_offset: current,
                        tick: now,
                    })
                }
            }
        }
        let Some(phase) = self.phase.as_mut() else {
            return (current.clamp(-maximum, px(0.)), false);
        };
        phase.target = phase.target.clamp(-maximum, px(0.));
        if reduced || config.is_settled(phase.state, f32::from(phase.target), 0.001) {
            let target = phase.target;
            self.phase = None;
            return (target, false);
        }
        let offset = px(phase.state.position).clamp(-maximum, px(0.));
        phase.last_offset = offset;
        (offset, true)
    }
}
#[derive(Clone)]
struct ScrollRevealAnimation {
    config: gpui::SpringConfig,
    owner: Entity<RefCell<ScrollRevealMotion>>,
}
#[derive(Clone, Default)]
struct ListViewportPreparation {
    handle: gpui::ListLayoutHandle,
    target: Rc<RefCell<Option<gpui::ListLayoutTarget>>>,
    reveal_target: Rc<RefCell<Option<gpui::ListLayoutTarget>>>,
    metrics: Rc<Cell<Option<gpui::PreparedListLayout>>>,
    bound: Rc<Cell<bool>>,
}
#[derive(Clone)]
pub(crate) struct ScrollViewport {
    runtime: Entity<Runtime>,
    layout: Rc<Cell<Option<LayoutId>>>,
    reveal: Rc<
        RefCell<
            Option<(
                Rc<Cell<Option<LayoutId>>>,
                gpui::ScrollStrategy,
                ScrollRevealTransition,
            )>,
        >,
    >,
    reveal_animation: Option<ScrollRevealAnimation>,
    list_preparation: Option<ListViewportPreparation>,
    padding: gpui::Edges<Pixels>,
    clip_inset: Rc<Cell<gpui::Edges<gpui::AbsoluteLength>>>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct ScrollViewportMetrics {
    pub offset: Point<Pixels>,
    pub maximum: Point<Pixels>,
    pub revision: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScrollDirection {
    Up,
    Down,
}
impl ScrollDirection {
    fn index(self) -> usize {
        match self {
            Self::Up => 0,
            Self::Down => 1,
        }
    }
}
impl ScrollViewport {
    pub(crate) fn new(
        id: ElementId,
        handle: ScrollHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        Self::for_native(id, handle, ScrollAreaAxes::Vertical, window, cx)
    }
    pub(crate) fn for_native(
        id: ElementId, handle: ScrollHandle, axes: ScrollAreaAxes,
        window: &mut Window, cx: &mut App,
    ) -> Self {
        let runtime = scroll_runtime(id, axes, window, cx);
        runtime.update(cx, |runtime, _| {
            runtime.axes = axes;
            runtime.scroll = ScrollOwner::Native(handle)
        });
        Self {
            runtime,
            layout: Rc::new(Cell::new(None)),
            reveal: Rc::default(),
            reveal_animation: None,
            list_preparation: None,
            padding: gpui::Edges::all(px(0.)),
            clip_inset: Rc::new(Cell::new(gpui::Edges::all(px(0.).into()))),
        }
    }
    /// The id must keep the same caller-owned ListState for its mounted lifetime.
    pub(crate) fn for_list(
        id: ElementId,
        list: gpui::ListState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let runtime = scroll_runtime_with_owner(
            id,
            ScrollAreaAxes::Vertical,
            || ScrollOwner::List(list.clone()),
            window,
            cx,
        );
        runtime.update(cx, |runtime, _| runtime.scroll = ScrollOwner::List(list));
        Self {
            runtime,
            layout: Rc::new(Cell::new(None)),
            reveal: Rc::default(),
            reveal_animation: None,
            list_preparation: Some(ListViewportPreparation::default()),
            padding: gpui::Edges::all(px(0.)),
            clip_inset: Rc::new(Cell::new(gpui::Edges::all(px(0.).into()))),
        }
    }
    /// Registers the same List element whose state owns this viewport.
    pub(crate) fn bind_list(&self, list: gpui::List) -> gpui::List {
        let preparation = self.list_preparation.as_ref().expect("list binding requires a List scroll owner");
        preparation.bound.set(true);
        list.track_layout(&preparation.handle)
    }
    /// Selects the actual descendant used for preparation; this does not request scrolling.
    pub(crate) fn list_target(self, index: usize, layout: Rc<Cell<Option<LayoutId>>>) -> Self {
        let preparation = self.list_preparation.as_ref().expect("list target requires a List scroll owner");
        *preparation.target.borrow_mut() = Some(gpui::ListLayoutTarget { index, layout });
        self
    }
    /// Supplies a reveal target distinct from popup alignment's retained target.
    pub(crate) fn reveal_list_target(self, index: usize, layout: Rc<Cell<Option<LayoutId>>>) -> Self {
        let preparation = self.list_preparation.as_ref().expect("list reveal target requires a List scroll owner");
        *preparation.reveal_target.borrow_mut() = Some(gpui::ListLayoutTarget { index, layout });
        self
    }
    /// Returns the unscrolled actual descendant rectangle prepared in this frame.
    pub(crate) fn prepared_list_target(&self) -> Option<Bounds<Pixels>> {
        self.list_preparation.as_ref().and_then(|preparation| preparation.metrics.get()).and_then(|metrics| metrics.target)
    }
    fn prepare_list_layout(&self, preparation: &ListViewportPreparation, window: &mut Window, cx: &mut App) -> ScrollViewportMetrics {
        assert!(preparation.bound.get(), "List layout reveal requires bind_list on the native List element");
        let alignment_target = preparation.target.borrow();
        let reveal_target = preparation.reveal_target.borrow();
        let target = reveal_target.as_ref().or(alignment_target.as_ref());
        if let (Some(alignment), Some(reveal)) = (alignment_target.as_ref(), reveal_target.as_ref()) {
            if !Rc::ptr_eq(&alignment.layout, &reveal.layout) {
                preparation.handle.prepare(Some(alignment), window, cx);
            }
        }
        let measured = preparation.handle.prepare(target, window, cx);
        let before = measured.offset;
        let reveal = self.reveal.borrow_mut().take();
        let clip = self.clip_inset.get().map(|edge| edge.to_pixels(window.rem_size()));
        let padding = gpui::Edges { top: self.padding.top + clip.top, right: self.padding.right + clip.right, bottom: self.padding.bottom + clip.bottom, left: self.padding.left + clip.left };
        let request = reveal.as_ref().map(|(layout, strategy, transition)| {
            let target = target.expect("List reveal requires list_target in this frame");
            assert!(Rc::ptr_eq(layout, &target.layout), "List reveal must target its prepared descendant");
            (measured.reveal_offset(*strategy, padding).y, *transition)
        });
        let (offset, running) = if let Some(animation) = &self.reveal_animation {
            let now = cx.background_executor().now();
            let reduced = cx.reduce_motion();
            animation.owner.update(cx, |motion, _| motion.borrow_mut().advance(before.y, request, measured.maximum.y, animation.config, now, reduced))
        } else {
            (request.map_or(before.y, |(goal, _)| goal), false)
        };
        self.runtime.read(cx).scroll.set_offset(point(before.x, offset));
        let prepared = preparation.handle.prepare(target, window, cx);
        let aligned = if alignment_target.is_some() {
            preparation.handle.prepare(alignment_target.as_ref(), window, cx)
        } else { prepared };
        preparation.metrics.set(Some(aligned));
        if let Some(animation) = &self.reveal_animation {
            animation.owner.update(cx, |motion, _| {
                if let Some(phase) = motion.borrow_mut().phase.as_mut() { phase.last_offset = aligned.offset.y; }
            });
        }
        if running { window.request_animation_frame(); }
        self.runtime.update(cx, |runtime, cx| {
            let direction = runtime.direction.unwrap_or(ScrollAreaDirection::Ltr);
            runtime.measure(direction, window, cx);
            ScrollViewportMetrics { offset: aligned.offset, maximum: aligned.maximum, revision: runtime.scroll_revision }
        })
    }
    pub(crate) fn scroll_padding(mut self, padding: gpui::Edges<Pixels>) -> Self {
        self.padding = padding;
        self
    }
    /// Reveals the logical item first, then protects this viewport's additional scroll padding.
    /// The target bounds are window coordinates; existing child callbacks remain intact.
    pub(crate) fn reveal_list_item(
        &self,
        index: usize,
        target_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
        child: Stateful<Div>,
        cx: &App,
    ) -> AnyElement {
        let list = match &self.runtime.read(cx).scroll {
            ScrollOwner::List(list) => list.clone(),
            ScrollOwner::Native(_) => panic!("List item reveal requires a List scroll owner"),
        };
        list.scroll_to_reveal_item(index);
        let padding = self.padding;
        let applied = Cell::new(false);
        crate::popup::ObserveBounds::new(child, move |_, window, _| {
            if applied.get() {
                return;
            }
            let Some(target) = target_bounds
                .get()
                .and_then(|bounds| window.window_to_element(bounds))
            else {
                return;
            };
            applied.set(true);
            let viewport = list.viewport_bounds();
            let delta = -reveal_delta(
                target.top(),
                target.bottom(),
                viewport.top() + padding.top,
                viewport.bottom() - padding.bottom,
            );
            if delta != px(0.) {
                let before = list.scroll_px_offset_for_scrollbar();
                list.scroll_by(delta);
                if list.scroll_px_offset_for_scrollbar() != before {
                    window.refresh();
                }
            }
        })
        .into_any_element()
    }
    pub(crate) fn set_layout_offset(&self, offset: Point<Pixels>, cx: &App) {
        self.runtime.read(cx).scroll.set_offset(offset);
    }
    pub(crate) fn prepare_layout(
        &self,
        window: &mut Window,
        cx: &mut App,
    ) -> ScrollViewportMetrics {
        if let Some(preparation) = &self.list_preparation {
            return self.prepare_list_layout(preparation, window, cx);
        }
        let layout = self
            .layout_id()
            .get()
            .expect("scroll viewport must be laid out in this frame");
        let handle = self
            .runtime
            .read(cx)
            .scroll
            .native()
            .expect("Layout-based reveal requires a native scroll owner")
            .clone();
        let before = handle.offset();
        let reveal = self.reveal.borrow_mut().take();
        if let Some((target, strategy, _)) = &reveal {
            handle.scroll_to_layout(
                target
                    .get()
                    .expect("scroll reveal target must be laid out in this frame"),
                *strategy,
            );
        }
        let clip = self
            .clip_inset
            .get()
            .map(|edge| edge.to_pixels(window.rem_size()));
        let padding = gpui::Edges {
            top: self.padding.top + clip.top,
            right: self.padding.right + clip.right,
            bottom: self.padding.bottom + clip.bottom,
            left: self.padding.left + clip.left,
        };
        window.prepare_scroll(layout, &handle, padding);
        if let Some(animation) = &self.reveal_animation {
            let now = cx.background_executor().now();
            let request = reveal
                .as_ref()
                .map(|(_, _, transition)| (handle.offset().y, *transition));
            let maximum = handle.max_offset().y;
            let reduced = cx.reduce_motion();
            let (offset, running) = animation.owner.update(cx, |motion, _| {
                motion.borrow_mut().advance(
                    before.y,
                    request,
                    maximum,
                    animation.config,
                    now,
                    reduced,
                )
            });
            handle.set_offset(point(handle.offset().x, offset));
            window.prepare_scroll(layout, &handle, padding);
            animation.owner.update(cx, |motion, _| {
                if let Some(phase) = motion.borrow_mut().phase.as_mut() {
                    phase.last_offset = handle.offset().y;
                }
            });
            if running {
                window.request_animation_frame();
            }
        }
        self.runtime.update(cx, |runtime, cx| {
            if reveal.is_some() && handle.offset() != before {
                runtime.mark_scroll_request();
            }
            runtime.measure(ScrollAreaDirection::Ltr, window, cx);
            ScrollViewportMetrics {
                offset: handle.offset(),
                maximum: handle.max_offset(),
                revision: runtime.scroll_revision,
            }
        })
    }
    /// The opaque border inset matches the viewport's actual paint clip.
    pub(crate) fn visible_height(&self, window: &Window, cx: &App) -> Pixels {
        let inset = self.clip_inset.get();
        let bounds = self.runtime.read(cx).scroll.bounds();
        (bounds.size.height
            - inset.top.to_pixels(window.rem_size())
            - inset.bottom.to_pixels(window.rem_size()))
        .max(px(0.))
    }
    pub(crate) fn layout_id(&self) -> Rc<Cell<Option<LayoutId>>> {
        self.layout.clone()
    }
    pub(crate) fn reveal(
        self,
        target: Rc<Cell<Option<LayoutId>>>,
        strategy: gpui::ScrollStrategy,
    ) -> Self {
        *self.reveal.borrow_mut() = Some((target, strategy, ScrollRevealTransition::Instant));
        self
    }
    pub(crate) fn reveal_motion(
        mut self,
        config: gpui::SpringConfig,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let owner = window.use_keyed_state(
            ("scroll-reveal-motion", self.runtime.entity_id()),
            cx,
            |_, _| RefCell::new(ScrollRevealMotion::default()),
        );
        self.reveal_animation = Some(ScrollRevealAnimation { config, owner });
        self
    }
    pub(crate) fn reveal_animated(
        self,
        target: Rc<Cell<Option<LayoutId>>>,
        strategy: gpui::ScrollStrategy,
    ) -> Self {
        assert!(
            self.reveal_animation.is_some(),
            "animated reveal requires an explicit spring configuration"
        );
        *self.reveal.borrow_mut() = Some((target, strategy, ScrollRevealTransition::Spring));
        self
    }
    pub(crate) fn cancel_reveal(self, cx: &mut App) -> Self {
        if let Some(animation) = &self.reveal_animation {
            animation
                .owner
                .update(cx, |motion, _| motion.borrow_mut().phase = None);
        }
        self
    }
    pub(crate) fn element(self, mut element: Stateful<Div>, cx: &App) -> ScrollViewportElement {
        self.clip_inset.set(scroll_clip_inset(element.style()));
        let element = match self.runtime.read(cx).axes {
            ScrollAreaAxes::Both => element.overflow_scroll(),
            ScrollAreaAxes::Vertical => element.overflow_y_scroll().overflow_x_hidden(),
            ScrollAreaAxes::Horizontal => element.overflow_x_scroll().overflow_y_hidden(),
            ScrollAreaAxes::None => element.overflow_hidden(),
        };
        let child = wire_viewport(element, &self.runtime, cx).into_any_element();
        ScrollViewportElement {
            child,
            controller: self,
        }
    }
    /// Adds the existing scroll keyboard contract to an explicitly focusable content viewport.
    pub(crate) fn focusable_element(
        self, element: Stateful<Div>, focus: &FocusHandle, window: &Window, cx: &mut App,
    ) -> ScrollViewportElement {
        let element = self.keyboard_element(element.role(Role::ScrollView),focus,window,cx);
        self.element(element, cx)
    }
    /// Shares keyboard scrolling with a caller whose native List owns the viewport.
    pub(crate) fn keyboard_element(&self,element:Stateful<Div>,focus:&FocusHandle,window:&Window,cx:&mut App)->Stateful<Div>{
        self.runtime.update(cx,|runtime,_|runtime.focus=focus.clone());
        wire_keyboard_viewport(element.track_focus(&focus.clone().tab_stop(true)),&self.runtime,focus,window,cx)
    }
    /// Decorates an already wired native child without creating a second scroll owner.
    pub(crate) fn presentation(self, child: impl IntoElement) -> ScrollViewportPresentation {
        let prepare_list = self.list_preparation.as_ref().is_some_and(|preparation| preparation.bound.get()).then(|| self.clone());
        ScrollViewportPresentation {
            prepare_list,
            runtime: self.runtime,
            child: child.into_any_element(),
            bars: Vec::new(),
            mask: None,
        }
    }
    pub(crate) fn arrow(
        &self,
        element: Stateful<Div>,
        direction: ScrollDirection,
        keep_mounted: bool,
        items: Vec<Rc<Cell<Option<LayoutId>>>>,
        _cx: &App,
    ) -> ScrollArrowElement {
        let moved = self.runtime.clone();
        let left = self.runtime.clone();
        let interaction: Rc<RefCell<Option<ScrollInteraction>>> = Rc::default();
        let moved_interaction = interaction.clone();
        let element = element
            .occlude()
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_mouse_move(move |event, window, cx| {
                let handler = moved_interaction.borrow().clone();
                let accepted = moved.update(cx, |runtime, cx| {
                    runtime.start_arrow(direction, event.position, handler.clone(), window, cx)
                });
                if accepted && let Some(handler) = handler {
                    handler(window, cx);
                }
            })
            .on_hover(move |hovered, window, cx| {
                if !hovered {
                    left.update(cx, |runtime, _| {
                        runtime.arrow_pointer = window.mouse_position();
                        if runtime.arrow_direction == Some(direction) {
                            runtime.arrow_timer = None;
                            runtime.arrow_direction = None;
                        }
                    });
                }
            });
        ScrollArrowElement {
            child: element.into_any_element(),
            runtime: self.runtime.clone(),
            direction,
            keep_mounted,
            items,
            interaction,
        }
    }
}
pub(crate) struct ScrollViewportElement {
    child: AnyElement,
    controller: ScrollViewport,
}
impl IntoElement for ScrollViewportElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for ScrollViewportElement {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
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
    ) -> (LayoutId, ()) {
        let layout = self.child.request_layout(window, cx);
        self.controller.layout.set(Some(layout));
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
        self.controller.prepare_layout(window, cx);
        let boundary =
            gpui::FocusScroll::new(self.controller.runtime.entity_id(), None, |_, _, _| {});
        window.with_element_context(boundary, |window| self.child.prepaint(window, cx));
        self.controller.runtime.update(cx, |runtime, cx| {
            runtime.measure(ScrollAreaDirection::Ltr, window, cx)
        });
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
/// Presentation around an existing native viewport. Layout, input, reveal and the scroll handle remain owned by that viewport.
pub struct ScrollViewportPresentation {
    prepare_list: Option<ScrollViewport>,
    runtime: Entity<Runtime>,
    child: AnyElement,
    bars: Vec<ScrollAreaScrollbar>,
    mask: Option<ViewportMask>,
}
impl ScrollViewportPresentation {
    /// Adds one native pointer-only scrollbar on this axis.
    pub fn scrollbar(mut self, scrollbar: ScrollAreaScrollbar) -> Self {
        assert!(
            !self
                .bars
                .iter()
                .any(|bar| bar.orientation == scrollbar.orientation),
            "Scroll viewport presentation supports one scrollbar per axis"
        );
        self.bars.push(scrollbar);
        self
    }
    /// Paints an alpha mask over the viewport content, leaving scrollbars unmasked.
    pub fn mask(
        mut self,
        paint: impl Fn(Bounds<Pixels>, &ScrollAreaState, &mut Window) + 'static,
    ) -> Self {
        self.mask = Some(Rc::new(paint));
        self
    }
    /// Fades the existing viewport without masking its overlaid scrollbars.
    pub fn scroll_fade(self, fade: ScrollFade) -> Self {
        self.mask(move |bounds, state, window| fade.paint(bounds, state, window))
    }
}
impl IntoElement for ScrollViewportPresentation {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
#[doc(hidden)]
pub struct ScrollViewportPresentationFrame {
    decorations: ScrollDecorationFrame,
    hover: gpui::Hitbox,
}
impl Element for ScrollViewportPresentation {
    type RequestLayoutState = ();
    type PrepaintState = ScrollViewportPresentationFrame;
    fn id(&self) -> Option<ElementId> {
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
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> ScrollViewportPresentationFrame {
        let hover = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        if let Some(controller) = &self.prepare_list {
            controller.prepare_layout(window, cx);
        }
        self.child.prepaint(window, cx);
        self.runtime.update(cx, |runtime, cx| {
            let direction = runtime.direction.unwrap_or(ScrollAreaDirection::Ltr);
            runtime.measure(direction, window, cx);
        });
        let decorations = prepare_scroll_decorations(
            std::mem::take(&mut self.bars),
            None,
            &self.runtime,
            bounds,
            window,
            cx,
        );
        ScrollViewportPresentationFrame { decorations, hover }
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        frame: &mut ScrollViewportPresentationFrame,
        window: &mut Window,
        cx: &mut App,
    ) {
        register_scrollbar_drag(&self.runtime, window);
        let hover = frame.hover.clone();
        let runtime = self.runtime.clone();
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
            if !phase.capture() {
                return;
            }
            let hovered = hover.should_handle_scroll(window);
            runtime.update(cx, |runtime, cx| {
                if runtime.state.hovering != hovered {
                    runtime.state.hovering = hovered;
                    if !hovered {
                        runtime.hovered_tracks = [false; 2];
                    }
                    cx.notify();
                }
            });
        });
        paint_scroll_viewport(
            &mut self.child,
            self.mask.as_ref(),
            bounds,
            &self.runtime,
            window,
            cx,
        );
        paint_scroll_decorations(&mut frame.decorations, window, cx);
    }
}

type ScrollInteraction = Rc<dyn Fn(&mut Window, &mut App)>;
pub(crate) struct ScrollArrowElement {
    child: AnyElement,
    runtime: Entity<Runtime>,
    direction: ScrollDirection,
    keep_mounted: bool,
    items: Vec<Rc<Cell<Option<LayoutId>>>>,
    interaction: Rc<RefCell<Option<ScrollInteraction>>>,
}
impl ScrollArrowElement {
    pub(crate) fn on_interaction(self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        *self.interaction.borrow_mut() = Some(Rc::new(handler));
        self
    }
}
impl IntoElement for ScrollArrowElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for ScrollArrowElement {
    type RequestLayoutState = ();
    type PrepaintState = bool;
    fn id(&self) -> Option<ElementId> {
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
    ) -> (LayoutId, ()) {
        (
            window.with_a11y_hidden_content(|window| self.child.request_layout(window, cx)),
            (),
        )
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        if bounds.size.width <= px(0.) || bounds.size.height <= px(0.) {
            self.runtime.update(cx, |runtime, _| {
                runtime.arrow_heights[self.direction.index()] = px(0.);
                if runtime.arrow_direction == Some(self.direction) {
                    runtime.arrow_timer = None;
                    runtime.arrow_direction = None;
                }
            });
            return false;
        }
        let rows = if matches!(self.runtime.read(cx).scroll, ScrollOwner::List(_)) {
            Vec::new()
        } else {
            self.items.iter().map(|item| window.layout_bounds(item.get().expect("scroll arrow item must be laid out in this frame"))).collect()
        };
        let visible = self.runtime.update(cx, |runtime, _| {
            runtime.arrow_items = rows;
            runtime.arrow_heights[self.direction.index()] = bounds.size.height;
            let visible = runtime.arrow_visible(self.direction);
            if !visible && runtime.arrow_direction == Some(self.direction) {
                runtime.arrow_timer = None;
                runtime.arrow_direction = None;
            }
            visible
        });
        // Layout is retained until current-frame overflow is known. Hidden
        // arrows never paint, receive input, or enter the accessibility tree.
        if visible {
            window.with_a11y_hidden_content(|window| self.child.prepaint(window, cx));
        } else if !self.keep_mounted {
            self.child = gpui::div().into_any_element();
        }
        visible
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        visible: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if *visible {
            window.with_a11y_hidden_content(|window| self.child.paint(window, cx));
        }
    }
}
fn scroll_arrow_visible(direction: ScrollDirection, offset: Pixels, maximum: Pixels) -> bool {
    // Pixel ordering distinguishes signed zero; scroll distances do not.
    let position = -f32::from(offset);
    match direction {
        ScrollDirection::Up => position > 0.,
        ScrollDirection::Down => position < f32::from(maximum),
    }
}
fn arrow_target_offset(
    direction: ScrollDirection,
    rows: impl Iterator<Item = Bounds<Pixels>>,
    top: Pixels,
    bottom: Pixels,
    old: Pixels,
) -> Option<Pixels> {
    let mut previous = None;
    for row in rows {
        match direction {
            ScrollDirection::Up => {
                if row.top() >= top { break; }
                previous = Some(old + top - row.top());
            }
            ScrollDirection::Down => {
                if row.bottom() > bottom { return Some(old + bottom - row.bottom()); }
            }
        }
    }
    previous
}
impl Runtime {
    fn arrow_visible(&self, direction: ScrollDirection) -> bool {
        scroll_arrow_visible(direction, self.scroll.offset().y, self.physical_max().y)
    }
    fn arrow_step(
        &mut self,
        direction: ScrollDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.arrow_visible(direction) {
            return false;
        }
        let viewport = self.scroll.bounds();
        let old = self.scroll.offset();
        let top = viewport.top()
            + if self.arrow_visible(ScrollDirection::Up) {
                self.arrow_heights[0]
            } else {
                px(0.)
            };
        let bottom = viewport.bottom()
            - if self.arrow_visible(ScrollDirection::Down) {
                self.arrow_heights[1]
            } else {
                px(0.)
            };
        let target = match &self.scroll {
            ScrollOwner::Native(_) => arrow_target_offset(
                direction, self.arrow_items.iter().map(|row| Bounds::new(row.origin + old, row.size)), top, bottom, old.y,
            ),
            ScrollOwner::List(list) => {
                let current = list.logical_scroll_top().item_ix;
                let previous = current.checked_sub(1).filter(|&index| list.bounds_for_item(index).is_some());
                let start = previous.unwrap_or(current);
                arrow_target_offset(direction,
                    (start..list.item_count()).map_while(|index| list.bounds_for_item(index)),
                    top, bottom, old.y,
                )
            }
        };
        target.is_some_and(|y| self.user_offset(point(old.x, y), window, cx))
    }
    fn start_arrow(
        &mut self,
        direction: ScrollDirection,
        position: Point<Pixels>,
        interaction: Option<ScrollInteraction>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let moved = self.arrow_pointer != position;
        self.arrow_pointer = position;
        if !moved || self.arrow_direction == Some(direction) || !self.arrow_visible(direction) {
            return false;
        }
        self.arrow_direction = Some(direction);
        self.arrow_timer = Some(cx.spawn_in(window, async move |runtime, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
                let Ok(changed) = cx.update(|window, cx| {
                    let Some(runtime) = runtime.upgrade() else {
                        return false;
                    };
                    if runtime.read(cx).arrow_direction != Some(direction) {
                        return false;
                    }
                    if let Some(handler) = &interaction {
                        handler(window, cx);
                    }
                    runtime.update(cx, |runtime, cx| {
                        if runtime.arrow_direction != Some(direction) {
                            return false;
                        }
                        let changed = runtime.arrow_step(direction, window, cx);
                        if !changed {
                            runtime.arrow_direction = None;
                        }
                        changed
                    })
                }) else {
                    return;
                };
                if !changed {
                    return;
                }
            }
        }));
        true
    }
}

struct ScrollDecorationFrame {
    tracks: Vec<AnyElement>,
    corner: Option<AnyElement>,
}
fn prepare_scroll_decorations(
    mut bars: Vec<ScrollAreaScrollbar>,
    mut corner: Option<ScrollAreaCorner>,
    runtime: &Entity<Runtime>,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> ScrollDecorationFrame {
    let state = runtime.read(cx).state;
    let dimensions = bars
        .iter_mut()
        .map(|bar| {
            let axis = bar.orientation;
            let enabled = state.max_position.along(axis) > px(0.);
            if enabled || bar.keep_mounted {
                track_size(
                    bar,
                    &ScrollAreaScrollbarState {
                        area: state,
                        orientation: axis,
                        hovered: runtime.read(cx).hovered_tracks[axis_index(axis)],
                    },
                    bounds,
                    window,
                    cx,
                )
            } else {
                Size::default()
            }
        })
        .collect::<Vec<_>>();
    let mut corner_size = Size::default();
    if state.has_overflow_x && state.has_overflow_y {
        for (bar, dimensions) in bars.iter().zip(&dimensions) {
            match bar.orientation {
                Axis::Vertical => corner_size.width = dimensions.width,
                Axis::Horizontal => corner_size.height = dimensions.height,
            }
        }
    }
    let present = bars
        .iter()
        .filter(|bar| state.max_position.along(bar.orientation) > px(0.))
        .map(|bar| bar.orientation)
        .collect::<Vec<_>>();
    runtime.update(cx, |runtime, cx| {
        runtime.tracks = [None, None];
        for axis in [Axis::Horizontal, Axis::Vertical] {
            if !present.contains(&axis) && runtime.hovered_tracks[axis_index(axis)] {
                runtime.hovered_tracks[axis_index(axis)] = false;
                cx.notify();
            }
        }
        if runtime
            .drag
            .is_some_and(|drag| !present.contains(&drag.axis))
        {
            runtime.finish_drag(window, cx);
        }
    });
    let mut tracks = Vec::new();
    for (bar, dimensions) in bars.into_iter().zip(dimensions) {
        if state.max_position.along(bar.orientation) == px(0.) && !bar.keep_mounted {
            continue;
        }
        let state = ScrollAreaScrollbarState {
            area: state,
            orientation: bar.orientation,
            hovered: runtime.read(cx).hovered_tracks[axis_index(bar.orientation)],
        };
        tracks.push(prepare_track(
            bar,
            runtime.clone(),
            state,
            bounds,
            dimensions,
            corner_size,
            window,
            cx,
        ));
    }
    let mut corner_element = None;
    if corner_size.width > px(0.) && corner_size.height > px(0.) {
        if let Some(corner) = corner.take() {
            let mut element = corner
                .element
                .w(corner_size.width)
                .h(corner_size.height)
                .into_any_element();
            window.with_inert_content(|window| {
                element.layout_as_root(
                    size(
                        AvailableSpace::Definite(corner_size.width),
                        AvailableSpace::Definite(corner_size.height),
                    ),
                    window,
                    cx,
                )
            });
            window.with_inert_content(|window| {
                element.prepaint_at(
                    point(
                        if runtime.read(cx).direction == Some(ScrollAreaDirection::Rtl) {
                            bounds.left()
                        } else {
                            bounds.right() - corner_size.width
                        },
                        bounds.bottom() - corner_size.height,
                    ),
                    window,
                    cx,
                );
            });
            corner_element = Some(element);
        }
    }
    runtime.update(cx, |runtime, cx| runtime.publish(window, cx));
    ScrollDecorationFrame {
        tracks,
        corner: corner_element,
    }
}

fn register_scrollbar_drag(runtime: &Entity<Runtime>, window: &mut Window) {
    let moving = runtime.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if !phase.capture() {
            return;
        }
        moving.update(cx, |runtime, cx| {
            let Some(drag) = runtime.drag else {
                return;
            };
            if event.pressed_button != Some(MouseButton::Left)
                || window.captured_hitbox() != Some(drag.capture)
            {
                runtime.finish_drag(window, cx);
                return;
            }
            let Some(geometry) = runtime.tracks[axis_index(drag.axis)] else {
                runtime.finish_drag(window, cx);
                return;
            };
            if geometry.travel <= px(0.) {
                return;
            }
            let ratio = f32::from(
                event.position.along(drag.axis)
                    - geometry.track.origin.along(drag.axis)
                    - drag.grab,
            ) / f32::from(geometry.travel);
            runtime.user_offset(
                runtime
                    .scroll
                    .offset()
                    .apply_along(drag.axis, |_| -geometry.max * ratio.clamp(0., 1.)),
                window,
                cx,
            );
            cx.stop_propagation();
        });
    });
    let release = runtime.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase.capture() && event.button == MouseButton::Left && release.read(cx).drag.is_some() {
            release.update(cx, |runtime, cx| runtime.finish_drag(window, cx));
            cx.stop_propagation();
        }
    });
}

fn paint_scroll_viewport(
    child: &mut AnyElement,
    mask: Option<&ViewportMask>,
    bounds: Bounds<Pixels>,
    runtime: &Entity<Runtime>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(mask) = mask {
        let state = runtime.read(cx).state;
        window
            .paint_alpha_mask(
                |window| child.paint(window, cx),
                |window| mask(bounds, &state, window),
            )
            .expect("Scroll viewport mask requires alpha-mask rendering");
    } else {
        child.paint(window, cx);
    }
}
fn paint_scroll_decorations(
    decorations: &mut ScrollDecorationFrame,
    window: &mut Window,
    cx: &mut App,
) {
    for track in &mut decorations.tracks {
        track.paint(window, cx);
    }
    if let Some(corner) = decorations.corner.as_mut() {
        window.with_inert_content(|window| corner.paint(window, cx));
    }
}

impl RenderOnce for ScrollArea {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let runtime = scroll_runtime(self.id.clone(), self.viewport.axes, window, cx);
        runtime.update(cx, |runtime, _| {
            if let Some(handle) = self.handle {
                runtime.scroll = ScrollOwner::Native(handle);
            }
            if let Some(focus) = self.viewport.focus {
                runtime.focus = focus;
            }
            runtime.axes = self.viewport.axes;
            runtime.threshold = self.threshold;
            runtime.change = self.change;
        });
        let state = runtime.read(cx).state;
        if let Some(style) = self.state_style {
            self.element.style().refine(&style(&state));
        }
        if let Some(style) = self.viewport.state_style {
            self.viewport.element.style().refine(&style(&state));
        }
        let viewport_mask = self.viewport.mask;
        let (focus, elastic_axes) = {
            let runtime = runtime.read(cx);
            let max = runtime.physical_max();
            let elastic_axes = if runtime.drag.is_some() {
                ScrollAreaAxes::None
            } else {
                match (max.x > px(0.), max.y > px(0.)) {
                    (true, true) => ScrollAreaAxes::Both,
                    (true, false) => ScrollAreaAxes::Horizontal,
                    (false, true) => ScrollAreaAxes::Vertical,
                    (false, false) => ScrollAreaAxes::None,
                }
            };
            (
                runtime
                    .focus
                    .clone()
                    .tab_stop(max.x > px(0.) || max.y > px(0.)),
                elastic_axes,
            )
        };
        let key = runtime.clone();
        let key_focus = focus.clone();
        let viewport = self
            .viewport
            .element
            .size_full()
            .min_w_0()
            .min_h_0()
            .id((self.id.clone(), "viewport"));
        let viewport = match self.viewport.transition {
            Some(transition) => viewport.transition(transition),
            None => viewport,
        };
        let viewport = match self.viewport.axes {
            ScrollAreaAxes::Both => viewport.overflow_scroll(),
            ScrollAreaAxes::Vertical => viewport.overflow_y_scroll().overflow_x_hidden(),
            ScrollAreaAxes::Horizontal => viewport.overflow_x_scroll().overflow_y_hidden(),
            ScrollAreaAxes::None => viewport.overflow_hidden(),
        };
        let mut viewport = wire_viewport(
            viewport.role(Role::ScrollView).track_focus(&focus),
            &runtime,
            cx,
        );
        viewport = wire_keyboard_viewport(viewport, &key, &key_focus, window, cx);
        if let Some(label) = self.viewport.label {
            viewport = viewport.aria_label(label);
        }
        let clip_inset = scroll_clip_inset(viewport.style());
        let mut viewport = viewport.scroll_elasticity(elastic_axes).into_any_element();
        let hover = runtime.clone();
        let prepaint_runtime = runtime.clone();
        let bars = self.bars;
        let corner = self.corner;
        self.element
            .relative()
            .on_hover(move |hovered, _window, cx| {
                hover.update(cx, |runtime, cx| {
                    runtime.state.hovering = *hovered;
                    if !hovered {
                        runtime.hovered_tracks = [false; 2];
                    }
                    cx.notify();
                });
            })
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let focused = window.focused(cx);
                        let target = prepaint_runtime.update(cx, |runtime, _| {
                            let target = if runtime.last_focus != focused {
                                focused.clone()
                            } else {
                                None
                            };
                            runtime.last_focus = focused;
                            target
                        });
                        let clip = clip_inset.map(|edge| edge.to_pixels(window.rem_size()));
                        let parent_scroll = window.element_context::<gpui::FocusScroll>().cloned();
                        let weak = prepaint_runtime.downgrade();
                        let focus_scroll = gpui::FocusScroll::new(
                            prepaint_runtime.entity_id(),
                            target,
                            move |requested, window, cx| {
                                let Some(runtime) = weak.upgrade() else {
                                    return;
                                };
                                let scroll = runtime.read(cx).scroll.clone();
                                let viewport = scroll.bounds();
                                let visible = Bounds::from_corners(
                                    point(viewport.left() + clip.left, viewport.top() + clip.top),
                                    point(
                                        viewport.right() - clip.right,
                                        viewport.bottom() - clip.bottom,
                                    ),
                                );
                                let old = scroll.offset();
                                let delta = point(
                                    reveal_delta(
                                        requested.left(),
                                        requested.right(),
                                        visible.left(),
                                        visible.right(),
                                    ),
                                    reveal_delta(
                                        requested.top(),
                                        requested.bottom(),
                                        visible.top(),
                                        visible.bottom(),
                                    ),
                                );
                                let next = bounded(old + delta, runtime.read(cx).physical_max());
                                if next != old {
                                    let runtime = runtime.downgrade();
                                    window.defer(cx, move |window, cx| {
                                        if let Some(runtime) = runtime.upgrade() {
                                            runtime.update(cx, |runtime, cx| {
                                                runtime.scroll.set_offset(next);
                                                runtime.last_offset = next;
                                                window.refresh();
                                                cx.notify();
                                            });
                                        }
                                    });
                                }
                                if let Some(parent) = &parent_scroll {
                                    parent.reveal(
                                        Bounds::new(
                                            requested.origin + (next - old),
                                            requested.size,
                                        ),
                                        window,
                                        cx,
                                    );
                                }
                            },
                        );
                        let context = prepaint_runtime.read(cx).state;
                        window.with_element_context(context, |window| {
                            window.with_element_context(focus_scroll, |window| {
                                viewport.layout_as_root(
                                    size(
                                        AvailableSpace::Definite(bounds.size.width),
                                        AvailableSpace::Definite(bounds.size.height),
                                    ),
                                    window,
                                    cx,
                                );
                                viewport.prepaint_at(bounds.origin, window, cx);
                            })
                        });
                        prepaint_runtime.update(cx, |runtime, cx| {
                            runtime.measure(self.direction, window, cx)
                        });
                        let decorations = prepare_scroll_decorations(
                            bars,
                            corner,
                            &prepaint_runtime,
                            bounds,
                            window,
                            cx,
                        );
                        (viewport, decorations)
                    },
                    move |bounds, (mut viewport, mut decorations), window, cx| {
                        register_scrollbar_drag(&runtime, window);
                        paint_scroll_viewport(
                            &mut viewport,
                            viewport_mask.as_ref(),
                            bounds,
                            &runtime,
                            window,
                            cx,
                        );
                        paint_scroll_decorations(&mut decorations, window, cx);
                    },
                )
                .size_full(),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Button, Input,
        test_support::{draw, key},
    };
    use gpui::{
        AppContext, Context, Modifiers, Render, ScrollDelta, ScrollEvent, ScrollSource,
        TestAppContext, TouchPhase, VisualTestContext,
    };
    struct ZeroSizeArrowFixture {
        controller: Option<ScrollViewport>,
        prepainted: Rc<Cell<usize>>,
    }
    impl Render for ZeroSizeArrowFixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let controller = ScrollViewport::new(
                "zero-size-arrow".into(),
                ScrollHandle::new(),
                window,
                cx,
            );
            self.controller = Some(controller.clone());
            let mut root = gpui::div().flex().flex_col().w(px(100.)).h(px(100.));
            for (direction, width, height) in [
                (ScrollDirection::Up, px(100.), px(0.)),
                (ScrollDirection::Down, px(0.), px(20.)),
            ] {
                let prepainted = self.prepainted.clone();
                let child = gpui::div()
                    .id(match direction { ScrollDirection::Up => "zero-height", ScrollDirection::Down => "zero-width" })
                    .w(width).h(height).flex_none()
                    .on_prepainted(move |_, _, _| prepainted.set(prepainted.get() + 1));
                root = root.child(controller.arrow(
                    child, direction, true, vec![Rc::new(Cell::new(None))], cx,
                ));
            }
            root
        }
    }
    #[gpui::test]
    fn zero_size_arrows_do_not_require_row_layout_or_prepaint_interactive_children(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| ZeroSizeArrowFixture {
            controller: None,
            prepainted: Rc::default(),
        });
        draw(cx);
        view.read_with(cx, |view, cx| {
            assert_eq!(view.prepainted.get(), 0);
            let runtime = view.controller.as_ref().unwrap().runtime.read(cx);
            assert_eq!(runtime.arrow_heights, [px(0.), px(0.)]);
            assert!(runtime.arrow_direction.is_none());
            assert!(runtime.arrow_items.is_empty());
        });
    }

    struct ListArrowFixture {
        list: gpui::ListState,
        controller: Option<ScrollViewport>,
    }
    impl Render for ListArrowFixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let controller = ScrollViewport::for_list("list-arrows".into(), self.list.clone(), window, cx);
            let list = controller.bind_list(gpui::list(self.list.clone(), |index, _, _| {
                div().id(index).h(px(20.)).w_full().into_any_element()
            }).w(px(200.)).h(px(100.)).py(px(4.)));
            self.controller = Some(controller.clone());
            let up = controller.arrow(div().id("list-up").w_full().h(px(10.)), ScrollDirection::Up, true, vec![Rc::new(Cell::new(None))], cx);
            let down = controller.arrow(div().id("list-down").w_full().h(px(10.)), ScrollDirection::Down, true, Vec::new(), cx);
            div().flex().flex_col().w(px(200.)).h(px(120.)).child(up).child(controller.presentation(list)).child(down)
        }
    }
    #[gpui::test]
    fn list_arrows_use_measured_rows_without_eager_layout_ids_and_reveal_the_first_clipped_row(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| ListArrowFixture {
            list: gpui::ListState::new(1000, gpui::ListAlignment::Top, px(100.)).with_uniform_item_height(px(20.)),
            controller: None,
        });
        draw(cx);
        let (list, runtime) = view.read_with(cx, |view, _| (view.list.clone(), view.controller.as_ref().unwrap().runtime.clone()));
        cx.update(|window, cx| {
            assert!(runtime.update(cx, |runtime, cx| runtime.arrow_step(ScrollDirection::Down, window, cx)));
        });
        draw(cx);
        assert_eq!(list.scroll_px_offset_for_scrollbar().y, px(-14.));
        assert_eq!(list.bounds_for_item(4).unwrap().bottom(), list.viewport_bounds().bottom() - px(10.));
        cx.update(|window, cx| {
            assert!(runtime.update(cx, |runtime, cx| runtime.arrow_step(ScrollDirection::Up, window, cx)));
        });
        draw(cx);
        assert_eq!(list.scroll_px_offset_for_scrollbar().y, px(0.));
        assert!(runtime.read_with(cx, |runtime, _| runtime.arrow_items.is_empty()));
    }

    #[test]
    fn scroll_fade_preserves_real_edges_and_short_content() {
        let fade = ScrollFade::new(Axis::Vertical, px(48.));
        let mut state = ScrollAreaState::default();
        assert_eq!(
            fade.bands(px(192.), &state),
            [
                (px(0.), px(48.), 1., 1.),
                (px(48.), px(96.), 1., 1.),
                (px(144.), px(48.), 1., 1.),
            ]
        );
        state.max_position.y = px(200.);
        assert_eq!(fade.bands(px(192.), &state)[0].2, 1.);
        assert_eq!(fade.bands(px(192.), &state)[2].3, 0.);
        state.position.y = px(24.);
        assert_eq!(fade.bands(px(192.), &state)[0].2, 0.5);
        state.position.y = px(100.);
        assert_eq!(fade.bands(px(192.), &state)[0].2, 0.);
        assert_eq!(fade.bands(px(192.), &state)[2].3, 0.);
        state.position.y = px(176.);
        assert_eq!(fade.bands(px(192.), &state)[2].3, 0.5);
        state.position.y = px(200.);
        assert_eq!(fade.bands(px(192.), &state)[2].3, 1.);
    }

    #[test]
    fn scroll_fade_uses_only_its_axis_and_keeps_short_viewport_bands_disjoint() {
        let state = ScrollAreaState {
            position: point(px(24.), px(0.)),
            max_position: point(px(200.), px(0.)),
            ..Default::default()
        };
        let bands = ScrollFade::new(Axis::Horizontal, px(48.)).bands(px(40.), &state);
        assert_eq!(
            bands,
            [
                (px(0.), px(20.), 0.5, 1.),
                (px(20.), px(0.), 1., 1.),
                (px(20.), px(20.), 1., 0.),
            ]
        );
        let vertical = ScrollFade::new(Axis::Vertical, px(48.)).bands(px(40.), &state);
        assert_eq!(vertical[0].2, 1.);
        assert_eq!(vertical[2].3, 1.);
        let empty = ScrollFade::new(Axis::Vertical, px(48.)).bands(px(0.), &state);
        assert!(empty.iter().all(|(_, length, _, _)| *length == px(0.)));
    }

    #[test]
    fn scroll_fade_overflow_extent_tracks_both_edges_without_changing_edge_alpha() {
        let fade = ScrollFade::overflow_extent(Axis::Vertical, px(40.));
        let mut state = ScrollAreaState::default();
        assert_eq!(
            fade.bands(px(192.), &state),
            [
                (px(0.), px(0.), 0., 1.),
                (px(0.), px(192.), 1., 1.),
                (px(192.), px(0.), 1., 0.),
            ]
        );
        state.max_position.y = px(200.);
        for (position, expected_start, expected_end) in [
            (0., 0., 40.),
            (20., 20., 40.),
            (100., 40., 40.),
            (170., 40., 30.),
            (200., 40., 0.),
        ] {
            state.position.y = px(position);
            let bands = fade.bands(px(192.), &state);
            assert_eq!(bands[0], (px(0.), px(expected_start), 0., 1.));
            assert_eq!(
                bands[2],
                (px(192. - expected_end), px(expected_end), 1., 0.)
            );
        }
        state.position.y = px(100.);
        assert_eq!(
            fade.bands(px(20.), &state),
            [
                (px(0.), px(10.), 0., 1.),
                (px(10.), px(0.), 1., 1.),
                (px(10.), px(10.), 1., 0.),
            ]
        );
        let horizontal = ScrollFade::overflow_extent(Axis::Horizontal, px(40.));
        state.position.x = px(15.);
        state.max_position.x = px(100.);
        assert_eq!(horizontal.bands(px(192.), &state)[0].1, px(15.));
        assert_eq!(horizontal.bands(px(192.), &state)[2].1, px(40.));
    }

    #[test]
    fn popup_fade_uses_the_callers_thirty_two_pixel_band() {
        let fade = ScrollFade::new(Axis::Vertical, px(32.));
        let state = ScrollAreaState {
            position: point(px(0.), px(16.)),
            max_position: point(px(0.), px(48.)),
            ..Default::default()
        };
        assert_eq!(
            fade.bands(px(100.), &state),
            [
                (px(0.), px(32.), 0.5, 1.),
                (px(32.), px(36.), 1., 1.),
                (px(68.), px(32.), 1., 0.),
            ]
        );
    }

    #[test]
    fn scroll_fade_rejects_invalid_band_lengths() {
        for length in [0., -1., f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(
                std::panic::catch_unwind(|| ScrollFade::new(Axis::Vertical, px(length))).is_err()
            );
        }
    }
    #[test]
    fn scroll_arrows_are_hidden_for_all_signed_zero_ranges() {
        for offset in [px(0.), px(-0.)] {
            for maximum in [px(0.), px(-0.)] {
                for direction in [ScrollDirection::Up, ScrollDirection::Down] {
                    assert!(
                        !scroll_arrow_visible(direction, offset, maximum),
                        "zero range must hide {direction:?}: offset={offset:?}, maximum={maximum:?}"
                    );
                }
            }
        }
        assert!(scroll_arrow_visible(ScrollDirection::Down, px(0.), px(0.5)));
        assert!(scroll_arrow_visible(ScrollDirection::Up, px(-0.5), px(1.)));
        assert!(!scroll_arrow_visible(
            ScrollDirection::Down,
            px(-1.),
            px(1.)
        ));
    }

    #[gpui::test]
    fn scroll_arrows_are_hidden_on_the_first_paint_of_a_naturally_fitted_viewport(
        cx: &mut TestAppContext,
    ) {
        struct FittedViewport {
            handle: ScrollHandle,
        }
        impl Render for FittedViewport {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let controller = ScrollViewport::new(
                    "fitted-controller".into(),
                    self.handle.clone(),
                    window,
                    cx,
                );
                let mut list = div()
                    .id("fitted-list")
                    .debug_selector(|| "fitted-list".into())
                    .flex()
                    .flex_col()
                    .py(px(4.));
                for index in 0..3 {
                    list = list.child(
                        div()
                            .debug_selector(move || format!("fitted-row-{index}"))
                            .h(px(50.))
                            .flex_none()
                            .child(format!("Row {index}")),
                    );
                }
                let viewport = controller.clone().element(list, cx);
                let mut surface = div()
                    .relative()
                    .flex()
                    .flex_col()
                    .w(px(200.))
                    .h(px(160.))
                    .border_1()
                    .child(viewport);
                for direction in [ScrollDirection::Up, ScrollDirection::Down] {
                    let selector = match direction {
                        ScrollDirection::Up => "fitted-up",
                        ScrollDirection::Down => "fitted-down",
                    };
                    let mut arrow = div()
                        .id(selector)
                        .debug_selector(move || selector.into())
                        .absolute()
                        .left(px(0.))
                        .w_full()
                        .h(px(16.))
                        .child(selector);
                    arrow = match direction {
                        ScrollDirection::Up => arrow.top(px(0.)),
                        ScrollDirection::Down => arrow.bottom(px(0.)),
                    };
                    surface =
                        surface.child(controller.arrow(arrow, direction, false, Vec::new(), cx));
                }
                surface
            }
        }
        let (view, cx) = cx.add_window_view(|_, _| FittedViewport {
            handle: ScrollHandle::new(),
        });
        draw(cx);
        let (offset, maximum) = view.read_with(cx, |view, _| {
            (view.handle.offset(), view.handle.max_offset())
        });
        assert_eq!(
            maximum.y,
            px(0.),
            "natural children plus padding fit: {maximum:?}"
        );
        let viewport = cx.debug_bounds("fitted-list").unwrap();
        assert_eq!(viewport.size.height, px(158.));
        assert_eq!(
            cx.debug_bounds("fitted-row-2").unwrap().bottom(),
            viewport.bottom() - px(4.)
        );
        assert!(
            cx.debug_bounds("fitted-up").is_none(),
            "initial up arrow with offset={offset:?}, maximum={maximum:?}"
        );
        assert!(
            cx.debug_bounds("fitted-down").is_none(),
            "initial down arrow with offset={offset:?}, maximum={maximum:?}"
        );
    }

    struct Harness {
        handle: ScrollHandle,
        focus: FocusHandle,
        before: FocusHandle,
        inside: FocusHandle,
        rows: usize,
        wide: bool,
        rtl: bool,
        show: bool,
        bars: bool,
        root_size: Size<Pixels>,
        state: Option<ScrollAreaState>,
        clicks: usize,
        text: SharedString,
        threshold: ScrollAreaEdges,
        bar_states: Rc<Cell<[Option<ScrollAreaScrollbarState>; 2]>>,
        bar_interactive: bool,
        animate_thumb: bool,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut content = ScrollAreaContent::new().flex().flex_col();
            if self.wide {
                content = content.w(px(600.));
            } else {
                content = content.w_full();
            }
            for index in 0..self.rows {
                content = content.child(
                    div()
                        .id(index)
                        .debug_selector(move || format!("row-{index}"))
                        .h(px(32.))
                        .flex_none()
                        .child(format!("Row {index}")),
                );
            }
            content = content.child(
                Input::new("editable", self.text.clone())
                    .track_focus(&self.inside)
                    .h(px(24.))
                    .w(px(120.))
                    .on_change(cx.listener(|v, text: &SharedString, _, cx| {
                        v.text = text.clone();
                        cx.notify();
                    })),
            );
            let mut viewport = ScrollAreaViewport::new()
                .accessibility_label("Release notes")
                .track_focus(&self.focus)
                .child(content);
            viewport.element = viewport.element.debug_selector(|| "viewport".into());
            let mut root = ScrollArea::new("area", viewport)
                .track_scroll(&self.handle)
                .overflow_edge_threshold(self.threshold)
                .w(self.root_size.width)
                .h(self.root_size.height)
                .direction(if self.rtl {
                    ScrollAreaDirection::Rtl
                } else {
                    ScrollAreaDirection::Ltr
                })
                .on_state_change(cx.listener(|v, state: &ScrollAreaState, _, cx| {
                    v.state = Some(*state);
                    cx.notify();
                }));
            if self.bars {
                for axis in [Axis::Vertical, Axis::Horizontal] {
                    let mut thumb = ScrollAreaThumb::new();
                    thumb.element = thumb.element.debug_selector(move || {
                        match axis {
                            Axis::Vertical => "v-thumb",
                            Axis::Horizontal => "h-thumb",
                        }
                        .into()
                    });
                    if self.animate_thumb {
                        thumb = thumb
                            .state_style(|state| {
                                StyleRefinement::default().bg(if state.hovered {
                                    gpui::white()
                                } else {
                                    gpui::black()
                                })
                            })
                            .transition(gpui::StyleTransition::colors(gpui::Animation::new(
                                Duration::from_millis(160),
                            )));
                    }
                    let states = self.bar_states.clone();
                    let interactive = self.bar_interactive;
                    let mut bar = ScrollAreaScrollbar::new(axis, thumb)
                        .state_style(move |state| {
                            let mut current = states.get();
                            current[axis_index(axis)] = Some(*state);
                            states.set(current);
                            StyleRefinement::default()
                        })
                        .interactive_when(move |_| interactive)
                        .inset(px(1.))
                        .p(px(2.));
                    bar.element = bar.element.debug_selector(move || {
                        match axis {
                            Axis::Vertical => "v-track",
                            Axis::Horizontal => "h-track",
                        }
                        .into()
                    });
                    bar = match axis {
                        Axis::Vertical => bar.w(px(16.)),
                        Axis::Horizontal => bar.h(px(16.)),
                    };
                    root = root.scrollbar(bar);
                }
                let mut corner = ScrollAreaCorner::new();
                corner.element = corner.element.debug_selector(|| "corner".into());
                root = root.corner(corner);
            }
            let mut before = Button::new("before")
                .track_focus(&self.before)
                .h(px(28.))
                .child("Before");
            before.control.element = before.control.element.debug_selector(|| "before".into());
            let mut after = Button::new("after")
                .h(px(28.))
                .child("After")
                .on_click(cx.listener(|v, _, _, cx| {
                    v.clicks += 1;
                    cx.notify();
                }));
            after.control.element = after.control.element.debug_selector(|| "after".into());
            let mut body = div()
                .tab_group()
                .flex()
                .flex_col()
                .items_start()
                .child(before);
            if self.show {
                body = body.child(root);
            }
            body.child(after)
        }
    }
    fn setup(cx: &mut TestAppContext) -> (Entity<Harness>, &mut VisualTestContext) {
        let (v, cx) = cx.add_window_view(|_, cx| Harness {
            handle: ScrollHandle::new(),
            focus: cx.focus_handle(),
            before: cx.focus_handle(),
            inside: cx.focus_handle(),
            rows: 10,
            wide: false,
            rtl: false,
            show: true,
            bars: true,
            root_size: size(px(240.), px(120.)),
            state: None,
            clicks: 0,
            text: "".into(),
            threshold: ScrollAreaEdges::default(),
            bar_states: Rc::new(Cell::new([None, None])),
            bar_interactive: true,
            animate_thumb: false,
        });
        frame(cx);
        (v, cx)
    }
    #[gpui::test]
    fn scrollbar_hover_is_axis_local_and_clears_when_input_is_disabled(cx: &mut TestAppContext) {
        let (view, cx) = setup(cx);
        view.update(cx, |view, cx| {
            view.wide = true;
            cx.notify();
        });
        frame(cx);
        let vertical = cx.debug_bounds("v-track").unwrap();
        let horizontal = cx.debug_bounds("h-track").unwrap();
        cx.simulate_mouse_move(vertical.center(), None, Modifiers::default());
        frame(cx);
        let states = view.read_with(cx, |view, _| view.bar_states.get());
        assert!(states[1].unwrap().hovered);
        assert!(!states[0].unwrap().hovered);
        assert!(states[1].unwrap().area.hovering);
        cx.simulate_mouse_move(horizontal.center(), None, Modifiers::default());
        frame(cx);
        let states = view.read_with(cx, |view, _| view.bar_states.get());
        assert!(states[0].unwrap().hovered);
        assert!(!states[1].unwrap().hovered);
        view.update(cx, |view, cx| {
            view.bar_interactive = false;
            cx.notify();
        });
        frame(cx);
        let states = view.read_with(cx, |view, _| view.bar_states.get());
        assert!(!states[0].unwrap().hovered);
        assert!(!states[1].unwrap().hovered);
        cx.simulate_mouse_move(point(px(700.), px(700.)), None, Modifiers::default());
        frame(cx);
        assert!(
            view.read_with(cx, |view, _| view.bar_states.get())
                .iter()
                .flatten()
                .all(|state| !state.hovered)
        );
    }

    #[gpui::test]
    fn removed_scrollbars_do_not_restore_stale_hover_on_reopen(cx: &mut TestAppContext) {
        let (view, cx) = setup(cx);
        let track = cx.debug_bounds("v-track").unwrap();
        cx.simulate_mouse_move(track.center(), None, Modifiers::default());
        frame(cx);
        assert!(view.read_with(cx, |view, _| view.bar_states.get()[1].unwrap().hovered));
        view.update(cx, |view, cx| {
            view.show = false;
            cx.notify();
        });
        frame(cx);
        cx.simulate_mouse_move(point(px(700.), px(700.)), None, Modifiers::default());
        frame(cx);
        view.update(cx, |view, cx| {
            view.show = true;
            cx.notify();
        });
        frame(cx);
        assert!(!view.read_with(cx, |view, _| view.bar_states.get()[1].unwrap().hovered));
        view.update(cx, |view, cx| {
            view.rows = 0;
            cx.notify();
        });
        frame(cx);
        assert!(cx.debug_bounds("v-track").is_none());
        view.update(cx, |view, cx| {
            view.rows = 10;
            cx.notify();
        });
        frame(cx);
        assert!(!view.read_with(cx, |view, _| view.bar_states.get()[1].unwrap().hovered));
    }

    #[gpui::test]
    fn thumb_transition_reserves_frames_only_while_hover_color_changes(cx: &mut TestAppContext) {
        let (view, cx) = setup(cx);
        view.update(cx, |view, cx| {
            view.animate_thumb = true;
            cx.notify();
        });
        frame(cx);
        let track = cx.debug_bounds("v-track").unwrap();
        cx.simulate_mouse_move(track.center(), None, Modifiers::default());
        frame(cx);
        assert!(cx.update(|window, cx| window.simulate_next_frame(cx)) > 0);
        cx.executor().advance_clock(Duration::from_millis(200));
        frame(cx);
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        frame(cx);
        assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
    }

    #[test]
    fn scrollbar_and_thumb_accept_independent_transition_contracts() {
        let animation = gpui::Animation::new(Duration::from_millis(160));
        let thumb =
            ScrollAreaThumb::new().transition(gpui::StyleTransition::colors(animation.clone()));
        assert!(thumb.transition.is_some());
        let bar = ScrollAreaScrollbar::new(Axis::Vertical, thumb).state_transition(move |state| {
            gpui::StyleTransition::opacity(gpui::Animation::new(Duration::from_millis(
                if state.hovered { 160 } else { 280 },
            )))
        });
        let resolve = bar.state_transition.as_ref().unwrap();
        let _ = resolve(&ScrollAreaScrollbarState {
            area: ScrollAreaState::default(),
            orientation: Axis::Vertical,
            hovered: true,
        });
        let _ = resolve(&ScrollAreaScrollbarState {
            area: ScrollAreaState::default(),
            orientation: Axis::Vertical,
            hovered: false,
        });
    }

    fn frame(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            draw(cx);
            cx.run_until_parked();
        }
    }
    fn scroll_step(
        cx: &mut VisualTestContext,
        position: Point<Pixels>,
        delta: Point<Pixels>,
        phase: TouchPhase,
        source: ScrollSource,
    ) {
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(delta),
            modifiers: Modifiers::default(),
            touch_phase: phase,
            source,
        });
        frame(cx);
    }
    fn wheel(cx: &mut VisualTestContext, position: Point<Pixels>, delta: Point<Pixels>) {
        scroll_step(
            cx,
            position,
            delta,
            TouchPhase::Moved,
            ScrollSource::Pointer,
        );
    }
    fn viewport_focus(v: &Entity<Harness>, cx: &mut VisualTestContext) {
        cx.update(|w, cx| {
            w.activate_window();
            let focus = v.read(cx).focus.clone();
            focus.focus(w, cx);
        });
        frame(cx);
    }
    #[test]
    fn thumb_geometry_is_finite_at_tiny_tracks_and_matches_scroll_proportion() {
        let bounds = Bounds::new(point(px(10.), px(20.)), size(px(12.), px(100.)));
        let geometry = thumb_geometry(
            bounds,
            Axis::Vertical,
            px(100.),
            px(300.),
            px(150.),
            px(0.),
            px(16.),
        );
        assert_eq!(geometry.thumb.size.height, px(25.));
        assert_eq!(geometry.thumb.top(), px(57.5));
        let stretched = thumb_geometry(
            bounds,
            Axis::Vertical,
            px(100.),
            px(300.),
            px(300.),
            px(-100.),
            px(16.),
        );
        assert!(stretched.thumb.size.height < geometry.thumb.size.height);
        assert_eq!(stretched.thumb.bottom(), bounds.bottom());
        let tiny = thumb_geometry(
            Bounds::new(Point::default(), size(px(1.), px(5.))),
            Axis::Vertical,
            px(100.),
            px(300.),
            px(150.),
            px(0.),
            px(16.),
        );
        assert_eq!(tiny.thumb.size.height, px(5.));
        assert_eq!(tiny.travel, px(0.));
    }
    #[gpui::test]
    fn horizontal_gesture_over_vertical_scrollbar_keeps_its_axis(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        let position = cx.debug_bounds("v-track").unwrap().center();
        for (phase, delta) in [
            (TouchPhase::Started, point(px(-40.), px(-2.))),
            (TouchPhase::Moved, point(px(-20.), px(-1.))),
            (TouchPhase::Ended, Point::default()),
        ] {
            scroll_step(cx, position, delta, phase, ScrollSource::Pointer);
            cx.update(|_, cx| {
                assert_eq!(
                    v.read(cx).handle.offset().y,
                    px(0.),
                    "Scrollbar input must use the same gesture axis as viewport input"
                )
            });
        }
        scroll_step(
            cx,
            position,
            point(px(0.), px(-20.)),
            TouchPhase::Started,
            ScrollSource::Pointer,
        );
        cx.update(|_, cx| assert_eq!(v.read(cx).handle.offset().y, px(-20.)));
    }

    #[gpui::test]
    fn wheel_keyboard_and_thumb_use_the_same_measured_scroll_range(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        let viewport = cx.debug_bounds("viewport").unwrap();
        let thumb = cx.debug_bounds("v-thumb").unwrap();
        cx.update(|_, cx| {
            let state = v.read(cx).state.unwrap();
            assert!(state.has_overflow_y);
            assert!(!state.has_overflow_x);
            assert!(state.overflow_y_end);
            assert_eq!(state.position.y, px(0.));
        });
        assert!(cx.debug_bounds("h-track").is_none());
        assert!(cx.debug_bounds("corner").is_none());
        wheel(cx, viewport.center(), point(px(0.), px(-70.)));
        cx.update(|_, cx| assert_eq!(v.read(cx).handle.offset().y, px(-70.)));
        assert!(cx.debug_bounds("v-thumb").unwrap().top() > thumb.top());
        viewport_focus(&v, cx);
        key(cx, "end");
        frame(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(-v.handle.offset().y, v.state.unwrap().max_position.y);
            assert!(!v.state.unwrap().overflow_y_end);
        });
        key(cx, "home");
        frame(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).handle.offset().y, px(0.)));
        key(cx, "pagedown");
        frame(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).handle.offset().y, px(-108.)));
        key(cx, "pageup");
        frame(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).handle.offset().y, px(0.)));
    }
    #[gpui::test]
    fn track_press_and_drag_preserve_focus_and_release_stops_movement(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        viewport_focus(&v, cx);
        let track = cx.debug_bounds("v-track").unwrap();
        let thumb = cx.debug_bounds("v-thumb").unwrap();
        let p = point(track.center().x, track.bottom() - px(8.));
        cx.simulate_mouse_move(p, None, Modifiers::default());
        cx.simulate_mouse_down(p, MouseButton::Left, Modifiers::default());
        frame(cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert!(v.focus.is_focused(w));
            assert!(v.handle.offset().y < px(-100.));
            assert_eq!(v.state.unwrap().dragging, Some(Axis::Vertical));
        });
        let dest = point(p.x, track.top() - px(100.));
        cx.simulate_mouse_move(dest, Some(MouseButton::Left), Modifiers::default());
        frame(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).handle.offset().y, px(0.)));
        cx.simulate_mouse_up(dest, MouseButton::Left, Modifiers::default());
        frame(cx);
        cx.simulate_mouse_move(p, None, Modifiers::default());
        frame(cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert!(w.captured_hitbox().is_none());
            assert!(v.state.unwrap().dragging.is_none());
            assert_eq!(v.handle.offset().y, px(0.));
        });
        assert_eq!(cx.debug_bounds("v-thumb").unwrap().size, thumb.size);
        // A lost release outside the window must not leave a live drag.
        cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::default());
        frame(cx);
        cx.simulate_mouse_move(p, None, Modifiers::default());
        frame(cx);
        cx.update(|w, cx| {
            assert!(w.captured_hitbox().is_none());
            assert!(v.read(cx).state.unwrap().dragging.is_none());
        });
        // Removing overflow during a drag releases the pointer immediately.
        let thumb = cx.debug_bounds("v-thumb").unwrap();
        cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::default());
        frame(cx);
        v.update(cx, |v, cx| {
            v.rows = 1;
            cx.notify();
        });
        frame(cx);
        cx.update(|w, cx| {
            assert!(w.captured_hitbox().is_none());
            assert!(v.read(cx).state.unwrap().dragging.is_none());
        });
    }
    #[gpui::test]
    fn horizontal_rtl_corner_and_content_changes_stay_consistent(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        v.update(cx, |v, cx| {
            v.wide = true;
            v.rtl = true;
            cx.notify();
        });
        frame(cx);
        let viewport = cx.debug_bounds("viewport").unwrap();
        let vertical = cx.debug_bounds("v-track").unwrap();
        let horizontal = cx.debug_bounds("h-track").unwrap();
        assert!(vertical.left() < viewport.center().x);
        assert!(horizontal.left() >= vertical.right());
        assert!(cx.debug_bounds("corner").is_some());
        cx.update(|_, cx| {
            let v = v.read(cx);
            let state = v.state.unwrap();
            assert_eq!(state.position.x, px(0.));
            assert_eq!(v.handle.offset().x, -state.max_position.x);
        });
        viewport_focus(&v, cx);
        key(cx, "left");
        frame(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).state.unwrap().position.x, px(40.)));
        v.update(cx, |v, cx| {
            v.wide = false;
            v.rows = 1;
            cx.notify();
        });
        frame(cx);
        assert!(cx.debug_bounds("v-track").is_none());
        assert!(cx.debug_bounds("h-track").is_none());
        assert!(cx.debug_bounds("corner").is_none());
        cx.update(|_, cx| assert_eq!(v.read(cx).handle.offset(), Point::default()));
    }
    #[gpui::test]
    fn fitting_viewport_skips_tab_and_unmounting_a_drag_releases_capture(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        v.update(cx, |v, cx| {
            v.rows = 1;
            cx.notify();
        });
        frame(cx);
        cx.update(|w, cx| {
            let before = v.read(cx).before.clone();
            w.activate_window();
            before.focus(w, cx);
            w.focus_next(cx);
        });
        frame(cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert!(v.inside.is_focused(w));
            assert!(!v.focus.is_focused(w));
        });
        v.update(cx, |v, cx| {
            v.rows = 10;
            cx.notify();
        });
        frame(cx);
        let thumb = cx.debug_bounds("v-thumb").unwrap();
        cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::default());
        frame(cx);
        v.update(cx, |v, cx| {
            v.show = false;
            cx.notify();
        });
        frame(cx);
        cx.update(|w, _| assert!(w.captured_hitbox().is_none()));
    }
    #[gpui::test]
    fn enabling_a_second_axis_preserves_descendant_input_history(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        cx.update(|w, cx| {
            w.activate_window();
            let focus = v.read(cx).inside.clone();
            focus.focus(w, cx);
        });
        frame(cx);
        cx.simulate_input("k");
        frame(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).text, "k"));
        v.update(cx, |v, cx| {
            v.wide = true;
            cx.notify();
        });
        frame(cx);
        key(
            cx,
            if cfg!(target_os = "macos") {
                "cmd-z"
            } else {
                "ctrl-z"
            },
        );
        frame(cx);
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx).text,
                "",
                "Changing scroll axes must preserve native input history"
            )
        });
    }
    #[gpui::test]
    fn nested_areas_distinguish_new_wheel_input_from_an_owned_fling(cx: &mut TestAppContext) {
        struct Nested {
            outer: ScrollHandle,
            inner: ScrollHandle,
        }
        impl Render for Nested {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut inner = ScrollAreaViewport::new().child(div().h(gpui::px(600.)).w_full());
                inner.element = inner.element.debug_selector(|| "inner".into());
                ScrollArea::new(
                    "outer",
                    ScrollAreaViewport::new().child(
                        ScrollAreaContent::new()
                            .flex()
                            .flex_col()
                            .child(
                                ScrollArea::new("inner", inner)
                                    .track_scroll(&self.inner)
                                    .h(px(100.))
                                    .w(px(200.))
                                    .flex_none(),
                            )
                            .child(div().h(px(500.)).flex_none()),
                    ),
                )
                .track_scroll(&self.outer)
                .w(px(240.))
                .h(px(180.))
            }
        }
        let (v, cx) = cx.add_window_view(|_, _| Nested {
            outer: ScrollHandle::new(),
            inner: ScrollHandle::new(),
        });
        frame(cx);
        let p = cx.debug_bounds("inner").unwrap().center();
        wheel(cx, p, point(px(0.), px(-80.)));
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.inner.offset().y, px(-80.));
            assert_eq!(v.outer.offset().y, px(0.));
        });
        cx.update(|w, cx| {
            let handle = v.read(cx).inner.clone();
            handle.set_offset(point(px(0.), -handle.max_offset().y));
            w.refresh();
        });
        frame(cx);
        wheel(cx, p, point(px(0.), px(-80.)));
        cx.update(|_, cx| assert!(v.read(cx).outer.offset().y < px(0.)));
        cx.update(|w, cx| {
            let v = v.read(cx);
            v.outer.set_offset(Point::default());
            v.inner.set_offset(Point::default());
            w.refresh();
        });
        frame(cx);
        // Finger contact starts inside the inner viewport. After release,
        // momentum reaches its end and must stay with that same viewport.
        for (phase, delta) in [
            (TouchPhase::Started, 0.),
            (TouchPhase::Moved, -80.),
            (TouchPhase::Ended, 0.),
            (TouchPhase::Moved, -450.),
            (TouchPhase::Moved, -40.),
        ] {
            scroll_step(
                cx,
                p,
                point(px(0.), px(delta)),
                phase,
                ScrollSource::Pointer,
            );
        }
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.inner.offset().y, -v.inner.max_offset().y);
            assert_eq!(
                v.outer.offset().y,
                px(0.),
                "An inner fling must not move the parent after reaching the boundary"
            );
        });
        for (phase, delta) in [
            (TouchPhase::Started, 0.),
            (TouchPhase::Moved, -40.),
            (TouchPhase::Ended, 0.),
        ] {
            scroll_step(
                cx,
                p,
                point(px(0.), px(delta)),
                phase,
                ScrollSource::Pointer,
            );
        }
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx).outer.offset().y,
                px(-40.),
                "A new gesture at the boundary may choose the parent"
            )
        });
    }
    #[gpui::test]
    fn shared_list_viewport_bounces_at_both_edges_without_moving_its_parent(
        cx: &mut TestAppContext,
    ) {
        struct NestedList {
            outer: ScrollHandle,
            inner: ScrollHandle,
        }
        impl Render for NestedList {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let viewport =
                    ScrollViewport::new("shared-list".into(), self.inner.clone(), window, cx);
                let list = div()
                    .id("shared-list-viewport")
                    .debug_selector(|| "shared-list-viewport".into())
                    .w(px(200.))
                    .h(px(100.))
                    .flex_none()
                    .child(
                        div()
                            .h(px(600.))
                            .w_full()
                            .debug_selector(|| "shared-list-content".into()),
                    );
                div()
                    .id("shared-list-parent")
                    .w(px(240.))
                    .h(px(180.))
                    .overflow_y_scroll()
                    .track_scroll(&self.outer)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(viewport.element(list, cx))
                            .child(div().h(px(500.)).flex_none()),
                    )
            }
        }
        for (start, delta) in [(-50_f32, 80_f32), (-450., -80.)] {
            let (view, cx) = cx.add_window_view(|_, _| NestedList {
                outer: ScrollHandle::new(),
                inner: ScrollHandle::new(),
            });
            frame(cx);
            cx.update(|window, cx| {
                view.read(cx).inner.set_offset(point(px(0.), px(start)));
                window.refresh();
            });
            frame(cx);
            let bounds = cx.debug_bounds("shared-list-viewport").unwrap();
            for (phase, movement) in [
                (TouchPhase::Started, 0.),
                (TouchPhase::Moved, delta.signum() * 30.),
                (TouchPhase::Moved, delta),
            ] {
                scroll_step(
                    cx,
                    bounds.center(),
                    point(px(0.), px(movement)),
                    phase,
                    ScrollSource::Pointer,
                );
            }
            let elastic = view.read_with(cx, |view, _| {
                assert_eq!(view.outer.offset(), Point::default());
                assert_eq!(view.outer.overscroll_offset(), Point::default());
                let elastic = view.inner.overscroll_offset().y;
                assert!(
                    f32::from(elastic) * delta > 0.,
                    "The shared list must retain its own boundary bounce: {elastic:?}"
                );
                elastic
            });
            assert_eq!(cx.debug_bounds("shared-list-viewport").unwrap(), bounds);
            let logical = view.read_with(cx, |view, _| view.inner.offset().y);
            assert!(
                (cx.debug_bounds("shared-list-content").unwrap().top()
                    - bounds.top()
                    - logical
                    - elastic)
                    .abs()
                    < px(0.5)
            );
            scroll_step(
                cx,
                bounds.center(),
                Point::default(),
                TouchPhase::Ended,
                ScrollSource::Pointer,
            );
        }
    }
    #[gpui::test]
    fn inner_fling_does_not_scroll_or_bounce_the_native_parent(cx: &mut TestAppContext) {
        struct NativeParent {
            outer: ScrollHandle,
            inner: ScrollHandle,
        }
        impl Render for NativeParent {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut inner = ScrollAreaViewport::new().child(div().h(px(600.)).w_full());
                inner.element = inner.element.debug_selector(|| "native-inner".into());
                div()
                    .id("native-viewport")
                    .w(px(240.))
                    .h(px(180.))
                    .overflow_y_scroll()
                    .track_scroll(&self.outer)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                ScrollArea::new("inner", inner)
                                    .track_scroll(&self.inner)
                                    .w(px(200.))
                                    .h(px(100.))
                                    .flex_none(),
                            )
                            .child(div().h(px(500.)).flex_none()),
                    )
            }
        }
        let (v, cx) = cx.add_window_view(|_, _| NativeParent {
            outer: ScrollHandle::new(),
            inner: ScrollHandle::new(),
        });
        frame(cx);
        cx.update(|w, cx| {
            v.read(cx).inner.set_offset(point(px(0.), px(-100.)));
            w.refresh();
        });
        frame(cx);
        let p = cx.debug_bounds("native-inner").unwrap().center();
        for (phase, delta) in [
            (TouchPhase::Started, 0.),
            (TouchPhase::Moved, 30.),
            (TouchPhase::Ended, 0.),
            (TouchPhase::Moved, 30.),
            (TouchPhase::Moved, 30.),
            (TouchPhase::Moved, 30.),
            (TouchPhase::Moved, 20.),
        ] {
            scroll_step(
                cx,
                p,
                point(px(0.), px(delta)),
                phase,
                ScrollSource::Pointer,
            );
            cx.update(|_, cx| {
                assert_eq!(v.read(cx).outer.offset().y, px(0.));
                assert_eq!(
                    v.read(cx).outer.overscroll_offset().y,
                    px(0.),
                    "The native parent must not rubber-band during an inner fling"
                );
            });
        }
        cx.update(|_, cx| assert_eq!(v.read(cx).inner.offset().y, px(0.)));
    }
    #[gpui::test]
    fn focus_reveal_respects_opaque_viewport_border_and_padding(cx: &mut TestAppContext) {
        struct BorderFocus {
            focus: FocusHandle,
            handle: ScrollHandle,
        }
        impl Render for BorderFocus {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut target = Button::new("border-target")
                    .track_focus(&self.focus)
                    .h(px(28.))
                    .child("Target");
                target.control.element = target
                    .control
                    .element
                    .debug_selector(|| "border-target".into());
                let mut viewport = ScrollAreaViewport::new()
                    .axes(ScrollAreaAxes::Vertical)
                    .p(px(6.))
                    .border_2()
                    .border_color(gpui::rgb(0x171717))
                    .child(
                        ScrollAreaContent::new()
                            .flex()
                            .flex_col()
                            .child(div().h(px(400.)).flex_none())
                            .child(target),
                    );
                viewport.element = viewport.element.debug_selector(|| "border-viewport".into());
                ScrollArea::new("border-area", viewport)
                    .w(px(200.))
                    .h(px(120.))
                    .track_scroll(&self.handle)
            }
        }
        let (view, cx) = cx.add_window_view(|_, cx| BorderFocus {
            focus: cx.focus_handle(),
            handle: ScrollHandle::new(),
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        frame(cx);
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        frame(cx);
        let row = cx.debug_bounds("border-target").unwrap();
        let viewport = cx.debug_bounds("border-viewport").unwrap();
        assert!(
            row.top() >= viewport.top() + px(2.) && row.bottom() <= viewport.bottom() - px(2.),
            "focused child must fit the real opaque clip: row={row:?}, viewport={viewport:?}"
        );
    }
    #[gpui::test]
    fn focusing_content_reveals_it_once_without_overriding_later_scrolls(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        cx.update(|w, cx| {
            w.activate_window();
            let focus = v.read(cx).inside.clone();
            focus.focus(w, cx);
        });
        frame(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(
                -v.handle.offset().y,
                v.handle.max_offset().y,
                "Focused input must be revealed at the end of the content"
            );
        });
        let p = cx.debug_bounds("viewport").unwrap().center();
        wheel(cx, p, point(px(0.), px(500.)));
        cx.update(|_, cx| assert_eq!(v.read(cx).handle.offset().y, px(0.)));
        key(cx, "right");
        frame(cx);
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx).handle.offset().y,
                px(0.),
                "A caret movement must not request another focus scroll"
            )
        });
    }
    #[gpui::test]
    fn cached_deferred_content_is_revealed_on_focus(cx: &mut TestAppContext) {
        struct Content {
            focus: FocusHandle,
        }
        impl Render for Content {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .flex_col()
                    .child(div().h(px(500.)).flex_none())
                    .child(
                        Input::new("deferred-input", "")
                            .track_focus(&self.focus)
                            .h(px(24.))
                            .w(px(120.)),
                    )
            }
        }
        struct Root {
            content: Entity<Content>,
            handle: ScrollHandle,
        }
        impl Render for Root {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                ScrollArea::new(
                    "cached-area",
                    ScrollAreaViewport::new().child(gpui::deferred(
                        self.content
                            .clone()
                            .cached(StyleRefinement::default().w(px(240.)).h(px(524.))),
                    )),
                )
                .track_scroll(&self.handle)
                .w(px(240.))
                .h(px(120.))
            }
        }
        let (v, cx) = cx.add_window_view(|_, cx| Root {
            content: cx.new(|cx| Content {
                focus: cx.focus_handle(),
            }),
            handle: ScrollHandle::new(),
        });
        frame(cx);
        cx.update(|w, cx| {
            w.activate_window();
            let focus = v.read(cx).content.read(cx).focus.clone();
            focus.focus(w, cx);
        });
        frame(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert!(v.handle.max_offset().y > px(0.));
            assert_eq!(-v.handle.offset().y, v.handle.max_offset().y);
        });
    }
    #[gpui::test]
    fn scrolling_state_times_out_and_overflow_threshold_is_applied(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        v.update(cx, |v, cx| {
            v.threshold = ScrollAreaEdges::all(px(80.));
            cx.notify();
        });
        frame(cx);
        let p = cx.debug_bounds("viewport").unwrap().center();
        wheel(cx, p, point(px(0.), px(-70.)));
        cx.update(|_, cx| assert!(v.read(cx).state.unwrap().scrolling_y));
        cx.executor().advance_clock(Duration::from_millis(499));
        frame(cx);
        cx.update(|_, cx| assert!(v.read(cx).state.unwrap().scrolling_y));
        cx.executor().advance_clock(Duration::from_millis(2));
        frame(cx);
        cx.update(|_, cx| assert!(!v.read(cx).state.unwrap().scrolling_y));
        assert_eq!(ScrollAreaEdges::all(px(-5.)), ScrollAreaEdges::default());
    }
    #[gpui::test]
    fn kept_track_fills_available_space_and_decorative_children_stay_out_of_tab_order(
        cx: &mut TestAppContext,
    ) {
        struct Root {
            before: FocusHandle,
            viewport: FocusHandle,
            inside: FocusHandle,
            state: Option<ScrollAreaState>,
        }
        impl Render for Root {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let mut thumb = ScrollAreaThumb::new()
                    .child(Button::new("decorative-child").child("Decoration"));
                thumb.element = thumb.element.debug_selector(|| "kept-thumb".into());
                let mut bar = ScrollAreaScrollbar::new(Axis::Vertical, thumb)
                    .w(px(16.))
                    .keep_mounted(true);
                bar.element = bar.element.debug_selector(|| "kept-track".into());
                div()
                    .tab_group()
                    .flex()
                    .flex_col()
                    .child(
                        Button::new("before")
                            .track_focus(&self.before)
                            .h(px(24.))
                            .child("Before"),
                    )
                    .child(
                        ScrollArea::new(
                            "kept",
                            ScrollAreaViewport::new().track_focus(&self.viewport).child(
                                Button::new("inside")
                                    .track_focus(&self.inside)
                                    .h(px(24.))
                                    .child("Inside"),
                            ),
                        )
                        .w(px(200.))
                        .h(px(100.))
                        .scrollbar(bar)
                        .on_state_change(cx.listener(
                            |v, state: &ScrollAreaState, _, cx| {
                                v.state = Some(*state);
                                cx.notify();
                            },
                        )),
                    )
            }
        }
        let (v, cx) = cx.add_window_view(|_, cx| Root {
            before: cx.focus_handle(),
            viewport: cx.focus_handle(),
            inside: cx.focus_handle(),
            state: None,
        });
        frame(cx);
        assert_eq!(
            cx.debug_bounds("kept-thumb").unwrap().size.height,
            cx.debug_bounds("kept-track").unwrap().size.height
        );
        cx.update(|w, cx| {
            w.activate_window();
            let f = v.read(cx).before.clone();
            f.focus(w, cx);
            w.focus_next(cx);
        });
        frame(cx);
        cx.update(|w, cx| {
            assert!(v.read(cx).inside.is_focused(w));
            w.focus_next(cx);
        });
        frame(cx);
        cx.update(|w, cx| {
            let v = v.read(cx);
            assert!(v.before.is_focused(w));
            assert!(v.state.unwrap().corner_hidden);
        });
    }
    #[gpui::test]
    fn root_viewport_and_content_styles_follow_measured_state(cx: &mut TestAppContext) {
        struct StyledArea {
            tall: bool,
            handle: ScrollHandle,
        }
        impl Render for StyledArea {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let mut viewport = ScrollAreaViewport::new()
                    .state_style(|s| {
                        StyleRefinement::default()
                            .border_1()
                            .border_color(if s.has_overflow_y {
                                gpui::rgb(0x0000ff)
                            } else {
                                gpui::rgb(0xffffff)
                            })
                    })
                    .mask(|bounds, state, window| {
                        let distance = state.overflow_distances();
                        assert_eq!(distance.y_start + distance.y_end, state.max_position.y);
                        window.paint_quad(gpui::fill(bounds, gpui::white()));
                    })
                    .child(
                        ScrollAreaContent::new()
                            .state_style(|s| {
                                StyleRefinement::default().pl(if s.has_overflow_y {
                                    px(12.)
                                } else {
                                    px(0.)
                                })
                            })
                            .child(
                                div()
                                    .id("styled-child")
                                    .debug_selector(|| "styled-child".into())
                                    .h(if self.tall { px(500.) } else { px(20.) })
                                    .w_full(),
                            ),
                    );
                viewport.element = viewport.element.debug_selector(|| "styled-viewport".into());
                let mut root = ScrollArea::new("styled-area", viewport)
                    .h(px(120.))
                    .track_scroll(&self.handle)
                    .state_style(|s| {
                        StyleRefinement::default().w(if s.has_overflow_y {
                            px(250.)
                        } else {
                            px(240.)
                        })
                    });
                root.element = root.element.debug_selector(|| "styled-root".into());
                root
            }
        }
        let (v, cx) = cx.add_window_view(|_, _| StyledArea {
            tall: true,
            handle: ScrollHandle::new(),
        });
        frame(cx);
        assert_eq!(cx.debug_bounds("styled-root").unwrap().size.width, px(250.));
        assert_eq!(cx.debug_bounds("styled-child").unwrap().left(), px(13.));
        v.update(cx, |v, cx| {
            v.tall = false;
            cx.notify();
        });
        frame(cx);
        assert_eq!(cx.debug_bounds("styled-root").unwrap().size.width, px(240.));
        assert_eq!(cx.debug_bounds("styled-child").unwrap().left(), px(1.));
    }
    #[gpui::test]
    fn owned_scroll_area_keeps_its_own_boundary_bounce(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx);
        let initial = cx.debug_bounds("viewport").unwrap();
        let p = initial.center();
        scroll_step(
            cx,
            p,
            point(px(0.), px(-1.)),
            TouchPhase::Started,
            ScrollSource::Pointer,
        );
        scroll_step(
            cx,
            p,
            point(px(0.), px(-80.)),
            TouchPhase::Moved,
            ScrollSource::Pointer,
        );
        // This move crosses the lower boundary while the finger is still down.
        scroll_step(
            cx,
            p,
            point(px(0.), px(-220.)),
            TouchPhase::Moved,
            ScrollSource::Pointer,
        );
        cx.update(|_, cx| {
            let h = &v.read(cx).handle;
            assert_eq!(h.offset().y, -h.max_offset().y);
        });
        assert_eq!(
            cx.debug_bounds("viewport").unwrap(),
            initial,
            "Elastic scrolling must keep the viewport frame fixed"
        );
        let logical = v.read_with(cx, |v, _| v.handle.offset().y);
        assert!(
            cx.debug_bounds("row-0").unwrap().top() < initial.top() + logical,
            "Only the content must move beyond the lower boundary"
        );
        scroll_step(
            cx,
            p,
            Point::default(),
            TouchPhase::Ended,
            ScrollSource::Pointer,
        );
    }
    #[gpui::test]
    fn nonzero_start_keeps_upper_boundary_bounce(cx: &mut TestAppContext) {
        let (_, cx) = setup(cx);
        let initial = cx.debug_bounds("viewport").unwrap();
        scroll_step(
            cx,
            initial.center(),
            point(px(0.), px(1.)),
            TouchPhase::Started,
            ScrollSource::Pointer,
        );
        scroll_step(
            cx,
            initial.center(),
            point(px(0.), px(40.)),
            TouchPhase::Moved,
            ScrollSource::Pointer,
        );
        assert_eq!(
            cx.debug_bounds("viewport").unwrap(),
            initial,
            "Elastic scrolling must keep the viewport frame fixed"
        );
        assert!(
            cx.debug_bounds("row-0").unwrap().top() > initial.top(),
            "Only the content must move beyond the upper boundary"
        );
    }

    // Insert inside scroll_area.rs's existing tests module.
    gpui::actions!(scroll_owner_regression, [ScrollAncestor, ScrollUnrelated]);
    struct ScrollOwnerRegression {
        handle: ScrollHandle,
        focus: FocusHandle,
        input_focus: FocusHandle,
        text: SharedString,
        ancestor: usize,
        unrelated: usize,
    }
    impl Render for ScrollOwnerRegression {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .key_context("ScrollOwnerRegression")
                .on_action(cx.listener(|view, _: &ScrollAncestor, _, cx| {
                    view.ancestor += 1;
                    cx.notify();
                }))
                .on_action(cx.listener(|view, _: &ScrollUnrelated, _, cx| {
                    view.unrelated += 1;
                    cx.notify();
                }))
                .child(
                    ScrollArea::new(
                        "scroll-owner",
                        ScrollAreaViewport::new()
                            .track_focus(&self.focus)
                            .axes(ScrollAreaAxes::Vertical)
                            .child(
                                ScrollAreaContent::new()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        crate::Input::new("child-input", self.text.clone())
                                            .track_focus(&self.input_focus)
                                            .w(px(160.))
                                            .h(px(28.))
                                            .on_change(cx.listener(
                                                |view, text: &SharedString, _, cx| {
                                                    view.text = text.clone();
                                                    cx.notify();
                                                },
                                            )),
                                    )
                                    .child(div().flex_none().h(px(600.))),
                            ),
                    )
                    .w(px(200.))
                    .h(px(120.))
                    .track_scroll(&self.handle),
                )
        }
    }
    #[gpui::test]
    fn viewport_scroll_owns_moving_keys_but_not_child_input_or_unrelated_shortcuts(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            cx.bind_keys([
                gpui::KeyBinding::new("down", ScrollAncestor, Some("ScrollOwnerRegression")),
                gpui::KeyBinding::new("ctrl-k", ScrollUnrelated, Some("ScrollOwnerRegression")),
            ])
        });
        let (view, cx) = cx.add_window_view(|_, cx| ScrollOwnerRegression {
            handle: ScrollHandle::new(),
            focus: cx.focus_handle(),
            input_focus: cx.focus_handle(),
            text: "child".into(),
            ancestor: 0,
            unrelated: 0,
        });
        frame(cx);
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        frame(cx);
        key(cx, "down");
        frame(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.handle.offset().y),
            px(-40.)
        );
        assert_eq!(view.read_with(cx, |view, _| view.ancestor), 0);
        key(cx, "fn-down");
        frame(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.handle.offset().y),
            px(-80.)
        );
        assert_eq!(view.read_with(cx, |view, _| view.ancestor), 0);
        key(cx, "ctrl-k");
        assert_eq!(view.read_with(cx, |view, _| view.unrelated), 1);
        key(cx, "end");
        frame(cx);
        let at_end = view.read_with(cx, |view, _| view.handle.offset());
        key(cx, "down");
        frame(cx);
        assert_eq!(view.read_with(cx, |view, _| view.handle.offset()), at_end);
        assert_eq!(
            view.read_with(cx, |view, _| view.ancestor),
            1,
            "an unchanged scroll edge preserves the ancestor binding"
        );
        key(cx, "home");
        frame(cx);
        cx.update(|window, cx| view.read(cx).input_focus.clone().focus(window, cx));
        frame(cx);
        let before = view.read_with(cx, |view, _| view.handle.offset());
        key(cx, "down");
        frame(cx);
        assert_eq!(view.read_with(cx, |view, _| view.ancestor), 2);
        assert_eq!(view.read_with(cx, |view, _| view.handle.offset()), before);
        cx.simulate_input("X");
        frame(cx);
        assert!(view.read_with(cx, |view, _| view.text.contains('X')));
    }
}

/// Records the actual child's layout identity without introducing a layout box.
pub(crate) struct MeasuredLayout {
    child: AnyElement,
    layout: Rc<Cell<Option<LayoutId>>>,
    bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
}
impl MeasuredLayout {
    pub(crate) fn new(child: impl IntoElement, layout: Rc<Cell<Option<LayoutId>>>) -> Self {
        Self {
            child: child.into_any_element(),
            layout,
            bounds: None,
        }
    }
    pub(crate) fn bounds(mut self, bounds: Rc<Cell<Option<Bounds<Pixels>>>>) -> Self {
        self.bounds = Some(bounds);
        self
    }
}
impl IntoElement for MeasuredLayout {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for MeasuredLayout {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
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
    ) -> (LayoutId, ()) {
        let layout = self.child.request_layout(window, cx);
        self.layout.set(Some(layout));
        (layout, ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
        if let Some(measured) = &self.bounds {
            measured.set(Some(window.element_to_window(bounds)));
        }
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

#[cfg(test)]
mod viewport_presentation_tests {
    use super::*;
    use gpui::{
        Modifiers, Render, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase,
        VisualTestContext,
    };

    struct LayoutProbe {
        child: AnyElement,
        measured: Rc<Cell<Option<LayoutId>>>,
    }
    impl IntoElement for LayoutProbe {
        type Element = Self;
        fn into_element(self) -> Self {
            self
        }
    }
    impl Element for LayoutProbe {
        type RequestLayoutState = ();
        type PrepaintState = ();
        fn id(&self) -> Option<ElementId> {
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
        ) -> (LayoutId, ()) {
            let layout = self.child.request_layout(window, cx);
            self.measured.set(Some(layout));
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
    struct Harness {
        handle: ScrollHandle,
        controller: Option<ScrollViewport>,
        wrapper_layout: Rc<Cell<Option<LayoutId>>>,
        last_row: Rc<Cell<Option<LayoutId>>>,
        mask_bounds: Rc<Cell<Bounds<Pixels>>>,
        reveal: bool,
        arrow: bool,
        focus: FocusHandle,
        last_clicks: Rc<Cell<usize>>,
    }
    impl Render for Harness {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let controller = ScrollViewport::new(
                "existing-controller".into(),
                self.handle.clone(),
                window,
                cx,
            );
            self.controller = Some(controller.clone());
            let controller = if self.reveal {
                controller.reveal(self.last_row.clone(), gpui::ScrollStrategy::Top)
            } else {
                controller
            };
            let mut list = div()
                .id("existing-viewport")
                .role(Role::ScrollView)
                .aria_label("Existing viewport")
                .track_focus(&self.focus)
                .debug_selector(|| "decorated-viewport".into())
                .w(px(200.))
                .h(px(100.))
                .flex()
                .flex_col();
            let mut rows = Vec::new();
            for index in 0..20 {
                let row = div().h(px(30.)).flex_none().child(format!("Row {index}"));
                if index == 19 {
                    let clicked = self.last_clicks.clone();
                    let row = row
                        .id("last-row")
                        .on_click(move |_, _, _| clicked.set(clicked.get() + 1));
                    list = list.child(LayoutProbe {
                        child: row.into_any_element(),
                        measured: self.last_row.clone(),
                    });
                } else {
                    list = list.child(row);
                }
            }
            rows.push(self.last_row.clone());
            let child = controller.clone().element(list, cx);
            let mut bar = ScrollAreaScrollbar::new(
                Axis::Vertical,
                ScrollAreaThumb::new().bg(gpui::black()).rounded_full(),
            )
            .w(px(10.))
            .h_full();
            bar.element = bar.element.debug_selector(|| "decorated-track".into());
            bar.thumb.element = bar
                .thumb
                .element
                .debug_selector(|| "decorated-thumb".into());
            let mask = self.mask_bounds.clone();
            let decorated = controller.clone().presentation(child).scrollbar(bar).mask(
                move |bounds, _, window| {
                    mask.set(bounds);
                    window.paint_quad(gpui::fill(bounds, gpui::white()));
                },
            );
            let mut root = div()
                .relative()
                .w(px(240.))
                .h(px(140.))
                .p(px(20.))
                .child(LayoutProbe {
                    child: decorated.into_any_element(),
                    measured: self.wrapper_layout.clone(),
                });
            if self.arrow {
                root = root.child(
                    controller.arrow(
                        div()
                            .id("down-arrow")
                            .absolute()
                            .right(px(20.))
                            .bottom(px(20.))
                            .w(px(200.))
                            .h(px(16.))
                            .debug_selector(|| "decorated-arrow".into()),
                        ScrollDirection::Down,
                        false,
                        rows,
                        cx,
                    ),
                );
            }
            root
        }
    }
    fn fixture(cx: &mut Context<Harness>) -> Harness {
        Harness {
            handle: ScrollHandle::new(),
            controller: None,
            wrapper_layout: Rc::default(),
            last_row: Rc::default(),
            mask_bounds: Rc::new(Cell::new(Bounds::default())),
            reveal: false,
            arrow: false,
            focus: cx.focus_handle(),
            last_clicks: Rc::new(Cell::new(0)),
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
            cx.run_until_parked();
        }
    }
    #[gpui::test]
    fn decoration_preserves_layout_id_handle_owner_and_explicit_reveal(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| fixture(cx));
        draw(cx);
        let runtime = view.read_with(cx, |view, _| {
            view.controller.as_ref().unwrap().runtime.clone()
        });
        let owner = runtime.entity_id();
        view.read_with(cx, |view, cx| {
            let controller = view.controller.as_ref().unwrap();
            assert_eq!(view.wrapper_layout.get(), controller.layout_id().get());
            assert_eq!(view.mask_bounds.get().size, size(px(200.), px(100.)));
            assert_eq!(runtime.read(cx).scroll.bounds(), view.handle.bounds());
            assert_eq!(view.handle.max_offset().y, px(500.));
        });
        let bounds = cx.debug_bounds("decorated-viewport").unwrap();
        cx.simulate_click(
            point(bounds.left() + px(30.), bounds.top() + px(585.)),
            Modifiers::default(),
        );
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.last_clicks.get()),
            0,
            "native overflow must clip content outside the viewport"
        );
        cx.simulate_event(ScrollEvent {
            position: bounds.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.handle.offset().y),
            px(-40.)
        );
        assert_eq!(
            runtime.read_with(cx, |runtime, _| runtime.scroll.offset().y),
            px(-40.)
        );
        view.update(cx, |view, cx| {
            view.reveal = true;
            cx.notify();
        });
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.handle.offset().y),
            px(-500.)
        );
        assert_eq!(
            view.read_with(cx, |view, _| view
                .controller
                .as_ref()
                .unwrap()
                .runtime
                .entity_id()),
            owner
        );
    }
    #[gpui::test]
    fn thumb_drag_and_hover_share_native_geometry_without_taking_focus(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| fixture(cx));
        draw(cx);
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        draw(cx);
        let track = cx.debug_bounds("decorated-track").unwrap();
        cx.simulate_mouse_move(track.center(), None, Modifiers::default());
        draw(cx);
        let runtime = view.read_with(cx, |view, _| {
            view.controller.as_ref().unwrap().runtime.clone()
        });
        assert!(runtime.read_with(cx, |runtime, _| runtime.state.hovering));
        assert!(runtime.read_with(cx, |runtime, _| runtime.hovered_tracks[1]));
        let thumb = cx.debug_bounds("decorated-thumb").unwrap();
        cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(
            point(thumb.center().x, track.bottom() - px(15.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.handle.offset().y) < px(-100.));
        assert!(cx.update(|window, cx| view.read(cx).focus.is_focused(window)));
        cx.simulate_mouse_up(track.center(), MouseButton::Left, Modifiers::default());
        draw(cx);
        assert!(cx.update(|window, _| window.captured_hitbox().is_none()));
        cx.simulate_mouse_move(point(px(300.), px(200.)), None, Modifiers::default());
        draw(cx);
        assert!(!runtime.read_with(cx, |runtime, _| runtime.state.hovering));
    }
    #[derive(gpui::private::serde::Deserialize)]
    #[serde(crate = "gpui::private::serde")]
    struct AxTree {
        nodes: std::collections::BTreeMap<String, AxNode>,
    }
    #[derive(gpui::private::serde::Deserialize)]
    #[serde(crate = "gpui::private::serde")]
    struct AxNode {
        accesskit_id: String,
        aria: AxSemantics,
    }
    #[derive(gpui::private::serde::Deserialize)]
    #[serde(crate = "gpui::private::serde")]
    struct AxSemantics {
        role: String,
        label: Option<String>,
    }
    #[gpui::test]
    fn accessibility_scroll_and_native_arrow_keep_the_original_input_owner(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| fixture(cx));
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        let json = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        let tree: AxTree = gpui::private::serde_json::from_str(&json).unwrap();
        let scroll = tree
            .nodes
            .values()
            .filter(|node| node.aria.role == "ScrollView")
            .collect::<Vec<_>>();
        assert_eq!(scroll.len(), 1);
        assert_eq!(scroll[0].aria.label.as_deref(), Some("Existing viewport"));
        cx.update(|window, cx| {
            window.simulate_a11y_action(
                gpui::accesskit::ActionRequest {
                    action: gpui::accesskit::Action::ScrollDown,
                    target_tree: gpui::accesskit::TreeId::ROOT,
                    target_node: gpui::accesskit::NodeId(scroll[0].accesskit_id.parse().unwrap()),
                    data: None,
                },
                cx,
            )
        });
        draw(cx);
        let offset = view.read_with(cx, |view, _| view.handle.offset().y);
        assert!(offset < px(0.));
        view.update(cx, |view, cx| {
            view.arrow = true;
            cx.notify();
        });
        draw(cx);
        let arrow = cx.debug_bounds("decorated-arrow").unwrap();
        cx.simulate_mouse_move(arrow.center(), None, Modifiers::default());
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.handle.offset().y), offset);
        cx.executor().advance_clock(Duration::from_millis(40));
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.handle.offset().y) < offset);
    }
}

#[cfg(test)]
mod reveal_spring_tests {
    use super::*;
    use crate::test_support::draw;
    use gpui::{Render, TestAppContext, VisualTestContext};
    fn spring() -> gpui::SpringConfig {
        gpui::SpringConfig::new(1000., 60., 1.)
    }
    #[test]
    fn reveal_spring_retains_velocity_and_external_offsets_cancel_it() {
        let now = Instant::now();
        let mut motion = ScrollRevealMotion::default();
        let (initial, running) = motion.advance(
            px(0.),
            Some((px(-300.), ScrollRevealTransition::Spring)),
            px(500.),
            spring(),
            now,
            false,
        );
        assert_eq!(initial, px(0.));
        assert!(running);
        let (moved, running) = motion.advance(
            initial,
            None,
            px(500.),
            spring(),
            now + Duration::from_millis(30),
            false,
        );
        assert!(moved < px(0.) && moved > px(-300.));
        assert!(running);
        let velocity = motion.phase.as_ref().unwrap().state.velocity;
        motion.advance(
            moved,
            Some((px(-100.), ScrollRevealTransition::Spring)),
            px(500.),
            spring(),
            now + Duration::from_millis(30),
            false,
        );
        assert_eq!(motion.phase.as_ref().unwrap().state.velocity, velocity);
        let (external, running) = motion.advance(
            px(-20.),
            None,
            px(500.),
            spring(),
            now + Duration::from_millis(40),
            false,
        );
        assert_eq!(external, px(-20.));
        assert!(!running);
        assert!(motion.phase.is_none());
    }
    #[test]
    fn instant_reveal_and_reduced_motion_snap_with_current_range_clamping() {
        let now = Instant::now();
        let mut motion = ScrollRevealMotion::default();
        assert_eq!(
            motion.advance(
                px(0.),
                Some((px(-300.), ScrollRevealTransition::Spring)),
                px(100.),
                spring(),
                now,
                true
            ),
            (px(-100.), false)
        );
        assert_eq!(
            motion.advance(
                px(-100.),
                Some((px(0.), ScrollRevealTransition::Instant)),
                px(100.),
                spring(),
                now,
                false
            ),
            (px(0.), false)
        );
    }
    struct Fixture {
        scroll: ScrollHandle,
        target: Rc<Cell<Option<LayoutId>>>,
        request: bool,
    }
    impl Render for Fixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut viewport =
                ScrollViewport::new("spring-viewport".into(), self.scroll.clone(), window, cx)
                    .reveal_motion(spring(), window, cx);
            if self.request {
                viewport =
                    viewport.reveal_animated(self.target.clone(), gpui::ScrollStrategy::Center);
            }
            viewport.element(
                div()
                    .id("spring-viewport-content")
                    .w(px(100.))
                    .h(px(100.))
                    .flex()
                    .flex_col()
                    .children((0..20).map(|i| {
                        let row = div().flex_none().h(px(20.)).child(i.to_string());
                        if i == 10 {
                            MeasuredLayout::new(row, self.target.clone()).into_any_element()
                        } else {
                            row.into_any_element()
                        }
                    })),
                cx,
            )
        }
    }
    fn offset(view: &Entity<Fixture>, cx: &mut VisualTestContext) -> Pixels {
        view.read_with(cx, |view, _| view.scroll.offset().y)
    }
    #[gpui::test]
    fn shared_viewport_center_reveal_animates_and_user_offset_wins(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Fixture {
            scroll: ScrollHandle::new(),
            target: Rc::new(Cell::new(None)),
            request: false,
        });
        draw(cx);
        assert_eq!(offset(&view, cx), px(0.));
        view.update(cx, |view, cx| {
            view.request = true;
            cx.notify();
        });
        draw(cx);
        assert_eq!(offset(&view, cx), px(0.));
        view.update(cx, |view, cx| {
            view.request = false;
            cx.notify();
        });
        cx.executor().advance_clock(Duration::from_millis(30));
        draw(cx);
        assert!(offset(&view, cx) < px(0.) && offset(&view, cx) > px(-160.));
        let handle = view.read_with(cx, |view, _| view.scroll.clone());
        handle.set_offset(point(px(0.), px(-20.)));
        draw(cx);
        assert_eq!(offset(&view, cx), px(-20.));
        cx.executor().advance_clock(Duration::from_millis(100));
        draw(cx);
        assert_eq!(offset(&view, cx), px(-20.));
    }
}
#[cfg(test)]
mod external_uniform_presentation_tests {
    use super::*;
    use crate::test_support::draw;
    use gpui::{ListSizingBehavior, Render, TestAppContext, UniformListScrollHandle, uniform_list};

    struct ExternalUniform {
        handle: UniformListScrollHandle,
        rows: usize,
        observed: Rc<Cell<Option<ScrollAreaScrollbarState>>>,
        controller: Option<ScrollViewport>,
        direction: Option<ScrollAreaDirection>,
    }
    impl Render for ExternalUniform {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let controller = ScrollViewport::new(
                "external-uniform-controller".into(),
                self.handle.0.borrow().base_handle.clone(),
                window,
                cx,
            );
            if self.controller.is_none() {
                controller
                    .runtime
                    .update(cx, |runtime, _| runtime.direction = self.direction);
            }
            self.controller = Some(controller.clone());
            let list = uniform_list("external-uniform-viewport", self.rows, |range, _, _| {
                range
                    .map(|index| div().h(px(20.)).w_full().child(format!("Row {index}")))
                    .collect::<Vec<_>>()
            })
            .w(px(200.))
            .h(px(100.))
            .with_sizing_behavior(ListSizingBehavior::Auto)
            .track_scroll(&self.handle);
            let observed = self.observed.clone();
            let mut scrollbar =
                ScrollAreaScrollbar::new(Axis::Vertical, ScrollAreaThumb::new().bg(gpui::black()))
                    .w(px(10.))
                    .h_full()
                    .keep_mounted(true)
                    .state_style(move |state| {
                        observed.set(Some(*state));
                        StyleRefinement::default()
                    });
            scrollbar.element = scrollbar
                .element
                .debug_selector(|| "external-uniform-track".into());
            scrollbar.thumb.element = scrollbar
                .thumb
                .element
                .debug_selector(|| "external-uniform-thumb".into());
            controller.presentation(list).scrollbar(scrollbar)
        }
    }
    #[gpui::test]
    fn external_uniform_viewport_presentation_synchronizes_native_range_and_offset(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| ExternalUniform {
            handle: UniformListScrollHandle::new(),
            rows: 1_000,
            observed: Rc::new(Cell::new(None)),
            controller: None,
            direction: None,
        });
        draw(cx);
        let initial = view.read_with(cx, |view, _| {
            view.observed
                .get()
                .expect("Scrollbar must receive measured state")
        });
        assert!(initial.area.has_overflow_y);
        assert_eq!(initial.area.max_position.y, px(19_900.));
        assert_eq!(initial.area.viewport, gpui::size(px(200.), px(100.)));
        assert!(cx.debug_bounds("external-uniform-thumb").is_some());
        cx.update(|window, cx| {
            view.read(cx)
                .handle
                .scroll_to_item(500, gpui::ScrollStrategy::Top);
            window.refresh();
        });
        draw(cx);
        let scrolled = view.read_with(cx, |view, _| view.observed.get().unwrap());
        assert_eq!(scrolled.area.position.y, px(10_000.));
        view.update(cx, |view, cx| {
            view.rows = 3;
            cx.notify();
        });
        draw(cx);
        let fitting = view.read_with(cx, |view, _| view.observed.get().unwrap());
        assert!(!fitting.area.has_overflow_y);
        assert_eq!(fitting.area.max_position.y, px(0.));
        assert_eq!(fitting.area.position.y, px(0.));
    }
    #[gpui::test]
    fn external_viewport_metric_sync_preserves_the_existing_direction(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| ExternalUniform {
            handle: UniformListScrollHandle::new(),
            rows: 10,
            observed: Rc::new(Cell::new(None)),
            controller: None,
            direction: Some(ScrollAreaDirection::Rtl),
        });
        draw(cx);
        let direction = view.read_with(cx, |view, cx| {
            view.controller.as_ref().unwrap().runtime.read(cx).direction
        });
        assert_eq!(direction, Some(ScrollAreaDirection::Rtl));
        assert!(view.read_with(cx, |view, _| {
            view.observed.get().unwrap().area.has_overflow_y
        }));
    }
}

#[cfg(test)]
mod list_scroll_adapter_tests {
    use super::*;
    use crate::test_support::draw;
    use gpui::{
        ListAlignment, ListSizingBehavior, ListState, Modifiers, Render, ScrollDelta, ScrollEvent,
        ScrollSource, TestAppContext, TouchPhase,
    };

    struct Fixture {
        list: ListState,
        controller: Option<ScrollViewport>,
        observed: Rc<Cell<Option<ScrollAreaScrollbarState>>>,
        show: bool,
    }
    impl Render for Fixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if !self.show {
                return gpui::Empty.into_any_element();
            }
            let viewport =
                ScrollViewport::for_list("list-adapter".into(), self.list.clone(), window, cx);
            self.controller = Some(viewport.clone());
            let list = gpui::list(self.list.clone(), |index, _, _| {
                let row = div().w_full().h(px(20.)).child(format!("Row {index}"));
                if index == 0 {
                    row.id("list-adapter-first-row")
                        .debug_selector(|| "list-adapter-first-row".into())
                        .into_any_element()
                } else {
                    row.into_any_element()
                }
            })
            .with_sizing_behavior(ListSizingBehavior::Auto)
            .w(px(200.))
            .h(px(100.));
            let observed = self.observed.clone();
            let mut bar =
                ScrollAreaScrollbar::new(Axis::Vertical, ScrollAreaThumb::new().bg(gpui::black()))
                    .w(px(10.))
                    .h_full()
                    .state_style(move |state| {
                        observed.set(Some(*state));
                        StyleRefinement::default()
                    });
            bar.element = bar.element.debug_selector(|| "list-adapter-track".into());
            bar.thumb.element = bar
                .thumb
                .element
                .debug_selector(|| "list-adapter-thumb".into());
            viewport
                .presentation(list)
                .scrollbar(bar)
                .into_any_element()
        }
    }
    fn mount(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut gpui::VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, _| Fixture {
            list: ListState::new(1000, ListAlignment::Top, px(0.))
                .with_uniform_item_height(px(20.)),
            controller: None,
            observed: Rc::new(Cell::new(None)),
            show: true,
        });
        draw(cx);
        (view, cx)
    }
    #[gpui::test]
    fn list_adapter_reads_and_sets_the_original_list_owner(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx);
        view.read_with(cx, |view, cx| {
            let owner = &view.controller.as_ref().unwrap().runtime.read(cx).scroll;
            assert!(matches!(owner, ScrollOwner::List(_)));
            assert_eq!(owner.max_offset(), view.list.max_offset_for_scrollbar());
            assert_eq!(owner.bounds(), view.list.viewport_bounds());
            owner.set_offset(point(px(0.), px(-1000.)));
            assert_eq!(view.list.scroll_px_offset_for_scrollbar().y, px(-1000.));
        });
        cx.update(|window, _| window.refresh());
        draw(cx);
        let facts = view.read_with(cx, |view, _| view.observed.get().unwrap());
        assert!(facts.area.has_overflow_y);
        assert_eq!(facts.area.max_position.y, px(19900.));
        assert_eq!(facts.area.position.y, px(1000.));
    }
    #[gpui::test]
    fn list_metric_measure_does_not_turn_a_noop_into_scrollbar_input(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx);
        cx.update(|window, cx| {
            let list = view.read(cx).list.clone();
            list.set_follow_mode(gpui::FollowMode::Tail);
            window.refresh();
        });
        draw(cx);
        cx.update(|window,cx|{
            let list=view.read(cx).list.clone();
            list.pause_following_tail();
            assert!(!list.is_following_tail());
            let runtime=view.read(cx).controller.as_ref().unwrap().runtime.clone();
            runtime.update(cx,|runtime,cx|{runtime.measure(ScrollAreaDirection::Ltr,window,cx);runtime.measure(ScrollAreaDirection::Ltr,window,cx);});
            assert!(!list.is_following_tail(),"Ordinary measurement must not resume a paused tail through set_offset_from_scrollbar");
        });
    }
    #[gpui::test]
    fn list_scrollbar_drag_brackets_the_list_drag_contract_and_release(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx);
        let thumb = cx.debug_bounds("list-adapter-thumb").unwrap();
        let track = cx.debug_bounds("list-adapter-track").unwrap();
        cx.simulate_mouse_move(thumb.center(), None, Modifiers::default());
        cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::default());
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.list.is_scrollbar_dragging()));
        let target = point(thumb.center().x, track.bottom() - px(8.));
        cx.simulate_mouse_move(target, Some(MouseButton::Left), Modifiers::default());
        draw(cx);
        assert!(
            view.read_with(cx, |view, _| view.list.scroll_px_offset_for_scrollbar().y
                < px(-100.))
        );
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        draw(cx);
        assert!(!view.read_with(cx, |view, _| view.list.is_scrollbar_dragging()));
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
        let thumb = cx.debug_bounds("list-adapter-thumb").unwrap();
        cx.simulate_mouse_down(thumb.center(), MouseButton::Left, Modifiers::default());
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.list.is_scrollbar_dragging()));
        view.update(cx, |view, cx| {
            view.show = false;
            view.controller = None;
            cx.notify();
        });
        for _ in 0..3 {
            draw(cx);
            cx.run_until_parked();
        }
        assert!(!view.read_with(cx, |view, _| view.list.is_scrollbar_dragging()));
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
    }
    #[gpui::test]
    fn wheel_over_list_scrollbar_is_handled_once_by_the_original_list(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx);
        let track = cx.debug_bounds("list-adapter-track").unwrap();
        let position = track.center();
        cx.simulate_mouse_move(position, None, Modifiers::default());
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::DiscretePointer,
        });
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.list.scroll_px_offset_for_scrollbar().y),
            px(-40.),
            "Scrollbar must not copy or double-handle the List viewport's wheel input"
        );
    }
    #[gpui::test]
    fn list_presentation_keeps_native_content_bounce_while_thumb_uses_logical_geometry(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = mount(cx);
        let viewport = view.read_with(cx, |view, _| view.list.viewport_bounds());
        let first = cx
            .debug_bounds("list-adapter-first-row")
            .expect("Visible first row");
        for (phase, delta) in [(TouchPhase::Started, px(1.)), (TouchPhase::Moved, px(40.))] {
            cx.simulate_event(ScrollEvent {
                position: viewport.center(),
                delta: ScrollDelta::Pixels(point(px(0.), delta)),
                modifiers: Modifiers::default(),
                touch_phase: phase,
                source: ScrollSource::Pointer,
            });
            draw(cx);
        }
        let moved = cx
            .debug_bounds("list-adapter-first-row")
            .expect("Bouncing first row remains rendered");
        assert!(
            moved.top() > first.top(),
            "Native List content must move beyond its top boundary: initial={first:?}, moved={moved:?}"
        );
        assert_eq!(
            view.read_with(cx, |view, _| view.list.viewport_bounds()),
            viewport,
            "The viewport itself must remain fixed"
        );
        assert_eq!(
            view.read_with(cx, |view, _| view.list.scroll_px_offset_for_scrollbar()),
            Point::default(),
            "Elastic paint displacement must remain separate from the logical scroll position"
        );
        assert_eq!(
            view.read_with(cx, |view, _| view.observed.get().unwrap().area.position),
            Point::default()
        );
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(Point::default()),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Ended,
            source: ScrollSource::Pointer,
        });
    }
    #[gpui::test]
    fn list_scroll_activity_observes_position_changes_without_double_scrolling(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = mount(cx);
        let position = view.read_with(cx, |view, _| view.list.viewport_bounds().center());
        for (delta, expected) in [
            (point(px(40.), px(0.)), false),
            (point(px(0.), px(-40.)), true),
        ] {
            cx.simulate_event(ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(delta),
                modifiers: Modifiers::default(),
                touch_phase: TouchPhase::Moved,
                source: ScrollSource::DiscretePointer,
            });
            cx.run_until_parked();
            draw(cx);
            assert_eq!(
                view.read_with(cx, |view, _| view.observed.get().unwrap().area.scrolling_y),
                expected
            );
        }
        assert_eq!(
            view.read_with(cx, |view, _| view.list.scroll_px_offset_for_scrollbar().y),
            px(-40.)
        );
        cx.executor().advance_clock(Duration::from_millis(499));
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.observed.get().unwrap().area.scrolling_y));
        cx.executor().advance_clock(Duration::from_millis(2));
        draw(cx);
        assert!(!view.read_with(cx, |view, _| view.observed.get().unwrap().area.scrolling_y));
    }
}

/// Shared pointer-driven selection and block-drag scrolling velocity.
pub(crate) fn pointer_scroll_delta(position: gpui::Pixels, start: gpui::Pixels, end: gpui::Pixels, elapsed: f32) -> gpui::Pixels {
    let distance=if position<start {position-start} else if position>end {position-end} else {gpui::px(0.)};
    gpui::px((f32::from(distance)*12.).clamp(-1200.,1200.)*elapsed.min(0.05))
}

#[cfg(test)]
mod scoped_invalidation_tests {
    use super::*;
    use crate::test_support::draw;
    use gpui::{
        AppContext as _, Modifiers, Render, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext,
        TouchPhase,
    };

    struct Unrelated {
        renders: Rc<Cell<usize>>,
    }
    impl Render for Unrelated {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            div().size_full().child("Unrelated content")
        }
    }
    struct Scroller {
        handle: ScrollHandle,
        renders: Rc<Cell<usize>>,
        observed: Rc<Cell<Option<ScrollAreaState>>>,
        first_row: Rc<Cell<Option<Bounds<Pixels>>>>,
    }
    impl Render for Scroller {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let first_row = self.first_row.clone();
            let content = div().flex().flex_col().children((0..100).map(move |i| {
                let first_row = first_row.clone();
                div()
                    .h(px(20.))
                    .flex_none()
                    .child(format!("Heading {i}"))
                    .on_prepainted(move |bounds, _, _| {
                        if i == 0 {
                            first_row.set(Some(bounds));
                        }
                    })
            }));
            let mut viewport = ScrollAreaViewport::new().child(content);
            viewport.element = viewport.element.debug_selector(|| "scoped-viewport".into());
            let observed = self.observed.clone();
            ScrollArea::new("scoped-area", viewport)
                .track_scroll(&self.handle)
                .size_full()
                .on_state_change(move |state, _, _| observed.set(Some(*state)))
        }
    }
    struct Shell {
        left: Entity<Unrelated>,
        middle: Entity<Unrelated>,
        right: Entity<Scroller>,
    }
    impl Render for Shell {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let style = StyleRefinement::default().w(px(200.)).h(px(160.));
            div()
                .flex()
                .w(px(600.))
                .h(px(160.))
                .child(self.left.clone().cached(style.clone()))
                .child(self.middle.clone().cached(style.clone()))
                .child(self.right.clone().cached(style))
        }
    }
    #[gpui::test]
    fn wheel_and_idle_timer_preserve_unrelated_cached_views(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Shell {
            left: cx.new(|_| Unrelated {
                renders: Rc::default(),
            }),
            middle: cx.new(|_| Unrelated {
                renders: Rc::default(),
            }),
            right: cx.new(|_| Scroller {
                handle: ScrollHandle::new(),
                renders: Rc::default(),
                observed: Rc::new(Cell::new(None)),
                first_row: Rc::new(Cell::new(None)),
            }),
        });
        for _ in 0..3 {
            draw(cx);
            cx.run_until_parked();
        }
        let (left, middle, right) = view.read_with(cx, |view, _| {
            (view.left.clone(), view.middle.clone(), view.right.clone())
        });
        let before = (
            left.read_with(cx, |v, _| v.renders.get()),
            middle.read_with(cx, |v, _| v.renders.get()),
        );
        let right_before = right.read_with(cx, |v, _| v.renders.get());
        let row_before = right.read_with(cx, |v, _| v.first_row.get().unwrap());
        draw(cx);
        cx.run_until_parked();
        assert_eq!(
            before,
            (
                left.read_with(cx, |v, _| v.renders.get()),
                middle.read_with(cx, |v, _| v.renders.get())
            ),
            "No-input control must reuse the cached siblings"
        );
        let position = cx.debug_bounds("scoped-viewport").unwrap().center();
        let before_hover = before;
        cx.simulate_event(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
        for _ in 0..3 {
            draw(cx);
            cx.run_until_parked();
        }
        let after_hover = (
            left.read_with(cx, |v, _| v.renders.get()),
            middle.read_with(cx, |v, _| v.renders.get()),
        );
        let before = after_hover;

        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(-80.))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::DiscretePointer,
        });
        for _ in 0..3 {
            draw(cx);
            cx.run_until_parked();
        }
        assert!(right.read_with(cx, |v, _| v.renders.get()) > right_before);
        assert_eq!(right.read_with(cx, |v, _| v.handle.offset().y), px(-80.));
        assert_eq!(
            right.read_with(cx, |v, _| v.first_row.get().unwrap().top()),
            row_before.top() - px(80.)
        );
        assert!(right.read_with(cx, |v, _| v.observed.get().unwrap().scrolling_y));
        assert_eq!(
            before,
            (
                left.read_with(cx, |v, _| v.renders.get()),
                middle.read_with(cx, |v, _| v.renders.get())
            ),
            "Right scroll must not rebuild either cached sibling"
        );
        cx.executor().advance_clock(Duration::from_millis(501));
        for _ in 0..3 {
            draw(cx);
            cx.run_until_parked();
        }
        assert!(
            !right.read_with(cx, |v, _| v.observed.get().unwrap().scrolling_y),
            "Idle visibility state must still settle"
        );
        assert_eq!(
            before,
            (
                left.read_with(cx, |v, _| v.renders.get()),
                middle.read_with(cx, |v, _| v.renders.get())
            ),
            "Idle timer must not rebuild either cached sibling"
        );
        assert_eq!(
            before_hover, after_hover,
            "Entering the scroll area must not rebuild cached siblings"
        );
        assert!(right.read_with(cx, |v, _| v.observed.get().unwrap().hovering));
        cx.simulate_event(MouseMoveEvent {
            position: point(px(100.), px(80.)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
        for _ in 0..3 {
            draw(cx);
            cx.run_until_parked();
        }
        assert!(!right.read_with(cx, |v, _| v.observed.get().unwrap().hovering));
        assert_eq!(
            before_hover,
            (
                left.read_with(cx, |v, _| v.renders.get()),
                middle.read_with(cx, |v, _| v.renders.get())
            ),
            "Leaving the scroll area must not rebuild cached siblings"
        );
    }
}
