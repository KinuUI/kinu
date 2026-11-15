use crate::{
    Button,
    dialog::{Dialog, DialogOpenChangeReason, DialogPlacement, DialogSurface},
    popup::{PopupActions, PopupDismissReason, PopupEdge, PopupHandle},
};
use gpui::{
    App, Bounds, Context, Div, Element, ElementId, Entity, Hitbox, IntoElement, MouseButton,
    Pixels, Point, RenderOnce, SharedString, Stateful, StyleRefinement, Styled, Subscription,
    Window, px,
};
use std::{rc::Rc, time::Instant};

/// The viewport edge occupied by a modal drawer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawerEdge {
    Top,
    Right,
    Bottom,
    Left,
}
impl DrawerEdge {
    fn popup(self) -> PopupEdge {
        match self {
            Self::Top => PopupEdge::Top,
            Self::Right => PopupEdge::Right,
            Self::Bottom => PopupEdge::Bottom,
            Self::Left => PopupEdge::Left,
        }
    }
    fn outward(self, delta: Point<Pixels>) -> Pixels {
        match self {
            Self::Top => -delta.y,
            Self::Right => delta.x,
            Self::Bottom => delta.y,
            Self::Left => -delta.x,
        }
    }
    fn cross(self, delta: Point<Pixels>) -> Pixels {
        match self {
            Self::Top | Self::Bottom => delta.x,
            Self::Right | Self::Left => delta.y,
        }
    }
    fn extent(self, bounds: Bounds<Pixels>) -> Pixels {
        match self {
            Self::Top | Self::Bottom => bounds.size.height,
            Self::Right | Self::Left => bounds.size.width,
        }
    }
}
/// The interaction requesting an application-owned drawer visibility change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawerOpenChangeReason {
    TriggerPress,
    Dismiss(PopupDismissReason),
    Drag,
}
/// A visible drawer extent, measured against the viewport for fractional points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawerSnapPoint {
    Fraction(f32),
    Length(gpui::AbsoluteLength),
}
impl DrawerSnapPoint {
    fn resolve(self, viewport: Pixels, rem: Pixels) -> Pixels {
        let value = match self {
            Self::Fraction(fraction) => {
                assert!(
                    fraction.is_finite() && (0. ..=1.).contains(&fraction),
                    "Drawer snap fraction must be finite and between zero and one"
                );
                viewport * fraction
            }
            Self::Length(length) => length.to_pixels(rem),
        };
        assert!(
            f32::from(value).is_finite() && value >= px(0.),
            "Drawer snap length must be finite and nonnegative"
        );
        value
    }
}
/// Whether release velocity may skip across intermediate snap points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawerSnapMode {
    Projected,
    Sequential,
}
#[derive(Clone, Copy)]
struct ResolvedSnap {
    value: DrawerSnapPoint,
    offset: Pixels,
}
fn resolve_snaps(
    points: &[DrawerSnapPoint],
    viewport: Pixels,
    surface: Pixels,
    rem: Pixels,
) -> Vec<ResolvedSnap> {
    let maximum = surface.min(viewport).max(px(0.));
    let mut resolved = Vec::<ResolvedSnap>::new();
    for &value in points.iter().rev() {
        let height = value.resolve(viewport, rem).min(maximum);
        let offset = (surface - height).max(px(0.));
        if !resolved
            .iter()
            .any(|point| (point.offset - offset).abs() <= px(1.))
        {
            resolved.push(ResolvedSnap { value, offset });
        }
    }
    resolved.reverse();
    resolved
}
fn active_offset(
    points: &[ResolvedSnap],
    active: Option<DrawerSnapPoint>,
    viewport: Pixels,
    surface: Pixels,
    rem: Pixels,
) -> Pixels {
    match active {
        None => px(0.),
        Some(value) => points
            .iter()
            .find(|point| point.value == value)
            .map(|point| point.offset)
            .unwrap_or_else(|| {
                let target =
                    (surface - value.resolve(viewport, rem).min(surface.min(viewport))).max(px(0.));
                points
                    .iter()
                    .min_by(|a, b| {
                        f32::from((a.offset - target).abs())
                            .total_cmp(&f32::from((b.offset - target).abs()))
                    })
                    .expect("Drawer snap points are nonempty")
                    .offset
            }),
    }
}
fn choose_snap(
    points: &[ResolvedSnap],
    base: Pixels,
    delta: Pixels,
    velocity: f32,
    surface: Pixels,
    mode: DrawerSnapMode,
) -> Option<DrawerSnapPoint> {
    let drag_direction = f32::from(delta).signum();
    let drag_target = (base + delta).clamp(px(0.), surface);
    let projection = if velocity.abs() >= 0.5 {
        px(velocity.clamp(-4., 4.) * 300.)
    } else {
        px(0.)
    };
    let target = match mode {
        DrawerSnapMode::Projected => (drag_target + projection).clamp(px(0.), surface),
        DrawerSnapMode::Sequential => drag_target,
    };
    let nearest = |target: Pixels| -> ResolvedSnap {
        *points
            .iter()
            .min_by(|a, b| {
                f32::from((a.offset - target).abs())
                    .total_cmp(&f32::from((b.offset - target).abs()))
            })
            .expect("Drawer snap points are nonempty")
    };
    let mut selected = nearest(target);
    let mut effective = target;
    if mode == DrawerSnapMode::Sequential {
        let mut ordered = points.to_vec();
        ordered.sort_by(|a, b| f32::from(a.offset).total_cmp(&f32::from(b.offset)));
        let current = ordered
            .iter()
            .position(|point| point.value == nearest(base).value)
            .expect("Resolved current snap");
        if drag_direction != 0. && velocity.signum() == drag_direction && velocity.abs() >= 0.5 {
            let adjacent = (current as isize + drag_direction as isize)
                .clamp(0, ordered.len() as isize - 1) as usize;
            if adjacent != current {
                let point = ordered[adjacent];
                if (drag_direction > 0. && target < point.offset)
                    || (drag_direction < 0. && target > point.offset)
                {
                    selected = point;
                    effective = point.offset;
                }
            } else if drag_direction > 0. {
                return None;
            }
        }
    } else if velocity >= 0.5 && delta > px(0.) {
        return None;
    }
    if (effective - surface).abs() < (effective - selected.offset).abs() {
        None
    } else {
        Some(selected.value)
    }
}
fn release_duration(remaining: Pixels, velocity: f32) -> Option<std::time::Duration> {
    if remaining <= px(0.) || velocity <= 0.2 {
        return None;
    }
    let duration = (f32::from(remaining) / velocity.clamp(0.2, 4.)).clamp(80., 360.);
    let scalar = 0.1 + (duration - 80.) / 280. * 0.9;
    Some(std::time::Duration::from_secs_f32(scalar * 0.4))
}
type SnapChange = Rc<dyn Fn(Option<DrawerSnapPoint>, &mut Window, &mut App)>;
type OpenChange = Rc<dyn Fn(bool, DrawerOpenChangeReason, &mut Window, &mut App)>;
struct Release {
    close: bool,
    open_change: Option<OpenChange>,
    snap_change: Option<SnapChange>,
    snap: Option<DrawerSnapPoint>,
}
struct Settle {
    from: Pixels,
    to: Pixels,
    started: Instant,
    animation: gpui::Animation,
}
impl Settle {
    fn value(&self, now: Instant, reduced: bool) -> Pixels {
        if reduced || now.saturating_duration_since(self.started) >= self.animation.duration {
            return self.to;
        }
        let progress = now.saturating_duration_since(self.started).as_secs_f32()
            / self.animation.duration.as_secs_f32();
        self.from + (self.to - self.from) * (self.animation.easing)(progress)
    }
}
struct Drag {
    origin: Point<Pixels>,
    started: Instant,
    active: bool,
    last_position: Point<Pixels>,
    last_sample: Instant,
    release_velocity: f32,
    base_offset: Pixels,
}
struct Runtime {
    open: bool,
    edge: DrawerEdge,
    popup: Option<PopupHandle>,
    bounds: Option<Bounds<Pixels>>,
    displacement: Pixels,
    drag: Option<Drag>,
    capture: Option<gpui::HitboxId>,
    change: Option<OpenChange>,
    release: Option<Subscription>,
    snaps: Vec<DrawerSnapPoint>,
    active_snap: Option<DrawerSnapPoint>,
    snap_mode: DrawerSnapMode,
    snap_change: Option<SnapChange>,
    base_offset: Pixels,
    release_duration: Option<std::time::Duration>,
    current_offset: Option<Pixels>,
    retained_progress: Option<f32>,
    settle: Option<Settle>,
    settle_animation: Option<gpui::Animation>,
    backdrop_animation: Option<gpui::Animation>,
}
impl Runtime {
    fn eligible(&self) -> bool {
        self.open
            && self
                .popup
                .as_ref()
                .is_some_and(PopupHandle::is_topmost_interactive)
    }
    fn cancel(&mut self, window: &mut Window) {
        let changed = self.drag.is_some() || self.displacement != px(0.);
        if let Some(capture) = self.capture.take() {
            if window.captured_hitbox() == Some(capture) {
                window.release_pointer();
            }
        }
        self.drag = None;
        self.displacement = px(0.);
        if changed {
            window.refresh();
        }
    }
    fn begin(
        &mut self,
        position: Point<Pixels>,
        hitbox: gpui::HitboxId,
        window: &mut Window,
        cx: &App,
    ) {
        if !self.eligible() {
            return;
        }
        self.cancel(window);
        self.drag = Some(Drag {
            origin: position,
            started: cx.background_executor().now(),
            active: false,
            last_position: position,
            last_sample: cx.background_executor().now(),
            release_velocity: 0.,
            base_offset: self.current_offset.unwrap_or(self.base_offset),
        });
        self.capture = Some(hitbox);
        window.capture_pointer(hitbox);
    }
    fn move_pointer(&mut self, position: Point<Pixels>, window: &mut Window, cx: &App) {
        if !self.eligible() {
            self.cancel(window);
            return;
        }
        let Some(drag) = &mut self.drag else {
            return;
        };
        let delta = position - drag.origin;
        let outward = self.edge.outward(delta);
        let now = cx.background_executor().now();
        let sample = self.edge.outward(position - drag.last_position);
        if sample.abs() >= px(1.) {
            let elapsed = now
                .saturating_duration_since(drag.last_sample)
                .as_secs_f32()
                * 1000.;
            drag.release_velocity = f32::from(sample) / elapsed.max(4.);
            drag.last_sample = now;
            drag.last_position = position;
        }
        if !drag.active
            && (if self.snaps.is_empty() {
                outward
            } else {
                outward.abs()
            }) >= px(10.)
            && outward.abs() > self.edge.cross(delta).abs()
        {
            drag.active = true;
        }
        if drag.active {
            self.displacement = if self.snaps.is_empty() {
                outward.max(px(0.))
            } else {
                let offset = drag.base_offset + outward;
                if offset < px(0.) {
                    -px(f32::from(-offset).sqrt()) - drag.base_offset
                } else {
                    outward
                }
            };
            window.refresh();
        }
    }
    fn swipe_progress(&self, window: &Window) -> f32 {
        if !self.open {
            if let Some(progress) = self.retained_progress {
                return progress;
            }
        }
        let Some(bounds) = self.bounds else {
            return 0.;
        };
        let surface = self.edge.extent(bounds);
        if surface <= px(0.) {
            return 0.;
        }
        if !self.snaps.is_empty() {
            let points = resolve_snaps(
                &self.snaps,
                window.viewport_size().height,
                surface,
                window.rem_size(),
            );
            if points.len() >= 2 {
                let mut offsets = points.iter().map(|point| point.offset).collect::<Vec<_>>();
                offsets.sort_by(|a, b| f32::from(*a).total_cmp(&f32::from(*b)));
                let offset = if self.drag.is_some() {
                    self.current_offset.unwrap_or(self.base_offset)
                } else {
                    self.base_offset
                };
                return f32::from((offset - offsets[0]) / (offsets[1] - offsets[0])).clamp(0., 1.);
            }
        }
        f32::from(self.displacement / surface).clamp(0., 1.)
    }
    fn geometry(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &App) -> Pixels {
        self.bounds = Some(bounds);
        if !self.open {
            return px(0.);
        }
        self.retained_progress = None;
        let target = if self.snaps.is_empty() {
            px(0.)
        } else {
            let viewport = window.viewport_size().height;
            let surface = self.edge.extent(bounds);
            let points = resolve_snaps(&self.snaps, viewport, surface, window.rem_size());
            active_offset(
                &points,
                self.active_snap,
                viewport,
                surface,
                window.rem_size(),
            )
        };
        self.base_offset = target;
        if let Some(drag) = &self.drag {
            if drag.active {
                let value = drag.base_offset + self.displacement;
                self.current_offset = Some(value);
                return value;
            }
        }
        let now = cx.background_executor().now();
        if self
            .settle
            .as_ref()
            .is_some_and(|settle| settle.to != target)
            || (self.settle.is_none()
                && self.current_offset.is_some_and(|current| current != target))
        {
            let from = self
                .settle
                .as_ref()
                .map(|settle| settle.value(now, cx.reduce_motion()))
                .or(self.current_offset)
                .expect("Existing drawer position");
            self.settle = self.settle_animation.clone().map(|animation| Settle {
                from,
                to: target,
                started: now,
                animation,
            });
        }
        let value = if let Some(settle) = &self.settle {
            let value = settle.value(now, cx.reduce_motion());
            if value != settle.to {
                window.request_animation_frame();
            }
            value
        } else {
            target
        };
        self.current_offset = Some(value);
        value
    }
    fn finish(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &App,
    ) -> Option<Release> {
        self.move_pointer(position, window, cx);
        let drag = self.drag.as_ref()?;
        let bounds = self.bounds?;
        let distance = self.edge.outward(position - drag.origin);
        let now = cx.background_executor().now();
        let age = now
            .saturating_duration_since(drag.last_sample)
            .as_secs_f32()
            * 1000.;
        let mut velocity = if age <= 80. {
            drag.release_velocity
        } else {
            0.
        };
        let millis = now.saturating_duration_since(drag.started).as_secs_f32() * 1000.;
        let average = if millis > 0. {
            f32::from(distance) / millis.max(50.)
        } else {
            0.
        };
        if distance.abs() >= px(10.)
            && velocity != 0.
            && velocity.signum() != f32::from(distance).signum()
        {
            velocity = average;
        }
        if !drag.active {
            self.cancel(window);
            return None;
        }
        let surface = self.edge.extent(bounds);
        let (close, snap) = if self.snaps.is_empty() {
            (
                distance > px(0.) && (distance > (surface * 0.5).max(px(10.)) || average >= 0.5),
                None,
            )
        } else {
            let points = resolve_snaps(
                &self.snaps,
                window.viewport_size().height,
                surface,
                window.rem_size(),
            );
            let point = choose_snap(
                &points,
                drag.base_offset,
                distance,
                velocity,
                surface,
                self.snap_mode,
            );
            (point.is_none(), point)
        };
        self.release_duration = close
            .then(|| {
                release_duration(
                    (surface - drag.base_offset - distance).max(px(0.)),
                    if velocity != 0. { velocity } else { average },
                )
            })
            .flatten();
        let release_offset = drag.base_offset + self.displacement;
        self.current_offset = Some(release_offset);
        if close {
            self.retained_progress = Some(self.swipe_progress(window));
            if let Some(popup) = &self.popup {
                popup.begin_edge_release(release_offset, self.release_duration, window);
            }
        }
        self.settle = None;
        let result = Release {
            close,
            open_change: self.change.clone(),
            snap_change: (!self.snaps.is_empty())
                .then(|| self.snap_change.clone())
                .flatten(),
            snap,
        };
        self.cancel(window);
        Some(result)
    }
}

