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
type OpenChange = Rc<dyn Fn(bool, DrawerOpenChangeReason, &mut Window, &mut App)>;
struct Drag {
    origin: Point<Pixels>,
    started: Instant,
    active: bool,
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
        });
        self.capture = Some(hitbox);
        window.capture_pointer(hitbox);
    }
    fn move_pointer(&mut self, position: Point<Pixels>, window: &mut Window) {
        if !self.eligible() {
            self.cancel(window);
            return;
        }
        let Some(drag) = &mut self.drag else {
            return;
        };
        let delta = position - drag.origin;
        let outward = self.edge.outward(delta);
        if !drag.active && outward >= px(10.) && outward > self.edge.cross(delta).abs() {
            drag.active = true;
        }
        if drag.active {
            self.displacement = outward.max(px(0.));
            window.refresh();
        }
    }
    fn finish(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &App,
    ) -> Option<OpenChange> {
        self.move_pointer(position, window);
        let close = self.drag.as_ref().is_some_and(|drag| {
            let Some(bounds) = self.bounds else {
                return false;
            };
            let distance = self.edge.outward(position - drag.origin);
            let millis = cx
                .background_executor()
                .now()
                .saturating_duration_since(drag.started)
                .as_secs_f32()
                * 1000.;
            let speed = f32::from(distance) / millis.max(50.);
            drag.active
                && distance > px(0.)
                && (distance > (self.edge.extent(bounds) * 0.5).max(px(10.)) || speed >= 0.5)
        });
        self.cancel(window);
        close.then(|| self.change.clone()).flatten()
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
        }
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
            state.open = self.open;
            state.edge = self.edge;
            state.change = self.change.clone();
        });
        let displacement = state.read(cx).displacement;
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
        self.dialog.modal_surface(DialogSurface {
            placement: DialogPlacement::Edge {
                edge: edge.popup(),
                displacement,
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
            moved.update(cx, |state, _| {
                if event.pressed_button == Some(MouseButton::Left) {
                    state.move_pointer(event.position, window);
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
            if let Some(change) = change {
                change(false, DrawerOpenChangeReason::Drag, window, cx);
            }
            window.refresh();
            window.prevent_default();
            cx.stop_propagation();
        });
    }
}
#[cfg(test)]
mod tests;
