use crate::{
    Button,
    popup::{
        CorridorDecision, PointerCorridor, PopupAlign, PopupAxisCollision, PopupDismissReason,
        PopupExit, PopupFocusOptions, PopupFocusPolicy, PopupFocusTarget, PopupGeometry,
        PopupHandle, PopupModality, PopupPositionOptions, PopupSide, PopupVisibility,
    },
};
use gpui::{
    AnyElement, App, Bounds, Context, Div, Element, ElementId, FocusHandle, Global,
    InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Subscription, Task, Window,
    div, px,
};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

/// The interaction requesting a change to application-owned tooltip visibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooltipOpenChangeReason {
    Hover,
    Focus,
    Blur,
    TriggerPress,
    Escape,
    OutsidePress,
    Disabled,
}
type OpenChange = Rc<dyn Fn(bool, TooltipOpenChangeReason, &mut Window, &mut App)>;
#[derive(Clone, Copy, PartialEq, Eq)]
enum HoverPopupKind {
    Tooltip,
    PreviewCard,
}
#[derive(Clone, Copy)]
enum Request {
    Open(TooltipOpenChangeReason),
    Close(TooltipOpenChangeReason),
}
struct Runtime {
    kind: HoverPopupKind,
    focus: FocusHandle,
    open: bool,
    disabled: bool,
    trigger_hovered: bool,
    content_hovered: bool,
    keyboard_focused: bool,
    suppressed: bool,
    open_delay: Duration,
    close_delay: Duration,
    pending: Option<Task<()>>,
    corridor: Option<PointerCorridor>,
    corridor_task: Option<Task<()>>,
    geometry: Rc<Cell<Option<PopupGeometry>>>,
    popup: Option<PopupHandle>,
    clock_origin: Instant,
    subscriptions: Vec<Subscription>,
    change: Option<OpenChange>,
}
impl Runtime {
    fn request(&self, request: Request, window: &mut Window, cx: &mut App) {
        let (open, reason) = match request {
            Request::Open(reason) => (true, reason),
            Request::Close(reason) => (false, reason),
        };
        if open != self.open
            && (!open || !self.disabled)
            && let Some(change) = &self.change
        {
            change(open, reason, window, cx);
        }
    }
    fn schedule(
        &mut self,
        request: Request,
        delay: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pending = None;
        if delay.is_zero() {
            self.request(request, window, cx);
            return;
        }
        self.pending = Some(cx.spawn_in(window, async move |state, cx| {
            cx.background_executor().timer(delay).await;
            if state.upgrade().is_none() {
                return;
            }
            let _ = state.update_in(cx, |state, window, cx| {
                state.pending = None;
                if matches!(request, Request::Close(TooltipOpenChangeReason::Hover))
                    && (state.keyboard_focused
                        || state.trigger_hovered
                        || state.content_hovered
                        || state.has_active_descendant())
                {
                    return;
                }
                state.request(request, window, cx);
            });
        }));
    }
    fn bind_focus(&mut self, focus: FocusHandle, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_intent();
        self.focus = focus.clone();
        self.pending = None;
        self.keyboard_focused = false;
        self.subscriptions = vec![
            cx.on_focus(&focus, window, |state, window, cx| {
                if !state.disabled && window.last_input_was_keyboard() {
                    state.cancel_intent();
                    state.keyboard_focused = true;
                    state.suppressed = false;
                    state.pending = None;
                    match state.kind {
                        HoverPopupKind::Tooltip => {
                            state.request(Request::Open(TooltipOpenChangeReason::Focus), window, cx)
                        }
                        HoverPopupKind::PreviewCard => state.schedule(
                            Request::Open(TooltipOpenChangeReason::Focus),
                            state.open_delay,
                            window,
                            cx,
                        ),
                    }
                }
            }),
            cx.on_blur(&focus, window, |state, window, cx| {
                state.cancel_intent();
                state.keyboard_focused = false;
                state.suppressed = false;
                state.pending = None;
                if state.kind == HoverPopupKind::PreviewCard
                    || (!state.trigger_hovered && !state.content_hovered)
                {
                    state.request(Request::Close(TooltipOpenChangeReason::Blur), window, cx);
                }
            }),
        ];
    }
    fn dismiss(&mut self, reason: TooltipOpenChangeReason, window: &mut Window, cx: &mut App) {
        self.cancel_intent();
        self.pending = None;
        self.suppressed = true;
        self.request(Request::Close(reason), window, cx);
    }
    fn cancel_intent(&mut self) {
        self.corridor = None;
        self.corridor_task = None;
    }
    fn has_active_descendant(&self) -> bool {
        self.popup
            .as_ref()
            .is_some_and(PopupHandle::has_active_descendant)
    }
    fn finish_intent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_active_descendant() {
            self.corridor_task = None;
            return;
        }
        self.cancel_intent();
        if !self.keyboard_focused && !self.trigger_hovered && !self.content_hovered {
            self.schedule(
                Request::Close(TooltipOpenChangeReason::Hover),
                self.close_delay,
                window,
                cx,
            );
        }
    }
    fn pointer_move(
        &mut self,
        point: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open || self.disabled || self.keyboard_focused || self.suppressed {
            self.cancel_intent();
            return;
        }
        let Some(corridor) = self.corridor else {
            return;
        };
        self.pending = None;
        self.corridor_task = None;
        if self.has_active_descendant() {
            return;
        }
        let now = cx
            .background_executor()
            .now()
            .duration_since(self.clock_origin);
        let geometry = self
            .geometry
            .get()
            .expect("active hover intent requires resolved geometry");
        let (next, decision) = corridor
            .with_geometry(
                geometry.anchor,
                geometry.position.bounds,
                geometry.position.side,
            )
            .sample(point, now);
        self.corridor = Some(next);
        match decision {
            CorridorDecision::Keep => {}
            CorridorDecision::Close => self.finish_intent(window, cx),
            CorridorDecision::KeepUntil(deadline) => {
                self.corridor_task = Some(cx.spawn_in(window, async move |state, cx| {
                    cx.background_executor().timer(deadline - now).await;
                    let _ = state.update_in(cx, |state, window, cx| {
                        state.corridor_task = None;
                        if state.open && !state.disabled && state.corridor.is_some() {
                            state.finish_intent(window, cx);
                        }
                    });
                }));
            }
        }
    }
    fn hover_trigger(&mut self, hovered: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.trigger_hovered = hovered;
        self.pending = None;
        if hovered {
            self.cancel_intent();
            if !self.disabled && !self.suppressed && !self.open {
                self.schedule(
                    Request::Open(TooltipOpenChangeReason::Hover),
                    self.open_delay,
                    window,
                    cx,
                );
            }
        } else {
            self.suppressed = false;
            if self.open && !self.disabled && !self.keyboard_focused {
                let geometry = self
                    .geometry
                    .get()
                    .expect("painted hover popup requires resolved geometry");
                self.corridor = Some(PointerCorridor::new(
                    geometry.anchor,
                    geometry.position.bounds,
                    geometry.position.side,
                    window.mouse_position(),
                ));
                self.pointer_move(window.mouse_position(), window, cx);
            }
        }
    }
    fn hover_content(&mut self, hovered: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.content_hovered = hovered;
        self.pending = None;
        self.corridor_task = None;
        if hovered {
            let geometry = self
                .geometry
                .get()
                .expect("painted hover content requires resolved geometry");
            let corridor = self.corridor.unwrap_or_else(|| {
                PointerCorridor::new(
                    geometry.anchor,
                    geometry.position.bounds,
                    geometry.position.side,
                    window.mouse_position(),
                )
            });
            self.corridor = Some(corridor.landed());
        } else if !self.keyboard_focused && !self.trigger_hovered {
            if self.corridor.is_some() {
                self.pointer_move(window.mouse_position(), window, cx);
            } else {
                self.finish_intent(window, cx);
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct TooltipDismiss;
struct TooltipBindings;
impl Global for TooltipBindings {}
fn ensure_bindings(cx: &mut App) {
    if !cx.has_global::<TooltipBindings>() {
        cx.bind_keys([gpui::KeyBinding::new(
            "escape",
            TooltipDismiss,
            Some("KinuTooltipOpen"),
        )]);
        cx.set_global(TooltipBindings);
    }
}

/// A controlled descriptive popup that preserves the current keyboard focus.
#[derive(IntoElement)]
pub struct Tooltip {
    kind: HoverPopupKind,
    id: ElementId,
    element: Div,
    open: bool,
    disabled: bool,
    trigger: Option<Button>,
    content: Option<Div>,
    description: Option<SharedString>,
    position: PopupPositionOptions,
    open_delay: Duration,
    close_delay: Duration,
    change: Option<OpenChange>,
}
impl Tooltip {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            kind: HoverPopupKind::Tooltip,
            id: id.into(),
            element: div(),
            open,
            disabled: false,
            trigger: None,
            content: None,
            description: None,
            position: PopupPositionOptions {
                min_anchor_width: None,
                side: PopupSide::Top,
                align: PopupAlign::Center,
                side_offset: px(0.),
                align_offset: px(0.),
                collision_padding: gpui::Edges::all(px(0.)),
                side_collision: PopupAxisCollision::FlipThenShift,
                align_collision: PopupAxisCollision::Shift,
            },
            open_delay: Duration::from_millis(600),
            close_delay: Duration::ZERO,
            change: None,
        }
    }
    pub(crate) fn into_preview_card(mut self) -> Self {
        self.kind = HoverPopupKind::PreviewCard;
        self.position.side = PopupSide::Bottom;
        self.position.collision_padding = gpui::Edges::all(px(5.));
        self.close_delay = Duration::from_millis(300);
        self
    }
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.trigger = Some(trigger);
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.content = Some(content);
        self
    }
    /// Sets the tooltip's accessible description independently of its visible content.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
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
    pub fn open_delay(mut self, delay: Duration) -> Self {
        self.open_delay = delay;
        self
    }
    pub fn close_delay(mut self, delay: Duration) -> Self {
        self.close_delay = delay;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, TooltipOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}
impl Styled for Tooltip {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl RenderOnce for Tooltip {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        ensure_bindings(cx);
        let mut trigger = self
            .trigger
            .take()
            .expect("Tooltip requires a trigger Button");
        let provided_focus = trigger.control.focus.clone();
        let state = window.use_keyed_state((self.id.clone(), "tooltip-state"), cx, |window, cx| {
            let focus = provided_focus.clone().unwrap_or_else(|| cx.focus_handle());
            let mut state = Runtime {
                kind: self.kind,
                focus: focus.clone(),
                open: false,
                disabled: false,
                trigger_hovered: false,
                content_hovered: false,
                keyboard_focused: false,
                suppressed: false,
                open_delay: Duration::from_millis(600),
                close_delay: Duration::ZERO,
                pending: None,
                corridor: None,
                corridor_task: None,
                geometry: Rc::new(Cell::new(None)),
                popup: None,
                clock_origin: cx.background_executor().now(),
                subscriptions: Vec::new(),
                change: None,
            };
            state.bind_focus(focus, window, cx);
            state
        });
        let focus = provided_focus.unwrap_or_else(|| state.read(cx).focus.clone());
        let disabled =
            self.disabled || trigger.control.disabled || crate::fieldset::controls_disabled(window);
        let request_disabled = state.update(cx, |state, cx| {
            let request_disabled = disabled && self.open && (!state.disabled || !state.open);
            if state.focus != focus || state.kind != self.kind {
                state.kind = self.kind;
                state.bind_focus(focus.clone(), window, cx);
            }
            if !self.open {
                state.cancel_intent();
                state.geometry.set(None);
            }
            state.open = self.open;
            state.change = self.change.clone();
            state.open_delay = self.open_delay;
            state.close_delay = self.close_delay;
            if state.disabled != disabled {
                state.disabled = disabled;
                if disabled {
                    state.cancel_intent();
                    state.pending = None;
                    state.suppressed = true;
                }
            }
            request_disabled
        });
        if request_disabled {
            let weak = state.downgrade();
            window.defer(cx, move |window, cx| {
                if let Some(state) = weak.upgrade() {
                    state.update(cx, |state, cx| {
                        if state.disabled {
                            state.request(
                                Request::Close(TooltipOpenChangeReason::Disabled),
                                window,
                                cx,
                            );
                        }
                    });
                }
            });
        }
        let popup = PopupHandle::for_element((self.id.clone(), "tooltip-popup").into(), window, cx);
        state.update(cx, |state, _| state.popup = Some(popup.clone()));
        let dismiss = state.downgrade();
        popup.synchronize_with_focus(
            if self.open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            PopupExit::Immediate,
            PopupModality::NonModal,
            PopupFocusOptions {
                policy: PopupFocusPolicy::Passive,
                initial: PopupFocusTarget::None,
                final_target: PopupFocusTarget::None,
            },
            focus.clone(),
            Rc::new(move |reason, window, cx| {
                if let Some(state) = dismiss.upgrade() {
                    state.update(cx, |state, cx| {
                        state.dismiss(
                            match reason {
                                PopupDismissReason::EscapeKey => TooltipOpenChangeReason::Escape,
                                _ => TooltipOpenChangeReason::OutsidePress,
                            },
                            window,
                            cx,
                        )
                    });
                }
            }),
            None,
            window,
            cx,
        );
        let tooltip_id: SharedString = format!("tooltip-{:?}-content", state.entity_id()).into();
        let hover = state.downgrade();
        let pressed = state.downgrade();
        let activated = state.downgrade();
        let activation = trigger.control.activation.take();
        trigger.control = trigger
            .control
            .track_focus(&focus)
            .on_click(move |event, window, cx| {
                if let Some(activate) = &activation {
                    activate(event, window, cx);
                }
                if let Some(state) = activated.upgrade() {
                    state.update(cx, |state, cx| {
                        state.dismiss(TooltipOpenChangeReason::TriggerPress, window, cx)
                    });
                }
            });
        let measured = popup.clone();
        trigger.control.element = trigger
            .control
            .element
            .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window))
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_hover(move |hovered, window, cx| {
                if let Some(state) = hover.upgrade() {
                    state.update(cx, |state, cx| state.hover_trigger(*hovered, window, cx));
                }
            })
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                if let Some(state) = pressed.upgrade() {
                    state.update(cx, |state, cx| {
                        state.dismiss(TooltipOpenChangeReason::TriggerPress, window, cx)
                    });
                }
            });
        if self.open {
            if self.kind == HoverPopupKind::Tooltip {
                trigger.control.element = trigger
                    .control
                    .element
                    .aria_described_by(tooltip_id.clone());
            }
        }
        let mut root = self.element.id(self.id).child(trigger);
        if popup.presence().is_present() {
            let hover = state.downgrade();
            let content = self.content.take().expect("Hover popup requires content");
            let mut content = match self.kind {
                HoverPopupKind::Tooltip => content
                    .id("tooltip-content")
                    .role(Role::Tooltip)
                    .accessibility_id(tooltip_id),
                HoverPopupKind::PreviewCard => {
                    div()
                        .id("preview-card-content")
                        .flex()
                        .child(PreviewContent {
                            child: content.into_any_element(),
                        })
                }
            }
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_hover(move |hovered, window, cx| {
                if let Some(state) = hover.upgrade() {
                    state.update(cx, |state, cx| state.hover_content(*hovered, window, cx));
                }
            });
            if self.kind == HoverPopupKind::Tooltip {
                if let Some(description) = self.description {
                    content = content.aria_label(description);
                }
            }
            let geometry = state.read(cx).geometry.clone();
            root = root.child(popup.positioned(
                self.position,
                HoverSurface {
                    child: popup.decorate_passive_popup(content).into_any_element(),
                    state: state.downgrade(),
                    geometry,
                },
            ));
        }
        root
    }
}
struct HoverSurface {
    child: AnyElement,
    state: gpui::WeakEntity<Runtime>,
    geometry: Rc<Cell<Option<PopupGeometry>>>,
}
impl Element for HoverSurface {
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
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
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
                .element_context::<PopupGeometry>()
                .expect("hover surface requires resolved popup geometry"),
        ));
        self.child.prepaint(window, cx);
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
        if self.state.upgrade().is_some_and(|state| {
            let state = state.read(cx);
            state.open && !state.disabled
        }) {
            let escape = self.state.clone();
            window.on_window_action("KinuTooltipOpen", move |_: &TooltipDismiss, window, cx| {
                let Some(state) = escape.upgrade() else {
                    cx.propagate();
                    return;
                };
                let popup = {
                    let state = state.read(cx);
                    if state.open && !state.disabled {
                        state.popup.clone()
                    } else {
                        None
                    }
                };
                if let Some(popup) = popup.filter(PopupHandle::is_topmost_interactive) {
                    popup.dismiss(PopupDismissReason::EscapeKey, window, cx);
                } else {
                    cx.propagate();
                }
            });
        }
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if phase == gpui::DispatchPhase::Capture
                && let Some(state) = state.upgrade()
            {
                state.update(cx, |state, cx| {
                    state.pointer_move(event.position, window, cx)
                });
            }
        });
        let state = self.state.clone();
        window.on_mouse_event(move |_: &gpui::MouseExitEvent, phase, window, cx| {
            if phase == gpui::DispatchPhase::Bubble
                && let Some(state) = state.upgrade()
            {
                state.update(cx, |state, cx| {
                    state.trigger_hovered = false;
                    state.content_hovered = false;
                    state.finish_intent(window, cx);
                });
            }
        });
        self.child.paint(window, cx);
    }
}
impl IntoElement for HoverSurface {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
/// Keeps supplementary content visible while its outer hover surface owns input.
struct PreviewContent {
    child: AnyElement,
}
impl Element for PreviewContent {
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
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (
            window.with_inert_content(|window| self.child.request_layout(window, cx)),
            (),
        )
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
        window.with_inert_content(|window| self.child.prepaint(window, cx));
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
        window.with_inert_content(|window| self.child.paint(window, cx));
    }
}
impl IntoElement for PreviewContent {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
mod pointer_intent_regressions {
    use super::*;
    use crate::popup::PopupGeometry;
    use crate::test_support::draw;
    use gpui::{Modifiers, Render, TestAppContext, VisualTestContext, canvas, point};
    use std::cell::Cell;

