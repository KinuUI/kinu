use crate::{Button, DisabledFocus, Pressable};
use gpui::StatefulInteractiveElement;
use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, StyleRefinement, Styled, Window, div,
};

use gpui::{Bounds, Element, GlobalElementId, InspectorElementId, LayoutId, Pixels, Size, px};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPhase {
    Closed,
    Opening,
    Open,
    Closing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelState {
    pub phase: PanelPhase,
    pub content_size: Option<Size<Pixels>>,
    pub visible_height: Pixels,
}

/// Instant is the default; applications explicitly choose a transition duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelTransition {
    Instant,
    Timed(Duration),
}

struct HeightTween {
    from: Pixels,
    to: Pixels,
    started: Instant,
    duration: Duration,
}
struct PanelMotion {
    target_open: bool,
    phase: PanelPhase,
    size: Option<Size<Pixels>>,
    height: Pixels,
    tween: Option<HeightTween>,
    reported: Option<PanelState>,
}
impl PanelMotion {
    fn new(open: bool) -> Self {
        Self {
            target_open: open,
            phase: if open {
                PanelPhase::Open
            } else {
                PanelPhase::Closed
            },
            size: None,
            height: px(0.),
            tween: None,
            reported: None,
        }
    }
    fn sample(&self, now: Instant) -> PanelState {
        let mut phase = self.phase;
        let mut height = self.height;
        if let Some(tween) = &self.tween {
            let progress = (now.saturating_duration_since(tween.started).as_secs_f32()
                / tween.duration.as_secs_f32())
            .clamp(0., 1.);
            // Smoothstep is continuous when an in-progress transition is retargeted.
            let eased = progress * progress * (3. - 2. * progress);
            height = tween.from + (tween.to - tween.from) * eased;
            if progress >= 1. {
                phase = if self.target_open {
                    PanelPhase::Open
                } else {
                    PanelPhase::Closed
                };
            }
        }
        PanelState {
            phase,
            content_size: self.size,
            visible_height: height,
        }
    }
    fn settle(&mut self, now: Instant) {
        let state = self.sample(now);
        self.height = state.visible_height;
        self.phase = state.phase;
        if matches!(state.phase, PanelPhase::Closed | PanelPhase::Open) {
            self.tween = None;
        }
    }
    fn start(&mut self, to: Pixels, transition: PanelTransition, now: Instant) {
        self.settle(now);
        match transition {
            PanelTransition::Timed(duration) if !duration.is_zero() && self.height != to => {
                self.tween = Some(HeightTween {
                    from: self.height,
                    to,
                    started: now,
                    duration,
                });
                self.phase = if self.target_open {
                    PanelPhase::Opening
                } else {
                    PanelPhase::Closing
                };
            }
            _ => {
                self.height = to;
                self.tween = None;
                self.phase = if self.target_open {
                    PanelPhase::Open
                } else {
                    PanelPhase::Closed
                };
            }
        }
    }
    fn target(&mut self, open: bool, transition: PanelTransition, now: Instant) {
        self.settle(now);
        if self.target_open == open {
            return;
        }
        self.target_open = open;
        if open
            && self.size.is_none()
            && matches!(transition, PanelTransition::Timed(duration) if !duration.is_zero())
        {
            self.phase = PanelPhase::Opening;
        } else {
            self.start(
                if open {
                    self.size.map(|size| size.height).unwrap_or(px(0.))
                } else {
                    px(0.)
                },
                transition,
                now,
            );
        }
    }
    fn measure(&mut self, size: Size<Pixels>, transition: PanelTransition, now: Instant) {
        self.settle(now);
        let changed = self.size != Some(size);
        self.size = Some(size);
        if self.target_open {
            if self.phase == PanelPhase::Opening && changed {
                self.start(size.height, transition, now);
            } else if self.phase == PanelPhase::Open {
                self.height = size.height;
            }
        }
    }
}

type StateListener = Rc<dyn Fn(&PanelState, &mut Window, &mut App)>;

/// Delegates layout and painting while suppressing input for inactive panel content.
pub(super) struct PanelElement {
    pub(super) element: AnyElement,
    pub(super) open: bool,
}
impl IntoElement for PanelElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for PanelElement {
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
        (self.element.request_layout(window, cx), ())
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
        if self.open {
            self.element.prepaint(window, cx);
        } else {
            window.with_inert_content(|window| self.element.prepaint(window, cx));
        }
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
        if self.open {
            self.element.paint(window, cx);
        } else {
            window.with_inert_content(|window| self.element.paint(window, cx));
        }
    }
}

