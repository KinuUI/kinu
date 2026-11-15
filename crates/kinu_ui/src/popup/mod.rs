mod layer;
mod position;
mod presence;

pub use layer::InertContent;
pub(crate) use layer::{ObserveBounds, PresentationLayerClip, PresentationLayers};
pub(crate) use presence::{PopupFadeState, PopupMotionState, PopupMotionValue};
pub use layer::{PopupDismissReason, PopupModality};
pub(crate) use position::{CorridorDecision, PointerCorridor, PopupPositionOptions};
pub use position::{PopupAlign, PopupAxisCollision, PopupSide};
pub use presence::{
    PopupCompletionError, PopupExit, PopupExitToken, PopupFade, PopupMotion, PopupMotionAxes, PopupPhase,
    PopupPresence, PopupTransformOrigin, PopupVisibility,
};

use self::{
    layer::{PopupLayer, PopupLayers},
    position::{
        SCROLL_EDGE_TOLERANCE, ScrollGrowth, ScrollGrowthEdge, ScrollGrowthPhase,
        ScrollOffsetAdjustment, aligned_scroll_origin, plan_scroll_growth, resolve_position,
    },
};
use gpui::{
    AnyElement, App, Bounds, Div, Element, ElementId, FocusHandle, GlobalElementId, HitboxBehavior,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, Pixels, Position, Stateful,
    Style, Window, point, px, size,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

pub(crate) type PopupMeasurement = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App)>;
pub(crate) type PopupDismissHandler = Rc<dyn Fn(PopupDismissReason, &mut Window, &mut App)>;
pub(crate) type PopupCompleteHandler = Rc<dyn Fn(PopupVisibility, &mut Window, &mut App)>;

struct PopupActionTarget {
    session: std::rc::Weak<RefCell<PopupSession>>,
    layers: std::rc::Weak<RefCell<PopupLayers>>,
}

/// Requests a controlled close or completes an externally animated exit without retaining its owner.
#[derive(Clone)]
pub struct PopupActions(Rc<RefCell<Option<PopupActionTarget>>>);

impl Default for PopupActions {
    fn default() -> Self {
        Self::new()
    }
}

impl PopupActions {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(None)))
    }

    pub(crate) fn attach(&self, handle: &PopupHandle) {
        if let Some(previous) = self
            .0
            .borrow()
            .as_ref()
            .and_then(|target| target.session.upgrade())
        {
            assert!(
                Rc::ptr_eq(&previous, &handle.session),
                "one PopupActions can only attach to one mounted popup"
            );
        }
        *self.0.borrow_mut() = Some(PopupActionTarget {
            session: Rc::downgrade(&handle.session),
            layers: Rc::downgrade(&handle.layers),
        });
    }

    pub fn exit_token(&self) -> Option<PopupExitToken> {
        let session = self.0.borrow().as_ref()?.session.upgrade()?;
        session.borrow().presence.exit_token()
    }

    /// Requests this popup to close, even when another popup is above it.
    /// The owning application decides whether to accept the request.
    pub fn close(&self, window: &mut Window, cx: &mut App) -> Result<(), PopupCompletionError> {
        let handle = self.target_handle(window)?;
        let layer = {
            let session = handle.session.borrow();
            if !session.presence.is_interactive() {
                return Ok(());
            }
            session.layer.clone()
        };
        layer.dismiss(PopupDismissReason::Programmatic, window, cx);
        Ok(())
    }

    pub fn complete_exit(
        &self,
        token: PopupExitToken,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<(), PopupCompletionError> {
        self.target_handle(window)?.complete_exit(token, window, cx)
    }

    fn target_handle(&self, window: &Window) -> Result<PopupHandle, PopupCompletionError> {
        let (session, layers) = {
            let target = self.0.borrow();
            let target = target.as_ref().ok_or(PopupCompletionError::NotMounted)?;
            (
                target
                    .session
                    .upgrade()
                    .ok_or(PopupCompletionError::NotMounted)?,
                target
                    .layers
                    .upgrade()
                    .ok_or(PopupCompletionError::NotMounted)?,
            )
        };
        if !window
            .window_state::<RefCell<PopupLayers>>()
            .is_some_and(|current| Rc::ptr_eq(&current, &layers))
        {
            return Err(PopupCompletionError::WrongWindow);
        }
        Ok(PopupHandle { session, layers })
    }
}

const POPUP_FOCUS_CONTEXT: &str = "KinuPopupFocus";
struct PopupFocusBindings;
impl gpui::Global for PopupFocusBindings {}