/// A controlled modal surface that can be dismissed through its explicit drag handle.
#[derive(IntoElement)]
pub struct Drawer {
    id: ElementId,
    open: bool,
    dialog: Dialog,
    edge: DrawerEdge,
    handle: Option<Div>,
    change: Option<OpenChange>,
    snaps: Vec<DrawerSnapPoint>,
    active_snap: Option<DrawerSnapPoint>,
    snap_mode: DrawerSnapMode,
    snap_change: Option<SnapChange>,
    settle_animation: Option<gpui::Animation>,
    backdrop_animation: Option<gpui::Animation>,
    backdrop_opacity: Option<Rc<dyn Fn(f32) -> f32>>,
}
impl Drawer {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        let id = id.into();
        Self {
            dialog: Dialog::new(id.clone(), open),
            id,
            open,
            edge: DrawerEdge::Bottom,
            handle: None,
            change: None,
            snaps: Vec::new(),
            active_snap: None,
            snap_mode: DrawerSnapMode::Projected,
            snap_change: None,
            settle_animation: None,
            backdrop_animation: None,
            backdrop_opacity: None,
        }
    }
    /// Supplies caller-owned snap state. Fractional extents use the current viewport height.
    pub fn snap_points(
        mut self,
        points: Vec<DrawerSnapPoint>,
        active: Option<DrawerSnapPoint>,
    ) -> Self {
        assert!(!points.is_empty(), "Drawer snap points must be nonempty");
        self.snaps = points;
        self.active_snap = active;
        self
    }
    pub fn snap_mode(mut self, mode: DrawerSnapMode) -> Self {
        self.snap_mode = mode;
        self
    }
    pub fn on_snap_change(
        mut self,
        change: impl Fn(Option<DrawerSnapPoint>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.snap_change = Some(Rc::new(change));
        self
    }
    pub fn edge(mut self, edge: DrawerEdge) -> Self {
        self.edge = edge;
        self
    }
    /// Supplies a dedicated pointer region, positioned inside the content box.
    pub fn drag_handle(mut self, handle: Div) -> Self {
        self.handle = Some(handle);
        self
    }
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.dialog = self.dialog.trigger(trigger);
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.dialog = self.dialog.content(content);
        self
    }
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.dialog = self.dialog.title(title);
        self
    }
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.dialog = self.dialog.description(description);
        self
    }
    pub fn actions(mut self, actions: PopupActions) -> Self {
        self.dialog = self.dialog.actions(actions);
        self
    }
    /// Presents the drawer with the shared popup motion implementation.
    pub fn motion(mut self, motion: crate::popup::PopupMotion) -> Self {
        self.settle_animation = Some(motion.enter.clone());
        self.dialog = self.dialog.motion(motion);
        self
    }
    /// Uses current surface dimensions for relative entry and exit travel.
    pub fn motion_distance(
        mut self,
        enter: gpui::TranslationLength,
        exit: gpui::TranslationLength,
    ) -> Self {
        self.dialog = self.dialog.motion_distance(enter, exit);
        self
    }
    pub fn backdrop(mut self, backdrop: crate::popup::PopupBackdrop) -> Self {
        self.dialog = self.dialog.backdrop(backdrop);
        self
    }
    /// Maps native swipe progress to a source-owned backdrop opacity multiplier.
    pub fn backdrop_opacity(mut self, opacity: impl Fn(f32) -> f32 + 'static) -> Self {
        self.backdrop_opacity = Some(Rc::new(opacity));
        self
    }
    pub fn backdrop_motion(mut self, motion: crate::popup::PopupFade) -> Self {
        self.backdrop_animation = Some(motion.enter.clone());
        self.dialog = self.dialog.backdrop_motion(motion);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, DrawerOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}