/// Whether closing discards keyed element state or keeps it out of layout and input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelRetention {
    Unmount,
    KeepMounted,
}

/// A disclosure's application-styled contents. Closed panels cannot receive input.
pub struct CollapsiblePanel {
    element: gpui::Stateful<Div>,
    retention: PanelRetention,
    transition: PanelTransition,
    state_listener: Option<StateListener>,
}

impl CollapsiblePanel {
    pub fn new(retention: PanelRetention) -> Self {
        Self {
            element: div().id("panel"),
            retention,
            transition: PanelTransition::Instant,
            state_listener: None,
        }
    }
    pub fn transition(mut self, transition: PanelTransition) -> Self {
        self.transition = transition;
        self
    }
    /// Reports measured dimensions, visible height and phase when they change.
    pub fn on_state_change(
        mut self,
        listener: impl Fn(&PanelState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.state_listener = Some(Rc::new(listener));
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
}

impl Styled for CollapsiblePanel {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for CollapsiblePanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements);
    }
}

#[derive(Clone)]
struct DisclosureFocus {
    trigger: FocusHandle,
    panel: FocusHandle,
}
type OpenHandler = Box<dyn Fn(&bool, &mut Window, &mut App)>;

/// A controlled disclosure whose appearance and transition duration belong to its caller.
///
/// Applications own the open value. Enter, Space and pointer activation request
/// its inverse. Closing restores focus to the trigger when focus was in the panel.
/// Retained panels preserve keyed state while suppressing layout space and input.
#[derive(IntoElement)]
pub struct Collapsible {
    disclosure: Disclosure,
}
impl Collapsible {
    /// Uses the supplied trigger presentation and handler with disclosure-owned
    /// semantics and focus behavior.
    pub fn new(
        id: impl Into<ElementId>,
        open: bool,
        trigger: Button,
        panel: CollapsiblePanel,
    ) -> Self {
        Self {
            disclosure: Disclosure::new(id, open, trigger.control, panel),
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disclosure = self.disclosure.disabled(disabled);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.disclosure = self.disclosure.on_open_change(change);
        self
    }
    /// Wraps the trigger in a semantic heading without imposing presentation.
    pub fn heading_level(mut self, level: usize) -> Self {
        self.disclosure = self.disclosure.heading_level(level);
        self
    }
}
impl Styled for Collapsible {
    fn style(&mut self) -> &mut StyleRefinement {
        self.disclosure.style()
    }
}
impl RenderOnce for Collapsible {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.disclosure.trigger.element = self.disclosure.trigger.element.role(Role::Button);
        self.disclosure
            .render(DisabledFocus::RetainCurrent, window, cx)
    }
}