fn ensure_focus_bindings(cx: &mut App) {
    if !cx.has_global::<PopupFocusBindings>() {
        cx.bind_keys([
            gpui::KeyBinding::new("tab", gpui::NoAction, Some(POPUP_FOCUS_CONTEXT)),
            gpui::KeyBinding::new("shift-tab", gpui::NoAction, Some(POPUP_FOCUS_CONTEXT)),
            gpui::KeyBinding::new("escape", gpui::NoAction, Some(POPUP_FOCUS_CONTEXT)),
        ]);
        cx.set_global(PopupFocusBindings);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PopupFocusPolicy {
    Composite,
    TabbableContent,
    Passive,
    Editable,
}
#[derive(Clone)]
pub(crate) enum PopupFocusTarget {
    Default,
    None,
    Handle(gpui::WeakFocusHandle),
}

pub(crate) struct PopupFocusOptions {
    pub policy: PopupFocusPolicy,
    pub initial: PopupFocusTarget,
    pub final_target: PopupFocusTarget,
}
impl PopupFocusOptions {
    pub(crate) fn new(policy: PopupFocusPolicy) -> Self {
        Self {
            policy,
            initial: PopupFocusTarget::Default,
            final_target: PopupFocusTarget::Default,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PopupTabDirection {
    Forward,
    Backward,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PopupGeometry {
    pub anchor: Bounds<Pixels>,
    pub position: position::PopupPosition,
}

/// A modal backdrop's source-owned presentation.
#[derive(Clone, Copy, Debug)]
pub struct PopupBackdrop {
    pub color: gpui::Hsla,
    pub blur_radius: Pixels,
}

/// Resolved facts for painting a popup and its adornments in the current frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupSurfaceState {
    pub bounds: Bounds<Pixels>,
    pub anchor: Option<Bounds<Pixels>>,
    pub side: Option<PopupSide>,
    pub align: Option<PopupAlign>,
    pub transform_origin: gpui::Point<Pixels>,
    pub phase: PopupPhase,
}

fn presentation_exit(
    exit: PopupExit,
    motion: Option<&PopupMotion>,
    fade: Option<&PopupFade>,
    reduced: bool,
) -> PopupExit {
    if reduced {
        return PopupExit::Immediate;
    }
    let Some(fade) = fade else {
        return exit;
    };
    let duration = fade
        .exit
        .duration
        .max(motion.map_or(std::time::Duration::ZERO, |motion| motion.exit.duration));
    match exit {
        PopupExit::Manual => PopupExit::Manual,
        PopupExit::Immediate => PopupExit::Timed(duration),
        PopupExit::Timed(requested) => PopupExit::Timed(requested.max(duration)),
    }
}

pub(crate) type PopupEdgeDisplacement = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App) -> Pixels>;
pub(crate) enum PopupBackdropOpacityTarget {
    Immediate(f32),
    Transition {
        opacity: f32,
        animation: gpui::Animation,
    },
}
impl PopupBackdropOpacityTarget {
    fn opacity(&self) -> f32 {
        match self {
            Self::Immediate(opacity) | Self::Transition { opacity, .. } => *opacity,
        }
    }
}
pub(crate) type PopupBackdropOpacity =
    Rc<dyn Fn(&mut Window, &mut App) -> PopupBackdropOpacityTarget>;

struct BackdropOpacityState {
    target: f32,
    fade: Option<PopupFadeState>,
}
impl BackdropOpacityState {
    fn new(opacity: f32) -> Self {
        Self {
            target: opacity,
            fade: None,
        }
    }
    fn value(&self, now: Instant) -> f32 {
        self.fade
            .as_ref()
            .map_or(self.target, |fade| fade.value(now, false))
    }
    fn synchronize(&mut self, update: PopupBackdropOpacityTarget, now: Instant) -> f32 {
        match update {
            PopupBackdropOpacityTarget::Immediate(opacity) => {
                self.target = opacity;
                self.fade = None;
            }
            PopupBackdropOpacityTarget::Transition { opacity, animation } => {
                if opacity != self.target {
                    self.fade = Some(PopupFadeState::new(
                        self.value(now),
                        opacity,
                        animation,
                        now,
                    ));
                    self.target = opacity;
                }
            }
        }
        self.value(now)
    }
}

#[derive(Clone, Copy)]
struct PopupEdgeRelease {
    displacement: Pixels,
    duration: Option<std::time::Duration>,
}

struct PopupSession {
    layer: PopupLayer,
    presence: PopupPresence,
    motion: Option<PopupMotion>,
    motion_axes: PopupMotionAxes,
    motion_distance: Option<(gpui::TranslationLength, gpui::TranslationLength)>,
    motion_state: Option<PopupMotionState>,
    edge_release: Option<PopupEdgeRelease>,
    resolved_edge_motion: bool,
    last_edge_displacement: Option<Pixels>,
    backdrop_motion: Option<PopupFade>,
    backdrop_motion_state: Option<PopupFadeState>,
    backdrop: Option<PopupBackdrop>,
    backdrop_opacity: Option<PopupBackdropOpacity>,
    backdrop_opacity_state: Option<BackdropOpacityState>,
    prefer_anchor_width: bool,
    focus: FocusHandle,
    trigger_focus: Option<FocusHandle>,
    anchor: Rc<Cell<Option<Bounds<Pixels>>>>,
    pending_dismiss: Option<PopupDismissReason>,
    outside_press_origin: Option<gpui::WeakFocusHandle>,
    on_dismiss: Option<PopupDismissHandler>,
    on_complete: Option<PopupCompleteHandler>,
    focus_subscription: Option<gpui::Subscription>,
    trigger_focus_subscription: Option<gpui::Subscription>,
    focus_policy: PopupFocusPolicy,
    initial_focus: PopupFocusTarget,
    final_focus: PopupFocusTarget,
    focus_generation: u64,
    pending_initial_focus: Option<u64>,
    aligned_scroll: Option<AlignedScrollPlacement>,
}

/// One mounted popup's state. The window owns the registry, not this registration.
#[derive(Clone)]
pub(crate) struct PopupHandle {
    session: Rc<RefCell<PopupSession>>,
    layers: Rc<RefCell<PopupLayers>>,
}

impl PopupHandle {
    pub(crate) fn configure_resolved_edge_motion(&self) {
        self.session.borrow_mut().resolved_edge_motion = true;
    }
    pub(crate) fn configure_backdrop_opacity(&self, opacity: Option<PopupBackdropOpacity>) {
        self.session.borrow_mut().backdrop_opacity = opacity;
    }
    /// Transfers the current gesture offset into the next accepted closing motion.
    pub(crate) fn begin_edge_release(
        &self,
        displacement: Pixels,
        duration: Option<std::time::Duration>,
        window: &mut Window,
    ) {
        assert!(
            f32::from(displacement).is_finite(),
            "popup release displacement must be finite"
        );
        self.session.borrow_mut().edge_release = Some(PopupEdgeRelease {
            displacement,
            duration,
        });
        window.refresh();
    }

    pub(crate) fn configure_motion_distance(
        &self,
        distances: Option<(gpui::TranslationLength, gpui::TranslationLength)>,
    ) {
        self.session.borrow_mut().motion_distance = distances;
    }
    pub(crate) fn configure_motion_axes(&self, axes: PopupMotionAxes) {
        self.session.borrow_mut().motion_axes = axes;
    }
    pub(crate) fn configure_backdrop_motion(&self, motion: Option<PopupFade>) {
        if let Some(fade) = &motion {
            assert!(
                fade.initial_opacity.is_finite() && (0. ..=1.).contains(&fade.initial_opacity),
                "popup backdrop opacity must be within zero and one"
            );
            assert!(
                fade.enter.oneshot && fade.exit.oneshot && !fade.enter.synced && !fade.exit.synced,
                "popup backdrop fade requires one-shot animations"
            );
        }
        let mut state = self.session.borrow_mut();
        if motion.is_none() {
            state.backdrop_motion_state = None;
        }
        state.backdrop_motion = motion;
    }

    pub(crate) fn configure_presentation(
        &self,
        motion: Option<PopupMotion>,
        backdrop: Option<PopupBackdrop>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.configure_backdrop_motion(None);
        self.configure_surface_presentation(motion, backdrop, window, cx);
    }

    pub(crate) fn configure_presentation_with_backdrop_motion(
        &self,
        motion: Option<PopupMotion>,
        backdrop: Option<PopupBackdrop>,
        fade: Option<PopupFade>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.configure_backdrop_motion(fade);
        self.configure_surface_presentation(motion, backdrop, window, cx);
    }

    fn configure_surface_presentation(
        &self,
        motion: Option<PopupMotion>,
        backdrop: Option<PopupBackdrop>,
        _: &mut Window,
        _: &mut App,
    ) {
        if let Some(motion) = &motion {
            assert!(
                motion.initial_opacity.is_finite() && (0. ..=1.).contains(&motion.initial_opacity),
                "invalid popup opacity"
            );
            assert!(
                motion.initial_scale.is_finite() && motion.initial_scale >= 0.,
                "invalid popup scale"
            );
            assert!(
                motion.enter.oneshot
                    && motion.exit.oneshot
                    && !motion.enter.synced
                    && !motion.exit.synced,
                "popup motion requires one-shot animations"
            );
        }
        let mut state = self.session.borrow_mut();
        if motion.is_none() {
            state.motion_state = None;
        }
        state.motion = motion;
        state.motion_axes = PopupMotionAxes::Both;
        state.resolved_edge_motion = false;
        state.motion_distance = None;
        state.backdrop_opacity = None;
        state.backdrop = backdrop;
        state.prefer_anchor_width = false;
    }

    pub(crate) fn prefer_anchor_width(&self) {
        self.session.borrow_mut().prefer_anchor_width = true;
    }

    pub(crate) fn has_active_descendant(&self) -> bool {
        let layer = self.session.borrow().layer.clone();
        self.layers.borrow().has_active_descendant(&layer)
    }

    pub(crate) fn for_element(id: ElementId, window: &mut Window, cx: &mut App) -> Self {
        let parent = window.element_context::<PopupLayer>().cloned();
        Self::register_element(id, parent, window, cx)
    }

    /// Registers a logical child using an explicit mounted parent capability.
    pub(crate) fn child_for_element(
        id: ElementId,
        parent: &Self,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let layers = window.get_or_insert_window_state(|| RefCell::new(PopupLayers::default()));
        assert!(
            Rc::ptr_eq(&layers, &parent.layers),
            "explicit popup parent must belong to the target window registry"
        );
        let parent_layer = parent.session.borrow().layer.clone();
        let child = Self::register_element(id, Some(parent_layer.clone()), window, cx);
        assert!(
            child.session.borrow().layer.has_parent(&parent_layer),
            "popup session must retain its explicitly registered parent owner"
        );
        child
    }

    fn register_element(
        id: ElementId,
        parent: Option<PopupLayer>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let namespace: Option<ElementId> = parent
            .as_ref()
            .map(|parent| (parent.owner_id(), "popup-owner").into());
        let register = move |window: &mut Window| {
            let layers = window.get_or_insert_window_state(|| RefCell::new(PopupLayers::default()));
            window.use_keyed_state((id, "popup-session"), cx, move |window, cx| {
            let session = Rc::new_cyclic(|weak: &std::rc::Weak<RefCell<PopupSession>>| {
                let weak = weak.clone();
                let focus = cx.focus_handle();
                let owner_id = ElementId::from(&focus);
                let layer = layers.borrow_mut().register(parent.as_ref(), owner_id, PopupModality::NonModal,
                    Rc::new(move |reason, window, cx| {
                        if let Some(session) = weak.upgrade() {
                            let callback = {
                                let mut state = session.borrow_mut();
                                if reason == PopupDismissReason::OutsidePress {
                                    state.outside_press_origin = window.focused(cx).filter(|focus| {
                                        state.focus.contains(focus, window) || state.trigger_focus.as_ref()
                                            .is_some_and(|trigger| trigger.contains(focus, window))
                                    }).map(|focus| focus.downgrade());
                                }
                                state.pending_dismiss = Some(reason);
                                state.on_dismiss.clone().expect("mounted popup must configure its dismiss handler before receiving input")
                            };
                            callback(reason, window, cx);
                            // Reconcile a rejected controlled request before a later unrelated close.
                            window.refresh();
                        }
                    }));
                RefCell::new(PopupSession {
                    layer,
                    presence: PopupPresence::new(PopupVisibility::Hidden),
                    motion: None,
                    motion_axes: PopupMotionAxes::Both,
                    motion_distance: None,
                    motion_state: None,
                    edge_release: None,
                    resolved_edge_motion: false,
                    last_edge_displacement: None,
                    backdrop_motion: None,
                    backdrop_motion_state: None,
                    backdrop: None,
                    backdrop_opacity: None,
                    backdrop_opacity_state: None,
                    prefer_anchor_width: false,
                    aligned_scroll: None,
                    focus,
                    trigger_focus: None,
                    anchor: Rc::new(Cell::new(None)),
                    pending_dismiss: None,
                    outside_press_origin: None,
                    on_dismiss: None,
                    on_complete: None,
                    focus_subscription: None,
                    trigger_focus_subscription: None,
                    focus_policy: PopupFocusPolicy::Composite,
                    initial_focus: PopupFocusTarget::Default,
                    final_focus: PopupFocusTarget::Default,
                    focus_generation: 0,
                    pending_initial_focus: None,
                })
            });
            let focus = session.borrow().focus.clone();
            let subscription = Self::observe_focus_out(&focus, &session, &layers, window, cx);
            session.borrow_mut().focus_subscription = Some(subscription);
            Self { session, layers }
        }).read(cx).clone()
        };
        match namespace {
            Some(namespace) => window.with_element_namespace(namespace, register),
            None => register(window),
        }
    }

    fn observe_focus_out(
        focus: &FocusHandle,
        session: &Rc<RefCell<PopupSession>>,
        layers: &Rc<RefCell<PopupLayers>>,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::Subscription {
        let weak_session = Rc::downgrade(session);
        let weak_layers = Rc::downgrade(layers);
        window.on_focus_out(focus, cx, move |event, window, cx| {
            let blurred = event.blurred;
            let weak_session = weak_session.clone();
            let weak_layers = weak_layers.clone();
            window.defer(cx, move |window, cx| {
                let (Some(session), Some(layers)) = (weak_session.upgrade(), weak_layers.upgrade())
                else {
                    return;
                };
                let (layer, restore) = {
                    let mut state = session.borrow_mut();
                    if state.focus.contains_focused(window, cx)
                        || state
                            .trigger_focus
                            .as_ref()
                            .is_some_and(|focus| focus.contains_focused(window, cx))
                    {
                        state.outside_press_origin = None;
                        return;
                    }
                    if state.outside_press_origin.take().as_ref() == Some(&blurred) {
                        // The outside press already requested this exact focus transition.
                        return;
                    }
                    let restore = (state.presence.is_interactive()
                        && state.focus_policy == PopupFocusPolicy::TabbableContent
                        && state.layer.modality() == PopupModality::Modal
                        && window.focused(cx).is_none_or(|current| {
                            window
                                .first_in_focus_order(std::slice::from_ref(&current))
                                .is_none()
                        })
                        && window
                            .first_in_focus_order(std::slice::from_ref(&state.focus))
                            .is_some())
                    .then(|| state.focus.clone());
                    (state.layer.clone(), restore)
                };
                if layers.borrow().is_top(&layer) {
                    if let Some(restore) = restore {
                        restore.focus(window, cx);
                        return;
                    }
                    layer.dismiss(PopupDismissReason::FocusOut, window, cx);
                }
            });
        })
    }

    /// Keeps owned popup keys ahead of ancestor bindings only while open.
    pub(crate) fn with_focus_key_context(&self, element: Stateful<Div>) -> Stateful<Div> {
        let state = self.session.borrow();
        if state.presence.is_interactive()
            && state.focus_policy == PopupFocusPolicy::TabbableContent
        {
            element.key_context(POPUP_FOCUS_CONTEXT)
        } else {
            element
        }
    }

    /// Uses the trigger's tab order position while its nonmodal content stays mounted.
    pub(crate) fn handle_trigger_tab(
        &self,
        direction: PopupTabDirection,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let layer = {
            let state = self.session.borrow();
            if !state.presence.is_interactive()
                || state.focus_policy != PopupFocusPolicy::TabbableContent
                || !state
                    .trigger_focus
                    .as_ref()
                    .is_some_and(|focus| focus.contains_focused(window, cx))
            {
                return false;
            }
            state.layer.clone()
        };
        if !self.layers.borrow().is_top(&layer) {
            return false;
        }
        match direction {
            PopupTabDirection::Forward => self.focus_content(window, cx),
            PopupTabDirection::Backward => {
                self.dismiss(PopupDismissReason::TabBackward, window, cx)
            }
        }
        true
    }

    fn focus_content(&self, window: &mut Window, cx: &mut App) {
        let popup = self.focus_handle();
        window
            .first_tabbable_within(&popup)
            .unwrap_or(popup)
            .focus(window, cx);
    }

    fn tab_in_content(&self, direction: PopupTabDirection, window: &mut Window, cx: &mut App) {
        let (policy, popup, trigger) = {
            let state = self.session.borrow();
            (
                state.focus_policy,
                state.focus.clone(),
                state.trigger_focus.clone(),
            )
        };
        if policy == PopupFocusPolicy::TabbableContent
            && self.session.borrow().layer.modality() == PopupModality::Modal
        {
            let current = window.focused(cx).unwrap_or_else(|| popup.clone());
            let next = |current: &FocusHandle, window: &Window| match direction {
                PopupTabDirection::Forward => window.next_tabbable(current),
                PopupTabDirection::Backward => window.previous_tabbable(current),
            };
            if let Some(mut candidate) = next(&current, window) {
                let start = candidate.clone();
                loop {
                    if candidate != popup && popup.contains(&candidate, window) {
                        candidate.focus(window, cx);
                        return;
                    }
                    candidate = next(&candidate, window)
                        .expect("a registered tab stop remains in the current focus order");
                    if candidate == start {
                        break;
                    }
                }
            }
            popup.focus(window, cx);
            return;
        }
        if policy == PopupFocusPolicy::TabbableContent {
            let target = window.focused(cx).and_then(|current| {
                let candidate = match direction {
                    PopupTabDirection::Forward => window.next_tabbable(&current),
                    PopupTabDirection::Backward => window.previous_tabbable(&current),
                }?;
                (candidate != current && popup.contains(&candidate, window)).then_some(candidate)
            });
            if let Some(target) = target {
                target.focus(window, cx);
                return;
            }
            if direction == PopupTabDirection::Backward {
                trigger
                    .expect("mounted popup must have a trigger focus handle")
                    .focus(window, cx);
                return;
            }
        }
        self.dismiss(
            match direction {
                PopupTabDirection::Forward => PopupDismissReason::TabForward,
                PopupTabDirection::Backward => PopupDismissReason::TabBackward,
            },
            window,
            cx,
        );
    }

    fn schedule_initial_focus(&self, window: &Window, cx: &mut App) {
        let Some(generation) = self.session.borrow_mut().pending_initial_focus.take() else {
            return;
        };
        let session = Rc::downgrade(&self.session);
        let layers = Rc::downgrade(&self.layers);
        window.defer(cx, move |window, cx| {
            let (Some(session), Some(layers)) = (session.upgrade(), layers.upgrade()) else {
                return;
            };
            let (layer, target, policy, focus) = {
                let state = session.borrow();
                if state.focus_generation != generation
                    || !state.presence.is_interactive()
                    || !matches!(
                        state.focus_policy,
                        PopupFocusPolicy::TabbableContent | PopupFocusPolicy::Composite
                    )
                {
                    return;
                }
                (
                    state.layer.clone(),
                    state.initial_focus.clone(),
                    state.focus_policy,
                    state.focus.clone(),
                )
            };
            if layers.borrow().is_top(&layer) {
                match target {
                    PopupFocusTarget::Default => match policy {
                        PopupFocusPolicy::Composite => focus.focus(window, cx),
                        PopupFocusPolicy::TabbableContent => {
                            Self { session, layers }.focus_content(window, cx)
                        }
                        _ => unreachable!(
                            "initial focus scheduling only accepts active focus policies"
                        ),
                    },
                    PopupFocusTarget::None => {}
                    PopupFocusTarget::Handle(target) => {
                        if let Some(target) = target.upgrade()
                            && window
                                .first_in_focus_order(std::slice::from_ref(&target))
                                .is_some()
                        {
                            target.focus(window, cx);
                        }
                    }
                }
            }
        });
    }

    pub(crate) fn synchronize_with_focus(
        &self,
        visibility: PopupVisibility,
        exit: PopupExit,
        modality: PopupModality,
        focus_options: PopupFocusOptions,
        trigger_focus: FocusHandle,
        on_dismiss: PopupDismissHandler,
        on_complete: Option<PopupCompleteHandler>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_policy = focus_options.policy;
        if focus_policy == PopupFocusPolicy::TabbableContent {
            ensure_focus_bindings(cx);
        }
        let observe_trigger = {
            let state = self.session.borrow();
            matches!(
                focus_policy,
                PopupFocusPolicy::TabbableContent | PopupFocusPolicy::Editable
            ) && (state.focus_policy != focus_policy
                || state.trigger_focus.as_ref() != Some(&trigger_focus))
        };
        let (was_open, is_open, was_present, is_present, reason, popup_focus, layer) = {
            let mut state = self.session.borrow_mut();
            let was_open = state.presence.is_interactive();
            let was_present = state.presence.is_present();
            let now = Instant::now();
            let release = state
                .edge_release
                .take()
                .filter(|_| was_open && visibility == PopupVisibility::Hidden);
            let release_duration = release.and_then(|release| release.duration);
            let exit = presentation_exit(
                exit,
                state.motion.as_ref(),
                state.backdrop_motion.as_ref(),
                cx.reduce_motion(),
            );
            let exit = match (exit, release_duration) {
                (PopupExit::Manual, _) => PopupExit::Manual,
                (_, _) if cx.reduce_motion() => PopupExit::Immediate,
                (_, Some(duration)) => PopupExit::Timed(duration),
                (exit, None) => exit,
            };
            state.presence = state.presence.with_visibility(visibility, exit, now);
            state.focus_policy = focus_policy;
            state.initial_focus = focus_options.initial;
            state.final_focus = focus_options.final_target;
            state.trigger_focus = Some(trigger_focus.clone());
            state.on_dismiss = Some(on_dismiss);
            state.on_complete = on_complete;
            let is_open = state.presence.is_interactive();
            if was_open != is_open
                && let Some(motion) = &state.motion
            {
                let initial = PopupMotionValue {
                    opacity: motion.initial_opacity,
                    scale: motion.initial_scale,
                    offset: state
                        .motion_distance
                        .map_or(motion.enter_offset, |(enter, _)| {
                            enter.absolute.to_pixels(window.rem_size())
                        }),
                    offset_fraction: state
                        .motion_distance
                        .map_or(0., |(enter, _)| enter.fraction),
                };
                let mut from = if is_open && !was_present {
                    initial
                } else {
                    state
                        .motion_state
                        .as_ref()
                        .map(|motion| motion.value(now, cx.reduce_motion()))
                        .unwrap_or(if is_open {
                            initial
                        } else {
                            PopupMotionValue::visible()
                        })
                };
                if state.resolved_edge_motion && !(is_open && !was_present) {
                    let weight = state
                        .motion_state
                        .as_ref()
                        .map_or(1., |motion| motion.edge_weight(now, cx.reduce_motion()));
                    from.offset +=
                        release.map_or(state.last_edge_displacement.unwrap_or(px(0.)), |release| {
                            release.displacement
                        }) * weight;
                } else if let Some(release) = release {
                    from.offset += release.displacement;
                }
                let to = if is_open {
                    PopupMotionValue::visible()
                } else {
                    PopupMotionValue {
                        opacity: motion.initial_opacity,
                        scale: motion.initial_scale,
                        offset: state
                            .motion_distance
                            .map_or(motion.exit_offset, |(_, exit)| {
                                exit.absolute.to_pixels(window.rem_size())
                            }),
                        offset_fraction: state
                            .motion_distance
                            .map_or(0., |(_, exit)| exit.fraction),
                    }
                };
                let mut animation = if is_open {
                    motion.enter.clone()
                } else {
                    motion.exit.clone()
                };
                if let Some(duration) = release_duration {
                    animation.duration = duration;
                }
                let motion = PopupMotionState::new(from, to, animation, now);
                state.motion_state = Some(if state.resolved_edge_motion {
                    motion.with_edge_weights(0., if is_open { 1. } else { 0. })
                } else {
                    motion
                });
            }
            if was_open != is_open
                && let Some(fade) = &state.backdrop_motion
            {
                let from = if is_open && !was_present {
                    fade.initial_opacity
                } else {
                    state
                        .backdrop_motion_state
                        .as_ref()
                        .map(|fade| fade.value(now, cx.reduce_motion()))
                        .unwrap_or(if is_open { fade.initial_opacity } else { 1. })
                };
                let to = if is_open { 1. } else { fade.initial_opacity };
                let mut animation = if is_open {
                    fade.enter.clone()
                } else {
                    fade.exit.clone()
                };
                if let Some(duration) = release_duration {
                    animation.duration = duration;
                }
                state.backdrop_motion_state = Some(PopupFadeState::new(from, to, animation, now));
            }
            if !is_open
                || state.focus.contains_focused(window, cx)
                || trigger_focus.contains_focused(window, cx)
            {
                // A rejected nonfocusable press must not mask a later independent focus loss.
                state.outside_press_origin = None;
            }
            if was_open != is_open {
                state.focus_generation = state
                    .focus_generation
                    .checked_add(1)
                    .expect("popup focus generation overflow");
                state.pending_initial_focus = if is_open
                    && matches!(
                        focus_policy,
                        PopupFocusPolicy::TabbableContent | PopupFocusPolicy::Composite
                    ) {
                    Some(state.focus_generation)
                } else {
                    None
                };
            }
            if !was_open && is_open {
                state.aligned_scroll = None;
                state.backdrop_opacity_state = None;
            }
            let reason = state.pending_dismiss.take();
            (
                was_open,
                is_open,
                was_present,
                state.presence.is_present(),
                reason,
                state.focus.clone(),
                state.layer.clone(),
            )
        };
        if observe_trigger {
            let subscription =
                Self::observe_focus_out(&trigger_focus, &self.session, &self.layers, window, cx);
            self.session.borrow_mut().trigger_focus_subscription = Some(subscription);
        } else if !matches!(
            focus_policy,
            PopupFocusPolicy::TabbableContent | PopupFocusPolicy::Editable
        ) {
            self.session.borrow_mut().trigger_focus_subscription = None;
        }
        layer.set_modality(modality);
        layer.set_active(is_open);
        if !was_open && is_open {
            self.layers.borrow_mut().promote(&layer);
            self.report_complete(PopupVisibility::Visible, window, cx);
        } else if was_open
            && !is_open
            && !matches!(
                focus_policy,
                PopupFocusPolicy::Passive | PopupFocusPolicy::Editable
            )
        {
            match reason {
                Some(PopupDismissReason::TabForward) => {
                    self.focus_outside(PopupTabDirection::Forward, &trigger_focus, window, cx);
                }
                Some(PopupDismissReason::TabBackward) => {
                    self.focus_outside(PopupTabDirection::Backward, &trigger_focus, window, cx);
                }
                _ if focus_policy == PopupFocusPolicy::TabbableContent => {
                    self.restore_final_focus(reason, window, cx)
                }
                Some(reason) if reason.restores_focus() => {
                    self.restore_final_focus(Some(reason), window, cx)
                }
                None | Some(PopupDismissReason::Programmatic)
                    if popup_focus.contains_focused(window, cx) =>
                {
                    self.restore_final_focus(reason, window, cx);
                }
                _ => {}
            }
        }
        if was_present && !is_present {
            self.report_complete(PopupVisibility::Hidden, window, cx);
        }
    }

    fn release_detached_focus(
        origin: &Option<gpui::WeakFocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(origin) = origin
            && let Some(current) = window.focused(cx)
            && *origin == current
            && window
                .first_in_focus_order(std::slice::from_ref(&current))
                .is_none()
        {
            window.blur(cx);
        }
    }

    fn apply_focus_target(
        target: &gpui::WeakFocusHandle,
        origin: &Option<gpui::WeakFocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(target) = target.upgrade()
            && window
                .first_in_focus_order(std::slice::from_ref(&target))
                .is_some()
        {
            target.focus(window, cx);
        } else {
            Self::release_detached_focus(origin, window, cx);
        }
    }

    fn restore_final_focus(
        &self,
        reason: Option<PopupDismissReason>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (generation, target, popup, trigger, policy) = {
            let state = self.session.borrow();
            (
                state.focus_generation,
                state.final_focus.clone(),
                state.focus.clone(),
                state
                    .trigger_focus
                    .clone()
                    .expect("mounted popup must own a trigger focus handle"),
                state.focus_policy,
            )
        };
        let target = if reason == Some(PopupDismissReason::FocusOut) {
            PopupFocusTarget::None
        } else {
            target
        };
        let focused = window.focused(cx);
        if policy == PopupFocusPolicy::Composite && matches!(target, PopupFocusTarget::Default) {
            // Keep an eligible composite return inside the same Field focus boundary.
            if focused.is_none()
                || popup.contains_focused(window, cx)
                || trigger.contains_focused(window, cx)
            {
                trigger.focus(window, cx);
            }
            return;
        }
        let origin = focused.as_ref().map(FocusHandle::downgrade);
        let owned = focused
            .as_ref()
            .filter(|focus| popup.contains(focus, window))
            .map(FocusHandle::downgrade);
        let default = matches!(target, PopupFocusTarget::Default);
        let destination = match target {
            PopupFocusTarget::Default
                if owned.is_some() || focused.is_none() || trigger.contains_focused(window, cx) =>
            {
                Some(trigger.downgrade())
            }
            PopupFocusTarget::Handle(target) => Some(target),
            PopupFocusTarget::Default | PopupFocusTarget::None => None,
        };
        if destination.is_none() && owned.is_none() {
            return;
        }
        let session = Rc::downgrade(&self.session);
        window.defer(cx, move |window, cx| {
            let Some(session) = session.upgrade() else {
                return;
            };
            {
                let state = session.borrow();
                if state.focus_generation != generation || state.presence.is_interactive() {
                    return;
                }
            }
            let current = window.focused(cx).as_ref().map(FocusHandle::downgrade);
            if default && current.is_some() && current != origin {
                return;
            }
            if let Some(target) = destination {
                Self::apply_focus_target(&target, &owned, window, cx);
            } else {
                Self::release_detached_focus(&owned, window, cx);
            }
        });
    }

    fn focus_outside(
        &self,
        direction: PopupTabDirection,
        trigger: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        let popup_focus = self.focus_handle();
        let mut current = trigger.clone();
        let mut visited = vec![current.clone()];
        loop {
            let next = match direction {
                PopupTabDirection::Forward => window.next_tabbable(&current),
                PopupTabDirection::Backward => window.previous_tabbable(&current),
            };
            let Some(next) = next else {
                window.blur(cx);
                return;
            };
            if visited.contains(&next) {
                window.blur(cx);
                return;
            }
            if next != *trigger && !popup_focus.contains(&next, window) {
                next.focus(window, cx);
                return;
            }
            visited.push(next.clone());
            current = next;
        }
    }

    pub(crate) fn presence(&self) -> PopupPresence {
        self.session.borrow().presence
    }

    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.session.borrow().focus.clone()
    }

    /// Sets placement in window coordinates without changing trigger hit-test ownership.
    pub(crate) fn set_window_anchor(&self, bounds: Bounds<Pixels>) {
        self.session.borrow().anchor.set(Some(bounds));
    }

    /// Called inside the trigger's own visual transform, after measuring its border box.
    pub(crate) fn measure_trigger(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let bounds = window.element_to_window(bounds);
        let state = self.session.borrow();
        state.anchor.set(Some(bounds));
        state.layer.set_trigger_bounds(bounds);
    }

    /// Registers an explicit companion without enlarging the placement anchor.
    pub(crate) fn measure_trigger_companion(&self, bounds: Bounds<Pixels>, window: &Window) {
        let bounds = window.element_to_window(bounds);
        self.session.borrow().layer.add_companion_bounds(bounds);
    }

    /// Tests the owner's registered trigger and surface, independently of its placement anchor.
    pub(crate) fn contains_input(&self, point: gpui::Point<Pixels>) -> bool {
        self.session.borrow().layer.contains(point)
    }

    pub(crate) fn dismiss(&self, reason: PopupDismissReason, window: &mut Window, cx: &mut App) {
        let layer = self.session.borrow().layer.clone();
        if self.layers.borrow().is_top(&layer) {
            layer.dismiss(reason, window, cx);
        }
    }

    /// Dismisses this owner only when the top layer belongs to its logical family.
    pub(crate) fn dismiss_family(
        &self,
        reason: PopupDismissReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.owns_top_family() {
            let layer = self.session.borrow().layer.clone();
            layer.dismiss(reason, window, cx);
        }
    }

    pub(crate) fn owns_top_family(&self) -> bool {
        let layer = self.session.borrow().layer.clone();
        self.layers
            .borrow()
            .top()
            .is_some_and(|top| top == layer || top.is_descendant_of(&layer))
    }

    pub(crate) fn complete_exit(
        &self,
        token: PopupExitToken,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<(), PopupCompletionError> {
        let presence = self.session.borrow().presence.complete_exit(token)?;
        self.session.borrow_mut().presence = presence;
        self.report_complete(PopupVisibility::Hidden, window, cx);
        window.refresh();
        Ok(())
    }

    fn report_complete(&self, visibility: PopupVisibility, window: &Window, cx: &mut App) {
        let callback = self.session.borrow().on_complete.clone();
        if let Some(callback) = callback {
            window.defer(cx, move |window, cx| callback(visibility, window, cx));
        }
    }

    fn decorate_surface(
        &self,
        element: Stateful<Div>,
        measure: Option<PopupMeasurement>,
    ) -> Stateful<Div> {
        let outside = self.clone();
        let measured = self.clone();
        element
            .on_prepainted(move |bounds, window, cx| {
                let bounds = window.element_to_window(bounds);
                measured.session.borrow().layer.set_popup_bounds(bounds);
                if let Some(measure) = &measure {
                    measure(bounds, window, cx);
                }
            })
            .on_mouse_down_out(move |event, window, cx| {
                let layer = outside.layers.borrow().outside_target(event.position);
                let owned = outside.session.borrow().layer.clone();
                if layer.as_ref().is_some_and(|layer| layer == &owned) {
                    if owned.modality() == PopupModality::Modal {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                    owned.dismiss(PopupDismissReason::OutsidePress, window, cx);
                }
            })
    }

    pub(crate) fn decorate_passive_popup(&self, element: Stateful<Div>) -> Stateful<Div> {
        self.decorate_surface(element, None)
    }

    pub(crate) fn decorate_popup(&self, element: Stateful<Div>) -> Stateful<Div> {
        self.decorate_measured_popup(element, None)
    }

    pub(crate) fn decorate_measured_popup(
        &self,
        element: Stateful<Div>,
        measure: Option<PopupMeasurement>,
    ) -> Stateful<Div> {
        let keyboard = self.clone();
        self.decorate_surface(self.with_focus_key_context(element), measure)
            .track_focus(&self.focus_handle().tab_stop(false))
            .capture_key_down(move |event, window, cx| {
                let owned = keyboard.session.borrow().layer.clone();
                if !keyboard.layers.borrow().is_top(&owned) {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "escape" => {
                        window.prevent_default();
                        cx.stop_propagation();
                        owned.dismiss(PopupDismissReason::EscapeKey, window, cx);
                    }
                    "tab" => {
                        window.prevent_default();
                        cx.stop_propagation();
                        let direction = if event.keystroke.modifiers.shift {
                            PopupTabDirection::Backward
                        } else {
                            PopupTabDirection::Forward
                        };
                        keyboard.tab_in_content(direction, window, cx);
                    }
                    _ => {}
                }
            })
    }

    fn positioner(
        &self,
        options: PopupPositionOptions,
        child: impl IntoElement,
    ) -> PopupPositioner {
        PopupPositioner {
            child: child.into_any_element(),
            handle: self.clone(),
            interaction_region: None,
            placement: PopupPlacement::Anchored {
                options,
                text_alignment: None,
            },
        }
    }

    pub(crate) fn positioned(
        &self,
        options: PopupPositionOptions,
        child: impl IntoElement,
    ) -> gpui::Deferred {
        self.positioner(options, child).deferred()
    }

    pub(crate) fn positioned_in_region(
        &self,
        options: PopupPositionOptions,
        interaction_region: Rc<Cell<Option<Bounds<Pixels>>>>,
        child: impl IntoElement,
    ) -> gpui::Deferred {
        let mut positioner = self.positioner(options, child);
        positioner.interaction_region = Some(interaction_region);
        positioner.deferred()
    }

    pub(crate) fn is_topmost_interactive(&self) -> bool {
        let state = self.session.borrow();
        state.presence.is_interactive() && self.layers.borrow().is_top(&state.layer)
    }

    pub(crate) fn edge(
        &self,
        edge: PopupEdge,
        displacement: Pixels,
        child: impl IntoElement,
    ) -> gpui::Deferred {
        PopupPositioner {
            child: child.into_any_element(),
            handle: self.clone(),
            interaction_region: None,
            placement: PopupPlacement::Edge { edge, displacement },
        }
        .deferred()
    }

    pub(crate) fn centered(&self, child: impl IntoElement) -> gpui::Deferred {
        PopupPositioner {
            child: child.into_any_element(),
            handle: self.clone(),
            interaction_region: None,
            placement: PopupPlacement::Centered,
        }
        .deferred()
    }

    pub(crate) fn viewport_anchored(
        &self,
        anchor: PopupViewportAnchor,
        child: impl IntoElement,
    ) -> gpui::Deferred {
        anchor.validate();
        PopupPositioner {
            child: child.into_any_element(),
            handle: self.clone(),
            interaction_region: None,
            placement: PopupPlacement::Viewport(anchor),
        }
        .deferred()
    }
    pub(crate) fn edge_resolved(
        &self,
        edge: PopupEdge,
        displacement: PopupEdgeDisplacement,
        child: impl IntoElement,
    ) -> gpui::Deferred {
        PopupPositioner {
            child: child.into_any_element(),
            handle: self.clone(),
            interaction_region: None,
            placement: PopupPlacement::ResolvedEdge { edge, displacement },
        }
        .deferred()
    }

    pub(crate) fn positioned_aligned_scrolled(
        &self,
        options: PopupPositionOptions,
        reference: Rc<Cell<Option<Bounds<Pixels>>>>,
        target: Rc<Cell<Option<LayoutId>>>,
        scroll: PopupScrollAlignment,
        child: impl IntoElement,
    ) -> gpui::Deferred {
        PopupPositioner {
            child: child.into_any_element(),
            handle: self.clone(),
            interaction_region: None,
            placement: PopupPlacement::Anchored {
                options,
                text_alignment: Some(PopupTextAlignment {
                    reference,
                    target,
                    scroll,
                }),
            },
        }
        .deferred()
    }
}

pub(crate) enum PopupScrollAlignment {
    Initialize(crate::scroll_area::ScrollViewport),
    Preserve(crate::scroll_area::ScrollViewport),
}

struct PopupTextAlignment {
    scroll: PopupScrollAlignment,
    reference: Rc<Cell<Option<Bounds<Pixels>>>>,
    target: Rc<Cell<Option<LayoutId>>>,
}

#[derive(Clone, Copy)]
struct AlignedScrollPlacement {
    growth: ScrollGrowth,
    edge_gap: Pixels,
    revision: u64,
}

impl PopupTextAlignment {
    fn desired_origin(
        &self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
    ) -> (Bounds<Pixels>, gpui::Point<Pixels>) {
        let reference = self
            .reference
            .get()
            .expect("aligned popup requires measured reference text");
        let target = self.scroll.viewport().prepared_list_target().unwrap_or_else(|| {
            let layout = self.target.get()
                .expect("aligned popup requires current target text layout");
            window.layout_bounds(layout)
        });
        let target = window.element_to_window(target);
        let child = window.element_to_window(bounds);
        (
            reference,
            point(
                reference.left() - (target.left() - child.left()),
                reference.center().y - (target.center().y - child.top()),
            ),
        )
    }
}
impl PopupScrollAlignment {
    fn viewport(&self) -> &crate::scroll_area::ScrollViewport {
        match self {
            Self::Initialize(viewport) | Self::Preserve(viewport) => viewport,
        }
    }
}

#[cfg(test)]
mod submenu_regressions {
    use super::*;
    use gpui::{Context, Render, TestAppContext, VisualTestContext, div};
    use std::cell::{Cell, RefCell};

    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    struct InitialFocusFixture {
        trigger: FocusHandle,
    }
    impl Render for InitialFocusFixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let popup = PopupHandle::for_element("composite-none".into(), window, cx);
            popup.synchronize_with_focus(
                PopupVisibility::Visible,
                PopupExit::Immediate,
                PopupModality::NonModal,
                PopupFocusOptions {
                    policy: PopupFocusPolicy::Composite,
                    initial: PopupFocusTarget::None,
                    final_target: PopupFocusTarget::None,
                },
                self.trigger.clone(),
                Rc::new(|_, _, _| {}),
                None,
                window,
                cx,
            );
            div().id("visible-trigger").track_focus(&self.trigger)
        }
    }
    #[gpui::test]
    fn composite_initial_none_preserves_the_actual_trigger_focus(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| {
            let trigger = cx.focus_handle();
            trigger.focus(window, cx);
            InitialFocusFixture { trigger }
        });
        draw(cx);
        cx.update(|window, cx| assert!(view.read(cx).trigger.is_focused(window)));
    }

    type CapturedWeak = Rc<RefCell<Option<std::rc::Weak<RefCell<PopupSession>>>>>;
    struct FamilyFixture {
        mounted: bool,
        parent_visible: bool,
        trigger: FocusHandle,
        parent: CapturedWeak,
        other: CapturedWeak,
        child: Rc<RefCell<Option<PopupHandle>>>,
        calls: Rc<Cell<(usize, usize, usize)>>,
    }
    impl Render for FamilyFixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if !self.mounted {
                return div();
            }
            let parent = PopupHandle::for_element("family-parent".into(), window, cx);
            let other = PopupHandle::for_element("unrelated-root".into(), window, cx);
            for (index, popup, visible) in [(0, &parent, self.parent_visible), (1, &other, true)] {
                let calls = self.calls.clone();
                popup.synchronize_with_focus(
                    if visible {
                        PopupVisibility::Visible
                    } else {
                        PopupVisibility::Hidden
                    },
                    PopupExit::Immediate,
                    PopupModality::NonModal,
                    PopupFocusOptions {
                        policy: PopupFocusPolicy::Composite,
                        initial: PopupFocusTarget::None,
                        final_target: PopupFocusTarget::None,
                    },
                    self.trigger.clone(),
                    Rc::new(move |_, _, _| {
                        let (parent, other, child) = calls.get();
                        calls.set(if index == 0 {
                            (parent + 1, other, child)
                        } else {
                            (parent, other + 1, child)
                        });
                    }),
                    None,
                    window,
                    cx,
                );
            }
            let ambient = other.session.borrow().layer.clone();
            let child = window.with_element_context(ambient, |window| {
                PopupHandle::child_for_element("explicit-child".into(), &parent, window, cx)
            });
            let calls = self.calls.clone();
            child.synchronize_with_focus(
                // Deliberately retain child visibility when its explicit parent closes.
                PopupVisibility::Visible,
                PopupExit::Immediate,
                PopupModality::NonModal,
                PopupFocusOptions {
                    policy: PopupFocusPolicy::Composite,
                    initial: PopupFocusTarget::None,
                    final_target: PopupFocusTarget::None,
                },
                self.trigger.clone(),
                Rc::new(move |_, _, _| {
                    let (parent, other, child) = calls.get();
                    calls.set((parent, other, child + 1));
                }),
                None,
                window,
                cx,
            );
            *self.parent.borrow_mut() = Some(Rc::downgrade(&parent.session));
            *self.other.borrow_mut() = Some(Rc::downgrade(&other.session));
            *self.child.borrow_mut() = Some(child);
            div()
        }
    }
    #[gpui::test]
    fn explicit_parent_and_family_dismissal_do_not_depend_on_drawing_placement(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| FamilyFixture {
            mounted: true,
            parent_visible: true,
            trigger: cx.focus_handle(),
            parent: Rc::new(RefCell::new(None)),
            other: Rc::new(RefCell::new(None)),
            child: Rc::new(RefCell::new(None)),
            calls: Rc::new(Cell::new((0, 0, 0))),
        });
        draw(cx);
        cx.update(|window, cx| {
            let (child, parent_session, other_session, calls) = {
                let view = view.read(cx);
                (
                    view.child.borrow().as_ref().unwrap().clone(),
                    view.parent.borrow().as_ref().unwrap().upgrade().unwrap(),
                    view.other.borrow().as_ref().unwrap().upgrade().unwrap(),
                    view.calls.clone(),
                )
            };
            let parent = PopupHandle {
                session: parent_session,
                layers: child.layers.clone(),
            };
            let other = PopupHandle {
                session: other_session,
                layers: child.layers.clone(),
            };
            assert!(
                child
                    .session
                    .borrow()
                    .layer
                    .has_parent(&parent.session.borrow().layer)
            );
            assert!(
                !child
                    .session
                    .borrow()
                    .layer
                    .has_parent(&other.session.borrow().layer)
            );
            other.dismiss_family(PopupDismissReason::Selection, window, cx);
            assert_eq!(calls.get(), (0, 0, 0));
            parent.dismiss_family(PopupDismissReason::Selection, window, cx);
            assert_eq!(calls.get(), (1, 0, 0));
        });
        view.update(cx, |view, cx| {
            view.parent_visible = false;
            cx.notify();
        });
        draw(cx);
        cx.update(|window, cx| {
            let (child, calls) = {
                let view = view.read(cx);
                (
                    view.child.borrow().as_ref().unwrap().clone(),
                    view.calls.clone(),
                )
            };
            assert!(!child.owns_top_family());
            child.dismiss(PopupDismissReason::EscapeKey, window, cx);
            assert_eq!(calls.get(), (1, 0, 0));
        });
        let child = view.read_with(cx, |view, _| view.child.borrow().as_ref().unwrap().clone());
        let weak_parent =
            view.read_with(cx, |view, _| view.parent.borrow().as_ref().unwrap().clone());
        view.update(cx, |view, cx| {
            view.mounted = false;
            cx.notify();
        });
        for _ in 0..3 {
            draw(cx);
        }
        assert!(
            weak_parent.upgrade().is_none(),
            "retaining a child must not retain its parent session"
        );
        assert!(!child.owns_top_family());
    }
    #[gpui::test]
    #[should_panic(expected = "explicit popup parent must belong to the target window registry")]
    fn explicit_parent_from_another_window_is_rejected(cx: &mut TestAppContext) {
        let (view, first) = cx.add_window_view(|_, cx| FamilyFixture {
            mounted: true,
            parent_visible: true,
            trigger: cx.focus_handle(),
            parent: Rc::new(RefCell::new(None)),
            other: Rc::new(RefCell::new(None)),
            child: Rc::new(RefCell::new(None)),
            calls: Rc::new(Cell::new((0, 0, 0))),
        });
        draw(first);
        let parent = first.update(|_, cx| {
            let child = view.read(cx).child.borrow().as_ref().unwrap().clone();
            let session = view
                .read(cx)
                .parent
                .borrow()
                .as_ref()
                .unwrap()
                .upgrade()
                .unwrap();
            PopupHandle {
                session,
                layers: child.layers,
            }
        });
        let (_, second) = cx.add_window_view(|_, cx| InitialFocusFixture {
            trigger: cx.focus_handle(),
        });
        second.update(|window, cx| {
            PopupHandle::child_for_element("foreign-child".into(), &parent, window, cx);
        });
    }
}
fn local_height(window: &Window, height: Pixels) -> Pixels {
    window
        .window_to_element(Bounds::new(point(px(0.), px(0.)), size(px(0.), height)))
        .expect("aligned popup requires an invertible transform")
        .size
        .height
}
fn visual_height(window: &Window, height: Pixels) -> Pixels {
    window
        .element_to_window(Bounds::new(point(px(0.), px(0.)), size(px(0.), height)))
        .size
        .height
}
fn place_aligned_scroll(
    handle: &PopupHandle,
    alignment: &PopupTextAlignment,
    layout: LayoutId,
    containing: gpui::Size<Pixels>,
    viewport: Bounds<Pixels>,
    options: PopupPositionOptions,
    presence: PopupPresence,
    window: &mut Window,
    cx: &mut App,
) -> Bounds<Pixels> {
    let controller = alignment.scroll.viewport();
    let padding = options.collision_padding;
    let top = viewport.top() + padding.top;
    let bottom = (viewport.bottom() - padding.bottom).max(top);
    window.set_layout_maximum(layout, containing, containing, cx);
    let cap = window.layout_bounds(layout).size;
    let previous = handle.session.borrow().aligned_scroll;
    let initialize =
        matches!(alignment.scroll, PopupScrollAlignment::Initialize(_)) || previous.is_none();
    let (mut placement, position) = if initialize {
        let mut bounds = window.layout_bounds(layout);
        controller.prepare_layout(window, cx);
        let (_, desired) = alignment.desired_origin(bounds, window);
        // A leading item starts at scroll zero. Consume bottom overflow in
        // surface height instead of requesting an impossible positive offset.
        let height = cap
            .height
            .min(local_height(window, (bottom - desired.y).max(px(0.))));
        if height < cap.height {
            window.set_layout_maximum(layout, size(containing.width, height), containing, cx);
            bounds = window.layout_bounds(layout);
        }
        let metrics = controller.prepare_layout(window, cx);
        let (reference, desired) = alignment.desired_origin(bounds, window);
        let mut popup_size = window.element_to_window(bounds).size;
        let origin = aligned_scroll_origin(desired, reference, popup_size, viewport, padding);
        let shortage = ((origin.y - desired.y).max(px(0.))
            - visual_height(window, metrics.maximum.y))
        .max(px(0.));
        if shortage > px(0.) {
            let height = (bounds.size.height - local_height(window, shortage)).max(px(0.));
            window.set_layout_maximum(layout, size(containing.width, height), containing, cx);
            bounds = window.layout_bounds(layout);
            popup_size = window.element_to_window(bounds).size;
        }
        controller.prepare_layout(window, cx);
        let (reference, desired) = alignment.desired_origin(bounds, window);
        let origin = aligned_scroll_origin(desired, reference, popup_size, viewport, padding);
        let desired_local = window
            .window_to_element(Bounds::new(desired, popup_size))
            .expect("aligned popup requires inverse text geometry");
        let placed_local = window
            .window_to_element(Bounds::new(origin, popup_size))
            .expect("aligned popup requires inverse placement geometry");
        controller.set_layout_offset(point(px(0.), desired_local.top() - placed_local.top()), cx);
        let metrics = controller.prepare_layout(window, cx);
        let edge = if -metrics.offset.y >= metrics.maximum.y - SCROLL_EDGE_TOLERANCE {
            ScrollGrowthEdge::Top
        } else {
            ScrollGrowthEdge::Bottom
        };
        let gap = match edge {
            ScrollGrowthEdge::Top => origin.y - top,
            ScrollGrowthEdge::Bottom => bottom - (origin.y + popup_size.height),
        };
        (
            AlignedScrollPlacement {
                growth: ScrollGrowth {
                    edge,
                    height: bounds.size.height,
                    phase: if bounds.size.height >= cap.height {
                        ScrollGrowthPhase::Capped
                    } else {
                        ScrollGrowthPhase::Growing
                    },
                },
                edge_gap: local_height(window, gap.max(px(0.))),
                revision: metrics.revision,
            },
            Bounds::new(origin, popup_size),
        )
    } else {
        let mut placement = previous.expect("preserved aligned placement was initialized");
        let old_height = placement.growth.height;
        window.set_layout_maximum(
            layout,
            size(containing.width, old_height.min(cap.height)),
            containing,
            cx,
        );
        let mut bounds = window.layout_bounds(layout);
        placement.growth.height = bounds.size.height;
        if bounds.size.height < old_height {
            placement.growth.phase = ScrollGrowthPhase::Capped;
        }
        let mut metrics = controller.prepare_layout(window, cx);
        if metrics.revision != placement.revision && presence.is_interactive() {
            let plan = plan_scroll_growth(
                placement.growth,
                cap.height,
                -metrics.offset.y,
                metrics.maximum.y,
            );
            window.set_layout_maximum(layout, size(containing.width, plan.height), containing, cx);
            bounds = window.layout_bounds(layout);
            let previous_offset = metrics.offset;
            metrics = controller.prepare_layout(window, cx);
            let offset = match plan.offset {
                ScrollOffsetAdjustment::Preserve => previous_offset.y,
                ScrollOffsetAdjustment::Start => px(0.),
                ScrollOffsetAdjustment::End => -metrics.maximum.y,
                ScrollOffsetAdjustment::Exact(value) => -value,
            };
            controller.set_layout_offset(point(previous_offset.x, offset), cx);
            metrics = controller.prepare_layout(window, cx);
            placement.growth.phase = plan.phase;
            placement.growth.height = bounds.size.height;
        }
        placement.revision = metrics.revision;
        let popup_size = window.element_to_window(bounds).size;
        let (reference, desired) = alignment.desired_origin(bounds, window);
        let left = aligned_scroll_origin(desired, reference, popup_size, viewport, padding).x;
        let gap = visual_height(window, placement.edge_gap);
        let y = match placement.growth.edge {
            ScrollGrowthEdge::Top => top + gap,
            ScrollGrowthEdge::Bottom => bottom - gap - popup_size.height,
        }
        .clamp(top, (bottom - popup_size.height).max(top));
        (placement, Bounds::new(point(left, y), popup_size))
    };
    // The final viewport origin is supplied during actual child prepaint. Only
    // pure geometry and request revision survive in the popup session.
    placement.growth.height = window.layout_bounds(layout).size.height;
    handle.session.borrow_mut().aligned_scroll = Some(placement);
    position
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupEdge {
    Top,
    Right,
    Bottom,
    Left,
}
impl PopupEdge {
    fn place(
        self,
        viewport: Bounds<Pixels>,
        popup: gpui::Size<Pixels>,
        displacement: Pixels,
    ) -> Bounds<Pixels> {
        let origin = match self {
            Self::Top => point(
                viewport.center().x - popup.width / 2.,
                viewport.top() - displacement,
            ),
            Self::Right => point(
                viewport.right() - popup.width + displacement,
                viewport.center().y - popup.height / 2.,
            ),
            Self::Bottom => point(
                viewport.center().x - popup.width / 2.,
                viewport.bottom() - popup.height + displacement,
            ),
            Self::Left => point(
                viewport.left() - displacement,
                viewport.center().y - popup.height / 2.,
            ),
        };
        Bounds::new(origin, popup)
    }
}

/// Positions a surface by matching fractional points in the viewport and the surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupViewportAnchor {
    pub viewport: gpui::Point<f32>,
    pub surface: gpui::Point<f32>,
}
impl PopupViewportAnchor {
    pub(crate) fn validate(self) {
        assert!(
            [
                self.viewport.x,
                self.viewport.y,
                self.surface.x,
                self.surface.y
            ]
            .iter()
            .all(|value| value.is_finite() && (0. ..=1.).contains(value)),
            "Popup viewport and surface anchor fractions must be finite and between zero and one"
        );
    }
}
enum PopupPlacement {
    Anchored {
        options: PopupPositionOptions,
        text_alignment: Option<PopupTextAlignment>,
    },
    Centered,
    Viewport(PopupViewportAnchor),
    Edge {
        edge: PopupEdge,
        displacement: Pixels,
    },
    ResolvedEdge {
        edge: PopupEdge,
        displacement: PopupEdgeDisplacement,
    },
}

