use super::parts::{
    PopoverClosePress, PopoverContext, PopoverFocusTarget, PopoverPopup, PopoverPositioner,
    PopoverTrigger, Surface,
};
use crate::{
    DisabledFocus,
    popup::{
        PopupDismissReason, PopupExit, PopupFocusOptions, PopupFocusPolicy, PopupFocusTarget,
        PopupHandle, PopupModality, PopupMotion, PopupMotionAxes, PopupTabDirection, PopupVisibility,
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
    trigger_focus: Option<gpui::FocusHandle>,
    trigger_suffix: Option<gpui::AnyElement>,
    trigger_frame: Option<Box<dyn FnOnce(gpui::AnyElement) -> Div>>,
    trigger_frame_with_suffix: Option<Box<dyn FnOnce(gpui::AnyElement, Option<gpui::AnyElement>) -> Div>>,
    positioner: PopoverPositioner,
    popup: Option<PopoverPopup>,
    motion: Option<PopupMotion>,
    motion_axes: PopupMotionAxes,
    on_open_change: Option<OpenChange>,
}
impl Popover {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            id: id.into(),
            element: div(),
            open,
            trigger: None,
            trigger_focus: None,
            trigger_suffix: None,
            trigger_frame: None,
            trigger_frame_with_suffix: None,
            positioner: PopoverPositioner::new(),
            popup: None,
            motion: None,
            motion_axes: PopupMotionAxes::Both,
            on_open_change: None,
        }
    }
    pub fn trigger(mut self, trigger: PopoverTrigger) -> Self {
        self.trigger = Some(trigger);
        self
    }
    /// Uses the caller-owned focus handle for the trigger and popup focus return.
    pub fn trigger_focus(mut self, focus: gpui::FocusHandle) -> Self {
        self.trigger_focus = Some(focus);
        self
    }
    /// Adds a sibling control within the trigger's anchor and input ownership region.
    pub fn trigger_suffix(mut self, suffix: impl IntoElement) -> Self {
        self.trigger_suffix = Some(suffix.into_any_element());
        self
    }
    /// Arranges a prepared trigger and companion controls within one measured ownership region.
    pub fn trigger_frame(mut self, render: impl FnOnce(gpui::AnyElement) -> Div + 'static) -> Self {
        self.trigger_frame = Some(Box::new(render));
        self
    }
    /// Arranges a visual frame while only the trigger and explicit suffix own popup input.
    /// The placement anchor remains the trigger's own border box.
    pub fn trigger_frame_with_suffix(mut self, render: impl FnOnce(gpui::AnyElement, Option<gpui::AnyElement>) -> Div + 'static) -> Self {
        self.trigger_frame_with_suffix = Some(Box::new(render));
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
    /// Configures surface presentation while the popup layer owns its lifetime.
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.motion = Some(motion);
        self
    }
    /// Restricts visual scaling to selected axes without changing popup layout.
    pub fn motion_axes(mut self, axes: PopupMotionAxes) -> Self {
        self.motion_axes = axes;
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
        let focus = self.trigger_focus.unwrap_or_else(|| state.read(cx).clone());
        let popup_id: SharedString = format!("popover-{:?}-popup", state.entity_id()).into();
        window.retain_a11y_owner(popup_id.clone(), &state);
        let handle = PopupHandle::for_element((self.id.clone(), "popup").into(), window, cx);
        handle.configure_presentation(self.motion.clone(), None, window, cx);
        handle.configure_motion_axes(self.motion_axes);
        let exit = if cx.reduce_motion() {
            PopupExit::Immediate
        } else {
            self.motion.as_ref().map_or(PopupExit::Immediate, |motion| {
                PopupExit::Timed(motion.exit.duration)
            })
        };
        let open = self.open;
        let surface = self.popup.take().expect("Popover requires a PopoverPopup");
        let dismiss = self.on_open_change.clone();
        handle.synchronize_with_focus(
            if open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            exit,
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
        let caller_activation = trigger.activation.take();
        trigger = trigger.on_click(move |event, window, cx| {
            if let Some(activate) = &caller_activation {
                activate(event, window, cx);
            }
            if window.default_prevented() {
                return;
            }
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
            .aria_controls(popup_id.clone());
        assert!(self.trigger_frame.is_none() || self.trigger_frame_with_suffix.is_none(), "Popover accepts one trigger frame presentation");
        assert!(self.trigger_frame.is_none() || self.trigger_suffix.is_none(), "Popover trigger_frame owns companion controls; do not also set trigger_suffix");
        if self.trigger_frame_with_suffix.is_some() || self.trigger_suffix.is_none() && self.trigger_frame.is_none() {
            trigger.element = trigger.element.on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window));
        }
        let trigger = trigger.render(DisabledFocus::RetainCurrent, window, cx).into_any_element();
        let trigger = if let Some(render) = self.trigger_frame_with_suffix {
            let suffix = self.trigger_suffix.map(|suffix| {
                let measured = handle.clone();
                div().child(suffix)
                    .on_prepainted(move |bounds, window, _| measured.measure_trigger_companion(bounds, window))
                    .into_any_element()
            });
            render(trigger, suffix).into_any_element()
        } else if let Some(render) = self.trigger_frame {
            let measured = handle.clone();
            render(trigger)
                .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window))
                .into_any_element()
        } else if let Some(suffix) = self.trigger_suffix {
            let measured = handle.clone();
            div().flex().items_center().child(trigger).child(suffix)
                .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window))
                .into_any_element()
        } else {
            trigger
        };
        let mut root = self.element.id(self.id).child(trigger);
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
