use gpui::{
    AnyElement, App, Axis, Bounds, Div, Element, ElementId, Entity, FocusHandle, Hitbox,
    InteractiveElement, IntoElement, KeyBinding, MouseButton, ParentElement, Pixels, Point,
    Refineable, RenderOnce, Role, Stateful, StatefulInteractiveElement, StyleRefinement, Styled,
    Window, div, px,
};
use std::rc::Rc;

gpui::actions!(
    resizable,
    [
        Decrease,
        Increase,
        LargeDecrease,
        LargeIncrease,
        Minimum,
        Maximum
    ]
);
struct Bindings;
impl gpui::Global for Bindings {}
fn install_bindings(cx: &mut App) {
    if cx.has_global::<Bindings>() {
        return;
    }
    for (context, previous, next) in [
        ("KinuResizableHorizontal", "left", "right"),
        ("KinuResizableVertical", "up", "down"),
    ] {
        cx.bind_keys([
            KeyBinding::new(previous, Decrease, Some(context)),
            KeyBinding::new(next, Increase, Some(context)),
            KeyBinding::new(&format!("shift-{previous}"), LargeDecrease, Some(context)),
            KeyBinding::new(&format!("shift-{next}"), LargeIncrease, Some(context)),
            KeyBinding::new("home", Minimum, Some(context)),
            KeyBinding::new("end", Maximum, Some(context)),
        ]);
    }
    cx.set_global(Bindings);
}
/// Constraints on a panel's percentage of the available panel space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelLimits {
    pub min: f32,
    pub max: f32,
}
impl PanelLimits {
    pub fn new(min: f32, max: f32) -> Self {
        assert!(
            min.is_finite() && max.is_finite() && 0. <= min && min <= max && max <= 100.,
            "Panel limits must satisfy 0 <= min <= max <= 100, got {min}..{max}"
        );
        Self { min, max }
    }
}
/// Returns a new layout after moving one separator, preserving the adjacent total.
pub fn resize_panels(
    sizes: &[f32],
    limits: &[PanelLimits],
    handle: usize,
    target: f32,
) -> Vec<f32> {
    assert!(
        target.is_finite(),
        "Resize target must be finite, got {target}"
    );
    let effective = effective_panel_limits(sizes, limits, handle);
    let total = sizes[handle] + sizes[handle + 1];
    let mut next = sizes.to_vec();
    next[handle] = target.clamp(effective.min, effective.max);
    next[handle + 1] = total - next[handle];
    next
}
fn effective_panel_limits(sizes: &[f32], limits: &[PanelLimits], handle: usize) -> PanelLimits {
    validate_layout(sizes, limits);
    assert!(
        handle + 1 < sizes.len(),
        "Resize handle {handle} must refer to an adjacent panel pair in {sizes:?}"
    );
    let total = sizes[handle] + sizes[handle + 1];
    PanelLimits::new(
        limits[handle].min.max(total - limits[handle + 1].max),
        limits[handle].max.min(total - limits[handle + 1].min),
    )
}
#[derive(Clone, Copy)]
struct PanelGeometry {
    origin: Point<Pixels>,
    extent: Pixels,
}
fn axis_position(point: Point<Pixels>, axis: Axis) -> Pixels {
    match axis {
        Axis::Horizontal => point.x,
        Axis::Vertical => point.y,
    }
}
fn axis_extent(bounds: Bounds<Pixels>, axis: Axis) -> Pixels {
    match axis {
        Axis::Horizontal => bounds.size.width,
        Axis::Vertical => bounds.size.height,
    }
}
fn validate_layout(sizes: &[f32], limits: &[PanelLimits]) {
    assert!(
        sizes.len() >= 2 && sizes.len() == limits.len(),
        "Resizable needs at least two panels and one size and limit per panel"
    );
    assert!(
        (sizes.iter().sum::<f32>() - 100.).abs() < 0.01,
        "Panel percentages must sum to100, got {sizes:?}"
    );
    for (&value, limit) in sizes.iter().zip(limits) {
        assert!(
            value.is_finite() && value >= limit.min && value <= limit.max,
            "Panel percentage {value} is outside {limit:?}"
        );
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeReason {
    Pointer,
    Keyboard,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ResizeChange {
    pub sizes: Vec<f32>,
    pub handle: usize,
    pub reason: ResizeReason,
}
type OnChange = Rc<dyn Fn(&ResizeChange, &mut Window, &mut App)>;
#[derive(Clone, Default)]
pub struct ResizableAppearance {
    pub group: StyleRefinement,
    pub handle: StyleRefinement,
    pub focus: StyleRefinement,
    pub grip: StyleRefinement,
}
pub struct ResizablePanel {
    content: AnyElement,
    limits: PanelLimits,
}
impl ResizablePanel {
    pub fn new(content: impl IntoElement) -> Self {
        Self {
            content: content.into_any_element(),
            limits: PanelLimits::new(0., 100.),
        }
    }
    pub fn limits(mut self, limits: PanelLimits) -> Self {
        self.limits = limits;
        self
    }
}
struct Drag {
    handle: usize,
    origin_fraction: f32,
    initial: Vec<f32>,
    capture: gpui::HitboxId,
}
struct Runtime {
    sizes: Vec<f32>,
    limits: Vec<PanelLimits>,
    axis: Axis,
    geometry: Option<PanelGeometry>,
    drag: Option<Drag>,
    focus: Vec<FocusHandle>,
    on_change: Option<OnChange>,
    disabled: bool,
}
impl Runtime {
    fn propose(
        &self,
        handle: usize,
        target: f32,
        reason: ResizeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.disabled {
            return;
        }
        let next = resize_panels(&self.sizes, &self.limits, handle, target);
        if next != self.sizes {
            if let Some(change) = &self.on_change {
                change(
                    &ResizeChange {
                        sizes: next,
                        handle,
                        reason,
                    },
                    window,
                    cx,
                );
            }
        }
    }
    fn stop(&mut self, window: &mut Window) {
        if let Some(drag) = self.drag.take() {
            if window.captured_hitbox() == Some(drag.capture) {
                window.release_pointer();
            }
        }
    }
    fn pointer(&self, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let (Some(drag), Some(geometry)) = (&self.drag, self.geometry) else {
            return;
        };
        if geometry.extent <= px(0.) {
            return;
        }
        let fraction = (axis_position(position, self.axis)
            - axis_position(geometry.origin, self.axis))
            / geometry.extent;
        self.propose(
            drag.handle,
            drag.initial[drag.handle] + (fraction - drag.origin_fraction) * 100.,
            ResizeReason::Pointer,
            window,
            cx,
        );
    }
}
/// A controlled panel group. Layout percentages always belong to its caller.
#[derive(IntoElement)]
pub struct Resizable {
    id: ElementId,
    sizes: Vec<f32>,
    panels: Vec<ResizablePanel>,
    axis: Axis,
    disabled: bool,
    appearance: ResizableAppearance,
    style: StyleRefinement,
    on_change: Option<OnChange>,
    with_handle: bool,
}
impl Resizable {
    pub fn new(id: impl Into<ElementId>, sizes: Vec<f32>) -> Self {
        Self {
            id: id.into(),
            sizes,
            panels: Vec::new(),
            axis: Axis::Horizontal,
            disabled: false,
            appearance: ResizableAppearance::default(),
            style: StyleRefinement::default(),
            on_change: None,
            with_handle: false,
        }
    }
    pub fn panel(mut self, panel: ResizablePanel) -> Self {
        self.panels.push(panel);
        self
    }
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn with_handle(mut self, with_handle: bool) -> Self {
        self.with_handle = with_handle;
        self
    }
    pub fn appearance(mut self, appearance: ResizableAppearance) -> Self {
        self.appearance = appearance;
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&ResizeChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(change));
        self
    }
}
impl Styled for Resizable {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Resizable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        install_bindings(cx);
        let limits: Vec<_> = self.panels.iter().map(|p| p.limits).collect();
        validate_layout(&self.sizes, &limits);
        let count = self.panels.len();
        let state = window.use_keyed_state((self.id.clone(), "resize-state"), cx, |window, cx| {
            cx.on_release_in(window, |state: &mut Runtime, window, _| state.stop(window))
                .detach();
            Runtime {
                sizes: self.sizes.clone(),
                limits: limits.clone(),
                axis: self.axis,
                geometry: None,
                drag: None,
                focus: (0..count - 1).map(|_| cx.focus_handle()).collect(),
                on_change: None,
                disabled: self.disabled,
            }
        });
        state.update(cx, |state, cx| {
            if state.axis != self.axis || state.focus.len() != count - 1 || self.disabled {
                state.stop(window);
            }
            if state.focus.len() != count - 1 {
                state.focus = (0..count - 1).map(|_| cx.focus_handle()).collect();
            }
            state.sizes = self.sizes.clone();
            state.limits = limits;
            state.axis = self.axis;
            state.on_change = self.on_change;
            state.disabled = self.disabled;
        });
        let measured = state.clone();
        let mut group = div()
            .flex()
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .on_children_prepainted(move |children, window, cx| {
                assert_eq!(
                    children.len(),
                    count * 2 - 1,
                    "Resizable panel and handle layout order must be preserved"
                );
                let first = window.element_to_window(children[0]);
                let extent = children
                    .into_iter()
                    .step_by(2)
                    .map(|bounds| axis_extent(window.element_to_window(bounds), self.axis))
                    .fold(px(0.), |total, length| total + length);
                measured.update(cx, |state, _| {
                    state.geometry = Some(PanelGeometry {
                        origin: first.origin,
                        extent,
                    });
                    if extent <= px(0.) {
                        state.stop(window);
                    }
                });
            })
            .id(self.id.clone());
        if self.axis == Axis::Vertical {
            group = group.flex_col();
        }
        group.style().refine(&self.appearance.group);
        group.style().refine(&self.style);
        for (index, panel) in self.panels.into_iter().enumerate() {
            let mut content = div()
                .id(("panel", index))
                .flex_grow(self.sizes[index])
                .flex_basis(px(0.))
                .min_w(px(0.))
                .min_h(px(0.))
                .overflow_hidden()
                .child(panel.content);
            content = match self.axis {
                Axis::Horizontal => content.h_full(),
                Axis::Vertical => content.w_full(),
            };
            group = group.child(content);
            if index + 1 == count {
                continue;
            }
            let focus = state.read(cx).focus[index].clone().tab_stop(!self.disabled);
            let effective = effective_panel_limits(&self.sizes, &state.read(cx).limits, index);
            let mut handle = div()
                .id(("separator", index))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .role(Role::Splitter)
                .aria_label(format!("Resize panel {}", index + 1))
                .aria_numeric_value(self.sizes[index] as f64)
                .aria_min_numeric_value(effective.min as f64)
                .aria_max_numeric_value(effective.max as f64)
                .aria_numeric_value_step(1.)
                .aria_orientation(match self.axis {
                    Axis::Horizontal => gpui::accesskit::Orientation::Vertical,
                    Axis::Vertical => gpui::accesskit::Orientation::Horizontal,
                })
                .aria_disabled(self.disabled)
                .track_focus(&focus)
                .key_context(match self.axis {
                    Axis::Horizontal => "KinuResizableHorizontal",
                    Axis::Vertical => "KinuResizableVertical",
                })
                .focus_visible(|_| self.appearance.focus.clone());
            handle = match self.axis {
                Axis::Horizontal => handle.w(px(1.)).h_full().cursor_col_resize(),
                Axis::Vertical => handle.h(px(1.)).w_full().cursor_row_resize(),
            };
            handle.style().refine(&self.appearance.handle);
            if self.with_handle {
                let mut grip = div().flex_none();
                grip.style().refine(&self.appearance.grip);
                if self.axis == Axis::Vertical {
                    let style = grip.style();
                    std::mem::swap(&mut style.size.width, &mut style.size.height);
                }
                handle = handle.child(grip);
            }
            macro_rules! action {
                ($ty:ty, $target:expr) => {{
                    let state = state.clone();
                    handle = handle.on_action(move |_: &$ty, window, cx| {
                        if state.read(cx).disabled {
                            cx.propagate();
                            return;
                        }
                        state.update(cx, |state, cx| {
                            let target: f32 = $target(&state.sizes, index);
                            state.propose(index, target, ResizeReason::Keyboard, window, cx);
                        });
                        cx.stop_propagation();
                    });
                }};
            }
            action!(Decrease, |s: &[f32], i| s[i] - 1.);
            action!(Increase, |s: &[f32], i| s[i] + 1.);
            action!(LargeDecrease, |s: &[f32], i| s[i] - 10.);
            action!(LargeIncrease, |s: &[f32], i| s[i] + 10.);
            action!(Minimum, |_: &[f32], _| 0.);
            action!(Maximum, |_: &[f32], _| 100.);
            group = group.child(Handle {
                element: handle,
                state: state.clone(),
                index,
            });
        }
        group
    }
}
/// Pixel limits for a controlled single-edge resize handle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeLimits {
    pub min: Pixels,
    pub max: Pixels,
}
impl ResizeLimits {
    pub fn new(min: Pixels, max: Pixels) -> Self {
        assert!(
            f32::from(min).is_finite() && f32::from(max).is_finite() && min >= px(0.) && min <= max,
            "Resize limits must satisfy finite 0 <= min <= max, got {min:?}..{max:?}"
        );
        Self { min, max }
    }
}
type OnEdgeChange = Rc<dyn Fn(Pixels, ResizeReason, &mut Window, &mut App)>;
struct EdgeDrag {
    origin: Pixels,
    initial: Pixels,
    capture: gpui::HitboxId,
}
struct EdgeRuntime {
    value: Pixels,
    limits: ResizeLimits,
    axis: Axis,
    step: Pixels,
    multiplier: f32,
    disabled: bool,
    focus: FocusHandle,
    drag: Option<EdgeDrag>,
    on_change: Option<OnEdgeChange>,
}
impl EdgeRuntime {
    fn propose(&self, target: Pixels, reason: ResizeReason, window: &mut Window, cx: &mut App) {
        if self.disabled {
            return;
        }
        let next = target.clamp(self.limits.min, self.limits.max);
        if next != self.value {
            if let Some(change) = &self.on_change {
                change(next, reason, window, cx);
            }
        }
    }
}
impl ResizeRuntime for EdgeRuntime {
    fn hit_slop(&self) -> Pixels {
        px(0.)
    }
    fn axis(&self) -> Axis {
        self.axis
    }
    fn disabled(&self) -> bool {
        self.disabled
    }
    fn capture(&self, _: usize) -> Option<gpui::HitboxId> {
        self.drag.as_ref().map(|drag| drag.capture)
    }
    fn rebind(&mut self, capture: gpui::HitboxId) {
        self.drag.as_mut().expect("Active edge drag").capture = capture;
    }
    fn start(
        &mut self,
        _: usize,
        position: Point<Pixels>,
        capture: gpui::HitboxId,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.focus.focus(window, cx);
        self.drag = Some(EdgeDrag {
            origin: axis_position(position, self.axis),
            initial: self.value,
            capture,
        });
    }
    fn pointer(&self, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
        if let Some(drag) = &self.drag {
            self.propose(
                drag.initial + (axis_position(position, self.axis) - drag.origin) * self.multiplier,
                ResizeReason::Pointer,
                window,
                cx,
            );
        }
    }
    fn stop(&mut self, window: &mut Window) {
        if let Some(drag) = self.drag.take() {
            if window.captured_hitbox() == Some(drag.capture) {
                window.release_pointer();
            }
        }
    }
}
/// A controlled pixel resize separator sharing panel pointer capture and keyboard actions.
#[derive(IntoElement)]
pub struct ResizeHandle {
    id: ElementId,
    label: gpui::SharedString,
    value: Pixels,
    limits: ResizeLimits,
    axis: Axis,
    step: Pixels,
    multiplier: f32,
    disabled: bool,
    style: StyleRefinement,
    on_change: Option<OnEdgeChange>,
    children: Vec<AnyElement>,
    focus: StyleRefinement,
}
impl ResizeHandle {
    pub fn new(id: impl Into<ElementId>, value: Pixels, limits: ResizeLimits) -> Self {
        let limits = ResizeLimits::new(limits.min, limits.max);
        assert!(
            f32::from(value).is_finite() && value >= limits.min && value <= limits.max,
            "Resize value {value:?} outside {limits:?}"
        );
        Self {
            id: id.into(),
            label: "Resize".into(),
            value,
            limits,
            axis: Axis::Horizontal,
            step: px(1.),
            multiplier: 1.,
            disabled: false,
            style: StyleRefinement::default(),
            on_change: None,
            children: Vec::new(),
            focus: StyleRefinement::default(),
        }
    }
    pub fn focus_style(mut self, focus: StyleRefinement) -> Self {
        self.focus = focus;
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.label = label.into();
        self
    }
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }
    pub fn step(mut self, step: Pixels) -> Self {
        assert!(
            f32::from(step).is_finite() && step > px(0.),
            "Resize step must be positive and finite, got {step:?}"
        );
        self.step = step;
        self
    }
    pub fn pointer_multiplier(mut self, multiplier: f32) -> Self {
        assert!(
            multiplier.is_finite() && multiplier != 0.,
            "Resize multiplier must be finite and nonzero, got {multiplier}"
        );
        self.multiplier = multiplier;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(Pixels, ResizeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(change));
        self
    }
}
impl ParentElement for ResizeHandle {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}
impl Styled for ResizeHandle {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for ResizeHandle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        install_bindings(cx);
        let state =
            window.use_keyed_state((self.id.clone(), "edge-resize-state"), cx, |window, cx| {
                cx.on_release_in(window, |state: &mut EdgeRuntime, window, _| {
                    state.stop(window)
                })
                .detach();
                EdgeRuntime {
                    value: self.value,
                    limits: self.limits,
                    axis: self.axis,
                    step: self.step,
                    multiplier: self.multiplier,
                    disabled: self.disabled,
                    focus: cx.focus_handle(),
                    drag: None,
                    on_change: None,
                }
            });
        state.update(cx, |state, _| {
            if state.axis != self.axis || self.disabled {
                state.stop(window);
            }
            state.value = self.value;
            state.limits = self.limits;
            state.axis = self.axis;
            state.step = self.step;
            state.multiplier = self.multiplier;
            state.disabled = self.disabled;
            state.on_change = self.on_change;
        });
        let focus = state.read(cx).focus.clone().tab_stop(!self.disabled);
        let mut handle = div()
            .id(self.id)
            .role(Role::Splitter)
            .aria_label(self.label)
            .aria_numeric_value(f64::from(f32::from(self.value)))
            .aria_min_numeric_value(f64::from(f32::from(self.limits.min)))
            .aria_max_numeric_value(f64::from(f32::from(self.limits.max)))
            .aria_numeric_value_step(f64::from(f32::from(self.step)))
            .aria_orientation(match self.axis {
                Axis::Horizontal => gpui::accesskit::Orientation::Vertical,
                Axis::Vertical => gpui::accesskit::Orientation::Horizontal,
            })
            .aria_disabled(self.disabled)
            .track_focus(&focus)
            .children(self.children)
            .focus_visible(move |_| self.focus.clone())
            .key_context(match self.axis {
                Axis::Horizontal => "KinuResizableHorizontal",
                Axis::Vertical => "KinuResizableVertical",
            });
        handle = match self.axis {
            Axis::Horizontal => handle.cursor_col_resize(),
            Axis::Vertical => handle.cursor_row_resize(),
        };
        handle.style().refine(&self.style);
        macro_rules! action {
            ($ty:ty, $target:expr) => {{
                let state = state.clone();
                handle = handle.on_action(move |_: &$ty, window, cx| {
                    if state.read(cx).disabled {
                        cx.propagate();
                        return;
                    }
                    state.update(cx, |state, cx| {
                        state.propose($target(state), ResizeReason::Keyboard, window, cx);
                    });
                    cx.stop_propagation();
                });
            }};
        }
        action!(Decrease, |s: &EdgeRuntime| s.value - s.step);
        action!(Increase, |s: &EdgeRuntime| s.value + s.step);
        action!(LargeDecrease, |s: &EdgeRuntime| s.value - s.step);
        action!(LargeIncrease, |s: &EdgeRuntime| s.value + s.step);
        action!(Minimum, |s: &EdgeRuntime| s.limits.min);
        action!(Maximum, |s: &EdgeRuntime| s.limits.max);
        Handle {
            element: handle,
            state,
            index: 0,
        }
    }
}