#[derive(Clone, Copy)]
enum ResolvedPopupPlacement {
    Anchored(PopupGeometry),
    Centered(Bounds<Pixels>),
    Edge(Bounds<Pixels>, PopupEdge),
}
impl ResolvedPopupPlacement {
    fn bounds(self) -> Bounds<Pixels> {
        match self {
            Self::Anchored(geometry) => geometry.position.bounds,
            Self::Centered(bounds) | Self::Edge(bounds, _) => bounds,
        }
    }

    fn with_scope<R>(self, window: &mut Window, draw: impl FnOnce(&mut Window) -> R) -> R {
        match self {
            Self::Anchored(geometry) => window.with_element_context(geometry, draw),
            Self::Centered(_) | Self::Edge(_, _) => draw(window),
        }
    }
}

#[derive(Clone, Copy)]
struct PopupFrame {
    placement: ResolvedPopupPlacement,
    surface: PopupSurfaceState,
    motion: PopupMotionValue,
    scale: gpui::Point<f32>,
    pivot: gpui::Point<Pixels>,
    translation: gpui::Point<Pixels>,
    backdrop: Option<PopupBackdrop>,
    backdrop_bounds: Option<Bounds<Pixels>>,
    backdrop_opacity: f32,
}

impl PopupFrame {
    fn with_geometry<R>(self, window: &mut Window, draw: impl FnOnce(&mut Window) -> R) -> R {
        window.with_element_translation(self.translation, |window| {
            window.with_element_scale_xy(self.pivot, self.scale, |window| {
                self.placement.with_scope(window, |window| {
                    window.with_element_context(self.surface, draw)
                })
            })
        })
    }
}

