use crate::{
    Button,
    popup::{
        PopupActions, PopupDismissReason, PopupEdge, PopupExit, PopupFocusOptions,
        PopupFocusPolicy, PopupFocusTarget, PopupHandle, PopupModality, PopupVisibility,
    },
};
use gpui::{
    AnyElement, App, Bounds, Div, Element, ElementId, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, div,
};
use std::rc::Rc;

/// The interaction requesting a change to an application-owned open value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogOpenChangeReason {
    TriggerPress,
    Dismiss(PopupDismissReason),
}
type OpenChange = Rc<dyn Fn(bool, DialogOpenChangeReason, &mut Window, &mut App)>;

#[derive(Clone, Copy)]
enum DialogKind {
    Dialog,
    Alert,
}
impl DialogKind {
    fn role(self) -> Role {
        match self {
            Self::Dialog => Role::Dialog,
            Self::Alert => Role::AlertDialog,
        }
    }
}

pub(crate) enum DialogPlacement {
    Centered,
    Edge {
        edge: PopupEdge,
        displacement: Pixels,
    },
}
pub(crate) type DialogMeasurement = Rc<dyn Fn(&PopupHandle, Bounds<Pixels>, &mut Window, &mut App)>;
pub(crate) struct DialogSurface {
    pub placement: DialogPlacement,
    pub adornment: Option<AnyElement>,
    pub measure: Option<DialogMeasurement>,
}
impl DialogSurface {
    fn centered() -> Self {
        Self {
            placement: DialogPlacement::Centered,
            adornment: None,
            measure: None,
        }
    }
}

/// A controlled modal dialog composed from an ordinary button and content box.
#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    kind: DialogKind,
    element: Div,
    open: bool,
    trigger: Option<Button>,
    content: Option<Div>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    actions: Option<PopupActions>,
    on_open_change: Option<OpenChange>,
    surface: DialogSurface,
}
impl Dialog {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            id: id.into(),
            kind: DialogKind::Dialog,
            element: div(),
            open,
            trigger: None,
            content: None,
            title: None,
            description: None,
            actions: None,
            on_open_change: None,
            surface: DialogSurface::centered(),
        }
    }
    pub(crate) fn modal_surface(mut self, surface: DialogSurface) -> Self {
        self.surface = surface;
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
    /// Sets the dialog's accessible name independently of its visible content.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }
    /// Sets the dialog's accessible description.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
    /// Attaches application-owned imperative actions to this dialog instance.
    pub fn actions(mut self, actions: PopupActions) -> Self {
        self.actions = Some(actions);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, DialogOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(change));
        self
    }
}
impl Styled for Dialog {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl RenderOnce for Dialog {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state((self.id.clone(), "dialog-state"), cx, |_, cx| {
            cx.focus_handle()
        });
        let mut trigger = self
            .trigger
            .take()
            .expect("Dialog requires a trigger Button");
        let focus = trigger
            .control
            .focus
            .clone()
            .unwrap_or_else(|| state.read(cx).clone());
        let trigger_disabled =
            trigger.control.disabled || crate::fieldset::controls_disabled(window);
        let content_id: SharedString = format!("dialog-{:?}-content", state.entity_id()).into();
        window.retain_a11y_owner(content_id.clone(), &state);
        let handle = PopupHandle::for_element((self.id.clone(), "popup").into(), window, cx);
        if let Some(actions) = &self.actions {
            actions.attach(&handle);
        }
        let open = self.open;
        let kind = self.kind;
        let dismiss = self.on_open_change.clone();
        handle.synchronize_with_focus(
            if open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            PopupExit::Immediate,
            PopupModality::Modal,
            PopupFocusOptions {
                policy: PopupFocusPolicy::TabbableContent,
                initial: PopupFocusTarget::Default,
                final_target: if trigger_disabled {
                    PopupFocusTarget::None
                } else {
                    PopupFocusTarget::Default
                },
            },
            focus.clone(),
            Rc::new(move |reason, window, cx| {
                if matches!(
                    (kind, reason),
                    (DialogKind::Alert, PopupDismissReason::OutsidePress)
                ) {
                    return;
                }
                if open && let Some(change) = &dismiss {
                    let reason = if reason == PopupDismissReason::TriggerPress {
                        DialogOpenChangeReason::TriggerPress
                    } else {
                        DialogOpenChangeReason::Dismiss(reason)
                    };
                    change(false, reason, window, cx);
                }
            }),
            None,
            window,
            cx,
        );
        let caller_activation = trigger.control.activation.take();
        let trigger_change = self.on_open_change;
        let trigger_popup = handle.clone();
        trigger.control = trigger
            .control
            .track_focus(&focus)
            .on_click(move |event, window, cx| {
                if let Some(activate) = &caller_activation {
                    activate(event, window, cx);
                }
                if window.default_prevented() {
                    return;
                }
                if open {
                    trigger_popup.dismiss(PopupDismissReason::TriggerPress, window, cx);
                } else if let Some(change) = &trigger_change {
                    change(true, DialogOpenChangeReason::TriggerPress, window, cx);
                }
            });
        let measured = handle.clone();
        trigger.control.element = trigger
            .control
            .element
            .aria_has_popup(Some(gpui::accesskit::HasPopup::Dialog))
            .aria_expanded(open)
            .aria_controls(content_id.clone())
            .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window));
        let content = self.content.take().expect("Dialog requires a content Div");
        let mut root = self.element.id(self.id.clone()).child(trigger);
        if handle.presence().is_present() {
            let mut content = content
                .id((self.id, "content"))
                .role(self.kind.role())
                .accessibility_id(content_id);
            if let Some(title) = self.title {
                content = content.aria_label(title);
            }
            if let Some(description) = self.description {
                content = content.aria_description(description);
            }
            if let Some(adornment) = self.surface.adornment {
                content = content.relative().child(adornment);
            }
            let measure = self.surface.measure.map(|measure| {
                let popup = handle.clone();
                Rc::new(move |bounds, window: &mut Window, cx: &mut App| {
                    measure(&popup, bounds, window, cx)
                }) as crate::popup::PopupMeasurement
            });
            let content = ModalSurface(handle.decorate_measured_popup(content, measure));
            root = root.child(match self.surface.placement {
                DialogPlacement::Centered => handle.centered(content),
                DialogPlacement::Edge { edge, displacement } => {
                    handle.edge(edge, displacement, content)
                }
            });
        }
        root
    }
}

