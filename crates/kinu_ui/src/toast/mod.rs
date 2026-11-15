mod manager;
mod stack;
pub use manager::{
    ToastAction, ToastActionBehavior, ToastDismissReason, ToastId, ToastKind, ToastManager,
    ToastManagerError, ToastMessage, ToastMotion, ToastPriority, ToastSwipeDirection,
};
pub use stack::{ToastAppearance, ToastGlyph, ToastStack};

use gpui::{
    App, Context, Div, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, StyleRefinement,
    Styled, Subscription, Task, WeakEntity, WeakFocusHandle, Window, WindowId, div,
};
use std::{
    cell::RefCell,
    fmt,
    rc::Rc,
    time::{Duration, Instant},
};

/// The lifetime of a toast while the user is not interacting with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTimeout {
    After(Duration),
    Persistent,
}
/// The interaction requesting closure of an application-owned toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastOpenChangeReason {
    Timeout,
    Programmatic,
}
type OpenChange = Rc<dyn Fn(bool, ToastOpenChangeReason, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastActionError {
    NotMounted,
    WrongWindow,
}
impl fmt::Display for ToastActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotMounted => f.write_str("toast action requires a mounted Toast owner"),
            Self::WrongWindow => f.write_str("toast action was invoked in another window"),
        }
    }
}
impl std::error::Error for ToastActionError {}
struct ActionTarget {
    window: WindowId,
    state: WeakEntity<Runtime>,
}
/// Application-owned actions targeting one mounted toast without retaining it.
#[derive(Clone)]
pub struct ToastActions(Rc<RefCell<Option<ActionTarget>>>);
impl ToastActions {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(None)))
    }
    pub fn close(&self, window: &mut Window, cx: &mut App) -> Result<(), ToastActionError> {
        let state = {
            let target = self.0.borrow();
            let target = target.as_ref().ok_or(ToastActionError::NotMounted)?;
            if target.window != window.window_handle().window_id() {
                return Err(ToastActionError::WrongWindow);
            }
            target.state.upgrade().ok_or(ToastActionError::NotMounted)?
        };
        request_close(&state, ToastOpenChangeReason::Programmatic, window, cx);
        Ok(())
    }
}
struct Runtime {
    open: bool,
    timeout: ToastTimeout,
    remaining: Option<Duration>,
    started: Option<Instant>,
    timer: Option<Task<()>>,
    generation: u64,
    expired: bool,
    hovered: bool,
    focused: bool,
    active: bool,
    stack_paused: bool,
    focus: FocusHandle,
    previous_focus: Option<WeakFocusHandle>,
    change: Option<OpenChange>,
    subscriptions: Vec<Subscription>,
}
impl Runtime {
    fn paused(&self) -> bool {
        self.hovered || self.focused || self.stack_paused || !self.active
    }
    fn stop_timer(&mut self, cx: &App) {
        self.generation = self.generation.wrapping_add(1);
        self.timer = None;
        if let (Some(started), Some(remaining)) = (self.started.take(), self.remaining) {
            self.remaining = Some(
                remaining.saturating_sub(
                    cx.background_executor()
                        .now()
                        .saturating_duration_since(started),
                ),
            );
        }
    }
    fn resume(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open || self.paused() || self.expired || self.timer.is_some() {
            return;
        }
        let Some(remaining) = self.remaining else {
            return;
        };
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.started = Some(cx.background_executor().now());
        self.timer = Some(cx.spawn_in(window, async move |state, cx| {
            cx.background_executor().timer(remaining).await;
            let Ok(change) = state.update_in(cx, |state, _, _| {
                if state.generation != generation || !state.open || state.paused() {
                    return None;
                }
                state.timer = None;
                state.started = None;
                state.remaining = Some(Duration::ZERO);
                state.expired = true;
                state.change.clone()
            }) else {
                return;
            };
            if let Some(change) = change {
                // The controlled callback may call actions again, so release the runtime borrow first.
                let _ = cx.update(|window, cx| {
                    change(false, ToastOpenChangeReason::Timeout, window, cx);
                    window.refresh();
                });
            }
        }));
    }
    fn refresh_timer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open || self.paused() {
            self.stop_timer(cx);
        } else {
            self.resume(window, cx);
        }
    }
    fn synchronize(
        &mut self,
        open: bool,
        timeout: ToastTimeout,
        change: Option<OpenChange>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entering = open && !self.open;
        let closing = !open && self.open;
        if entering || timeout != self.timeout {
            self.stop_timer(cx);
            self.remaining = match timeout {
                ToastTimeout::After(duration) => Some(duration),
                ToastTimeout::Persistent => None,
            };
            self.expired = false;
        }
        if entering {
            self.previous_focus = window.focused(cx).as_ref().map(FocusHandle::downgrade);
            self.hovered = false;
            self.focused = false;
        }
        if closing {
            self.stop_timer(cx);
            self.hovered = false;
            self.focused = false;
            if self.focus.contains_focused(window, cx) {
                let origin = window.focused(cx).as_ref().map(FocusHandle::downgrade);
                let previous = self.previous_focus.take();
                window.defer(cx, move |window, cx| {
                    if window.focused(cx).as_ref().map(FocusHandle::downgrade) != origin {
                        return;
                    }
                    let target = previous
                        .and_then(|target| target.upgrade())
                        .filter(|target| {
                            window
                                .first_in_focus_order(std::slice::from_ref(target))
                                .is_some()
                        });
                    if let Some(target) = target {
                        target.focus(window, cx);
                    } else {
                        window.blur(cx);
                    }
                });
            }
        }
        self.open = open;
        self.timeout = timeout;
        self.change = change;
        self.active = window.is_window_active();
        self.refresh_timer(window, cx);
    }
}
fn request_close(
    state: &Entity<Runtime>,
    reason: ToastOpenChangeReason,
    window: &mut Window,
    cx: &mut App,
) {
    let change = state.update(cx, |state, cx| {
        if !state.open {
            return None;
        }
        state.stop_timer(cx);
        state.change.clone()
    });
    if let Some(change) = change {
        change(false, reason, window, cx);
        window.refresh();
    }
}