fn popup_surface_state(
    placement: ResolvedPopupPlacement,
    options: Option<PopupPositionOptions>,
    origin: PopupTransformOrigin,
    phase: PopupPhase,
) -> PopupSurfaceState {
    let bounds = placement.bounds();
    let mut state = PopupSurfaceState {
        bounds,
        anchor: None,
        side: None,
        align: None,
        transform_origin: bounds.center(),
        phase,
    };
    if let ResolvedPopupPlacement::Edge(_, edge) = placement {
        state.side = Some(match edge {
            PopupEdge::Top => PopupSide::Bottom,
            PopupEdge::Right => PopupSide::Left,
            PopupEdge::Bottom => PopupSide::Top,
            PopupEdge::Left => PopupSide::Right,
        });
    }
    if let ResolvedPopupPlacement::Anchored(geometry) = placement {
        let options = options.expect("anchored surface requires positioning options");
        let anchor = geometry.anchor;
        let side = geometry.position.side;
        let align = geometry.position.align;
        let vertical = matches!(side, PopupSide::Top | PopupSide::Bottom);
        let (start, end, anchor_start, anchor_end, center) = if vertical {
            (
                bounds.left(),
                bounds.right(),
                anchor.left(),
                anchor.right(),
                anchor.center().x,
            )
        } else {
            (
                bounds.top(),
                bounds.bottom(),
                anchor.top(),
                anchor.bottom(),
                anchor.center().y,
            )
        };
        let padding = match origin {
            PopupTransformOrigin::Aligned => px(0.),
            PopupTransformOrigin::Anchor { padding } => padding.min((end - start) / 2.).max(px(0.)),
        };
        let projected = center.max(start + padding).min(end - padding);
        let cross = if matches!(origin, PopupTransformOrigin::Aligned) {
            let aligned_origin = match align {
                PopupAlign::Start => anchor_start + options.align_offset,
                PopupAlign::End => anchor_end - (end - start) - options.align_offset,
                PopupAlign::Center => start,
            };
            if (start - aligned_origin).abs() <= px(1.) {
                match align {
                    PopupAlign::Start => start,
                    PopupAlign::End => end,
                    PopupAlign::Center => projected,
                }
            } else {
                projected
            }
        } else {
            projected
        };
        state.anchor = Some(anchor);
        state.side = Some(side);
        state.align = Some(align);
        state.transform_origin = match side {
            PopupSide::Bottom => point(cross, bounds.top() - options.side_offset),
            PopupSide::Top => point(cross, bounds.bottom() + options.side_offset),
            PopupSide::Right => point(bounds.left() - options.side_offset, cross),
            PopupSide::Left => point(bounds.right() + options.side_offset, cross),
        };
        if vertical && bounds.top() < anchor.bottom() && bounds.bottom() > anchor.top() {
            state.transform_origin.y = anchor.center().y;
        }
    }
    state
}

fn popup_motion_offset(side: Option<PopupSide>, offset: Pixels) -> gpui::Point<Pixels> {
    match side {
        Some(PopupSide::Top) => point(px(0.), offset),
        Some(PopupSide::Bottom) => point(px(0.), -offset),
        Some(PopupSide::Left) => point(offset, px(0.)),
        Some(PopupSide::Right) => point(-offset, px(0.)),
        None => point(px(0.), px(0.)),
    }
}

struct PopupPositioner {
    child: AnyElement,
    handle: PopupHandle,
    interaction_region: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
    placement: PopupPlacement,
}

impl PopupPositioner {
    fn deferred(self) -> gpui::Deferred {
        let priority = self
            .handle
            .layers
            .borrow()
            .priority(&self.handle.session.borrow().layer);
        gpui::deferred(self)
            .with_priority(priority)
            .with_clipping(gpui::DeferredClipping::Viewport)
    }
}