/// Shared disclosure focus, motion, retention and trigger/panel coordination.
pub(super) struct Disclosure {
    id: ElementId,
    element: Div,
    open: bool,
    disabled: bool,
    trigger: Pressable,
    panel: CollapsiblePanel,
    change: Option<OpenHandler>,
    heading_level: Option<usize>,
}
impl Disclosure {
    pub fn new(
        id: impl Into<ElementId>,
        open: bool,
        trigger: Pressable,
        panel: CollapsiblePanel,
    ) -> Self {
        Self {
            id: id.into(),
            element: div(),
            open,
            disabled: false,
            trigger,
            panel,
            change: None,
            heading_level: None,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Box::new(change));
        self
    }
    /// Wraps the trigger in a semantic heading without imposing presentation.
    pub fn heading_level(mut self, level: usize) -> Self {
        assert!(
            level > 0,
            "Collapsible {}: heading level must be positive",
            self.id
        );
        self.heading_level = Some(level);
        self
    }
}
impl Styled for Disclosure {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl Disclosure {
    pub(super) fn render(
        mut self,
        disabled_focus: DisabledFocus,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::Stateful<Div> {
        self.disabled |= crate::fieldset::controls_disabled(window);
        let focus = window
            .use_keyed_state((self.id.clone(), "disclosure-focus"), cx, |_, cx| {
                DisclosureFocus {
                    trigger: cx.focus_handle(),
                    panel: cx.focus_handle(),
                }
            })
            .read(cx)
            .clone();
        let motion = window.use_keyed_state((self.id.clone(), "panel-motion"), cx, |_, _| {
            PanelMotion::new(self.open)
        });
        let now = Instant::now();
        let snapshot = motion.update(cx, |motion, _| {
            motion.target(self.open, self.panel.transition, now);
            motion.sample(now)
        });
        let author_prefix = format!("kinu-disclosure-{:?}", motion.entity_id());
        let trigger_id = format!("{author_prefix}-trigger");
        let panel_id = format!("{author_prefix}-panel");
        let trigger_focus = self.trigger.focus.clone().unwrap_or(focus.trigger);
        if !self.open && focus.panel.contains_focused(window, cx) {
            trigger_focus.focus(window, cx);
        }
        let open = self.open;
        let change = self.change;
        let mut trigger = self.trigger;
        trigger.disabled |= self.disabled;
        let application_activation = trigger.activation.take();
        trigger = trigger
            .track_focus(&trigger_focus)
            .on_click(move |event, window, cx| {
                if let Some(activate) = &application_activation {
                    activate(event, window, cx);
                }
                if window.default_prevented() {
                    return;
                }
                if let Some(change) = &change {
                    change(&!open, window, cx);
                }
            });
        trigger.element = trigger
            .element
            .accessibility_id(trigger_id.clone())
            .aria_expanded(open)
            .aria_controls(panel_id.clone());
        let trigger = trigger.render(disabled_focus, window, cx);
        let trigger = match self.heading_level {
            Some(level) => div()
                .id("heading")
                .role(Role::Heading)
                .aria_level(level)
                .child(trigger)
                .into_any_element(),
            None => trigger.into_any_element(),
        };
        let mounted = open || snapshot.phase == PanelPhase::Closing;
        let closed_motion = motion.clone();
        let closed_listener = self.panel.state_listener.clone();
        let root = self
            .element
            .on_children_prepainted(move |_, window, cx| {
                if !mounted {
                    let (state, report) = closed_motion.update(cx, |motion, _| {
                        let state = motion.sample(Instant::now());
                        let report = motion.reported != Some(state);
                        motion.reported = Some(state);
                        (state, report)
                    });
                    if report {
                        if let Some(listener) = &closed_listener {
                            listener(&state, window, cx);
                        }
                    }
                }
            })
            .id(self.id)
            .child(trigger);
        if !mounted && self.panel.retention == PanelRetention::Unmount {
            return root;
        }
        let transition = self.panel.transition;
        let listener = self.panel.state_listener;
        let measurement_motion = motion.clone();
        let content = self
            .panel
            .element
            .role(Role::Group)
            .accessibility_id(panel_id)
            .aria_labelled_by(trigger_id)
            .track_focus(&focus.panel.tab_stop(false))
            .flex_shrink_0();
        let frame = div()
            .overflow_hidden()
            .child(content)
            .on_children_prepainted(move |bounds, window, cx| {
                if let Some(bounds) = bounds.first() {
                    let now = Instant::now();
                    let (state, report) = measurement_motion.update(cx, |motion, _| {
                        motion.measure(bounds.size, transition, now);
                        let state = motion.sample(now);
                        let report = motion.reported != Some(state);
                        motion.reported = Some(state);
                        (state, report)
                    });
                    if matches!(state.phase, PanelPhase::Opening | PanelPhase::Closing) {
                        window.request_animation_frame();
                    }
                    if report {
                        if let Some(listener) = &listener {
                            listener(&state, window, cx);
                        }
                        window.request_animation_frame();
                    }
                }
            });
        let mut frame = frame.id("panel-frame");
        if !mounted {
            frame = frame.hidden();
        } else if snapshot.phase != PanelPhase::Open {
            frame = frame.h(snapshot.visible_height);
        }
        if matches!(snapshot.phase, PanelPhase::Opening | PanelPhase::Closing) {
            window.request_animation_frame();
        }
        root.child(PanelElement {
            element: frame.into_any_element(),
            open,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::AppContext;
    use gpui::{
        Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render, TestAppContext, point, px,
    };
    use std::{cell::Cell, rc::Rc};

    #[derive(IntoElement)]
    struct StatefulContent {
        initializations: Rc<Cell<usize>>,
    }
    impl RenderOnce for StatefulContent {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            window.use_keyed_state("content-state", cx, |_, _| {
                self.initializations.set(self.initializations.get() + 1);
                0usize
            });
            Button::new("inner")
                .size(px(40.))
                .child("Inside")
                .on_click(|_, _, _| {})
        }
    }
    #[test]
    fn motion_interruption_resize_and_completion() {
        let start = Instant::now();
        let transition = PanelTransition::Timed(Duration::from_millis(200));
        let mut motion = PanelMotion::new(false);
        motion.target(true, transition, start);
        assert_eq!(motion.sample(start).phase, PanelPhase::Opening);
        motion.measure(gpui::size(px(200.), px(100.)), transition, start);
        let halfway = start + Duration::from_millis(100);
        let height = motion.sample(halfway).visible_height;
        assert!(height > px(0.) && height < px(100.));
        motion.target(false, transition, halfway);
        assert_eq!(motion.sample(halfway).visible_height, height);
        assert_eq!(motion.sample(halfway).phase, PanelPhase::Closing);
        let reverse = halfway + Duration::from_millis(50);
        let reversed_height = motion.sample(reverse).visible_height;
        motion.target(true, transition, reverse);
        assert_eq!(motion.sample(reverse).visible_height, reversed_height);
        motion.measure(gpui::size(px(200.), px(180.)), transition, reverse);
        let end = reverse + Duration::from_millis(200);
        assert_eq!(motion.sample(end).phase, PanelPhase::Open);
        assert_eq!(motion.sample(end).visible_height, px(180.));
        motion.target(false, transition, end);
        assert_eq!(
            motion.sample(end + Duration::from_millis(200)).phase,
            PanelPhase::Closed
        );
        assert_eq!(
            motion
                .sample(end + Duration::from_millis(200))
                .visible_height,
            px(0.)
        );
    }

    struct StateReports {
        open: bool,
        states: Rc<std::cell::RefCell<Vec<PanelState>>>,
    }
    impl Render for StateReports {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let states = self.states.clone();
            Collapsible::new(
                "reports",
                self.open,
                Button::new("trigger").child("Details"),
                CollapsiblePanel::new(PanelRetention::Unmount)
                    .child(div().w(px(100.)).h(px(40.)))
                    .on_state_change(move |state, _, _| states.borrow_mut().push(*state)),
            )
        }
    }
    #[gpui::test]
    fn state_reports_include_measurements_and_final_unmounted_state(cx: &mut TestAppContext) {
        let states = Rc::new(std::cell::RefCell::new(Vec::new()));
        let (view, cx) = cx.add_window_view({
            let states = states.clone();
            move |_, _| StateReports {
                open: false,
                states,
            }
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        for open in [true, false] {
            cx.update(|window, cx| {
                view.update(cx, |this, cx| {
                    this.open = open;
                    cx.notify();
                });
                window.draw(cx).clear(cx);
            });
        }
        let states = states.borrow();
        assert_eq!(
            states.iter().map(|state| state.phase).collect::<Vec<_>>(),
            vec![PanelPhase::Closed, PanelPhase::Open, PanelPhase::Closed]
        );
        assert_eq!(states[1].content_size.unwrap().height, px(40.));
        assert_eq!(states[1].visible_height, px(40.));
        assert_eq!(states[2].visible_height, px(0.));
    }

    struct CachedControl {
        clicks: Rc<Cell<usize>>,
    }
    impl Render for CachedControl {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            Button::new("cached")
                .size(px(40.))
                .child("Cached")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
        }
    }
    struct InertControls {
        open: bool,
        cached: gpui::Entity<CachedControl>,
        clicks: Rc<Cell<usize>>,
        before: FocusHandle,
        after: FocusHandle,
    }
    impl Render for InertControls {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            let deferred_clicks = self.clicks.clone();
            div()
                .id("root")
                .tab_group()
                .child(
                    Button::new("before")
                        .track_focus(&self.before)
                        .size(px(40.))
                        .child("Before"),
                )
                .child(PanelElement {
                    open: self.open,
                    element: div()
                        .child(
                            Button::new("closing-child")
                                .size(px(40.))
                                .child("Still visible")
                                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                        )
                        .child(gpui::deferred(
                            Button::new("deferred")
                                .size(px(40.))
                                .child("Deferred")
                                .on_click(move |_, _, _| {
                                    deferred_clicks.set(deferred_clicks.get() + 1)
                                }),
                        ))
                        .child(self.cached.clone().cached(StyleRefinement::default()))
                        .into_any_element(),
                })
                .child(
                    Button::new("after")
                        .track_focus(&self.after)
                        .size(px(40.))
                        .child("After"),
                )
        }
    }
    #[gpui::test]
    fn visible_closing_content_is_inert(cx: &mut TestAppContext) {
        let clicks = Rc::new(Cell::new(0));
        let (view, cx) = cx.add_window_view({
            let clicks = clicks.clone();
            move |_, cx| InertControls {
                open: true,
                cached: cx.new(|_| CachedControl {
                    clicks: clicks.clone(),
                }),
                clicks,
                before: cx.focus_handle(),
                after: cx.focus_handle(),
            }
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.open = false;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        for y in [50., 90., 130.] {
            cx.simulate_click(point(px(10.), px(y)), Modifiers::default());
        }
        assert_eq!(clicks.get(), 0);
        cx.update(|window, cx| {
            let before = view.read(cx).before.clone();
            before.focus(window, cx);
            window.focus_next(cx);
            assert!(view.read(cx).after.is_focused(window));
        });
    }

    struct Harness {
        open: bool,
        disabled: bool,
        reject: bool,
        changes: usize,
        retention: PanelRetention,
        initializations: Rc<Cell<usize>>,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("root")
                .tab_group()
                .child(
                    Collapsible::new(
                        "details",
                        self.open,
                        Button::new("trigger").size(px(40.)).child("Details"),
                        CollapsiblePanel::new(self.retention).child(StatefulContent {
                            initializations: self.initializations.clone(),
                        }),
                    )
                    .disabled(self.disabled)
                    .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                        this.changes += 1;
                        if !this.reject {
                            this.open = *open;
                        }
                        cx.notify();
                    })),
                )
                .child(Button::new("after").size(px(40.)).child("After"))
        }
    }
    fn key(cx: &mut gpui::VisualTestContext, name: &str) {
        let stroke = Keystroke::parse(name).unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: stroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke: stroke });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }
    struct CancelledTrigger {
        activations: Rc<Cell<usize>>,
    }
    impl Render for CancelledTrigger {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let activations = self.activations.clone();
            Collapsible::new(
                "cancelled",
                false,
                Button::new("trigger")
                    .size(px(40.))
                    .child("Trigger")
                    .on_click(move |_, window, _| {
                        activations.set(activations.get() + 1);
                        window.prevent_default();
                    }),
                CollapsiblePanel::new(PanelRetention::Unmount).child("Content"),
            )
            .on_open_change(|_, _, _| panic!("Application cancelled disclosure activation"))
        }
    }
    #[gpui::test]
    fn application_trigger_handler_can_cancel_default_opening(cx: &mut TestAppContext) {
        let activations = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view({
            let activations = activations.clone();
            move |_, _| CancelledTrigger { activations }
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        key(cx, "enter");
        key(cx, "space");
        assert_eq!(activations.get(), 3);
    }

    #[gpui::test]
    fn closed_panel_skips_tab_and_closing_restores_focus(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Harness {
            open: false,
            disabled: false,
            reject: false,
            changes: 0,
            retention: PanelRetention::KeepMounted,
            initializations: Rc::new(Cell::new(0)),
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(view.read(cx).open);
        });
        let trigger = cx.update(|window, cx| window.focused(cx).unwrap());
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
            assert!(!trigger.is_focused(window));
        });
        cx.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.open = false;
                cx.notify();
            });
            window.draw(cx).clear(cx);
            assert!(trigger.is_focused(window));
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        let after = cx.update(|window, cx| window.focused(cx).unwrap());
        cx.update(|window, cx| {
            window.focus_prev(cx);
            window.draw(cx).clear(cx);
            assert!(trigger.is_focused(window));
        });
        key(cx, "enter");
        cx.update(|window, cx| {
            assert!(view.read(cx).open);
            view.update(cx, |this, cx| {
                this.disabled = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).changes, 2);
            window.focus_next(cx);
            window.draw(cx).clear(cx);
            assert!(!after.is_focused(window)); // Open panel remains reachable.
        });
    }
    #[gpui::test]
    fn retention_preserves_keyed_state_and_unmount_discards_it(cx: &mut TestAppContext) {
        for retention in [PanelRetention::KeepMounted, PanelRetention::Unmount] {
            let initializations = Rc::new(Cell::new(0));
            let (view, cx) = cx.add_window_view({
                let initializations = initializations.clone();
                move |_, _| Harness {
                    open: true,
                    disabled: false,
                    reject: false,
                    changes: 0,
                    retention,
                    initializations,
                }
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
            assert_eq!(initializations.get(), 1);
            for open in [false, true] {
                cx.update(|window, cx| {
                    view.update(cx, |this, cx| {
                        this.open = open;
                        cx.notify();
                    });
                    window.draw(cx).clear(cx);
                });
            }
            assert_eq!(
                initializations.get(),
                if retention == PanelRetention::KeepMounted {
                    1
                } else {
                    2
                }
            );
            cx.update(|window, cx| {
                view.update(cx, |this, cx| {
                    this.open = false;
                    this.reject = true;
                    cx.notify();
                });
                window.draw(cx).clear(cx);
            });
            cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
            cx.update(|_, cx| assert!(!view.read(cx).open));
        }
    }
}