    struct Harness {
        kind: HoverPopupKind,
        open: bool,
        accept: bool,
        shown: bool,
        disabled: bool,
        scale: f32,
        gap: Pixels,
        side: PopupSide,
        top: Pixels,
        nested: bool,
        unrelated: bool,
        requests: usize,
        trigger: FocusHandle,
        geometry: Rc<Cell<Option<PopupGeometry>>>,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut root = div().w_full().h_full();
            if self.shown {
                let geometry = self.geometry.clone();
                let mut content = div().relative().w(px(160.)).h(px(80.)).child(
                    canvas(
                        move |_, window, _| {
                            geometry.set(Some(*window.element_context::<PopupGeometry>().unwrap()));
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                );
                if self.nested {
                    content = content.child(nested_popup("nested-hover"));
                }
                let trigger = Button::new("intent-trigger")
                    .track_focus(&self.trigger)
                    .w(px(80.))
                    .h(px(30.));
                let mut popup = Tooltip::new("intent-popup", self.open);
                if self.kind == HoverPopupKind::PreviewCard {
                    popup = popup.into_preview_card();
                }
                let change = cx.listener(|view, open: &bool, _, cx| {
                    view.requests += 1;
                    if view.accept {
                        view.open = *open;
                    }
                    cx.notify();
                });
                root = root.child(
                    div()
                        .absolute()
                        .left(px(200.))
                        .top(self.top)
                        .scale(self.scale)
                        .child(
                            popup
                                .trigger(trigger)
                                .content(content)
                                .disabled(self.disabled)
                                .side(self.side)
                                .side_offset(self.gap)
                                .open_delay(Duration::ZERO)
                                .on_open_change(move |open, _, window, cx| {
                                    change(&open, window, cx)
                                }),
                        ),
                );
            }
            if self.unrelated {
                root = root.child(nested_popup("unrelated-hover"));
            }
            root
        }
    }
    fn nested_popup(id: &'static str) -> Tooltip {
        Tooltip::new(id, true)
            .trigger(Button::new((ElementId::from(id), "trigger")).size(px(10.)))
            .content(div().w(px(30.)).h(px(20.)))
    }
    fn advance(cx: &mut VisualTestContext, duration: Duration) {
        cx.run_until_parked();
        cx.executor().advance_clock(duration);
        cx.run_until_parked();
        draw(cx);
    }
    fn crossing(cx: &mut TestAppContext, kind: HoverPopupKind) {
        for (scale, side, top) in [
            (1., PopupSide::Bottom, px(200.)),
            (1.25, PopupSide::Bottom, px(200.)),
            (1., PopupSide::Top, px(10.)),
            (1.25, PopupSide::Top, px(10.)),
        ] {
            let geometry = Rc::new(Cell::new(None));
            let (view, cx) = cx.add_window_view(|_, cx| Harness {
                kind,
                open: true,
                accept: true,
                shown: true,
                disabled: false,
                scale,
                gap: px(40.),
                side,
                top,
                nested: false,
                unrelated: false,
                requests: 0,
                trigger: cx.focus_handle(),
                geometry: geometry.clone(),
            });
            cx.update(|window, _| window.activate_window());
            cx.run_until_parked();
            draw(cx);
            let measured = geometry.get().expect("positioned hover geometry");
            assert_eq!(measured.position.side, PopupSide::Bottom);
            let anchor = measured.anchor;
            let popup = measured.position.bounds;
            cx.simulate_mouse_move(anchor.center(), None, Modifiers::default());
            draw(cx);
            let gap = point(anchor.center().x, (anchor.bottom() + popup.top()) / 2.);
            cx.simulate_mouse_move(gap, None, Modifiers::default());
            advance(cx, Duration::from_millis(350));
            assert!(
                view.read_with(cx, |view, _| view.open),
                "crossing the measured trough must not close"
            );
            cx.simulate_mouse_move(popup.center(), None, Modifiers::default());
            advance(cx, Duration::from_millis(350));
            assert!(view.read_with(cx, |view, _| view.open));
            cx.simulate_mouse_move(gap, None, Modifiers::default());
            advance(cx, Duration::from_millis(350));
            assert!(
                view.read_with(cx, |view, _| view.open),
                "return through trough after landing"
            );
            cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
            advance(cx, Duration::from_millis(300));
            assert!(!view.read_with(cx, |view, _| view.open));
            cx.update(|window, cx| assert!(!view.read(cx).trigger.is_focused(window)));
        }
    }
    #[gpui::test]
    fn preview_polygon_tracks_diagonal_motion_then_applies_ordinary_close_delay(
        cx: &mut TestAppContext,
    ) {
        let geometry = Rc::new(Cell::new(None));
        let (view, cx) = cx.add_window_view(|_, cx| Harness {
            kind: HoverPopupKind::PreviewCard,
            open: true,
            accept: true,
            shown: true,
            disabled: false,
            scale: 1.,
            gap: px(400.),
            side: PopupSide::Bottom,
            top: px(200.),
            nested: false,
            unrelated: false,
            requests: 0,
            trigger: cx.focus_handle(),
            geometry: geometry.clone(),
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        draw(cx);
        let measured = geometry.get().unwrap();
        let anchor = measured.anchor;
        let popup = measured.position.bounds;
        assert_eq!(measured.position.side, PopupSide::Bottom);
        cx.simulate_mouse_move(anchor.center(), None, Modifiers::default());
        draw(cx);
        for step in 0..16 {
            let progress = step as f32 / 16.;
            let cursor = point(
                anchor.right() + px(2.) + px(12.) * progress,
                anchor.bottom() + px(2.) + (popup.top() - anchor.bottom() - px(4.)) * progress,
            );
            cx.simulate_mouse_move(cursor, None, Modifiers::default());
            advance(cx, Duration::from_millis(30));
            assert!(
                view.read_with(cx, |view, _| view.open),
                "moving polygon step {step}"
            );
        }
        // A stationary point outside the rectangular trough expires intent first.
        advance(cx, Duration::from_millis(9));
        assert!(view.read_with(cx, |view, _| view.open));
        advance(cx, Duration::from_millis(1));
        advance(cx, Duration::from_millis(299));
        assert!(view.read_with(cx, |view, _| view.open));
        advance(cx, Duration::from_millis(1));
        assert!(!view.read_with(cx, |view, _| view.open));
    }
    #[gpui::test]
    fn hover_intent_protects_only_actual_descendants_and_cancels_rejected_close(
        cx: &mut TestAppContext,
    ) {
        for nested in [true, false] {
            let geometry = Rc::new(Cell::new(None));
            let (view, cx) = cx.add_window_view(|_, cx| Harness {
                kind: HoverPopupKind::PreviewCard,
                open: true,
                accept: true,
                shown: true,
                disabled: false,
                scale: 1.,
                gap: px(40.),
                side: PopupSide::Bottom,
                top: px(200.),
                nested,
                unrelated: !nested,
                requests: 0,
                trigger: cx.focus_handle(),
                geometry: geometry.clone(),
            });
            cx.update(|window, _| window.activate_window());
            cx.run_until_parked();
            draw(cx);
            let anchor = geometry.get().unwrap().anchor;
            cx.simulate_mouse_move(anchor.center(), None, Modifiers::default());
            draw(cx);
            cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
            advance(cx, Duration::from_millis(500));
            assert_eq!(
                view.read_with(cx, |view, _| view.open),
                nested,
                "only a registered descendant protects hover"
            );
            if nested {
                view.update(cx, |view, cx| {
                    view.nested = false;
                    view.accept = false;
                    cx.notify();
                });
                draw(cx);
                cx.simulate_mouse_move(point(px(6.), px(5.)), None, Modifiers::default());
                advance(cx, Duration::from_millis(300));
                assert!(view.read_with(cx, |view, _| view.open));
                assert_eq!(view.read_with(cx, |view, _| view.requests), 1);
                advance(cx, Duration::from_secs(1));
                assert_eq!(
                    view.read_with(cx, |view, _| view.requests),
                    1,
                    "rejected close is not repeated by a retained timer"
                );
                view.update(cx, |view, cx| {
                    view.shown = false;
                    cx.notify();
                });
                draw(cx);
                advance(cx, Duration::from_secs(1));
                assert_eq!(view.read_with(cx, |view, _| view.requests), 1);
            }
        }
    }
    #[gpui::test]
    fn window_exit_cancels_pointer_intent_without_requiring_another_move(cx: &mut TestAppContext) {
        let geometry = Rc::new(Cell::new(None));
        let (view, cx) = cx.add_window_view(|_, cx| Harness {
            kind: HoverPopupKind::PreviewCard,
            open: true,
            accept: true,
            shown: true,
            disabled: false,
            scale: 1.,
            gap: px(40.),
            side: PopupSide::Bottom,
            top: px(200.),
            nested: false,
            unrelated: false,
            requests: 0,
            trigger: cx.focus_handle(),
            geometry: geometry.clone(),
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        draw(cx);
        let measured = geometry.get().unwrap();
        cx.simulate_mouse_move(measured.anchor.center(), None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(
            point(
                measured.anchor.center().x,
                (measured.anchor.bottom() + measured.position.bounds.top()) / 2.,
            ),
            None,
            Modifiers::default(),
        );
        advance(cx, Duration::from_millis(350));
        assert!(view.read_with(cx, |view, _| view.open));
        cx.simulate_event(gpui::MouseExitEvent {
            position: point(px(-1.), px(-1.)),
            ..Default::default()
        });
        advance(cx, Duration::from_millis(299));
        assert!(view.read_with(cx, |view, _| view.open));
        advance(cx, Duration::from_millis(1));
        assert!(!view.read_with(cx, |view, _| view.open));
    }
    #[gpui::test]
    fn tooltip_pointer_intent_crosses_measured_gap_without_close_delay(cx: &mut TestAppContext) {
        crossing(cx, HoverPopupKind::Tooltip);
    }
    #[gpui::test]
    fn preview_pointer_intent_preserves_trough_beyond_close_delay(cx: &mut TestAppContext) {
        crossing(cx, HoverPopupKind::PreviewCard);
    }
}