impl IntoElement for PopupPositioner {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for PopupPositioner {
    type RequestLayoutState = LayoutId;
    type PrepaintState = Option<PopupFrame>;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, LayoutId) {
        let layer = self.handle.session.borrow().layer.clone();
        let child =
            window.with_element_context(layer, |window| self.child.request_layout(window, cx));
        let layout = window.request_layout(
            Style {
                position: Position::Absolute,
                ..Style::default()
            },
            [child],
            cx,
        );
        (layout, child)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child_layout: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<PopupFrame> {
        let (measured_anchor, layer, presence) = {
            let state = self.handle.session.borrow();
            (state.anchor.get(), state.layer.clone(), state.presence)
        };
        if let Some(region) = &self.interaction_region {
            layer.set_trigger_bounds(region.get().expect(
                "popup interaction region must be measured before its deferred content in the same frame",
            ));
        }
        let viewport = window.fully_visible_bounds();
        let (child_bounds, placement) = match &self.placement {
            PopupPlacement::Anchored {
                options,
                text_alignment,
            } => {
                let Some(anchor) = measured_anchor else {
                    panic!(
                        "popup trigger must be measured before its positioned content in the same frame"
                    );
                };
                if let Some(offset) = options.min_anchor_width {
                    let padding = options.collision_padding;
                    let containing = Bounds::new(
                        viewport.origin,
                        size(
                            (viewport.size.width - padding.left - padding.right).max(px(0.)),
                            (viewport.size.height - padding.top - padding.bottom).max(px(0.)),
                        ),
                    );
                    let (Some(containing), Some(anchor)) = (
                        window.window_to_element(containing),
                        window.window_to_element(anchor),
                    ) else {
                        return None;
                    };
                    window.set_layout_constraints(
                        *child_layout,
                        gpui::LayoutConstraints {
                            minimum: size(Some((anchor.size.width + offset).max(px(0.))), None),
                            maximum: size(None, None),
                            containing_block: containing.size,
                        },
                        cx,
                    );
                }
                if self.handle.session.borrow().prefer_anchor_width {
                    let local_anchor = window.window_to_element(anchor)?;
                    let local_viewport = window.window_to_element(viewport)?;
                    window.set_layout_preferred_size(
                        *child_layout,
                        size(Some((local_anchor.size.width + options.min_anchor_width.unwrap_or(px(0.))).max(px(0.))), None),
                        local_viewport.size,
                        cx,
                    );
                }
                let natural_bounds = window.layout_bounds(*child_layout);
                let natural_size = window.element_to_window(natural_bounds).size;
                let natural_position = resolve_position(anchor, natural_size, viewport, *options);
                let available = if text_alignment.is_some() {
                    let padding = options.collision_padding;
                    size(
                        (viewport.size.width - padding.left - padding.right).max(px(0.)),
                        (viewport.size.height - padding.top - padding.bottom).max(px(0.)),
                    )
                } else {
                    natural_position.available_size
                };
                let Some(local_limit) =
                    window.window_to_element(Bounds::new(viewport.origin, available))
                else {
                    return None;
                };
                let (child_bounds, position) = if let Some(alignment) = &text_alignment {
                    let bounds = place_aligned_scroll(
                        &self.handle,
                        alignment,
                        *child_layout,
                        local_limit.size,
                        viewport,
                        *options,
                        presence,
                        window,
                        cx,
                    );
                    let mut position = resolve_position(anchor, bounds.size, viewport, *options);
                    position.bounds = bounds;
                    (window.layout_bounds(*child_layout), position)
                } else {
                    self.handle.session.borrow_mut().aligned_scroll = None;
                    if !self.handle.session.borrow().prefer_anchor_width {
                        window.set_layout_preferred_size(
                            *child_layout,
                            size(Some(natural_bounds.size.width), None),
                            local_limit.size,
                            cx,
                        );
                    }
                    window.constrain_layout(*child_layout, local_limit.size, cx);
                    let child_bounds = window.layout_bounds(*child_layout);
                    let popup_size = window.element_to_window(child_bounds).size;
                    (
                        child_bounds,
                        resolve_position(anchor, popup_size, viewport, *options),
                    )
                };
                (
                    child_bounds,
                    ResolvedPopupPlacement::Anchored(PopupGeometry { anchor, position }),
                )
            }
            PopupPlacement::Edge { edge, .. } | PopupPlacement::ResolvedEdge { edge, .. } => {
                let Some(local_viewport) = window.window_to_element(viewport) else {
                    return None;
                };
                self.handle.session.borrow_mut().aligned_scroll = None;
                window.constrain_layout(*child_layout, local_viewport.size, cx);
                let child_bounds = window.layout_bounds(*child_layout);
                let popup_size = window.element_to_window(child_bounds).size;
                let displacement = match &self.placement {
                    PopupPlacement::Edge { displacement, .. } => *displacement,
                    PopupPlacement::ResolvedEdge { displacement, .. } => {
                        displacement(edge.place(viewport, popup_size, px(0.)), window, cx)
                    }
                    _ => unreachable!("edge placement selected above"),
                };
                assert!(
                    f32::from(displacement).is_finite(),
                    "popup edge displacement must be finite"
                );
                if matches!(&self.placement, PopupPlacement::ResolvedEdge { .. }) {
                    self.handle.session.borrow_mut().last_edge_displacement = Some(displacement);
                }
                (
                    child_bounds,
                    ResolvedPopupPlacement::Edge(
                        edge.place(viewport, popup_size, displacement),
                        *edge,
                    ),
                )
            }
            PopupPlacement::Centered | PopupPlacement::Viewport(_) => {
                let Some(local_viewport) = window.window_to_element(viewport) else {
                    return None;
                };
                self.handle.session.borrow_mut().aligned_scroll = None;
                window.constrain_layout(*child_layout, local_viewport.size, cx);
                let child_bounds = window.layout_bounds(*child_layout);
                let popup_size = window.element_to_window(child_bounds).size;
                let anchor = match self.placement {
                    PopupPlacement::Viewport(anchor) => anchor,
                    _ => PopupViewportAnchor {
                        viewport: point(0.5, 0.5),
                        surface: point(0.5, 0.5),
                    },
                };
                let bounds = Bounds::new(
                    point(
                        viewport.left() + viewport.size.width * anchor.viewport.x
                            - popup_size.width * anchor.surface.x,
                        viewport.top() + viewport.size.height * anchor.viewport.y
                            - popup_size.height * anchor.surface.y,
                    ),
                    popup_size,
                );
                (child_bounds, ResolvedPopupPlacement::Centered(bounds))
            }
        };
        let Some(local_bounds) = window.window_to_element(placement.bounds()) else {
            // A zero-scale subtree has no invertible or interactive placement.
            return None;
        };
        if presence.is_interactive() && layer.modality() == PopupModality::Modal {
            let viewport = window.fully_visible_bounds();
            let areas = match placement {
                ResolvedPopupPlacement::Centered(_) | ResolvedPopupPlacement::Edge(_, _) => {
                    [Some(viewport), None, None, None]
                }
                ResolvedPopupPlacement::Anchored(_) => match layer.trigger_bounds() {
                    None => [Some(viewport), None, None, None],
                    Some(bounds) => {
                        let trigger = bounds.intersect(&viewport);
                        // The trigger remains operable while the modal surface blocks the rest of the window.
                        [
                            Bounds::new(
                                viewport.origin,
                                size(
                                    viewport.size.width,
                                    (trigger.top() - viewport.top()).max(px(0.)),
                                ),
                            ),
                            Bounds::new(
                                point(viewport.left(), trigger.bottom()),
                                size(
                                    viewport.size.width,
                                    (viewport.bottom() - trigger.bottom()).max(px(0.)),
                                ),
                            ),
                            Bounds::new(
                                point(viewport.left(), trigger.top()),
                                size(
                                    (trigger.left() - viewport.left()).max(px(0.)),
                                    trigger.size.height,
                                ),
                            ),
                            Bounds::new(
                                point(trigger.right(), trigger.top()),
                                size(
                                    (viewport.right() - trigger.right()).max(px(0.)),
                                    trigger.size.height,
                                ),
                            ),
                        ]
                        .map(Some)
                    }
                },
            };
            for area in areas.into_iter().flatten() {
                if area.size.width > px(0.) && area.size.height > px(0.) {
                    let Some(local) = window.window_to_element(area) else {
                        return None;
                    };
                    window.insert_hitbox(local, HitboxBehavior::BlockMouse);
                }
            }
        }
        let (motion, origin, backdrop, backdrop_opacity, opacity_resolver) = {
            let state = self.handle.session.borrow();
            let motion = if matches!(&self.placement, PopupPlacement::ResolvedEdge { .. }) {
                let displacement = state
                    .last_edge_displacement
                    .expect("resolved edge was measured above");
                let mut value = state
                    .motion_state
                    .as_ref()
                    .map(|motion| {
                        motion.value_with_edge(Instant::now(), cx.reduce_motion(), displacement)
                    })
                    .unwrap_or_else(|| {
                        let mut value = PopupMotionValue::visible();
                        value.offset = displacement;
                        value
                    });
                value.offset -= displacement;
                value
            } else {
                state
                    .motion_state
                    .as_ref()
                    .map(|motion| motion.value(Instant::now(), cx.reduce_motion()))
                    .unwrap_or_else(PopupMotionValue::visible)
            };
            let origin = state
                .motion
                .as_ref()
                .map(|motion| motion.origin)
                .unwrap_or(PopupTransformOrigin::Aligned);
            let opacity = state
                .backdrop_motion_state
                .as_ref()
                .map(|fade| fade.value(Instant::now(), cx.reduce_motion()))
                .unwrap_or(motion.opacity);
            (
                motion,
                origin,
                state.backdrop,
                opacity,
                state.backdrop_opacity.clone(),
            )
        };
        let opacity_multiplier = if let Some(resolve) = opacity_resolver {
            let update = resolve(window, cx);
            let opacity = update.opacity();
            assert!(
                opacity.is_finite() && (0. ..=1.).contains(&opacity),
                "popup backdrop opacity multiplier must be within zero and one"
            );
            let now = Instant::now();
            let mut session = self.handle.session.borrow_mut();
            let state = session
                .backdrop_opacity_state
                .get_or_insert_with(|| BackdropOpacityState::new(opacity));
            let update = if cx.reduce_motion() {
                PopupBackdropOpacityTarget::Immediate(opacity)
            } else if !presence.is_interactive()
                && matches!(update, PopupBackdropOpacityTarget::Transition { .. })
            {
                PopupBackdropOpacityTarget::Immediate(state.value(now))
            } else {
                update
            };
            let value = state.synchronize(update, now);
            if state.fade.as_ref().is_some_and(|fade| !fade.finished(now)) {
                window.request_animation_frame();
            }
            value
        } else {
            self.handle.session.borrow_mut().backdrop_opacity_state = None;
            1.
        };
        let backdrop_opacity = backdrop_opacity * opacity_multiplier;
        let options = match self.placement {
            PopupPlacement::Anchored { options, .. } => Some(options),
            _ => None,
        };
        let surface = popup_surface_state(placement, options, origin, presence.phase());
        let own_extent = match surface.side {
            Some(PopupSide::Top | PopupSide::Bottom) => surface.bounds.size.height,
            Some(PopupSide::Left | PopupSide::Right) => surface.bounds.size.width,
            None => px(0.),
        };
        let shift = popup_motion_offset(
            surface.side,
            motion.offset + own_extent * motion.offset_fraction,
        );
        let local_pivot = window
            .window_to_element(Bounds::new(surface.transform_origin, size(px(0.), px(0.))))?
            .origin;
        let parent_size = window
            .element_to_window(Bounds::new(point(px(0.), px(0.)), size(px(1.), px(1.))))
            .size;
        let scale = self.handle.session.borrow().motion_axes.factors(motion.scale);
        let frame = PopupFrame {
            placement,
            surface,
            motion,
            scale,
            pivot: local_pivot,
            translation: point(shift.x / f32::from(parent_size.width), shift.y / f32::from(parent_size.height)),
            backdrop,
            backdrop_opacity,
            backdrop_bounds: if backdrop.is_some() {
                window.window_to_element(viewport)
            } else {
                None
            },
        };
        let visual_bounds = Bounds::new(
            point(
                surface.transform_origin.x
                    + (surface.bounds.left() - surface.transform_origin.x) * scale.x
                    + shift.x,
                surface.transform_origin.y
                    + (surface.bounds.top() - surface.transform_origin.y) * scale.y
                    + shift.y,
            ),
            size(
                surface.bounds.size.width * scale.x,
                surface.bounds.size.height * scale.y,
            ),
        );
        layer.set_popup_bounds(visual_bounds);
        let offset = local_bounds.origin - child_bounds.origin;
        window.with_element_offset(offset, |window| {
            frame.with_geometry(window, |window| {
                window.with_element_opacity(Some(frame.motion.opacity), |window| {
                    window.with_element_context(layer, |window| {
                        if presence.is_interactive() {
                            self.child.prepaint(window, cx);
                        } else {
                            window.with_inert_content(|window| self.child.prepaint(window, cx));
                        }
                    });
                });
            });
        });
        Some(frame)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutId,
        placement: &mut Option<PopupFrame>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(frame) = *placement else {
            return;
        };
        let (layer, presence) = {
            let state = self.handle.session.borrow();
            (state.layer.clone(), state.presence)
        };
        if presence.is_interactive() {
            let locked = self.handle.clone();
            let owned = layer.clone();
            window.on_mouse_event(move |event: &gpui::ScrollEvent, phase, window, cx| {
                if phase == gpui::DispatchPhase::Capture
                    && locked
                        .layers
                        .borrow()
                        .scroll_lock_target(event.position)
                        .as_ref()
                        == Some(&owned)
                {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            });
        }
        if let Some((backdrop, local)) = frame.backdrop.zip(frame.backdrop_bounds) {
            window.with_group_opacity(Some(frame.backdrop_opacity), |window| {
                if backdrop.blur_radius > px(0.) {
                    window.paint_backdrop_blur(
                        local,
                        gpui::Corners::default(),
                        backdrop.blur_radius,
                    );
                }
                window.paint_quad(gpui::fill(local, backdrop.color));
            });
        }
        frame.with_geometry(window, |window| {
            window.with_group_opacity(Some(frame.motion.opacity), |window| {
                window.with_element_context(layer, |window| {
                    if presence.is_interactive() {
                        self.child.paint(window, cx);
                    } else {
                        window.with_inert_content(|window| self.child.paint(window, cx));
                    }
                });
            });
        });
        self.handle.schedule_initial_focus(window, cx);
        let motion_pending = !cx.reduce_motion() && {
            let state = self.handle.session.borrow();
            let now = Instant::now();
            state
                .motion_state
                .as_ref()
                .is_some_and(|motion| !motion.finished(now))
                || state
                    .backdrop_motion_state
                    .as_ref()
                    .is_some_and(|fade| !fade.finished(now))
        };
        if presence.needs_animation_frame() || motion_pending {
            let handle = self.handle.clone();
            window.on_next_frame(move |window, cx| {
                let (was_present, is_present) = {
                    let mut state = handle.session.borrow_mut();
                    let was_present = state.presence.is_present();
                    state.presence = state.presence.at(Instant::now());
                    (was_present, state.presence.is_present())
                };
                if was_present && !is_present {
                    handle.report_complete(PopupVisibility::Hidden, window, cx);
                }
                window.refresh();
            });
        }
    }
}

#[cfg(test)]
mod nested_drawing_regression {
    use super::*;
    use gpui::{
        Context, Edges, Render, RenderOnce, TestAppContext, VisualTestContext, div, prelude::*,
    };

    type Trace = Rc<RefCell<Vec<(&'static str, bool)>>>;
    type Captured = Rc<RefCell<Option<PopupHandle>>>;

    fn observe(trace: &Trace, stage: &'static str, expected: &PopupLayer, window: &Window) {
        trace.borrow_mut().push((
            stage,
            window.element_context::<PopupLayer>() == Some(expected),
        ));
    }

    #[derive(IntoElement)]
    struct LayerProbe {
        expected_parent: PopupLayer,
        child: Captured,
        trace: Trace,
    }
    impl RenderOnce for LayerProbe {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            observe(&self.trace, "render", &self.expected_parent, window);
            let child = PopupHandle::for_element("nested-session".into(), window, cx);
            child.synchronize_with_focus(
                PopupVisibility::Visible,
                PopupExit::Immediate,
                PopupModality::NonModal,
                PopupFocusOptions::new(PopupFocusPolicy::Composite),
                cx.focus_handle(),
                Rc::new(|_, _, _| {}),
                None,
                window,
                cx,
            );
            *self.child.borrow_mut() = Some(child);
            PhaseProbe {
                expected_parent: self.expected_parent,
                trace: self.trace,
                child: div().size(px(40.)).into_any_element(),
            }
        }
    }

    struct PhaseProbe {
        expected_parent: PopupLayer,
        trace: Trace,
        child: AnyElement,
    }
    impl IntoElement for PhaseProbe {
        type Element = Self;
        fn into_element(self) -> Self {
            self
        }
    }
    impl Element for PhaseProbe {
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
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (LayoutId, ()) {
            observe(&self.trace, "request_layout", &self.expected_parent, window);
            (self.child.request_layout(window, cx), ())
        }
        fn prepaint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            observe(&self.trace, "prepaint", &self.expected_parent, window);
            self.child.prepaint(window, cx);
        }
        fn paint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            observe(&self.trace, "paint", &self.expected_parent, window);
            self.child.paint(window, cx);
        }
    }

    struct NestedFixture {
        mounted: bool,
        open: bool,
        trigger: FocusHandle,
        parent: Captured,
        child: Captured,
        trace: Trace,
    }
    impl Render for NestedFixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if !self.mounted {
                return div().into_any_element();
            }
            let parent = PopupHandle::for_element("parent-session".into(), window, cx);
            parent.synchronize_with_focus(
                if self.open {
                    PopupVisibility::Visible
                } else {
                    PopupVisibility::Hidden
                },
                PopupExit::Immediate,
                PopupModality::NonModal,
                PopupFocusOptions::new(PopupFocusPolicy::Composite),
                self.trigger.clone(),
                Rc::new(|_, _, _| {}),
                None,
                window,
                cx,
            );
            *self.parent.borrow_mut() = Some(parent.clone());
            let measured = parent.clone();
            let trigger = div()
                .id("parent-trigger")
                .size(px(30.))
                .track_focus(&self.trigger)
                .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window));
            let mut root = div().child(trigger);
            if parent.presence().is_present() {
                let layer = parent.session.borrow().layer.clone();
                let surface = parent.decorate_popup(div().id("parent-surface").child(LayerProbe {
                    expected_parent: layer,
                    child: self.child.clone(),
                    trace: self.trace.clone(),
                }));
                root = root.child(parent.positioned(
                    PopupPositionOptions {
                        min_anchor_width: None,
                        side: PopupSide::Bottom,
                        align: PopupAlign::Start,
                        side_offset: px(0.),
                        align_offset: px(0.),
                        collision_padding: Edges::all(px(0.)),
                        side_collision: PopupAxisCollision::Shift,
                        align_collision: PopupAxisCollision::Shift,
                    },
                    surface,
                ));
            }
            root.into_any_element()
        }
    }
    fn frames(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn nested_drawing_propagates_parent_in_all_phases_and_leaves_no_active_orphan(
        cx: &mut TestAppContext,
    ) {
        let parent = Rc::new(RefCell::new(None));
        let child = Rc::new(RefCell::new(None));
        let trace = Rc::new(RefCell::new(Vec::new()));
        let (view, cx) = cx.add_window_view(|_, cx| NestedFixture {
            mounted: true,
            open: true,
            trigger: cx.focus_handle(),
            parent: parent.clone(),
            child: child.clone(),
            trace: trace.clone(),
        });
        frames(cx);
        let observations = trace.borrow();
        for stage in ["render", "request_layout", "prepaint", "paint"] {
            assert!(
                observations.iter().any(|(seen, _)| *seen == stage),
                "Missing phase: {stage}"
            );
            assert!(
                observations
                    .iter()
                    .filter(|(seen, _)| *seen == stage)
                    .all(|(_, matching)| *matching),
                "Parent context changed during {stage}"
            );
        }
        drop(observations);
        let retained_child = child.borrow().as_ref().unwrap().clone();
        let child_layer = retained_child.session.borrow().layer.clone();
        assert!(retained_child.layers.borrow().is_top(&child_layer));
        view.update(cx, |view, cx| {
            view.open = false;
            cx.notify();
        });
        frames(cx);
        assert!(
            retained_child.presence().is_interactive(),
            "Retain the child to prove registry ancestry, not accidental child disposal"
        );
        assert!(
            retained_child.layers.borrow().top().is_none(),
            "A hidden parent must deactivate the retained child's registration"
        );
        let weak_parent = Rc::downgrade(&parent.borrow().as_ref().unwrap().session);
        view.update(cx, |view, cx| {
            view.mounted = false;
            cx.notify();
        });
        parent.borrow_mut().take();
        frames(cx);
        assert!(
            weak_parent.upgrade().is_none(),
            "Registry/subscriptions must not retain the unmounted parent session"
        );
        assert!(
            retained_child.layers.borrow().top().is_none(),
            "A dropped parent must not leave an interactive orphan"
        );
        let layers = retained_child.layers.clone();
        let weak_child = Rc::downgrade(&retained_child.session);
        child.borrow_mut().take();
        drop(child_layer);
        drop(retained_child);
        frames(cx);
        assert!(
            weak_child.upgrade().is_none(),
            "Weak registry must not retain an unmounted child session"
        );
        assert!(layers.borrow().top().is_none());
    }
}

#[cfg(test)]
mod action_regressions {
    use super::*;
    use gpui::{Context, Render, TestAppContext, VisualTestContext};

    struct ActionFixture {
        mounted: bool,
        open: bool,
        actions: PopupActions,
        requests: Rc<RefCell<Vec<PopupDismissReason>>>,
        captured: Rc<RefCell<Option<PopupHandle>>>,
    }

    impl Render for ActionFixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if self.mounted {
                let handle = PopupHandle::for_element("action-popup".into(), window, cx);
                self.actions.attach(&handle);
                let requests = self.requests.clone();
                let actions = self.actions.clone();
                handle.synchronize_with_focus(
                    if self.open {
                        PopupVisibility::Visible
                    } else {
                        PopupVisibility::Hidden
                    },
                    PopupExit::Immediate,
                    PopupModality::NonModal,
                    PopupFocusOptions::new(PopupFocusPolicy::Composite),
                    cx.focus_handle(),
                    Rc::new(move |reason, _, _| {
                        requests.borrow_mut().push(reason);
                        assert!(actions.exit_token().is_none());
                    }),
                    None,
                    window,
                    cx,
                );
                *self.captured.borrow_mut() = Some(handle);
            }
            gpui::div()
        }
    }

    fn frames(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn imperative_close_targets_its_popup_and_keeps_controlled_rejection(cx: &mut TestAppContext) {
        let actions = PopupActions::new();
        let requests = Rc::new(RefCell::new(Vec::new()));
        let captured = Rc::new(RefCell::new(None));
        let (view, cx) = cx.add_window_view(|_, _| ActionFixture {
            mounted: true,
            open: true,
            actions: actions.clone(),
            requests: requests.clone(),
            captured: captured.clone(),
        });
        frames(cx);
        let handle = captured.borrow().as_ref().unwrap().clone();
        let other_requests = Rc::new(Cell::new(0));
        let other = cx.update(|_, _| {
            let count = other_requests.clone();
            let other = handle.layers.borrow_mut().register(
                None,
                ElementId::from("manual-other-owner"),
                PopupModality::NonModal,
                Rc::new(move |_, _, _| count.set(count.get() + 1)),
            );
            other.set_active(true);
            other
        });
        assert!(handle.layers.borrow().is_top(&other));
        cx.update(|window, cx| actions.close(window, cx).unwrap());
        frames(cx);
        assert_eq!(*requests.borrow(), vec![PopupDismissReason::Programmatic]);
        assert_eq!(other_requests.get(), 0);
        assert!(
            handle.presence().is_interactive(),
            "Controlled rejection must remain open"
        );
        view.update(cx, |view, cx| {
            view.open = false;
            cx.notify();
        });
        frames(cx);
        cx.update(|window, cx| actions.close(window, cx).unwrap());
        assert_eq!(
            requests.borrow().len(),
            1,
            "Closing an already closed popup is a no-op"
        );
    }

    #[gpui::test]
    fn imperative_close_rejects_foreign_windows_and_unmounted_owners(cx: &mut TestAppContext) {
        let foreign = cx.add_window(|_, _| gpui::Empty);
        let actions = PopupActions::new();
        let requests = Rc::new(RefCell::new(Vec::new()));
        let captured = Rc::new(RefCell::new(None));
        let (view, cx) = cx.add_window_view(|_, _| ActionFixture {
            mounted: true,
            open: true,
            actions: actions.clone(),
            requests: requests.clone(),
            captured: captured.clone(),
        });
        frames(cx);
        foreign
            .update(cx, |_, window, cx| {
                assert_eq!(
                    actions.close(window, cx),
                    Err(PopupCompletionError::WrongWindow)
                );
            })
            .unwrap();
        assert!(requests.borrow().is_empty());
        view.update(cx, |view, cx| {
            view.mounted = false;
            cx.notify();
        });
        captured.borrow_mut().take();
        frames(cx);
        cx.update(|window, cx| {
            assert_eq!(
                actions.close(window, cx),
                Err(PopupCompletionError::NotMounted)
            );
            assert_eq!(
                PopupActions::new().close(window, cx),
                Err(PopupCompletionError::NotMounted)
            );
        });
    }
}

