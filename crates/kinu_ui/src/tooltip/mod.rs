use crate::{
    Button,
    popup::{
        CorridorDecision, ObserveBounds, PointerCorridor, PopupAlign, PopupAxisCollision,
        PopupDismissReason, PopupExit, PopupFocusOptions, PopupFocusPolicy, PopupFocusTarget,
        PopupGeometry, PopupHandle, PopupModality, PopupMotion, PopupPositionOptions, PopupSide,
        PopupVisibility,
    },
};
use gpui::{
    AnyElement, App, Bounds, Context, Div, Element, ElementId, Entity, EntityId, FocusHandle,
    Global, InteractiveElement, IntoElement, LayoutId, Link, ParentElement, Pixels, RenderOnce,
    Refineable, Role, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Subscription, Task,
    Window, div, px,
};
use std::{
    cell::{Cell, RefCell},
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
    GroupSwitch,
}
/// A typed capability for reporting activation by an existing trigger owner.
#[derive(Clone, Default)]
pub struct TooltipActions(Rc<RefCell<Option<TooltipActionTarget>>>);
struct TooltipActionTarget {
    state: gpui::WeakEntity<Runtime>,
    window: gpui::AnyWindowHandle,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooltipActionError {
    Unmounted,
    WrongWindow { expected: gpui::AnyWindowHandle, actual: gpui::AnyWindowHandle },
}
impl std::fmt::Display for TooltipActionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unmounted => f.write_str("Tooltip trigger activation requires a mounted TooltipActions owner"),
            Self::WrongWindow { expected, actual } => write!(f, "Tooltip trigger activation belongs to window {expected:?}, received {actual:?}"),
        }
    }
}
impl std::error::Error for TooltipActionError {}
impl TooltipActions {
    pub fn new() -> Self { Self::default() }
    fn attach(&self, state: &Entity<Runtime>, window: &Window) {
        if let Some(previous) = self.0.borrow().as_ref().and_then(|target| target.state.upgrade()) {
            assert_eq!(previous.entity_id(), state.entity_id(), "One TooltipActions cannot describe two mounted tooltip owners");
        }
        *self.0.borrow_mut() = Some(TooltipActionTarget { state: state.downgrade(), window: window.window_handle() });
    }
    /// Reports a real trigger activation after its native input owner has handled it.
    /// Tooltip retains dismissal reasons, pending-intent cancellation and suppression.
    /// Dismissal runs after the current effect cycle so a trigger listener can safely
    /// update its own controlled open value from the open-change callback.
    pub fn trigger_press(&self, window: &mut Window, cx: &mut App) -> Result<(), TooltipActionError> {
        let (state, expected) = {
            let target = self.0.borrow();
            let target = target.as_ref().ok_or(TooltipActionError::Unmounted)?;
            (target.state.upgrade().ok_or(TooltipActionError::Unmounted)?, target.window)
        };
        let actual = window.window_handle();
        if expected != actual { return Err(TooltipActionError::WrongWindow { expected, actual }); }
        window.defer(cx, move |window, cx| {
            state.update(cx, |state, cx| {
                state.dismiss(TooltipOpenChangeReason::TriggerPress, window, cx)
            });
        });
        Ok(())
    }
}

type OpenChange = Rc<dyn Fn(bool, TooltipOpenChangeReason, &mut Window, &mut App)>;
type TriggerHover = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type OpenCondition = Rc<dyn Fn(&Window, &App) -> bool>;

/// The pointer axis followed by a tooltip's placement anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooltipCursorAxis {
    Horizontal,
    Vertical,
}

struct GroupState {
    active: Option<gpui::WeakEntity<Runtime>>,
    pending: Option<(gpui::WeakEntity<Runtime>, TooltipOpenChangeReason)>,
    last_closed: Option<Instant>,
    skip_delay: Duration,
}