trait ResizeRuntime: 'static {
    fn axis(&self) -> Axis;
    fn hit_slop(&self) -> Pixels;
    fn disabled(&self) -> bool;
    fn capture(&self, index: usize) -> Option<gpui::HitboxId>;
    fn rebind(&mut self, capture: gpui::HitboxId);
    fn start(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        capture: gpui::HitboxId,
        window: &mut Window,
        cx: &mut App,
    );
    fn pointer(&self, position: Point<Pixels>, window: &mut Window, cx: &mut App);
    fn stop(&mut self, window: &mut Window);
}
impl ResizeRuntime for Runtime {
    fn hit_slop(&self) -> Pixels {
        px(1.5)
    }
    fn axis(&self) -> Axis {
        self.axis
    }
    fn disabled(&self) -> bool {
        self.disabled
    }
    fn capture(&self, index: usize) -> Option<gpui::HitboxId> {
        self.drag
            .as_ref()
            .filter(|drag| drag.handle == index)
            .map(|drag| drag.capture)
    }
    fn rebind(&mut self, capture: gpui::HitboxId) {
        self.drag.as_mut().expect("Active panel drag").capture = capture;
    }
    fn start(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        capture: gpui::HitboxId,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(geometry) = self.geometry else {
            return;
        };
        if geometry.extent <= px(0.) {
            return;
        }
        self.focus[index].focus(window, cx);
        self.drag = Some(Drag {
            handle: index,
            origin_fraction: (axis_position(position, self.axis)
                - axis_position(geometry.origin, self.axis))
                / geometry.extent,
            initial: self.sizes.clone(),
            capture,
        });
    }
    fn pointer(&self, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
        Runtime::pointer(self, position, window, cx);
    }
    fn stop(&mut self, window: &mut Window) {
        Runtime::stop(self, window);
    }
}