#[cfg(test)]
mod focus_regression {
    use super::*;
    use crate::{
        Button,
        test_support::{draw, key},
    };
    use gpui::div;
    use gpui::{
        AppContext, Context, Entity, Modifiers, ParentElement, Render, Styled, TestAppContext,
        VisualTestContext,
    };

    gpui::actions!(popup_focus_fixture, [FocusNext, FocusPrevious, OuterEscape]);

    struct Fixture {
        open: bool,
        reject: bool,
        native_navigation: usize,
        native_escape: usize,
        content: bool,
        modality: PopupModality,
        top: Pixels,
        side: PopupSide,
        side_collision: PopupAxisCollision,
        geometry: Rc<RefCell<Vec<(&'static str, PopupGeometry)>>>,
        requests: Vec<PopupDismissReason>,
        before: FocusHandle,
        trigger: FocusHandle,
        first: FocusHandle,
        second: FocusHandle,
        after: FocusHandle,
        popup: Rc<RefCell<Option<PopupHandle>>>,
        nested: Option<Entity<Fixture>>,
    }
    impl Fixture {
        fn new(cx: &mut App) -> Self {
            Self {
                open: true,
                reject: false,
                native_navigation: 0,
                native_escape: 0,
                content: true,
                modality: PopupModality::NonModal,
                top: px(40.),
                side: PopupSide::Right,
                side_collision: PopupAxisCollision::Shift,
                geometry: Rc::default(),
                requests: Vec::new(),
                before: cx.focus_handle(),
                trigger: cx.focus_handle(),
                first: cx.focus_handle(),
                second: cx.focus_handle(),
                after: cx.focus_handle(),
                popup: Rc::default(),
                nested: None,
            }
        }
    }
    impl Render for Fixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let popup = PopupHandle::for_element("focus-fixture".into(), window, cx);
            *self.popup.borrow_mut() = Some(popup.clone());
            let owner = cx.entity().downgrade();
            popup.synchronize_with_focus(
                if self.open {
                    PopupVisibility::Visible
                } else {
                    PopupVisibility::Hidden
                },
                PopupExit::Immediate,
                self.modality,
                PopupFocusOptions::new(PopupFocusPolicy::TabbableContent),
                self.trigger.clone(),
                Rc::new(move |reason, _, cx| {
                    owner
                        .update(cx, |this, cx| {
                            this.requests.push(reason);
                            if !this.reject {
                                this.open = false;
                            }
                            cx.notify();
                        })
                        .expect("focus fixture remains mounted");
                }),
                None,
                window,
                cx,
            );
            let measured = popup.clone();
            let mut trigger = Button::new("focus-trigger")
                .track_focus(&self.trigger)
                .w(px(100.))
                .h(px(24.))
                .child("Trigger");
            trigger.control.element = trigger
                .control
                .element
                .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window));
            trigger.control.element = popup.with_focus_key_context(trigger.control.element);
            let trigger_tab = popup.clone();
            trigger.control.element =
                trigger
                    .control
                    .element
                    .capture_key_down(move |event, window, cx| {
                        if event.keystroke.key == "tab" {
                            let direction = if event.keystroke.modifiers.shift {
                                PopupTabDirection::Backward
                            } else {
                                PopupTabDirection::Forward
                            };
                            if trigger_tab.handle_trigger_tab(direction, window, cx) {
                                window.prevent_default();
                                cx.stop_propagation();
                            }
                        }
                    });
            let mut after = Button::new("focus-after")
                .track_focus(&self.after)
                .w(px(100.))
                .h(px(24.))
                .child("After");
            after.control.element = after
                .control
                .element
                .debug_selector(|| "focus-after".into());
            let mut root = div()
                .key_context("PopupFocusFixture")
                .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                    this.native_navigation += 1;
                    window.focus_next(cx);
                }))
                .on_action(cx.listener(|this, _: &FocusPrevious, window, cx| {
                    this.native_navigation += 1;
                    window.focus_prev(cx);
                }))
                .on_action(cx.listener(|this, _: &OuterEscape, _, _| {
                    this.native_escape += 1;
                }))
                .flex()
                .flex_col()
                .items_start()
                .px(px(40.))
                .pt(self.top)
                .pb(px(40.))
                .child(
                    Button::new("focus-before")
                        .track_focus(&self.before)
                        .h(px(24.))
                        .child("Before"),
                )
                .child(trigger)
                .child(after);
            root = root.child(
                div()
                    .debug_selector(|| "focus-blank".into())
                    .w(px(100.))
                    .h(px(24.)),
            );
            if popup.presence().is_present() {
                let mut surface = popup.decorate_popup(
                    div()
                        .id("focus-surface")
                        .flex()
                        .flex_col()
                        .w(px(160.))
                        .min_h(px(20.)),
                );
                let prepaint = self.geometry.clone();
                let paint = self.geometry.clone();
                surface = surface.child(
                    gpui::canvas(
                        move |_, window, _| {
                            prepaint.borrow_mut().push((
                                "prepaint",
                                *window.element_context::<PopupGeometry>().expect(
                                    "resolved popup geometry must be present before its children",
                                ),
                            ));
                        },
                        move |_, _, window, _| {
                            paint.borrow_mut().push((
                                "paint",
                                *window
                                    .element_context::<PopupGeometry>()
                                    .expect("paint must use the same resolved popup geometry"),
                            ));
                        },
                    )
                    .absolute()
                    .size(px(1.)),
                );
                if self.content {
                    surface = surface
                        .child(
                            Button::new("focus-first")
                                .track_focus(&self.first)
                                .h(px(24.))
                                .child("First"),
                        )
                        .child(
                            Button::new("focus-second")
                                .track_focus(&self.second)
                                .h(px(24.))
                                .child("Second"),
                        );
                }
                if let Some(nested) = &self.nested {
                    surface = surface.child(nested.clone());
                }
                root = root.child(popup.positioned(
                    PopupPositionOptions {
                        min_anchor_width: None,
                        side: self.side,
                        align: PopupAlign::Start,
                        side_offset: px(12.),
                        align_offset: px(0.),
                        collision_padding: gpui::Edges::all(px(0.)),
                        side_collision: self.side_collision,
                        align_collision: PopupAxisCollision::Shift,
                    },
                    surface,
                ));
            }
            root
        }
    }
    fn frame(cx: &mut VisualTestContext) {
        cx.update(|window, _| {
            if !window.is_window_active() {
                window.activate_window();
            }
        });
        draw(cx);
        cx.run_until_parked();
    }
    fn focus(
        view: &Entity<Fixture>,
        target: impl FnOnce(&Fixture) -> FocusHandle,
        cx: &mut VisualTestContext,
    ) {
        cx.update(|window, cx| target(view.read(cx)).focus(window, cx));
        frame(cx);
    }
    fn check_ancestor_bindings(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.bind_keys([
                gpui::KeyBinding::new("tab", FocusNext, Some("PopupFocusFixture")),
                gpui::KeyBinding::new("shift-tab", FocusPrevious, Some("PopupFocusFixture")),
                gpui::KeyBinding::new("escape", OuterEscape, Some("PopupFocusFixture")),
            ])
        });
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = Fixture::new(cx);
            view.open = false;
            view
        });
        frame(cx);
        focus(&view, |view| view.trigger.clone(), cx);
        key(cx, "tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.after.is_focused(window));
            assert_eq!(view.native_navigation, 1);
        });
        key(cx, "escape");
        frame(cx);
        assert_eq!(view.read_with(cx, |view, _| view.native_escape), 1);
        view.update(cx, |view, cx| {
            view.open = true;
            cx.notify();
        });
        frame(cx);
        key(cx, "shift-tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.open);
            assert!(
                view.trigger.is_focused(window),
                "ancestor action must not preempt popup backward Tab"
            );
            assert_eq!(view.native_navigation, 1);
        });
        key(cx, "tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.first.is_focused(window));
            assert_eq!(view.native_navigation, 1);
        });
        key(cx, "escape");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(!view.open);
            assert!(view.trigger.is_focused(window));
            assert_eq!(view.native_escape, 1);
        });
        view.update(cx, |view, cx| {
            view.open = true;
            view.reject = true;
            cx.notify();
        });
        frame(cx);
        focus(&view, |view| view.before.clone(), cx);
        key(cx, "tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.open);
            assert!(view.trigger.is_focused(window));
            assert_eq!(
                view.native_navigation, 2,
                "unrelated controls retain their ancestor binding"
            );
        });
    }
    #[gpui::test]
    fn popup_bindings_are_scoped_and_registered_independently_in_each_app(cx: &mut TestAppContext) {
        let mut other = cx.new_app();
        check_ancestor_bindings(cx);
        check_ancestor_bindings(&mut other);
    }

    #[gpui::test]
    fn tabbable_initial_focus_uses_first_registered_child_or_the_empty_popup(
        cx: &mut TestAppContext,
    ) {
        for content in [true, false] {
            let (view, cx) = cx.add_window_view(|_, cx| {
                let mut view = Fixture::new(cx);
                view.content = content;
                view
            });
            frame(cx);
            cx.update(|window, cx| {
                let view = view.read(cx);
                let expected = if content {
                    view.first.clone()
                } else {
                    view.popup.borrow().as_ref().unwrap().focus_handle()
                };
                assert!(expected.is_focused(window), "initial content={content}");
            });
        }
    }
    #[gpui::test]
    fn centered_modal_uses_viewport_geometry_without_an_anchor_or_trigger_hole(
        cx: &mut TestAppContext,
    ) {
        struct CenteredFixture {
            trigger: FocusHandle,
            scale: f32,
            bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
            requests: Rc<RefCell<Vec<PopupDismissReason>>>,
            clicks: Rc<Cell<usize>>,
            popup: Rc<RefCell<Option<PopupHandle>>>,
        }
        impl Render for CenteredFixture {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let popup = PopupHandle::for_element("centered-fixture".into(), window, cx);
                *self.popup.borrow_mut() = Some(popup.clone());
                let requests = self.requests.clone();
                popup.synchronize_with_focus(
                    PopupVisibility::Visible,
                    PopupExit::Immediate,
                    PopupModality::Modal,
                    PopupFocusOptions::new(PopupFocusPolicy::TabbableContent),
                    self.trigger.clone(),
                    Rc::new(move |reason, _, _| requests.borrow_mut().push(reason)),
                    None,
                    window,
                    cx,
                );
                let observed = self.bounds.clone();
                let surface = popup.decorate_popup(
                    div().id("centered-surface").w(px(160.)).h(px(80.)).child(
                        gpui::canvas(
                            move |bounds, window, _| {
                                observed.set(Some(window.element_to_window(bounds)));
                            },
                            |_, _, _, _| {},
                        )
                        .size_full(),
                    ),
                );
                let clicks = self.clicks.clone();
                div()
                    .size_full()
                    .scale(self.scale)
                    .child(
                        Button::new("centered-trigger")
                            .track_focus(&self.trigger)
                            .w(px(100.))
                            .h(px(24.))
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .child(popup.centered(surface))
            }
        }
        let (view, cx) = cx.add_window_view(|_, cx| CenteredFixture {
            trigger: cx.focus_handle(),
            scale: 1.,
            bounds: Rc::default(),
            requests: Rc::default(),
            clicks: Rc::default(),
            popup: Rc::default(),
        });
        for scale in [1., 1.25] {
            view.update(cx, |view, cx| {
                view.scale = scale;
                cx.notify();
            });
            frame(cx);
            cx.update(|window, cx| {
                let view = view.read(cx);
                let bounds = view.bounds.get().expect("centered surface was prepainted");
                assert_eq!(bounds.center(), window.fully_visible_bounds().center());
                assert_eq!(bounds.size, size(px(160. * scale), px(80. * scale)));
                let popup = view.popup.borrow();
                let popup = popup.as_ref().unwrap();
                assert!(popup.session.borrow().anchor.get().is_none());
                assert!(popup.session.borrow().layer.contains(bounds.center()));
            });
        }
        // The original trigger rectangle is blocked too, not carved out of a modal backdrop.
        view.update(cx, |view, cx| {
            view.scale = 1.;
            cx.notify();
        });
        frame(cx);
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert_eq!(view.clicks.get(), 0);
            assert!(!view.trigger.is_focused(window));
            assert_eq!(*view.requests.borrow(), [PopupDismissReason::OutsidePress]);
        });
    }

    #[gpui::test]
    fn modal_focus_loss_restores_removed_content_without_overriding_an_external_target(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut fixture = Fixture::new(cx);
            fixture.modality = PopupModality::Modal;
            fixture
        });
        frame(cx);
        focus(&view, |view| view.first.clone(), cx);
        view.update(cx, |view, cx| {
            view.content = false;
            cx.notify();
        });
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(
                view.open,
                "removing a focused modal child must not request close"
            );
            assert!(view.requests.is_empty());
            assert!(
                view.popup
                    .borrow()
                    .as_ref()
                    .unwrap()
                    .focus_handle()
                    .is_focused(window)
            );
            assert!(
                window
                    .first_in_focus_order(std::slice::from_ref(&view.first))
                    .is_none()
            );
        });

        cx.update(|window, cx| window.blur(cx));
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.open);
            assert!(view.requests.is_empty());
            assert!(
                view.popup
                    .borrow()
                    .as_ref()
                    .unwrap()
                    .focus_handle()
                    .is_focused(window)
            );
        });

        focus(&view, |view| view.after.clone(), cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(!view.open);
            assert_eq!(view.requests, [PopupDismissReason::FocusOut]);
            assert!(
                view.after.is_focused(window),
                "an explicit live external target must remain focused"
            );
        });
    }

    #[gpui::test]
    fn modal_tabbable_boundaries_cycle_without_trigger_or_background_focus(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut fixture = Fixture::new(cx);
            fixture.modality = PopupModality::Modal;
            fixture
        });
        frame(cx);
        focus(&view, |v| v.first.clone(), cx);
        key(cx, "shift-tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.second.is_focused(window));
            assert!(view.requests.is_empty());
        });
        key(cx, "tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.first.is_focused(window));
            assert!(view.requests.is_empty());
        });
        focus(
            &view,
            |v| v.popup.borrow().as_ref().unwrap().focus_handle(),
            cx,
        );
        view.update(cx, |view, cx| {
            view.content = false;
            cx.notify();
        });
        frame(cx);
        for stroke in ["tab", "shift-tab"] {
            key(cx, stroke);
            frame(cx);
            cx.update(|window, cx| {
                let view = view.read(cx);
                assert!(
                    view.popup
                        .borrow()
                        .as_ref()
                        .unwrap()
                        .focus_handle()
                        .is_focused(window)
                );
                assert!(view.open);
                assert!(view.requests.is_empty());
            });
        }
    }

    #[gpui::test]
    fn internal_tab_continues_and_a_rejected_boundary_close_keeps_focus_inside(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(cx));
        frame(cx);
        focus(&view, |v| v.first.clone(), cx);
        key(cx, "tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.second.is_focused(window));
            assert!(view.requests.is_empty());
        });
        view.update(cx, |v, cx| {
            v.reject = true;
            cx.notify();
        });
        frame(cx);
        key(cx, "tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.open);
            assert!(view.second.is_focused(window));
            assert_eq!(view.requests, [PopupDismissReason::TabForward]);
        });
        view.update(cx, |v, cx| {
            v.reject = false;
            cx.notify();
        });
        frame(cx);
        key(cx, "tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(!view.open);
            assert!(view.after.is_focused(window));
        });
    }
    #[gpui::test]
    fn backward_tab_from_the_first_child_keeps_the_popup_open_at_the_trigger(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(cx));
        frame(cx);
        focus(&view, |view| view.first.clone(), cx);
        key(cx, "shift-tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.open);
            assert!(view.trigger.is_focused(window));
            assert!(view.requests.is_empty());
        });
    }
    #[gpui::test]
    fn forward_tab_from_an_open_trigger_reenters_its_content(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(cx));
        frame(cx);
        focus(&view, |view| view.trigger.clone(), cx);
        key(cx, "tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.open);
            assert!(view.first.is_focused(window));
            assert!(view.requests.is_empty());
        });
    }
    #[gpui::test]
    fn backward_tab_from_an_open_trigger_closes_before_the_trigger(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(cx));
        frame(cx);
        focus(&view, |view| view.trigger.clone(), cx);
        key(cx, "shift-tab");
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(!view.open);
            assert!(view.before.is_focused(window));
            assert_eq!(view.requests, [PopupDismissReason::TabBackward]);
        });
    }
    #[gpui::test]
    fn rejected_outside_press_and_its_focus_change_request_only_one_close(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = Fixture::new(cx);
            view.reject = true;
            view
        });
        frame(cx);
        focus(&view, |v| v.first.clone(), cx);
        let outside = cx.debug_bounds("focus-after").unwrap().center();
        cx.simulate_click(outside, Modifiers::default());
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.open);
            assert!(view.after.is_focused(window));
            assert_eq!(view.requests, [PopupDismissReason::OutsidePress]);
        });
    }
    #[gpui::test]
    fn nonfocusable_outside_press_does_not_mask_a_later_focus_out(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = Fixture::new(cx);
            view.reject = true;
            view
        });
        frame(cx);
        focus(&view, |view| view.first.clone(), cx);
        let blank = cx.debug_bounds("focus-blank").unwrap().center();
        cx.simulate_click(blank, Modifiers::default());
        frame(cx);
        cx.update(|window, cx| assert!(view.read(cx).first.is_focused(window)));
        focus(&view, |view| view.after.clone(), cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.requests.clone()),
            [
                PopupDismissReason::OutsidePress,
                PopupDismissReason::FocusOut
            ]
        );
    }
    #[gpui::test]
    fn returning_inside_allows_a_new_focus_out_after_a_rejected_outside_press(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = Fixture::new(cx);
            view.reject = true;
            view
        });
        frame(cx);
        focus(&view, |view| view.first.clone(), cx);
        let outside = cx.debug_bounds("focus-after").unwrap().center();
        cx.simulate_click(outside, Modifiers::default());
        frame(cx);
        focus(&view, |view| view.first.clone(), cx);
        focus(&view, |view| view.after.clone(), cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.requests.clone()),
            [
                PopupDismissReason::OutsidePress,
                PopupDismissReason::FocusOut
            ]
        );
    }
    #[gpui::test]
    fn each_separate_outside_press_requests_close_once(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = Fixture::new(cx);
            view.reject = true;
            view
        });
        frame(cx);
        for _ in 0..2 {
            focus(&view, |view| view.first.clone(), cx);
            let outside = cx.debug_bounds("focus-after").unwrap().center();
            cx.simulate_click(outside, Modifiers::default());
            frame(cx);
        }
        assert_eq!(
            view.read_with(cx, |view, _| view.requests.clone()),
            [
                PopupDismissReason::OutsidePress,
                PopupDismissReason::OutsidePress
            ]
        );
    }
    #[gpui::test]
    fn focus_leaving_the_open_trigger_requests_close_once(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(cx));
        frame(cx);
        focus(&view, |view| view.trigger.clone(), cx);
        focus(&view, |view| view.after.clone(), cx);
        assert!(view.read_with(cx, |view, _| !view.open));
        assert_eq!(
            view.read_with(cx, |view, _| view.requests.clone()),
            [PopupDismissReason::FocusOut]
        );
    }
    #[gpui::test]
    fn boundary_close_changes_focus_only_once(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(cx));
        frame(cx);
        focus(&view, |view| view.second.clone(), cx);
        let before = cx.update(|window, _| window.debug_focus_generation());
        key(cx, "tab");
        frame(cx);
        let after = cx.update(|window, _| window.debug_focus_generation());
        assert_eq!(
            after - before,
            1,
            "boundary traversal must not focus intermediate candidates"
        );
        cx.update(|window, cx| assert!(view.read(cx).after.is_focused(window)));
    }
    #[gpui::test]
    fn close_press_restores_focus_only_after_controlled_acceptance(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = Fixture::new(cx);
            view.reject = true;
            view
        });
        frame(cx);
        focus(&view, |view| view.second.clone(), cx);
        let popup = view.read_with(cx, |view, _| view.popup.borrow().as_ref().unwrap().clone());
        cx.update(|window, cx| popup.dismiss(PopupDismissReason::ClosePress, window, cx));
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.open);
            assert!(view.second.is_focused(window));
        });
        view.update(cx, |view, cx| {
            view.reject = false;
            cx.notify();
        });
        frame(cx);
        cx.update(|window, cx| popup.dismiss(PopupDismissReason::ClosePress, window, cx));
        frame(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(!view.open);
            assert!(view.trigger.is_focused(window));
        });
    }
    #[gpui::test]
    fn resolved_geometry_flips_before_the_same_frame_child_prepaint_and_paint(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(cx));
        frame(cx);
        let height = cx.update(|window, _| window.fully_visible_bounds().size.height);
        view.update(cx, |view, cx| {
            view.top = height - px(72.);
            view.side = PopupSide::Bottom;
            view.side_collision = PopupAxisCollision::FlipThenShift;
            view.geometry.borrow_mut().clear();
            cx.notify();
        });
        frame(cx);
        let geometry = view.read_with(cx, |view, _| view.geometry.borrow().clone());
        let prepaint = geometry
            .iter()
            .find(|(phase, _)| *phase == "prepaint")
            .unwrap()
            .1;
        let paint = geometry
            .iter()
            .find(|(phase, _)| *phase == "paint")
            .unwrap()
            .1;
        assert_eq!(prepaint, paint);
        assert_eq!(prepaint.position.side, PopupSide::Top);
        assert!(prepaint.position.bounds.bottom() <= prepaint.anchor.top());
    }
    #[gpui::test]
    fn nested_rejected_escape_does_not_close_or_refocus_the_parent(cx: &mut TestAppContext) {
        let (parent, cx) = cx.add_window_view(|_, cx| {
            let nested = cx.new(|cx| {
                let mut view = Fixture::new(cx);
                view.reject = true;
                view
            });
            let mut parent = Fixture::new(cx);
            parent.nested = Some(nested);
            parent
        });
        frame(cx);
        let child = parent.read_with(cx, |parent, _| parent.nested.clone().unwrap());
        focus(&child, |v| v.first.clone(), cx);
        key(cx, "escape");
        frame(cx);
        assert!(parent.read_with(cx, |v, _| v.open && v.requests.is_empty()));
        cx.update(|window, cx| {
            let child = child.read(cx);
            assert!(child.open);
            assert!(child.first.is_focused(window));
            assert_eq!(child.requests, [PopupDismissReason::EscapeKey]);
        });
        child.update(cx, |v, cx| {
            v.reject = false;
            cx.notify();
        });
        frame(cx);
        key(cx, "escape");
        frame(cx);
        cx.update(|window, cx| {
            let child = child.read(cx);
            assert!(!child.open);
            assert!(child.trigger.is_focused(window));
        });
        assert!(parent.read_with(cx, |v, _| v.open && v.requests.is_empty()));
    }
}
#[cfg(test)]
mod focus_target_lifecycle {
    use super::*;
    use crate::{Button, test_support::draw};
    use gpui::{Context, ParentElement, Render, Styled, TestAppContext, div};
    type WeakSession = std::rc::Weak<RefCell<PopupSession>>;
    #[derive(Clone, Copy)]
    enum FollowUp {
        Reopen,
        Unmount,
        RemoveTarget,
    }
    struct Fixture {
        open: bool,
        mounted: bool,
        follow_up: Option<FollowUp>,
        trigger: FocusHandle,
        target: Option<FocusHandle>,
        target_weak: gpui::WeakFocusHandle,
        session: Rc<RefCell<Option<WeakSession>>>,
    }
    impl Fixture {
        fn new(follow_up: FollowUp, cx: &mut Context<Self>) -> Self {
            let target = cx.focus_handle();
            Self {
                open: true,
                mounted: true,
                follow_up: Some(follow_up),
                trigger: cx.focus_handle(),
                target_weak: target.downgrade(),
                target: Some(target),
                session: Rc::default(),
            }
        }
    }
    impl Render for Fixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if !self.mounted {
                return div();
            }
            let popup = PopupHandle::for_element("focus-target-lifecycle".into(), window, cx);
            *self.session.borrow_mut() = Some(Rc::downgrade(&popup.session));
            if !self.open
                && let Some(follow_up) = self.follow_up.take()
            {
                let owner = cx.entity().downgrade();
                window.defer(cx, move |window, cx| {
                    owner
                        .update(cx, |view, cx| {
                            match follow_up {
                                FollowUp::Reopen => view.open = true,
                                FollowUp::Unmount => view.mounted = false,
                                FollowUp::RemoveTarget => {
                                    view.target.take();
                                }
                            }
                            cx.notify();
                        })
                        .expect("lifecycle fixture remains alive");
                    window.draw(cx).clear(cx);
                });
            }
            popup.synchronize_with_focus(
                if self.open {
                    PopupVisibility::Visible
                } else {
                    PopupVisibility::Hidden
                },
                PopupExit::Immediate,
                PopupModality::NonModal,
                PopupFocusOptions {
                    policy: PopupFocusPolicy::TabbableContent,
                    initial: PopupFocusTarget::None,
                    final_target: match &self.target {
                        Some(target) => PopupFocusTarget::Handle(target.downgrade()),
                        None => PopupFocusTarget::None,
                    },
                },
                self.trigger.clone(),
                Rc::new(|_, _, _| {}),
                None,
                window,
                cx,
            );
            let measured = popup.clone();
            let mut trigger = Button::new("trigger")
                .track_focus(&self.trigger)
                .w(px(100.))
                .h(px(28.))
                .child("Trigger");
            trigger.control.element = trigger
                .control
                .element
                .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window));
            let mut root = div().p(px(40.)).flex().flex_col().child(trigger);
            if let Some(target) = &self.target {
                root = root.child(
                    Button::new("target")
                        .track_focus(target)
                        .w(px(100.))
                        .h(px(28.))
                        .child("Target"),
                );
            }
            if popup.presence().is_present() {
                root = root.child(popup.positioned(
                    PopupPositionOptions {
                        min_anchor_width: None,
                        side: PopupSide::Right,
                        align: PopupAlign::Start,
                        side_offset: px(8.),
                        align_offset: px(0.),
                        collision_padding: gpui::Edges::all(px(5.)),
                        side_collision: PopupAxisCollision::FlipThenShift,
                        align_collision: PopupAxisCollision::FlipThenShift,
                    },
                    popup.decorate_popup(div().id("surface").w(px(100.)).h(px(40.))),
                ));
            }
            root
        }
    }
    #[gpui::test]
    fn reopened_generation_cancels_the_previous_final_focus_without_a_temporary_move(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(FollowUp::Reopen, cx));
        draw(cx);
        cx.update(|window, cx| {
            let trigger = view.read(cx).trigger.clone();
            trigger.focus(window, cx);
        });
        draw(cx);
        let before = cx.update(|window, _| window.debug_focus_generation());
        view.update(cx, |view, cx| {
            view.open = false;
            cx.notify();
        });
        draw(cx);
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.open));
        cx.update(|window, cx| {
            assert!(view.read(cx).trigger.is_focused(window));
            assert_eq!(
                window.debug_focus_generation(),
                before,
                "a stale return must not briefly focus the target"
            );
        });
    }
    #[gpui::test]
    fn removing_the_target_cancels_the_return_and_does_not_keep_the_handle_alive(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(FollowUp::RemoveTarget, cx));
        draw(cx);
        cx.update(|window, cx| {
            let trigger = view.read(cx).trigger.clone();
            trigger.focus(window, cx);
        });
        draw(cx);
        let before = cx.update(|window, _| window.debug_focus_generation());
        let target = view.read_with(cx, |view, _| view.target_weak.clone());
        view.update(cx, |view, cx| {
            view.open = false;
            cx.notify();
        });
        draw(cx);
        draw(cx);
        assert!(
            target.upgrade().is_none(),
            "session and pending return store only weak target handles"
        );
        cx.update(|window, cx| {
            assert!(view.read(cx).trigger.is_focused(window));
            assert_eq!(window.debug_focus_generation(), before);
        });
    }
    #[gpui::test]
    fn unmounting_the_owner_cancels_the_pending_return_and_releases_the_session(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(FollowUp::Unmount, cx));
        draw(cx);
        cx.update(|window, cx| {
            let trigger = view.read(cx).trigger.clone();
            trigger.focus(window, cx);
        });
        draw(cx);
        let before = cx.update(|window, _| window.debug_focus_generation());
        let session = view.read_with(cx, |view, _| {
            view.session
                .borrow()
                .as_ref()
                .expect("mounted session")
                .clone()
        });
        view.update(cx, |view, cx| {
            view.open = false;
            cx.notify();
        });
        draw(cx);
        draw(cx);
        assert!(
            session.upgrade().is_none(),
            "a pending return must not retain its unmounted popup session"
        );
        cx.update(|window, _| assert_eq!(window.debug_focus_generation(), before));
    }
}