/// Window-owned timing shared explicitly by related tooltip triggers.
///
/// A switch requests the previous tooltip to close before requesting its successor
/// to open. Rejecting that controlled close leaves the successor closed.
#[derive(Clone)]
pub struct TooltipGroup {
    window: gpui::AnyWindowHandle,
    state: Entity<GroupState>,
}
impl TooltipGroup {
    pub fn new(
        id: impl Into<ElementId>,
        skip_delay: Duration,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let state = window.use_keyed_state((id.into(), "tooltip-group"), cx, |_, _| GroupState {
            active: None,
            pending: None,
            last_closed: None,
            skip_delay,
        });
        state.update(cx, |state, _| state.skip_delay = skip_delay);
        Self {
            window: window.window_handle(),
            state,
        }
    }

    fn delay(&self, ordinary: Duration, cx: &App) -> Duration {
        let state = self.state.read(cx);
        if state
            .active
            .as_ref()
            .is_some_and(|active| active.upgrade().is_some())
            || state.last_closed.is_some_and(|closed| {
                cx.background_executor().now().duration_since(closed) < state.skip_delay
            })
        {
            Duration::ZERO
        } else {
            ordinary
        }
    }

    fn request_open(
        &self,
        requester: gpui::WeakEntity<Runtime>,
        reason: TooltipOpenChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let previous = self.state.update(cx, |state, _| {
            let previous = state.active.as_ref().and_then(gpui::WeakEntity::upgrade);
            if previous
                .as_ref()
                .is_some_and(|active| active.entity_id() != requester.entity_id())
            {
                state.pending = Some((requester, reason));
                previous
            } else {
                None
            }
        });
        if let Some(previous) = previous {
            previous.update(cx, |state, cx| {
                state.dismiss(TooltipOpenChangeReason::GroupSwitch, window, cx);
            });
            false
        } else {
            true
        }
    }

    fn opened(&self, owner: gpui::WeakEntity<Runtime>, window: &mut Window, cx: &mut App) {
        let previous = self
            .state
            .update(cx, |state, _| state.active.replace(owner.clone()));
        if let Some(previous) =
            previous.filter(|previous| previous.entity_id() != owner.entity_id())
        {
            window.defer(cx, move |window, cx| {
                if let Some(previous) = previous.upgrade() {
                    previous.update(cx, |state, cx| {
                        state.dismiss(TooltipOpenChangeReason::GroupSwitch, window, cx);
                    });
                }
            });
        }
    }