impl Styled for Drawer {
    fn style(&mut self) -> &mut StyleRefinement {
        self.dialog.style()
    }
}
impl RenderOnce for Drawer {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        assert!(
            self.snaps.is_empty() || matches!(self.edge, DrawerEdge::Top | DrawerEdge::Bottom),
            "Drawer snap points require a vertical edge"
        );
        let state = window.use_keyed_state(
            (self.id.clone(), "drawer-drag"),
            cx,
            |window, cx: &mut Context<Runtime>| {
                let mut state = Runtime {
                    open: false,
                    edge: self.edge,
                    popup: None,
                    bounds: None,
                    displacement: px(0.),
                    drag: None,
                    capture: None,
                    change: None,
                    release: None,
                    snaps: Vec::new(),
                    active_snap: None,
                    snap_mode: DrawerSnapMode::Projected,
                    snap_change: None,
                    base_offset: px(0.),
                    release_duration: None,
                    current_offset: None,
                    retained_progress: None,
                    settle: None,
                    settle_animation: None,
                    backdrop_animation: None,
                };
                state.release =
                    Some(cx.on_release_in(window, |state, window, _| state.cancel(window)));
                state
            },
        );
        state.update(cx, |state, _| {
            if !self.open || state.edge != self.edge {
                state.cancel(window);
            }
            if (self.open && !state.open) || state.edge != self.edge {
                state.current_offset = None;
                state.settle = None;
            }
            state.open = self.open;
            state.edge = self.edge;
            state.change = self.change.clone();
            state.snaps = self.snaps.clone();
            state.active_snap = self.active_snap;
            state.snap_mode = self.snap_mode;
            state.snap_change = self.snap_change.clone();
            state.settle_animation = self.settle_animation.clone();
            state.backdrop_animation = self.backdrop_animation.clone();
        });
        let geometry = state.clone();
        let edge = self.edge;
        let change = self.change;
        self.dialog = self.dialog.on_open_change(move |open, reason, window, cx| {
            if let Some(change) = &change {
                change(
                    open,
                    match reason {
                        DialogOpenChangeReason::TriggerPress => {
                            DrawerOpenChangeReason::TriggerPress
                        }
                        DialogOpenChangeReason::Dismiss(reason) => {
                            DrawerOpenChangeReason::Dismiss(reason)
                        }
                    },
                    window,
                    cx,
                );
            }
        });
        let handle = self
            .handle
            .take()
            .expect("Drawer requires a dedicated drag handle Div");
        use gpui::InteractiveElement as _;
        let adornment = DragHandle {
            element: handle.id((self.id, "drag-handle")),
            state: state.clone(),
        };
        let opacity_state = state.clone();
        let backdrop_opacity = self.backdrop_opacity.map(|opacity| {
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let state = opacity_state.read(cx);
                let value = opacity(state.swipe_progress(window));
                assert!(
                    value.is_finite() && (0. ..=1.).contains(&value),
                    "Drawer backdrop opacity must be finite and between zero and one"
                );
                if state.drag.as_ref().is_some_and(|drag| drag.active)
                    || (!state.open && state.retained_progress.is_some())
                {
                    crate::popup::PopupBackdropOpacityTarget::Immediate(value)
                } else if let Some(animation) = state.backdrop_animation.clone() {
                    crate::popup::PopupBackdropOpacityTarget::Transition {
                        opacity: value,
                        animation,
                    }
                } else {
                    crate::popup::PopupBackdropOpacityTarget::Immediate(value)
                }
            }) as crate::popup::PopupBackdropOpacity
        });
        self.dialog.modal_surface(DialogSurface {
            backdrop_opacity,
            placement: DialogPlacement::ResolvedEdge {
                edge: edge.popup(),
                displacement: Rc::new(move |bounds, window, cx| {
                    geometry.update(cx, |state, cx| state.geometry(bounds, window, cx))
                }),
            },
            adornment: Some(adornment.into_any_element()),
            measure: Some(Rc::new(move |popup, bounds, _, cx| {
                state.update(cx, |state, _| {
                    state.popup = Some(popup.clone());
                    state.bounds = Some(bounds);
                })
            })),
        })
    }
}