#[cfg(test)]
mod parent_owner_migration_regression {
    use super::*;
    use gpui::{
        Context, Edges, Entity, Render, StyleRefinement, TestAppContext, VisualTestContext, div,
        prelude::*,
    };

    type Captured = Rc<RefCell<Option<PopupHandle>>>;

    fn options() -> PopupPositionOptions {
        PopupPositionOptions {
            min_anchor_width: None,
            side: PopupSide::Bottom,
            align: PopupAlign::Start,
            side_offset: px(0.),
            align_offset: px(0.),
            collision_padding: Edges::all(px(0.)),
            side_collision: PopupAxisCollision::Shift,
            align_collision: PopupAxisCollision::Shift,
        }
    }

    struct Child {
        trigger: FocusHandle,
        captured: Captured,
        ambient: Rc<RefCell<Option<PopupLayer>>>,
        renders: usize,
    }

    impl Render for Child {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            *self.ambient.borrow_mut() = window.element_context::<PopupLayer>().cloned();
            let handle = PopupHandle::for_element("same-child-session".into(), window, cx);
            handle.synchronize_with_focus(
                PopupVisibility::Visible,
                PopupExit::Immediate,
                PopupModality::NonModal,
                PopupFocusOptions::new(PopupFocusPolicy::Passive),
                self.trigger.clone(),
                Rc::new(|_, _, _| {}),
                None,
                window,
                cx,
            );
            *self.captured.borrow_mut() = Some(handle.clone());
            let measured = handle.clone();
            let trigger = div()
                .id("child-trigger")
                .size(px(20.))
                .track_focus(&self.trigger)
                .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window));
            let surface =
                handle.decorate_passive_popup(div().id("child-surface").w(px(80.)).h(px(40.)));
            div()
                .id("child-host")
                .child(trigger)
                .child(handle.positioned(options(), surface))
        }
    }

    enum HostPath {
        ChangesWithOwner,
        Stable,
    }

    struct Root {
        owner: usize,
        path: HostPath,
        keep_first: bool,
        open: bool,
        triggers: [FocusHandle; 2],
        parents: [Captured; 2],
        child: Entity<Child>,
    }

    impl Render for Root {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let handles = (0..2)
                .map(|index| {
                    if index == 0 && !self.keep_first {
                        self.parents[index].borrow_mut().take();
                        return None;
                    }
                    let handle = PopupHandle::for_element(("parent", index).into(), window, cx);
                    handle.synchronize_with_focus(
                        if self.open && index == self.owner {
                            PopupVisibility::Visible
                        } else {
                            PopupVisibility::Hidden
                        },
                        PopupExit::Immediate,
                        PopupModality::NonModal,
                        PopupFocusOptions::new(PopupFocusPolicy::Passive),
                        self.triggers[index].clone(),
                        Rc::new(|_, _, _| {}),
                        None,
                        window,
                        cx,
                    );
                    *self.parents[index].borrow_mut() = Some(handle.clone());
                    Some(handle)
                })
                .collect::<Vec<_>>();
            let parent = handles[self.owner]
                .as_ref()
                .expect("selected owner remains mounted")
                .clone();
            let id = match self.path {
                HostPath::ChangesWithOwner => ElementId::from(("host", self.owner)),
                HostPath::Stable => "host".into(),
            };
            let measured = parent.clone();
            let trigger = div()
                .id("parent-trigger")
                .size(px(30.))
                .track_focus(&self.triggers[self.owner])
                .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window));
            let content = gpui::deferred(
                self.child
                    .clone()
                    .cached(StyleRefinement::default().w(px(160.)).h(px(80.))),
            );
            let surface = parent.decorate_passive_popup(
                div()
                    .id("same-parent-surface")
                    .w(px(200.))
                    .h(px(120.))
                    .child(content),
            );
            div()
                .id(id)
                .w(px(400.))
                .h(px(300.))
                .p(px(40.))
                .child(trigger)
                .child(parent.positioned(options(), surface))
        }
    }

    fn frames(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn cached_deferred_child_uses_current_parent_after_owner_change(cx: &mut TestAppContext) {
        for path in [HostPath::ChangesWithOwner, HostPath::Stable] {
            let stable_path = matches!(path, HostPath::Stable);
            let captured = Rc::new(RefCell::new(None));
            let ambient = Rc::new(RefCell::new(None));
            let parents = [Rc::new(RefCell::new(None)), Rc::new(RefCell::new(None))];
            let (root, cx) = cx.add_window_view(|_, cx| Root {
                owner: 0,
                path,
                keep_first: true,
                open: true,
                triggers: [cx.focus_handle(), cx.focus_handle()],
                parents: parents.clone(),
                child: cx.new(|cx| Child {
                    trigger: cx.focus_handle(),
                    captured: captured.clone(),
                    ambient: ambient.clone(),
                    renders: 0,
                }),
            });
            frames(cx);
            let child_entity = root.read_with(cx, |root, _| root.child.clone());
            let before_renders = child_entity.read_with(cx, |child, _| child.renders);
            let before = captured
                .borrow()
                .as_ref()
                .expect("first child session")
                .clone();
            assert!(before.is_topmost_interactive());
            let old_parent = parents[0].borrow().as_ref().expect("parent A").clone();
            root.update(cx, |root, cx| {
                root.owner = 1;
                cx.notify();
            });
            frames(cx);
            assert!(
                child_entity.read_with(cx, |child, _| child.renders) > before_renders,
                "current parent context must invalidate the cached child"
            );
            let parent = parents[1].borrow().as_ref().expect("parent B").clone();
            assert!(
                !old_parent.presence().is_interactive(),
                "moving the child must not reactivate A"
            );
            assert!(parent.presence().is_interactive());
            assert!(
                ambient.borrow().as_ref() == Some(&parent.session.borrow().layer),
                "deferred rendering must observe B in this frame"
            );
            let current = captured
                .borrow()
                .as_ref()
                .expect("current child session")
                .clone();
            if !stable_path {
                assert!(
                    !Rc::ptr_eq(&before.session, &current.session),
                    "different ID paths create a new session"
                );
            }
            assert!(current.presence().is_interactive());
            assert!(
                current.is_topmost_interactive(),
                "an interactive child beneath B must not remain registered under inactive A (stable path={stable_path})"
            );
            let old_parent_session = Rc::downgrade(&old_parent.session);
            drop(old_parent);
            root.update(cx, |root, cx| {
                root.keep_first = false;
                cx.notify();
            });
            frames(cx);
            assert!(
                old_parent_session.upgrade().is_none(),
                "the moved child must not retain A's session"
            );
            assert!(
                captured
                    .borrow()
                    .as_ref()
                    .expect("child after A drop")
                    .is_topmost_interactive()
            );
            root.update(cx, |root, cx| {
                root.open = false;
                cx.notify();
            });
            frames(cx);
            let retained = captured
                .borrow()
                .as_ref()
                .expect("retained child after B hides")
                .clone();
            assert!(retained.presence().is_interactive());
            assert!(
                !retained.is_topmost_interactive(),
                "the child must depend on B after moving,not become an unrelated root"
            );
        }
    }
}

#[cfg(test)]
mod surface_origin_tests {
    use super::{
        PopupAlign, PopupAxisCollision, PopupGeometry, PopupPhase, PopupPositionOptions, PopupSide,
        PopupTransformOrigin, ResolvedPopupPlacement, popup_surface_state, resolve_position,
    };
    use gpui::{Bounds, Edges, Pixels, point, px, size};

