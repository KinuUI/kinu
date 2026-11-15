use crate::{
    Button,
    popup::{
        PopupActions, PopupBackdrop, PopupDismissReason, PopupEdge, PopupExit, PopupFocusOptions,
        PopupFocusPolicy, PopupFocusTarget, PopupHandle, PopupModality, PopupMotion,
        PopupVisibility,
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
    Viewport(crate::popup::PopupViewportAnchor),
    Edge {
        edge: PopupEdge,
        displacement: Pixels,
    },
    ResolvedEdge {
        edge: PopupEdge,
        displacement: crate::popup::PopupEdgeDisplacement,
    },
}
pub(crate) type DialogMeasurement = Rc<dyn Fn(&PopupHandle, Bounds<Pixels>, &mut Window, &mut App)>;
pub(crate) struct DialogSurface {
    pub placement: DialogPlacement,
    pub adornment: Option<AnyElement>,
    pub measure: Option<DialogMeasurement>,
    pub backdrop_opacity: Option<crate::popup::PopupBackdropOpacity>,
}
impl DialogSurface {
    fn centered() -> Self {
        Self {
            placement: DialogPlacement::Centered,
            adornment: None,
            measure: None,
            backdrop_opacity: None,
        }
    }
}

struct DialogRuntime {
    focus: gpui::FocusHandle,
    was_open: bool,
    previous: Option<gpui::WeakFocusHandle>,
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
    initial_focus: Option<gpui::WeakFocusHandle>,
    on_open_change: Option<OpenChange>,
    exit: PopupExit,
    motion: Option<PopupMotion>,
    motion_distance: Option<(gpui::TranslationLength, gpui::TranslationLength)>,
    backdrop: Option<PopupBackdrop>,
    backdrop_motion: Option<crate::popup::PopupFade>,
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
            initial_focus: None,
            on_open_change: None,
            exit: PopupExit::Immediate,
            motion: None,
            motion_distance: None,
            backdrop: None,
            backdrop_motion: None,
            surface: DialogSurface::centered(),
        }
    }
    /// Places the modal by matching viewport and surface fractional anchors.
    pub fn viewport_anchor(mut self, anchor: crate::popup::PopupViewportAnchor) -> Self {
        anchor.validate();
        self.surface.placement = DialogPlacement::Viewport(anchor);
        self
    }
    pub(crate) fn modal_surface(mut self, surface: DialogSurface) -> Self {
        self.surface = surface;
        self
    }
    /// Places the modal surface against a viewport edge without adding drag behavior.
    pub fn edge(mut self, edge: crate::popup::PopupEdge) -> Self {
        self.surface.placement = DialogPlacement::Edge {
            edge,
            displacement: gpui::px(0.),
        };
        self
    }
    /// Animates backdrop opacity independently from the modal content.
    pub fn backdrop_motion(mut self, motion: crate::popup::PopupFade) -> Self {
        self.backdrop_motion = Some(motion);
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
    /// Lets a native composite focus its owned panel without changing ordinary dialog defaults.
    pub(crate) fn initial_focus(mut self, focus: &gpui::FocusHandle) -> Self {
        self.initial_focus = Some(focus.downgrade());
        self
    }
    /// Retains the modal surface while its presentation finishes closing.
    pub fn exit(mut self, exit: PopupExit) -> Self {
        self.exit = exit;
        self
    }
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.motion = Some(motion);
        self
    }
    /// Resolves edge-surface animation travel against its final width or height each frame.
    pub fn motion_distance(
        mut self,
        enter: gpui::TranslationLength,
        exit: gpui::TranslationLength,
    ) -> Self {
        assert!(
            enter.fraction.is_finite()
                && exit.fraction.is_finite()
                && f32::from(enter.absolute.to_pixels(gpui::px(16.))).is_finite()
                && f32::from(exit.absolute.to_pixels(gpui::px(16.))).is_finite(),
            "popup motion distances must be finite"
        );
        self.motion_distance = Some((enter, exit));
        self
    }
    pub fn backdrop(mut self, backdrop: PopupBackdrop) -> Self {
        self.backdrop = Some(backdrop);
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
            DialogRuntime {
                focus: cx.focus_handle(),
                was_open: false,
                previous: None,
            }
        });
        let trigger = self.trigger.take();
        state.update(cx, |state, cx| {
            if trigger.is_none() && self.open && !state.was_open {
                state.previous = window
                    .focused(cx)
                    .as_ref()
                    .map(gpui::FocusHandle::downgrade);
            }
            state.was_open = self.open;
        });
        let triggerless = trigger.is_none();
        let focus = trigger
            .as_ref()
            .and_then(|trigger| trigger.control.focus.clone())
            .or_else(|| {
                if triggerless {
                    state
                        .read(cx)
                        .previous
                        .as_ref()
                        .and_then(gpui::WeakFocusHandle::upgrade)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| state.read(cx).focus.clone());
        let trigger_disabled = trigger.as_ref().is_some_and(|trigger| {
            trigger.control.disabled || crate::fieldset::controls_disabled(window)
        });
        let has_return_target = !triggerless
            || state
                .read(cx)
                .previous
                .as_ref()
                .and_then(gpui::WeakFocusHandle::upgrade)
                .is_some();
        let content_id: SharedString = format!("dialog-{:?}-content", state.entity_id()).into();
        window.retain_a11y_owner(content_id.clone(), &state);
        let handle = PopupHandle::for_element((self.id.clone(), "popup").into(), window, cx);
        handle.configure_presentation_with_backdrop_motion(
            self.motion.clone(),
            self.backdrop,
            self.backdrop_motion.clone(),
            window,
            cx,
        );
        handle.configure_motion_distance(self.motion_distance);
        if matches!(
            &self.surface.placement,
            DialogPlacement::ResolvedEdge { .. }
        ) {
            handle.configure_resolved_edge_motion();
        }
        handle.configure_backdrop_opacity(self.surface.backdrop_opacity.clone());
        if let Some(actions) = &self.actions {
            actions.attach(&handle);
        }
        let open = self.open;
        let kind = self.kind;
        let dismiss = self.on_open_change.clone();
        let exit = self.motion.as_ref().map_or(self.exit, |motion| {
            if cx.reduce_motion() {
                PopupExit::Immediate
            } else {
                PopupExit::Timed(motion.exit.duration)
            }
        });
        handle.synchronize_with_focus(
            if open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            exit,
            PopupModality::Modal,
            PopupFocusOptions {
                policy: PopupFocusPolicy::TabbableContent,
                initial: self
                    .initial_focus
                    .clone()
                    .map(PopupFocusTarget::Handle)
                    .unwrap_or(PopupFocusTarget::Default),
                final_target: if trigger_disabled || !has_return_target {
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
        let mut root = self.element.id(self.id.clone());
        if let Some(mut trigger) = trigger {
            let caller_activation = trigger.control.activation.take();
            let trigger_change = self.on_open_change;
            let trigger_popup = handle.clone();
            trigger.control =
                trigger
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
            root = root.child(trigger);
        }
        let content = self.content.take().expect("Dialog requires a content Div");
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
                DialogPlacement::Viewport(anchor) => handle.viewport_anchored(anchor, content),
                DialogPlacement::Edge { edge, displacement } => {
                    handle.edge(edge, displacement, content)
                }
                DialogPlacement::ResolvedEdge { edge, displacement } => {
                    handle.edge_resolved(edge, displacement, content)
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
    /// Configures shared popup presentation without changing alert dismissal rules.
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.0 = self.0.motion(motion);
        self
    }
    /// Uses the existing modal backdrop fade without changing alert dismissal rules.
    pub fn backdrop_motion(mut self, motion: crate::popup::PopupFade) -> Self {
        self.0 = self.0.backdrop_motion(motion);
        self
    }
    /// Configures the visual backdrop; input remains owned by the modal layer.
    pub fn backdrop(mut self, backdrop: PopupBackdrop) -> Self {
        self.0 = self.0.backdrop(backdrop);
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