struct Handle<S: ResizeRuntime> {
    element: Stateful<Div>,
    state: Entity<S>,
    index: usize,
}
impl<S: ResizeRuntime> IntoElement for Handle<S> {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl<S: ResizeRuntime> Element for Handle<S> {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = (<Stateful<Div> as Element>::PrepaintState, Hitbox);
    fn id(&self) -> Option<ElementId> {
        Element::id(&self.element)
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn a11y_role(&self) -> Option<Role> {
        self.element.a11y_role()
    }
    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        self.element.write_a11y_info(node);
    }

    fn request_layout(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        self.element.request_layout(id, inspector, window, cx)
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
        let paint = self
            .element
            .prepaint(id, inspector, bounds, layout, window, cx);
        let slop = self.state.read(cx).hit_slop();
        let band = match self.state.read(cx).axis() {
            Axis::Horizontal => Bounds::new(
                gpui::point(bounds.origin.x - slop, bounds.origin.y),
                gpui::size(bounds.size.width + slop * 2., bounds.size.height),
            ),
            Axis::Vertical => Bounds::new(
                gpui::point(bounds.origin.x, bounds.origin.y - slop),
                gpui::size(bounds.size.width, bounds.size.height + slop * 2.),
            ),
        };
        let hitbox = window.insert_hitbox(band, gpui::HitboxBehavior::Normal);
        self.state.update(cx, |state, _| {
            if let Some(old) = state.capture(self.index) {
                if window.captured_hitbox() == Some(old) {
                    window.capture_pointer(hitbox.id);
                    state.rebind(hitbox.id);
                } else {
                    state.stop(window);
                }
            }
        });
        (paint, hitbox)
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
        self.element
            .paint(id, inspector, bounds, layout, &mut prepaint.0, window, cx);
        let state = self.state.clone();
        let hitbox = prepaint.1.clone();
        let index = self.index;
        window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, window, cx| {
            if !phase.bubble()
                || event.button != MouseButton::Left
                || !hitbox.is_hovered_at(event.position, window)
                || state.read(cx).disabled()
            {
                return;
            }
            state.update(cx, |state, cx| {
                state.start(index, event.position, hitbox.id, window, cx);
            });
            if state.read(cx).capture(index).is_none() {
                return;
            }
            window.capture_pointer(hitbox.id);
            window.prevent_default();
            cx.stop_propagation();
        });
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if !phase.capture() || state.read(cx).capture(index).is_none() {
                return;
            }
            if state
                .read(cx)
                .capture(index)
                .is_some_and(|capture| window.captured_hitbox() != Some(capture))
            {
                state.update(cx, |state, _| state.stop(window));
                return;
            }
            if event.pressed_button == Some(MouseButton::Left) {
                state.update(cx, |state, cx| state.pointer(event.position, window, cx));
            } else {
                state.update(cx, |state, _| state.stop(window));
            }
            window.prevent_default();
            cx.stop_propagation();
        });
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, window, cx| {
            if !phase.capture()
                || event.button != MouseButton::Left
                || state.read(cx).capture(index).is_none()
            {
                return;
            }
            if state
                .read(cx)
                .capture(index)
                .is_some_and(|capture| window.captured_hitbox() != Some(capture))
            {
                state.update(cx, |state, _| state.stop(window));
                return;
            }
            state.update(cx, |state, cx| state.pointer(event.position, window, cx));
            state.update(cx, |state, _| state.stop(window));
            window.prevent_default();
            cx.stop_propagation();
        });
    }
}
#[cfg(test)]
mod tests;