    fn options(align: PopupAlign) -> PopupPositionOptions {
        PopupPositionOptions {
            min_anchor_width: None,
            side: PopupSide::Bottom,
            align,
            side_offset: px(4.),
            align_offset: px(0.),
            collision_padding: Edges::all(px(0.)),
            side_collision: PopupAxisCollision::Keep,
            align_collision: PopupAxisCollision::Keep,
        }
    }
    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[test]
    fn arrowless_aligned_edges_and_arrow_projection_have_distinct_origins() {
        let anchor = bounds(100., 100., 60., 20.);
        let options = options(PopupAlign::Start);
        let position = resolve_position(
            anchor,
            size(px(200.), px(80.)),
            bounds(0., 0., 600., 400.),
            options,
        );
        let placement = ResolvedPopupPlacement::Anchored(PopupGeometry { anchor, position });
        let aligned = popup_surface_state(
            placement,
            Some(options),
            PopupTransformOrigin::Aligned,
            PopupPhase::Open,
        );
        assert_eq!(
            aligned.transform_origin,
            point(position.bounds.left(), position.bounds.top() - px(4.))
        );
        let arrow = popup_surface_state(
            placement,
            Some(options),
            PopupTransformOrigin::Anchor { padding: px(10.) },
            PopupPhase::Open,
        );
        assert_eq!(
            arrow.transform_origin,
            point(anchor.center().x, position.bounds.top() - px(4.))
        );
        assert_ne!(aligned.transform_origin.x, arrow.transform_origin.x);
    }

    #[test]
    fn collision_shift_uses_anchor_projection_and_end_offset_matches_position_resolution() {
        let anchor = bounds(-20., 100., 60., 20.);
        let mut shifted_options = options(PopupAlign::Start);
        shifted_options.align_collision = PopupAxisCollision::Shift;
        let shifted = resolve_position(
            anchor,
            size(px(200.), px(80.)),
            bounds(0., 0., 600., 400.),
            shifted_options,
        );
        assert_eq!(shifted.bounds.left(), px(0.));
        let state = popup_surface_state(
            ResolvedPopupPlacement::Anchored(PopupGeometry {
                anchor,
                position: shifted,
            }),
            Some(shifted_options),
            PopupTransformOrigin::Aligned,
            PopupPhase::Open,
        );
        assert_eq!(state.transform_origin, point(px(10.), px(120.)));

        let anchor = bounds(300., 100., 60., 20.);
        let mut end_options = options(PopupAlign::End);
        end_options.align_offset = px(7.);
        let end = resolve_position(
            anchor,
            size(px(200.), px(80.)),
            bounds(0., 0., 600., 400.),
            end_options,
        );
        assert_eq!(end.bounds.left(), px(153.));
        let state = popup_surface_state(
            ResolvedPopupPlacement::Anchored(PopupGeometry {
                anchor,
                position: end,
            }),
            Some(end_options),
            PopupTransformOrigin::Aligned,
            PopupPhase::Closing,
        );
        assert_eq!(
            state.transform_origin,
            point(end.bounds.right(), end.bounds.top() - px(4.))
        );
        assert_eq!(state.phase, PopupPhase::Closing);
    }
}

#[cfg(test)]
mod independent_backdrop_tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn opacity_targets_interpolate_retarget_and_follow_an_active_drag_immediately() {
        let start = Instant::now();
        let animation = gpui::Animation::new(Duration::from_millis(100)).with_easing(gpui::linear);
        let mut state = BackdropOpacityState::new(1.);
        assert_eq!(
            state.synchronize(
                PopupBackdropOpacityTarget::Transition {
                    opacity: 0.5,
                    animation: animation.clone(),
                },
                start
            ),
            1.
        );
        let middle = start + Duration::from_millis(50);
        assert_eq!(state.value(middle), 0.75);
        assert_eq!(
            state.synchronize(
                PopupBackdropOpacityTarget::Transition {
                    opacity: 0.25,
                    animation,
                },
                middle
            ),
            0.75
        );
        assert_eq!(state.value(middle + Duration::from_millis(50)), 0.5);
        assert_eq!(
            state.synchronize(PopupBackdropOpacityTarget::Immediate(0.6), middle),
            0.6
        );
        assert_eq!(state.value(middle + Duration::from_secs(1)), 0.6);
        assert!(state.fade.is_none());
    }
    #[test]
    fn presence_waits_for_the_longer_timeline_and_reduce_motion_is_immediate() {
        let fade = PopupFade {
            enter: gpui::Animation::new(Duration::from_millis(150)),
            exit: gpui::Animation::new(Duration::from_millis(350)),
            initial_opacity: 0.,
        };
        let surface = PopupMotion {
            enter: gpui::Animation::new(Duration::from_millis(200)),
            exit: gpui::Animation::new(Duration::from_millis(200)),
            initial_opacity: 0.,
            initial_scale: 1.,
            enter_offset: px(40.),
            exit_offset: px(40.),
            origin: PopupTransformOrigin::Aligned,
        };
        let exit = presentation_exit(
            PopupExit::Timed(Duration::from_millis(200)),
            Some(&surface),
            Some(&fade),
            false,
        );
        assert_eq!(exit, PopupExit::Timed(Duration::from_millis(350)));
        let start = Instant::now();
        let closing = PopupPresence::new(PopupVisibility::Visible).with_visibility(
            PopupVisibility::Hidden,
            exit,
            start,
        );
        assert!(closing.at(start + Duration::from_millis(200)).is_present());
        assert!(!closing.at(start + Duration::from_millis(350)).is_present());
        assert_eq!(
            presentation_exit(exit, Some(&surface), Some(&fade), true),
            PopupExit::Immediate
        );
    }
    #[gpui::test]
    fn backdrop_configuration_is_owned_per_popup_and_legacy_configuration_clears_it(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::{Context, Render, div};
        struct Probe {
            checked: Rc<Cell<bool>>,
        }
        impl Render for Probe {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let first = PopupHandle::for_element("fade-first".into(), window, cx);
                let second = PopupHandle::for_element("fade-second".into(), window, cx);
                let fade = PopupFade {
                    enter: gpui::Animation::new(Duration::from_millis(150)),
                    exit: gpui::Animation::new(Duration::from_millis(150)),
                    initial_opacity: 0.,
                };
                first.configure_presentation_with_backdrop_motion(
                    None,
                    None,
                    Some(fade.clone()),
                    window,
                    cx,
                );
                assert!(first.session.borrow().backdrop_motion.is_some());
                assert!(second.session.borrow().backdrop_motion.is_none());
                let start = Instant::now();
                first.session.borrow_mut().backdrop_motion_state =
                    Some(PopupFadeState::new(0., 1., fade.enter.clone(), start));
                let now = start + Duration::from_millis(75);
                let before = first
                    .session
                    .borrow()
                    .backdrop_motion_state
                    .as_ref()
                    .unwrap()
                    .value(now, false);
                first.configure_presentation_with_backdrop_motion(
                    None,
                    None,
                    Some(fade),
                    window,
                    cx,
                );
                assert_eq!(
                    first
                        .session
                        .borrow()
                        .backdrop_motion_state
                        .as_ref()
                        .unwrap()
                        .value(now, false),
                    before
                );
                first.configure_presentation(None, None, window, cx);
                assert!(first.session.borrow().backdrop_motion.is_none());
                assert!(first.session.borrow().backdrop_motion_state.is_none());
                self.checked.set(true);
                div()
            }
        }
        let checked = Rc::new(Cell::new(false));
        let (_, cx) = cx.add_window_view(|_, _| Probe {
            checked: checked.clone(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            checked.get(),
            "the popup checks must run through the native render phase"
        );
    }
    #[test]
    fn edge_motion_points_outward_for_each_viewport_side() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(100.)));
        for (edge, expected) in [
            (PopupEdge::Top, point(px(0.), px(-40.))),
            (PopupEdge::Right, point(px(40.), px(0.))),
            (PopupEdge::Bottom, point(px(0.), px(40.))),
            (PopupEdge::Left, point(px(-40.), px(0.))),
        ] {
            let surface = popup_surface_state(
                ResolvedPopupPlacement::Edge(bounds, edge),
                None,
                PopupTransformOrigin::Aligned,
                PopupPhase::Open,
            );
            assert_eq!(popup_motion_offset(surface.side, px(40.)), expected);
        }
    }
}

#[cfg(test)]
mod relative_surface_motion_tests {
    use super::*;
    use gpui::{Context, ParentElement, Render, Styled, TestAppContext};
    use std::time::Duration;

    struct RelativeSurface {
        height: Pixels,
        displacement: Pixels,
        fraction: f32,
        scale: f32,
        motion_scale: f32,
        motion_axes: PopupMotionAxes,
        parent_axes: Option<gpui::Point<f32>>,
        resolve: Option<PopupEdgeDisplacement>,
        observed: Rc<Cell<Option<Bounds<Pixels>>>>,
        popup: Rc<RefCell<Option<PopupHandle>>>,
    }
    impl RelativeSurface {
        fn new(height: Pixels) -> Self {
            Self {
                height,
                displacement: px(0.),
                fraction: 0.,
                scale: 1.,
                motion_scale: 1.,
                motion_axes: PopupMotionAxes::Both,
                parent_axes: None,
                resolve: None,
                observed: Rc::new(Cell::new(None)),
                popup: Rc::new(RefCell::new(None)),
            }
        }
    }
    impl Render for RelativeSurface {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let popup = PopupHandle::for_element("relative-edge-surface".into(), window, cx);
            *self.popup.borrow_mut() = Some(popup.clone());
            let animation = gpui::Animation::new(Duration::from_millis(450));
            popup.configure_presentation(
                Some(PopupMotion {
                    enter: animation.clone(),
                    exit: animation.clone(),
                    initial_opacity: 1.,
                    initial_scale: 1.,
                    enter_offset: px(0.),
                    exit_offset: px(0.),
                    origin: PopupTransformOrigin::Aligned,
                }),
                None,
                window,
                cx,
            );
            popup.configure_motion_distance(Some((
                gpui::TranslationLength {
                    absolute: px(2.).into(),
                    fraction: 1.,
                },
                gpui::TranslationLength {
                    absolute: px(2.).into(),
                    fraction: 1.,
                },
            )));
            popup.configure_motion_axes(self.motion_axes);
            if self.resolve.is_some() {
                popup.configure_resolved_edge_motion();
            }
            popup.synchronize_with_focus(
                PopupVisibility::Visible,
                PopupExit::Immediate,
                PopupModality::NonModal,
                PopupFocusOptions::new(PopupFocusPolicy::Composite),
                cx.focus_handle(),
                Rc::new(|_, _, _| {}),
                None,
                window,
                cx,
            );
            popup.session.borrow_mut().motion_state = Some(PopupMotionState::new(
                PopupMotionValue {
                    opacity: 1.,
                    scale: self.motion_scale,
                    offset: px(2.) * self.fraction,
                    offset_fraction: self.fraction,
                },
                PopupMotionValue::visible(),
                animation,
                Instant::now() + Duration::from_secs(60),
            ));
            let observed = self.observed.clone();
            let content = popup.decorate_measured_popup(
                gpui::div()
                    .id("relative-pane")
                    .flex()
                    .flex_col()
                    .w(px(200.))
                    .child(gpui::div().h(self.height).flex_none()),
                Some(Rc::new(move |bounds, _, _| observed.set(Some(bounds)))),
            );
            let content = match self.resolve.clone() {
                Some(resolve) => popup.edge_resolved(PopupEdge::Bottom, resolve, content),
                None => popup.edge(PopupEdge::Bottom, self.displacement, content),
            };
            let mut root = gpui::div().size_full().scale(self.scale);
            if let Some(axes) = self.parent_axes {
                root = root.scale_x(axes.x).scale_y(axes.y);
            }
            root.child(content)
        }
    }
    #[gpui::test]
    fn axis_motion_preserves_the_other_dimension_and_parent_axis_translation(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| RelativeSurface::new(px(120.)));
        cx.simulate_resize(size(px(800.), px(600.)));
        for (axes, width, height) in [
            (PopupMotionAxes::Both, 100., 60.),
            (PopupMotionAxes::Horizontal, 100., 120.),
            (PopupMotionAxes::Vertical, 200., 60.),
        ] {
            view.update(cx, |view, cx| {
                view.motion_scale = 0.5;
                view.motion_axes = axes;
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let bounds = view.read_with(cx, |view, _| view.observed.get().unwrap());
            assert_eq!(bounds.size, size(px(width), px(height)));
        }
        view.update(cx, |view, cx| {
            view.parent_axes = Some(point(0.5, 2.));
            view.motion_scale = 1.;
            view.fraction = 1.;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let bounds = view.read_with(cx, |view, _| view.observed.get().unwrap());
        let viewport = cx.update(|window, _| window.fully_visible_bounds());
        assert_eq!(bounds.size, size(px(100.), px(240.)));
        assert_eq!(bounds.top(), viewport.bottom() + px(2.));
        cx.update(|_, cx| cx.set_reduce_motion(true));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let bounds = view.read_with(cx, |view, _| view.observed.get().unwrap());
        assert_eq!(bounds.top(), viewport.bottom() - px(240.));
    }
    #[gpui::test]
    fn relative_travel_resolves_auto_height_each_frame_and_composes_with_drag(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut view = RelativeSurface::new(px(120.));
            view.fraction = 1.;
            view
        });
        let observed = view.read_with(cx, |view, _| view.observed.clone());
        cx.simulate_resize(size(px(800.), px(600.)));
        for height in [120., 220.] {
            view.update(cx, |view, cx| {
                view.height = px(height);
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let bounds = observed.get().expect("Prepainted relative surface");
            let viewport = cx.update(|window, _| window.fully_visible_bounds());
            assert_eq!(bounds.size.height, px(height));
            assert_eq!(bounds.top(), viewport.bottom() + px(2.));
        }
        view.update(cx, |view, cx| {
            view.fraction = 0.5;
            view.height = px(320.);
            view.displacement = px(30.);
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let viewport = cx.update(|window, _| window.fully_visible_bounds());
        assert_eq!(
            observed.get().unwrap().top(),
            viewport.bottom() - px(160.) + px(31.)
        );
        cx.update(|_, cx| cx.set_reduce_motion(true));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            observed.get().unwrap().top(),
            viewport.bottom() - px(320.) + px(30.)
        );
    }

    #[gpui::test]
    fn resolved_edge_uses_current_surface_extent_on_the_first_frame_and_resize(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut view = RelativeSurface::new(px(120.));
            view.resolve = Some(Rc::new(|bounds, _, _| bounds.size.height / 2.));
            view
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        for (height, scale) in [(120., 1.), (220., 1.), (240., 1.25)] {
            view.update(cx, |view, cx| {
                view.height = px(height);
                view.scale = scale;
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let bounds = view.read_with(cx, |view, _| view.observed.get().unwrap());
            let viewport = cx.update(|window, _| window.fully_visible_bounds());
            assert_eq!(bounds.size.height, px(height * scale));
            assert_eq!(bounds.top(), viewport.bottom() - bounds.size.height / 2.);
        }
    }

    fn synchronize_visibility(
        popup: &PopupHandle,
        visibility: PopupVisibility,
        window: &mut Window,
        cx: &mut App,
    ) {
        popup.synchronize_with_focus(
            visibility,
            PopupExit::Timed(Duration::from_millis(450)),
            PopupModality::NonModal,
            PopupFocusOptions::new(PopupFocusPolicy::Composite),
            popup.focus_handle(),
            Rc::new(|_, _, _| {}),
            None,
            window,
            cx,
        );
    }

    #[gpui::test]
    fn gesture_release_preserves_offset_and_overrides_surface_fade_and_retention(
        cx: &mut TestAppContext,
    ) {
        for displacement in [px(75.), px(-12.)] {
            let (view, cx) = cx.add_window_view(|_, _| RelativeSurface::new(px(200.)));
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let popup = view.read_with(cx, |view, _| view.popup.borrow().as_ref().unwrap().clone());
            cx.update(|window, cx| {
                popup.configure_backdrop_motion(Some(PopupFade {
                    enter: gpui::Animation::new(Duration::from_millis(450)),
                    exit: gpui::Animation::new(Duration::from_millis(450)),
                    initial_opacity: 0.,
                }));
                popup.begin_edge_release(displacement, Some(Duration::from_millis(80)), window);
                synchronize_visibility(&popup, PopupVisibility::Hidden, window, cx);
                let state = popup.session.borrow();
                let before_start = Instant::now() - Duration::from_secs(1);
                let motion = state.motion_state.as_ref().unwrap();
                assert_eq!(motion.value(before_start, false).offset, displacement);
                assert!(motion.finished(Instant::now() + Duration::from_millis(100)));
                assert!(
                    state
                        .backdrop_motion_state
                        .as_ref()
                        .unwrap()
                        .finished(Instant::now() + Duration::from_millis(100))
                );
                assert!(
                    !state
                        .presence
                        .at(Instant::now() + Duration::from_millis(100))
                        .is_present()
                );
                assert!(state.edge_release.is_none());
            });
        }
    }

    #[gpui::test]
    fn rejected_release_does_not_affect_a_later_independent_close(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| RelativeSurface::new(px(200.)));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let popup = view.read_with(cx, |view, _| view.popup.borrow().as_ref().unwrap().clone());
        cx.update(|window, cx| {
            popup.begin_edge_release(px(75.), Some(Duration::from_millis(80)), window);
            synchronize_visibility(&popup, PopupVisibility::Visible, window, cx);
            assert!(popup.session.borrow().edge_release.is_none());
            synchronize_visibility(&popup, PopupVisibility::Hidden, window, cx);
            let state = popup.session.borrow();
            let motion = state.motion_state.as_ref().unwrap();
            assert_eq!(
                motion
                    .value(Instant::now() - Duration::from_secs(1), false)
                    .offset,
                px(0.)
            );
            assert!(!motion.finished(Instant::now() + Duration::from_millis(100)));
            assert!(
                state
                    .presence
                    .at(Instant::now() + Duration::from_millis(100))
                    .is_present()
            );
        });
    }

    #[gpui::test]
    fn independent_close_retains_the_last_resolved_snap_position(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut view = RelativeSurface::new(px(200.));
            view.resolve = Some(Rc::new(|bounds, _, _| bounds.size.height / 2.));
            view
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let popup = view.read_with(cx, |view, _| view.popup.borrow().as_ref().unwrap().clone());
        cx.update(|window, cx| {
            synchronize_visibility(&popup, PopupVisibility::Hidden, window, cx);
            let state = popup.session.borrow();
            assert_eq!(
                state
                    .motion_state
                    .as_ref()
                    .unwrap()
                    .value(Instant::now() - Duration::from_secs(1), false)
                    .offset,
                px(100.)
            );
        });
    }
}