/// A controlled nonmodal notification. Its content never takes focus on appearance.
#[derive(IntoElement)]
pub struct Toast {
    id: ElementId,
    open: bool,
    element: Div,
    content: Option<Div>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    timeout: ToastTimeout,
    actions: Option<ToastActions>,
    change: Option<OpenChange>,
    stack: Option<StackItemState>,
}
pub(crate) struct StackItemState {
    pub paused: bool,
    pub closing: bool,
    pub focus_style: StyleRefinement,
    pub priority: ToastPriority,
    pub viewport_focused: bool,
}
impl Toast {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            id: id.into(),
            open,
            element: div(),
            content: None,
            title: None,
            description: None,
            timeout: ToastTimeout::After(Duration::from_secs(5)),
            actions: None,
            change: None,
            stack: None,
        }
    }
    pub fn content(mut self, content: Div) -> Self {
        self.content = Some(content);
        self
    }
    pub(crate) fn stack_state(mut self, state: StackItemState) -> Self {
        self.stack = Some(state);
        self
    }
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
    pub fn timeout(mut self, timeout: ToastTimeout) -> Self {
        self.timeout = timeout;
        self
    }
    pub fn actions(mut self, actions: ToastActions) -> Self {
        self.actions = Some(actions);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, ToastOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}
impl Styled for Toast {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl RenderOnce for Toast {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            (self.id.clone(), "toast-state"),
            cx,
            |window, cx: &mut Context<Runtime>| {
                let focus = cx.focus_handle().tab_stop(false);
                let mut state = Runtime {
                    open: false,
                    timeout: ToastTimeout::Persistent,
                    remaining: None,
                    started: None,
                    timer: None,
                    generation: 0,
                    expired: false,
                    hovered: false,
                    focused: false,
                    active: window.is_window_active(),
                    stack_paused: false,
                    focus: focus.clone(),
                    previous_focus: None,
                    change: None,
                    subscriptions: Vec::new(),
                };
                state.subscriptions = vec![
                    cx.on_focus_in(&focus, window, |state, window, cx| {
                        state.focused = true;
                        state.refresh_timer(window, cx);
                    }),
                    cx.on_focus_out(&focus, window, |state, _, window, cx| {
                        state.focused = false;
                        state.refresh_timer(window, cx);
                    }),
                    cx.observe_window_activation(window, |state, window, cx| {
                        state.active = window.is_window_active();
                        state.refresh_timer(window, cx);
                    }),
                ];
                state
            },
        );
        state.update(cx, |state, cx| {
            state.stack_paused = self.stack.as_ref().is_some_and(|stack| stack.paused);
            state.synchronize(self.open, self.timeout, self.change, window, cx)
        });
        if let Some(actions) = &self.actions {
            *actions.0.borrow_mut() = Some(ActionTarget {
                window: window.window_handle().window_id(),
                state: state.downgrade(),
            });
        }
        if !self.open && !self.stack.as_ref().is_some_and(|stack| stack.closing) {
            return div().id(self.id);
        }
        let focus = state.read(cx).focus.clone().tab_stop(self.stack.is_some());
        let content_id: SharedString = format!("toast-{:?}-content", state.entity_id()).into();
        let mut content = self
            .content
            .expect("Toast requires a content Div")
            .id((self.id.clone(), "content"))
            .role(if let Some(stack) = &self.stack {
                if stack.priority == ToastPriority::High {
                    Role::AlertDialog
                } else {
                    Role::Dialog
                }
            } else {
                Role::Status
            })
            .accessibility_id(content_id)
            .track_focus(&focus)
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .on_hover(move |hovered, window, cx| {
                state.update(cx, |state, cx| {
                    state.hovered = *hovered;
                    state.refresh_timer(window, cx);
                });
            });
        if let Some(stack) = &self.stack {
            content = content.focus_visible(|_| stack.focus_style.clone());
        }
        if let Some(title) = self.title {
            content = content.aria_label(title);
        }
        if let Some(description) = self.description {
            content = content.aria_description(description);
        }
        let content = if self.stack.is_some() {
            content.into_any_element()
        } else {
            crate::live_region::LiveRegion(content, gpui::accesskit::Live::Polite)
                .into_any_element()
        };
        let content =
            if self.stack.as_ref().is_some_and(|stack| {
                stack.priority == ToastPriority::High && !stack.viewport_focused
            }) {
                crate::DecorativeElement::new(content).into_any_element()
            } else {
                content
            };
        self.element
            .id(self.id)
            .child(crate::collapsible::PanelElement {
                element: content,
                open: self.open,
            })
    }
}

#[cfg(test)]
mod tests;