struct DragHandle {
    element: Stateful<Div>,
    state: Entity<Runtime>,
}
impl IntoElement for DragHandle {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for DragHandle {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = (<Stateful<Div> as Element>::PrepaintState, Hitbox);
    fn id(&self) -> Option<ElementId> {
        Element::id(&self.element)
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        window.with_a11y_hidden_content(|window| {
            self.element.request_layout(id, inspector, window, cx)
        })
    }
    fn prepaint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let paint = window.with_a11y_hidden_content(|window| {
            self.element
                .prepaint(id, inspector, bounds, layout, window, cx)
        });
        (
            paint,
            window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        )
    }
    fn paint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_a11y_hidden_content(|window| {
            self.element
                .paint(id, inspector, bounds, layout, &mut prepaint.0, window, cx)
        });
        let down = self.state.clone();
        let hitbox = prepaint.1.clone();
        window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, window, cx| {
            if !phase.bubble() || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
                return;
            }
            let eligible = down.read(cx).eligible();
            if !eligible {
                return;
            }
            down.update(cx, |state, cx| {
                state.begin(event.position, hitbox.id, window, cx)
            });
            window.prevent_default();
            cx.stop_propagation();
        });
        let moved = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if !phase.capture() || moved.read(cx).drag.is_none() {
                return;
            }
            moved.update(cx, |state, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    state.move_pointer(event.position, window, cx);
                } else {
                    state.cancel(window);
                }
            });
            window.prevent_default();
            cx.stop_propagation();
        });
        let released = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, window, cx| {
            if !phase.capture()
                || event.button != MouseButton::Left
                || released.read(cx).drag.is_none()
            {
                return;
            }
            let change = released.update(cx, |state, cx| state.finish(event.position, window, cx));
            if let Some(release) = change {
                if let Some(change) = release.snap_change {
                    change(release.snap, window, cx);
                }
                if release.close {
                    if let Some(change) = release.open_change {
                        change(false, DrawerOpenChangeReason::Drag, window, cx);
                    }
                }
            }
            window.refresh();
            window.prevent_default();
            cx.stop_propagation();
        });
    }
}
#[cfg(test)]
mod tests;