/// A controlled modal alert that requires a deliberate closing interaction.
#[derive(IntoElement)]
pub struct AlertDialog(Dialog);
impl AlertDialog {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        let mut dialog = Dialog::new(id, open);
        dialog.kind = DialogKind::Alert;
        Self(dialog)
    }
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.0 = self.0.trigger(trigger);
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.0 = self.0.content(content);
        self
    }
    /// Sets the alert's accessible name independently of its visible content.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.0 = self.0.title(title);
        self
    }
    /// Sets the alert's accessible description.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.0 = self.0.description(description);
        self
    }
    /// Attaches application-owned imperative actions to this alert instance.
    pub fn actions(mut self, actions: PopupActions) -> Self {
        self.0 = self.0.actions(actions);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, DialogOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.0 = self.0.on_open_change(change);
        self
    }
}
impl Styled for AlertDialog {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}
impl RenderOnce for AlertDialog {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// Adds modal semantics without introducing another layout box.
struct ModalSurface(Stateful<Div>);
impl IntoElement for ModalSurface {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for ModalSurface {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;
    fn id(&self) -> Option<ElementId> {
        Element::id(&self.0)
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn a11y_role(&self) -> Option<Role> {
        self.0.a11y_role()
    }
    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        self.0.write_a11y_info(node);
        node.set_modal();
    }
    fn request_layout(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        self.0.request_layout(id, inspector, window, cx)
    }
    fn prepaint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<gpui::Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.0.prepaint(id, inspector, bounds, state, window, cx)
    }
    fn paint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<gpui::Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0
            .paint(id, inspector, bounds, layout, prepaint, window, cx);
    }
}

#[cfg(test)]
mod tests;
