use super::parts::{
    PopoverClosePress, PopoverContext, PopoverFocusTarget, PopoverPopup, PopoverPositioner,
    PopoverTrigger, Surface,
};
use crate::{
    DisabledFocus,
    popup::{
        PopupDismissReason, PopupExit, PopupFocusOptions, PopupFocusPolicy, PopupFocusTarget,
        PopupHandle, PopupModality, PopupTabDirection, PopupVisibility,
    },
};
use gpui::{
    App, Div, ElementContextScope, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window,
    div,
};
use std::rc::Rc;

/// The interaction that requested a change to an application-owned open value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopoverOpenChangeReason {
    TriggerPress,
    ClosePress,
    Dismiss(PopupDismissReason),
}
type OpenChange = Rc<dyn Fn(bool, PopoverOpenChangeReason, &mut Window, &mut App)>;

impl From<PopoverFocusTarget> for PopupFocusTarget {
    fn from(target: PopoverFocusTarget) -> Self {
        match target {
            PopoverFocusTarget::Default => Self::Default,
            PopoverFocusTarget::None => Self::None,
            PopoverFocusTarget::Handle(handle) => Self::Handle(handle.downgrade()),
        }
    }
}

/// A controlled nonmodal popup anchored to a single button.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    element: Div,
    open: bool,
    trigger: Option<PopoverTrigger>,
    positioner: PopoverPositioner,
    popup: Option<PopoverPopup>,
    on_open_change: Option<OpenChange>,
}
impl Popover {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            id: id.into(),
            element: div(),
            open,
            trigger: None,
            positioner: PopoverPositioner::new(),
            popup: None,
            on_open_change: None,
        }
    }
    pub fn trigger(mut self, trigger: PopoverTrigger) -> Self {
        self.trigger = Some(trigger);
        self
    }
    pub fn positioner(mut self, positioner: PopoverPositioner) -> Self {
        self.positioner = positioner;
        self
    }
    pub fn popup(mut self, popup: PopoverPopup) -> Self {
        self.popup = Some(popup);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, PopoverOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(change));
        self
    }
}
impl Styled for Popover {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl RenderOnce for Popover {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state((self.id.clone(), "popover-state"), cx, |_, cx| {
            cx.focus_handle()
        });
        let focus = state.read(cx).clone();
        let popup_id: SharedString = format!("popover-{:?}-popup", state.entity_id()).into();
        window.retain_a11y_owner(popup_id.clone(), &state);
        let handle = PopupHandle::for_element((self.id.clone(), "popup").into(), window, cx);
        let open = self.open;
        let surface = self.popup.take().expect("Popover requires a PopoverPopup");
        let dismiss = self.on_open_change.clone();
        handle.synchronize_with_focus(
            if open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            PopupExit::Immediate,
            PopupModality::NonModal,
            PopupFocusOptions {
                policy: PopupFocusPolicy::TabbableContent,
                initial: surface.initial_focus.into(),
                final_target: surface.final_focus.into(),
            },
            focus.clone(),
            Rc::new(move |reason, window, cx| {
                if open && let Some(change) = &dismiss {
                    let reason = if reason == PopupDismissReason::TriggerPress {
                        PopoverOpenChangeReason::TriggerPress
                    } else if reason == PopupDismissReason::ClosePress {
                        PopoverOpenChangeReason::ClosePress
                    } else {
                        PopoverOpenChangeReason::Dismiss(reason)
                    };
                    change(false, reason, window, cx);
                }
            }),
            None,
            window,
            cx,
        );
        let mut trigger = self
            .trigger
            .take()
            .expect("Popover requires a PopoverTrigger")
            .control
            .track_focus(&focus);
        let trigger_popup = handle.clone();
        let trigger_change = self.on_open_change;
        trigger = trigger.on_click(move |_, window, cx| {
            if open {
                trigger_popup.dismiss(PopupDismissReason::TriggerPress, window, cx);
            } else if let Some(change) = &trigger_change {
                change(true, PopoverOpenChangeReason::TriggerPress, window, cx);
            }
        });
        trigger.element = handle.with_focus_key_context(trigger.element);
        let measured = handle.clone();
        let keyboard = handle.clone();
        trigger.element = trigger.element.on_key_down(move |event, window, cx| {
            let modifiers = event.keystroke.modifiers;
            if modifiers.control || modifiers.platform || modifiers.alt {
                return;
            }
            let consumed = match event.keystroke.key.as_str() {
                "tab" => keyboard.handle_trigger_tab(
                    if modifiers.shift {
                        PopupTabDirection::Backward
                    } else {
                        PopupTabDirection::Forward
                    },
                    window,
                    cx,
                ),
                "escape" if open => {
                    keyboard.dismiss(PopupDismissReason::EscapeKey, window, cx);
                    true
                }
                _ => false,
            };
            if consumed {
                window.prevent_default();
                cx.stop_propagation();
            }
        });
        trigger.element = trigger
            .element
            .role(Role::Button)
            .aria_has_popup(Some(gpui::accesskit::HasPopup::Dialog))
            .aria_expanded(open)
            .aria_controls(popup_id.clone())
            .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window));
        let mut root = self.element.id(self.id).child(trigger.render(
            DisabledFocus::RetainCurrent,
            window,
            cx,
        ));
        if handle.presence().is_present() {
            let close = handle.clone();
            let content = handle.decorate_popup(
                surface
                    .element
                    .role(Role::Dialog)
                    .accessibility_id(popup_id.clone())
                    .on_action(move |_: &PopoverClosePress, window, cx| {
                        close.dismiss(PopupDismissReason::ClosePress, window, cx);
                    }),
            );
            let content = ElementContextScope::new(
                PopoverContext {
                    owner: state.entity_id(),
                    arrow_padding: self.positioner.arrow_padding,
                },
                Surface {
                    element: content,
                    owner: popup_id,
                },
            );
            root = root.child(handle.positioned(self.positioner.options, content));
        }
        root
    }
}