    fn closed(&self, owner: EntityId, window: &mut Window, cx: &mut App) {
        let pending = self.state.update(cx, |state, cx| {
            if state
                .pending
                .as_ref()
                .is_some_and(|(pending, _)| pending.entity_id() == owner)
            {
                state.pending = None;
            }
            if !state
                .active
                .as_ref()
                .is_some_and(|active| active.entity_id() == owner)
            {
                return None;
            }
            state.active = None;
            state.last_closed = Some(cx.background_executor().now());
            state.pending.take()
        });
        if let Some((pending, reason)) = pending {
            window.defer(cx, move |window, cx| {
                if let Some(pending) = pending.upgrade() {
                    pending.update(cx, |state, cx| {
                        if !state.disabled && (state.trigger_hovered || state.keyboard_focused) {
                            state.request(Request::Open(reason), window, cx);
                        }
                    });
                }
            });
        }
    }
}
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
    pointer_enabled: bool,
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
    trigger_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    cursor_axis: Option<TooltipCursorAxis>,
    cursor: Option<gpui::Point<Pixels>>,
    group: Option<TooltipGroup>,
    identity: gpui::WeakEntity<Self>,
    popup: Option<PopupHandle>,
    clock_origin: Instant,
    subscriptions: Vec<Subscription>,
    change: Option<OpenChange>,
    open_condition: Option<OpenCondition>,
    open_condition_active: bool,
}
impl Runtime {
    fn request(&self, request: Request, window: &mut Window, cx: &mut App) {
        #[cfg(test)]
        tests::record_runtime("request", self, window, cx);
        let (open, reason) = match request {
            Request::Open(reason) => (true, reason),
            Request::Close(reason) => (false, reason),
        };
        if open != self.open
            && (!open || !self.disabled)
            && (!open
                || self
                    .open_condition
                    .as_ref()
                    .is_none_or(|condition| condition(window, cx)))
            && (!matches!(request, Request::Open(TooltipOpenChangeReason::Hover))
                || self.pointer_enabled
                || self.keyboard_focused)
            && let Some(change) = &self.change
        {
            if open
                && let Some(group) = &self.group
                && !group.request_open(self.identity.clone(), reason, window, cx)
            {
                return;
            }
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
                #[cfg(test)]
                tests::record_runtime("focus", state, window, cx);
                if !state.disabled && window.last_input_was_keyboard() {
                    if state.cursor.take().is_some() {
                        cx.notify();
                    }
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
        if !self.open
            || self.disabled
            || !self.pointer_enabled
            || self.keyboard_focused
            || self.suppressed
        {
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
        #[cfg(test)]
        tests::record_runtime(
            if hovered { "hover-enter" } else { "hover-exit" },
            self,
            window,
            cx,
        );
        if !self.pointer_enabled {
            self.trigger_hovered = false;
            return;
        }
        self.trigger_hovered = hovered;
        self.pending = None;
        if hovered {
            let cursor = Some(window.mouse_position());
            if self.cursor != cursor {
                self.cursor = cursor;
                if self.open && self.cursor_axis.is_some() {
                    cx.notify();
                }
            }
            self.cancel_intent();
            if !self.disabled && !self.suppressed && !self.open {
                let delay = self
                    .group
                    .as_ref()
                    .map_or(self.open_delay, |group| group.delay(self.open_delay, cx));
                self.schedule(
                    Request::Open(TooltipOpenChangeReason::Hover),
                    delay,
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
        if !self.pointer_enabled {
            self.content_hovered = false;
            return;
        }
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
enum TooltipTrigger {
    Button(Button),
    Passive(gpui::Stateful<Div>),
    FocusedPassive { element: gpui::Stateful<Div>, focus: FocusHandle, owner: SharedString },
    NativeOwner { element: gpui::Stateful<Div>, focus: FocusHandle, owner: SharedString },
    Link { link: Link, focus: FocusHandle },
}
impl TooltipTrigger {
    fn focus_handle(&self) -> Option<FocusHandle> {
        match self {
            Self::Button(button) => button.control.focus.clone(),
            Self::Passive(_) => None,
            Self::FocusedPassive { focus, .. } | Self::NativeOwner { focus, .. } => Some(focus.clone()),
            Self::Link { focus, .. } => Some(focus.clone()),
        }
    }
    fn description_owner(&self) -> Option<SharedString> {
        match self { Self::FocusedPassive { owner, .. } | Self::NativeOwner { owner, .. } => Some(owner.clone()), _ => None }
    }
    fn disabled(&self) -> bool {
        match self {
            Self::Button(button) => button.control.disabled,
            Self::Passive(_) | Self::FocusedPassive { .. } | Self::NativeOwner { .. } => false,
            Self::Link { link, .. } => link.is_disabled(),
        }
    }
    fn prepare(
        self,
        focus: &FocusHandle,
        state: gpui::WeakEntity<Runtime>,
        description: Option<SharedString>,
    ) -> Self {
        match self {
            Self::FocusedPassive { element, focus, owner } => Self::FocusedPassive { element, focus, owner },
            Self::NativeOwner { element, focus, owner } => Self::NativeOwner { element, focus, owner },
            Self::Passive(mut element) => {
                if let Some(description) = description {
                    element = element.aria_described_by(description);
                }
                Self::Passive(element)
            }
            Self::Button(mut button) => {
                let activation = button.control.activation.take();
                button.control =
                    button
                        .control
                        .track_focus(focus)
                        .on_click(move |event, window, cx| {
                            if let Some(activation) = &activation {
                                activation(event, window, cx);
                            }
                            if let Some(state) = state.upgrade() {
                                state.update(cx, |state, cx| {
                                    state.dismiss(TooltipOpenChangeReason::TriggerPress, window, cx)
                                });
                            }
                        });
                if let Some(description) = description {
                    button.control.element = button.control.element.aria_described_by(description);
                }
                Self::Button(button)
            }
            Self::Link { link, .. } => {
                let tab_stop = link
                    .tracked_focus_handle()
                    .map_or_else(|| link.is_tab_stop(), |tracked| tracked.tab_stop);
                let focus = focus.clone().tab_stop(tab_stop);
                let mut link = link.track_focus(&focus).on_click(move |_, window, cx| {
                    if let Some(state) = state.upgrade() {
                        state.update(cx, |state, cx| {
                            state.dismiss(TooltipOpenChangeReason::TriggerPress, window, cx)
                        });
                    }
                });
                if let Some(description) = description {
                    link = link.aria_described_by(description);
                }
                Self::Link { link, focus }
            }
        }
    }
}
impl Styled for TooltipTrigger {
    fn style(&mut self) -> &mut StyleRefinement {
        match self {
            Self::Button(button) => button.style(),
            Self::Link { link, .. } => link.style(),
            Self::Passive(element) | Self::FocusedPassive { element, .. } | Self::NativeOwner { element, .. } => element.style(),
        }
    }
}
impl InteractiveElement for TooltipTrigger {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        match self {
            Self::Button(button) => button.control.element.interactivity(),
            Self::Link { link, .. } => link.interactivity(),
            Self::Passive(element) | Self::FocusedPassive { element, .. } | Self::NativeOwner { element, .. } => element.interactivity(),
        }
    }
}
impl StatefulInteractiveElement for TooltipTrigger {}
impl RenderOnce for TooltipTrigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        match self {
            Self::Button(button) => button.into_any_element(),
            Self::Link { link, .. } => link.into_any_element(),
            Self::Passive(element) | Self::FocusedPassive { element, .. } | Self::NativeOwner { element, .. } => element.into_any_element(),
        }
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
    trigger: Option<TooltipTrigger>,
    actions: Option<TooltipActions>,
    content: Option<Div>,
    description: Option<SharedString>,
    position: PopupPositionOptions,
    open_delay: Duration,
    close_delay: Duration,
    change: Option<OpenChange>,
    motion: Option<PopupMotion>,
    group: Option<TooltipGroup>,
    cursor_axis: Option<TooltipCursorAxis>,
    open_condition: Option<OpenCondition>,
    window_anchor: Option<Bounds<Pixels>>,
    trigger_hover: Option<TriggerHover>,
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
            actions: None,
            content: None,
            description: None,
            position: PopupPositionOptions {
                min_anchor_width: None,
                side: PopupSide::Top,
                align: PopupAlign::Center,
                side_offset: px(0.),
                align_offset: px(0.),
                collision_padding: gpui::Edges::all(px(0.)),
                side_collision: PopupAxisCollision::Flip,
                align_collision: PopupAxisCollision::Shift,
            },
            open_delay: Duration::from_millis(600),
            close_delay: Duration::ZERO,
            change: None,
            motion: None,
            group: None,
            cursor_axis: None,
            open_condition: None,
            window_anchor: None,
            trigger_hover: None,
        }
    }
    pub(crate) fn into_preview_card(mut self) -> Self {
        self.kind = HoverPopupKind::PreviewCard;
        self.position.side = PopupSide::Bottom;
        self.position.collision_padding = gpui::Edges::all(px(5.));
        self.close_delay = Duration::from_millis(300);
        self
    }
    /// Configures presentation motion without changing hover or focus behavior.
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.motion = Some(motion);
        self
    }
    /// Shares hover timing and interaction-driven switching within this window.
    pub fn group(mut self, group: &TooltipGroup) -> Self {
        self.group = Some(group.clone());
        self
    }
    /// Follows measured pointer movement along one axis without changing trigger ownership.
    pub fn follow_cursor(mut self, axis: TooltipCursorAxis) -> Self {
        self.cursor_axis = Some(axis);
        self
    }
    /// Positions content at explicit window coordinates while preserving the
    /// native trigger's existing input, focus, accessibility and close policy.
    pub fn window_anchor(mut self, bounds: Bounds<Pixels>) -> Self {
        self.window_anchor = Some(bounds);
        self
    }
    /// Observes the existing trigger's pointer-presence fact without installing
    /// a second GPUI hover listener or taking over its input ownership.
    pub fn on_trigger_hover(mut self, change: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.trigger_hover = Some(Rc::new(change));
        self
    }
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.trigger = Some(TooltipTrigger::Button(trigger));
        self
    }
    /// Describes a native link without replacing its URL or its activation callbacks.
    /// A new focus binding inherits the link's declared Tab policy; an existing
    /// tracked handle keeps its effective Tab policy.
    pub fn trigger_link(mut self, link: Link, focus: &FocusHandle) -> Self {
        self.trigger = Some(TooltipTrigger::Link {
            link,
            focus: focus.clone(),
        });
        self
    }
    /// Describes display-only content without introducing a focus or activation owner.
    /// The content retains its existing accessibility role and relations.
    pub fn passive_trigger(mut self, content: gpui::Stateful<Div>) -> Self {
        self.trigger = Some(TooltipTrigger::Passive(content));
        self
    }
    /// Describes an already-rendered interactive owner without replacing its role,
    /// activation, focus binding or tab policy. The ID must identify the real control.
    pub fn focused_passive_trigger(mut self, content: gpui::Stateful<Div>, focus: &FocusHandle, owner: impl Into<SharedString>) -> Self {
        self.trigger = Some(TooltipTrigger::FocusedPassive { element: content, focus: focus.clone(), owner: owner.into() });
        self
    }
    /// Keeps a crate-owned native input as the layout root. That owner supplies
    /// its hover fact observer and reserves its border-box prepaint observer.
    pub(crate) fn native_owner_trigger(mut self, element: gpui::Stateful<Div>, focus: &FocusHandle, owner: impl Into<SharedString>) -> Self {
        self.trigger = Some(TooltipTrigger::NativeOwner { element, focus: focus.clone(), owner: owner.into() });
        self
    }
    /// Registers this mounted owner with a trigger-activation capability.
    pub fn actions(mut self, actions: &TooltipActions) -> Self {
        self.actions = Some(actions.clone());
        self
    }
    /// Restricts the popup's visibility without disabling its native trigger.
    /// Re-evaluated for hover and focus requests, including delayed requests.
    pub fn open_when(mut self, condition: impl Fn(&Window, &App) -> bool + 'static) -> Self {
        self.open_condition = Some(Rc::new(condition));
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
        let trigger = self.trigger.take().expect("Tooltip requires a trigger");
        let provided_focus = trigger.focus_handle();
        let description_owner = trigger.description_owner();
        let state = window.use_keyed_state((self.id.clone(), "tooltip-state"), cx, |window, cx| {
            let focus = provided_focus.clone().unwrap_or_else(|| cx.focus_handle());
            let mut state = Runtime {
                kind: self.kind,
                focus: focus.clone(),
                open: false,
                disabled: false,
                pointer_enabled: true,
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
                trigger_bounds: Rc::new(Cell::new(None)),
                cursor_axis: None,
                cursor: None,
                group: None,
                identity: cx.entity().downgrade(),
                popup: None,
                clock_origin: cx.background_executor().now(),
                subscriptions: Vec::new(),
                change: None,
                open_condition: None,
                open_condition_active: true,
            };
            cx.on_release(|state: &mut Runtime, cx| {
                if let Some(group) = state.group.take() {
                    let identity = state.identity.entity_id();
                    let handle = group.window;
                    cx.defer(move |cx| {
                        let _ =
                            handle.update(cx, |_, window, cx| group.closed(identity, window, cx));
                    });
                }
            })
            .detach();
            state.bind_focus(focus, window, cx);
            state
        });
        if let Some(actions) = &self.actions { actions.attach(&state, window); }
        let focus = provided_focus.unwrap_or_else(|| state.read(cx).focus.clone());
        let disabled =
            self.disabled || trigger.disabled() || crate::fieldset::controls_disabled(window);
        if let Some(group) = &self.group {
            assert_eq!(
                group.window,
                window.window_handle(),
                "TooltipGroup belongs to another window"
            );
            assert!(
                self.kind == HoverPopupKind::Tooltip,
                "PreviewCard cannot join a TooltipGroup"
            );
        }
        let pointer_enabled = !window.are_pointer_events_disabled();
        let (request_disabled, request_pointer_close) = state.update(cx, |state, cx| {
            state.open_condition = self.open_condition.clone();
            let condition = state
                .open_condition
                .as_ref()
                .is_none_or(|condition| condition(window, cx));
            let became_allowed = condition && !state.open_condition_active;
            state.open_condition_active = condition;
            let request_disabled =
                self.open && ((!condition) || (disabled && (!state.disabled || !state.open)));
            let request_pointer_close = !pointer_enabled
                && state.pointer_enabled
                && self.open
                && !state.keyboard_focused
                && !state.has_active_descendant()
                && (state.trigger_hovered || state.content_hovered || state.corridor.is_some());
            state.pointer_enabled = pointer_enabled;
            if !pointer_enabled {
                state.cancel_intent();
                state.trigger_hovered = false;
                state.content_hovered = false;
                state.cursor = None;
                if !state.keyboard_focused {
                    state.pending = None;
                }
            }
            if state.focus != focus || state.kind != self.kind {
                state.kind = self.kind;
                state.bind_focus(focus.clone(), window, cx);
            }
            let group_changed = state.group.as_ref().map(|group| group.state.entity_id())
                != self.group.as_ref().map(|group| group.state.entity_id());
            if state.open
                && (!self.open || group_changed)
                && let Some(group) = &state.group
            {
                group.closed(state.identity.entity_id(), window, cx);
            }
            if self.open
                && (!state.open || group_changed)
                && let Some(group) = &self.group
            {
                group.opened(state.identity.clone(), window, cx);
            }
            state.group = self.group.clone();
            state.cursor_axis = self.cursor_axis;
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
            if became_allowed && !state.open && !state.disabled && !state.suppressed {
                if state.keyboard_focused {
                    state.request(Request::Open(TooltipOpenChangeReason::Focus), window, cx);
                } else if state.trigger_hovered {
                    state.hover_trigger(true, window, cx);
                }
            }
            (request_disabled, request_pointer_close)
        });
        #[cfg(test)]
        tests::record_runtime("render", state.read(cx), window, cx);
        if request_pointer_close && !request_disabled {
            let weak = state.downgrade();
            window.defer(cx, move |window, cx| {
                if let Some(state) = weak.upgrade() {
                    state.update(cx, |state, cx| {
                        if !state.pointer_enabled
                            && !state.keyboard_focused
                            && !state.has_active_descendant()
                        {
                            state.request(
                                Request::Close(TooltipOpenChangeReason::Hover),
                                window,
                                cx,
                            );
                        }
                    });
                }
            });
        }
        if request_disabled {
            let weak = state.downgrade();
            window.defer(cx, move |window, cx| {
                if let Some(state) = weak.upgrade() {
                    state.update(cx, |state, cx| {
                        if state.disabled
                            || !state
                                .open_condition
                                .as_ref()
                                .is_none_or(|condition| condition(window, cx))
                        {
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
        popup.configure_presentation(self.motion.clone(), None, window, cx);
        let exit = match &self.motion {
            Some(motion) if !cx.reduce_motion() => PopupExit::Timed(motion.exit.duration),
            _ => PopupExit::Immediate,
        };
        state.update(cx, |state, _| state.popup = Some(popup.clone()));
        let dismiss = state.downgrade();
        popup.synchronize_with_focus(
            if self.open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            exit,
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
        let description =
            (self.open && self.kind == HoverPopupKind::Tooltip).then(|| tooltip_id.clone());
        let trigger = trigger.prepare(&focus, state.downgrade(), description);
        let measured = popup.clone();
        let measured_state = state.downgrade();
        let explicit_anchor = self.window_anchor;
        let moved = state.downgrade();
        let trigger_hover = self.trigger_hover.clone();
        let trigger = trigger
            .on_mouse_move(move |event, _, cx| {
                if let Some(state) = moved.upgrade() {
                    state.update(cx, |state, cx| {
                        if state.cursor_axis.is_some()
                            && state.trigger_hovered
                            && state.cursor != Some(event.position)
                        {
                            state.cursor = Some(event.position);
                            if state.open {
                                cx.notify();
                            }
                        }
                    });
                }
            })
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_hover(move |hovered, window, cx| {
                if let Some(change) = &trigger_hover { change(*hovered, window, cx); }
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
        let observe = move |bounds, window: &mut Window, cx: &mut App| {
            #[cfg(test)]
            tests::record_bounds(bounds, cx);
            measured.measure_trigger(bounds, window);
            if let Some(anchor) = explicit_anchor { measured.set_window_anchor(anchor); }
            if let Some(state) = measured_state.upgrade() {
                let full = window.element_to_window(bounds);
                state.update(cx, |state, _| {
                    state.trigger_bounds.set(Some(full));
                    if explicit_anchor.is_none()
                        && let (Some(axis), Some(cursor)) = (state.cursor_axis, state.cursor) {
                        let mut anchor = full;
                        match axis {
                            TooltipCursorAxis::Horizontal => {
                                anchor.origin.x += cursor.x - full.center().x
                            }
                            TooltipCursorAxis::Vertical => {
                                anchor.origin.y += cursor.y - full.center().y
                            }
                        }
                        measured.set_window_anchor(anchor);
                    }
                });
            }
        };
        let mut root = match trigger {
            TooltipTrigger::NativeOwner { mut element, .. } => {
                element.style().refine(self.element.style());
                element.on_prepainted(observe)
            }
            trigger => self.element.id(self.id).child(ObserveBounds::new(trigger, observe)),
        };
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
            if self.open && self.kind == HoverPopupKind::Tooltip {
                if let Some(owner) = description_owner { content = content.accessibility_description_for(owner); }
            }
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
                    trigger_bounds: state.read(cx).trigger_bounds.clone(),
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
    trigger_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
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
        let mut geometry = *window
            .element_context::<PopupGeometry>()
            .expect("hover surface requires resolved popup geometry");
        geometry.anchor = self
            .trigger_bounds
            .get()
            .expect("hover surface requires measured trigger bounds");
        self.geometry.set(Some(geometry));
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
        pointer_enabled: bool,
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
            let mut root = div().w_full().h_full().pointer_events(self.pointer_enabled);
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
                pointer_enabled: true,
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
            pointer_enabled: true,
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
                pointer_enabled: true,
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
            pointer_enabled: true,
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

    #[gpui::test]
    fn ancestor_pointer_suppression_preserves_an_active_preview_descendant(
        cx: &mut TestAppContext,
    ) {
        let geometry = Rc::new(Cell::new(None));
        let (view, cx) = cx.add_window_view(|_, cx| Harness {
            kind: HoverPopupKind::PreviewCard,
            open: true,
            accept: true,
            shown: true,
            disabled: false,
            pointer_enabled: true,
            scale: 1.,
            gap: px(40.),
            side: PopupSide::Bottom,
            top: px(200.),
            nested: true,
            unrelated: false,
            requests: 0,
            trigger: cx.focus_handle(),
            geometry: geometry.clone(),
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        draw(cx);
        cx.simulate_mouse_move(
            geometry.get().unwrap().anchor.center(),
            None,
            Modifiers::default(),
        );
        draw(cx);
        cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
        advance(cx, Duration::from_millis(350));
        assert!(view.read_with(cx, |state, _| state.open));
        cx.update(|window, cx| assert!(!view.read(cx).trigger.is_focused(window)));
        view.update(cx, |state, cx| {
            state.pointer_enabled = false;
            cx.notify();
        });
        draw(cx);
        advance(cx, Duration::from_millis(350));
        assert!(view.read_with(cx, |state, _| state.open));
        assert_eq!(view.read_with(cx, |state, _| state.requests), 0);
    }
}
