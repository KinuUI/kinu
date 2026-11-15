mod menu;
use crate::{
    Dialog, ResizeLimits,
    popup::{PopupBackdrop, PopupEdge, PopupMotion},
};
use gpui::{
    AnyElement, App, Bounds, Context, Div, Element, ElementId, Entity, FocusHandle, Hitbox,
    InteractiveElement, IntoElement, KeyBinding, MouseButton, ParentElement, Pixels, Point,
    Refineable, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, StyleTransition, Styled, Task, WeakEntity, Window, div, px,
};
pub use menu::{
    SidebarMenu, SidebarMenuDisplay, SidebarMenuItem, SidebarMenuListPresentation,
    SidebarMenuNavigation, SidebarMenuPresentation, SidebarMenuRowFacts,
    SidebarMenuRowPresentation, SidebarMenuRowTooltipOwner, SidebarMenuSuffixSpacing,
};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

gpui::actions!(
    sidebar,
    [
        ToggleBracket,
        ToggleBracketRight,
        ToggleCommand,
        ToggleRail,
        ResizeLeft,
        ResizeRight,
        ResizeMinimum,
        ResizeMaximum,
        DismissPeek
    ]
);
struct Bindings;
impl gpui::Global for Bindings {}
fn install_bindings(cx: &mut App) {
    if cx.has_global::<Bindings>() {
        return;
    }
    cx.bind_keys([
        KeyBinding::new("[", ToggleBracket, Some("KinuSidebarLeft")),
        KeyBinding::new("]", ToggleBracketRight, Some("KinuSidebarRight")),
        KeyBinding::new("cmd-b", ToggleCommand, Some("KinuSidebar")),
        KeyBinding::new("ctrl-b", ToggleCommand, Some("KinuSidebar")),
        KeyBinding::new("enter", ToggleRail, Some("KinuSidebarRail")),
        KeyBinding::new("space", ToggleRail, Some("KinuSidebarRail")),
        KeyBinding::new("left", ResizeLeft, Some("KinuSidebarRail")),
        KeyBinding::new("right", ResizeRight, Some("KinuSidebarRail")),
        KeyBinding::new("home", ResizeMinimum, Some("KinuSidebarRail")),
        KeyBinding::new("end", ResizeMaximum, Some("KinuSidebarRail")),
        KeyBinding::new("escape", DismissPeek, Some("KinuSidebarPeek")),
        KeyBinding::new("[", ToggleBracket, Some("KinuSidebarWindow")),
        KeyBinding::new("]", ToggleBracketRight, Some("KinuSidebarWindow")),
        KeyBinding::new("cmd-b", ToggleCommand, Some("KinuSidebarWindow")),
        KeyBinding::new("ctrl-b", ToggleCommand, Some("KinuSidebarWindow")),
    ]);
    cx.set_global(Bindings);
}
/// Accepted values belong to the application; transient gestures never replace them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarState {
    pub open: bool,
    pub mobile_open: bool,
    pub width: Pixels,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarSide {
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarCollapse {
    Offcanvas,
    Icon,
    None,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarPeek {
    None,
    Hover,
    Click,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarShortcut {
    None,
    CommandB,
    Bracket,
}
/// The native panel branch currently being decorated, including retained exits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarPanelKind {
    Docked,
    Mobile,
    Peek,
}
/// Initial keyboard focus in the responsive modal presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarMobileFocus {
    Panel,
    FirstControl,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarChangeReason {
    Trigger,
    Keyboard,
    Resize,
    Dismiss,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarChange {
    pub state: SidebarState,
    pub reason: SidebarChangeReason,
}
/// Facts for the current frame's layout, not a channel for registering controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarFacts {
    pub state: SidebarState,
    pub side: SidebarSide,
    pub mobile: bool,
    pub collapsed: bool,
    pub peeking: bool,
    pub resizing: bool,
    pub visible_width: Pixels,
}
#[derive(Clone, Default)]
pub struct SidebarAppearance {
    pub root: StyleRefinement,
    pub panel: StyleRefinement,
    pub panel_left: StyleRefinement,
    pub panel_right: StyleRefinement,
    pub main: StyleRefinement,
    pub rail: StyleRefinement,
    pub rail_hover: StyleRefinement,
    pub rail_grip: StyleRefinement,
    pub rail_grip_hover: StyleRefinement,
    pub rail_focus: StyleRefinement,
    pub peek: StyleRefinement,
    pub backdrop: Option<PopupBackdrop>,
    pub motion: Option<PopupMotion>,
    pub transition: Option<StyleTransition>,
    pub desktop_motion: Option<SidebarMotion>,
}
/// Native presentation timing for the whole desktop column; drag tracking remains immediate.
#[derive(Clone)]
pub struct SidebarMotion {
    pub enter: gpui::Animation,
    pub exit: gpui::Animation,
}
type Change = Rc<dyn Fn(&SidebarChange, &mut Window, &mut App)>;
type Slot = Box<dyn FnOnce(&SidebarFacts, SidebarActions, &mut Window, &mut App) -> AnyElement>;
type SlotContext =
    Box<dyn FnOnce(Slot, &SidebarFacts, SidebarActions, &mut Window, &mut App) -> AnyElement>;

fn slot_context<T: Clone + PartialEq + 'static>(value: T) -> SlotContext {
    Box::new(move |slot, facts, actions, window, cx| {
        let child =
            window.with_element_context(value.clone(), |window| slot(facts, actions, window, cx));
        gpui::ElementContextScope::new(value, child).into_any_element()
    })
}

struct Drag {
    origin: Pixels,
    initial: SidebarState,
    capture: gpui::HitboxId,
    moved: bool,
    raw_width: Pixels,
}
struct Runtime {
    accepted: SidebarState,
    side: SidebarSide,
    mobile: bool,
    collapse: SidebarCollapse,
    limits: ResizeLimits,
    shortcut: SidebarShortcut,
    resizable: bool,
    change: Option<Change>,
    focus: FocusHandle,
    panel_focus: FocusHandle,
    previous: Option<gpui::WeakFocusHandle>,
    rail_focus: FocusHandle,
    drag: Option<Drag>,
    peek: SidebarPeek,
    peeking: bool,
    pending: Option<Task<()>>,
    panel_bounds: Option<Bounds<Pixels>>,
    presence: crate::popup::PopupPresence,
    motion: Option<crate::popup::PopupMotionState>,
    motion_goal: Pixels,
    motion_expanded: bool,
    peek_presence: crate::popup::PopupPresence,
    peek_motion: Option<crate::popup::PopupMotionState>,
    peek_target: bool,
    pinning: bool,
}
impl Runtime {
    fn propose(
        &self,
        next: SidebarState,
        reason: SidebarChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if next != self.accepted {
            if let Some(change) = &self.change {
                change(
                    &SidebarChange {
                        state: next,
                        reason,
                    },
                    window,
                    cx,
                );
            }
        }
    }
    fn request_open(
        &self,
        open: bool,
        reason: SidebarChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.collapse == SidebarCollapse::None {
            return;
        }
        let mut next = self.accepted;
        if self.mobile {
            next.mobile_open = open;
        } else {
            next.open = open;
        }
        self.propose(next, reason, window, cx);
    }
    fn toggle(&self, reason: SidebarChangeReason, window: &mut Window, cx: &mut App) {
        self.request_open(
            !(if self.mobile {
                self.accepted.mobile_open
            } else {
                self.accepted.open
            }),
            reason,
            window,
            cx,
        );
    }
    fn resize(
        &self,
        width: Pixels,
        reason: SidebarChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut next = self.accepted;
        next.width = width.clamp(self.limits.min, self.limits.max);
        self.propose(next, reason, window, cx);
    }
    fn stop(&mut self, window: &mut Window) {
        if let Some(drag) = self.drag.take() {
            if window.captured_hitbox() == Some(drag.capture) {
                window.release_pointer();
            }
        }
    }
    fn update_drag(&mut self, point: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let delta = (point.x - drag.origin)
            * if self.side == SidebarSide::Left {
                1.
            } else {
                -1.
            };
        drag.moved |= delta.abs() >= px(4.);
        if !drag.moved {
            return;
        }
        drag.raw_width = drag.initial.width + delta;
        let next_width = drag.raw_width.clamp(self.limits.min, self.limits.max);
        if drag.raw_width >= self.limits.min - px(56.) {
            self.resize(next_width, SidebarChangeReason::Resize, window, cx);
        }
        cx.notify();
    }
    fn finish_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        if window.captured_hitbox() == Some(drag.capture) {
            window.release_pointer();
        }
        if !drag.moved {
            self.toggle(SidebarChangeReason::Trigger, window, cx);
        } else {
            let mut next = self.accepted;
            next.open = drag.raw_width >= self.limits.min - px(56.);
            next.width = drag.raw_width.clamp(self.limits.min, self.limits.max);
            self.propose(next, SidebarChangeReason::Resize, window, cx);
        }
        cx.notify();
    }
    fn sample_width(&self, now: Instant, reduced: bool) -> Pixels {
        self.motion
            .as_ref()
            .map(|motion| motion.value(now, reduced).offset)
            .unwrap_or(self.motion_goal)
            .max(px(0.))
    }
    fn sample_peek(&self, now: Instant, reduced: bool) -> f32 {
        self.peek_motion
            .as_ref()
            .map(|motion| f32::from(motion.value(now, reduced).offset))
            .unwrap_or(if self.peek_target { 1. } else { 0. })
            .clamp(0., 1.)
    }
    fn reveal_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = None;
        if !self.peeking {
            self.previous = window.focused(cx).as_ref().map(FocusHandle::downgrade);
        }
        self.peeking = true;
        cx.notify();
    }
    fn dismiss_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = None;
        if self.peeking && self.panel_focus.contains_focused(window, cx) {
            if let Some(previous) = self
                .previous
                .as_ref()
                .and_then(gpui::WeakFocusHandle::upgrade)
            {
                previous.focus(window, cx);
            } else {
                self.focus.focus(window, cx);
            }
        }
        self.peeking = false;
        cx.notify();
    }
    fn schedule_peek(&mut self, visible: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = None;
        if self.peek == SidebarPeek::None || self.accepted.open || self.mobile {
            return;
        }
        let delay = Duration::from_millis(if visible { 150 } else { 250 });
        self.pending = Some(cx.spawn_in(window, async move |weak, cx| {
            cx.background_executor().timer(delay).await;
            if weak.upgrade().is_none() {
                return;
            }
            let _ = weak.update_in(cx, |state, window, cx| {
                state.pending = None;
                if !state.accepted.open && !state.mobile && state.peek != SidebarPeek::None {
                    if visible {
                        state.reveal_peek(window, cx);
                    } else {
                        state.dismiss_peek(window, cx);
                    }
                }
            });
        }));
    }
}
/// Explicit operations for controls supplied through Sidebar's layout slots.
#[derive(Clone)]
pub struct SidebarActions {
    state: WeakEntity<Runtime>,
    controls_id: SharedString,
}
impl SidebarActions {
    pub fn toggle(&self, window: &mut Window, cx: &mut App) {
        if let Some(state) = self.state.upgrade() {
            state.update(cx, |r, cx| {
                r.toggle(SidebarChangeReason::Trigger, window, cx)
            });
        }
    }
    pub fn open(&self, window: &mut Window, cx: &mut App) {
        if let Some(state) = self.state.upgrade() {
            state.update(cx, |r, cx| {
                r.request_open(true, SidebarChangeReason::Trigger, window, cx)
            });
        }
    }
    pub fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some(state) = self.state.upgrade() {
            state.update(cx, |r, cx| {
                r.request_open(false, SidebarChangeReason::Trigger, window, cx)
            });
        }
    }
    pub fn set_width(&self, width: Pixels, window: &mut Window, cx: &mut App) {
        assert!(
            f32::from(width).is_finite(),
            "Sidebar requested width must be finite"
        );
        if let Some(state) = self.state.upgrade() {
            state.update(cx, |r, cx| {
                r.resize(width, SidebarChangeReason::Resize, window, cx)
            });
        }
    }
    /// Registers this control with the sidebar's shared hover-peek intent timer.
    /// Tooltip and control observers keep their own hitboxes and input ownership.
    pub fn decorate_trigger(&self, trigger: crate::Button) -> crate::Button {
        let weak = self.state.clone();
        let observer = div()
            .id((
                ElementId::from(self.controls_id.clone()),
                "trigger-peek-intent",
            ))
            .absolute()
            .inset_0()
            .on_hover(move |inside, window, cx| {
                if let Some(state) = weak.upgrade() {
                    state.update(cx, |r, cx| {
                        if r.peek != SidebarPeek::Hover
                            || r.accepted.open
                            || r.mobile
                            || r.drag.is_some()
                        {
                            return;
                        }
                        if *inside {
                            if r.peeking {
                                r.pending = None;
                            } else {
                                r.schedule_peek(true, window, cx);
                            }
                        } else if !r.peeking {
                            r.pending = None;
                        }
                    });
                }
            });
        trigger.child(observer)
    }
    /// Stable relationship target for a caller-owned trigger's aria-controls.
    pub fn controls_id(&self) -> SharedString {
        self.controls_id.clone()
    }
}
/// A controlled app shell. Slots own their contents; this owner handles input and visibility.
#[derive(IntoElement)]
pub struct Sidebar {
    id: ElementId,
    state: SidebarState,
    side: SidebarSide,
    collapse: SidebarCollapse,
    peek: SidebarPeek,
    shortcut: SidebarShortcut,
    breakpoint: Pixels,
    mobile_width: Pixels,
    mobile_focus: SidebarMobileFocus,
    icon_width: Pixels,
    limits: ResizeLimits,
    resizable: bool,
    rail_width: Pixels,
    label: SharedString,
    appearance: SidebarAppearance,
    style: StyleRefinement,
    sidebar: Option<Slot>,
    main: Option<Slot>,
    main_presentation: Option<Rc<dyn Fn(&SidebarFacts) -> StyleRefinement>>,
    panel_presentation: Option<
        Box<
            dyn FnOnce(
                SidebarPanelKind,
                &SidebarFacts,
                AnyElement,
                &mut Window,
                &mut App,
            ) -> AnyElement,
        >,
    >,
    rail_presentation:
        Option<Box<dyn FnOnce(&SidebarFacts, AnyElement, &mut Window, &mut App) -> AnyElement>>,
    panel_context: Option<SlotContext>,
    mobile_context: Option<SlotContext>,
    main_context: Option<SlotContext>,
    peek_context: Option<SlotContext>,
    change: Option<Change>,
}
impl Sidebar {
    pub fn new(id: impl Into<ElementId>, state: SidebarState) -> Self {
        Self {
            id: id.into(),
            state,
            side: SidebarSide::Left,
            collapse: SidebarCollapse::Offcanvas,
            peek: SidebarPeek::None,
            shortcut: SidebarShortcut::None,
            breakpoint: px(768.),
            mobile_width: px(288.),
            mobile_focus: SidebarMobileFocus::FirstControl,
            icon_width: px(48.),
            limits: ResizeLimits::new(px(160.), px(360.)),
            resizable: false,
            rail_width: px(8.),
            label: "Sidebar".into(),
            appearance: SidebarAppearance::default(),
            style: StyleRefinement::default(),
            sidebar: None,
            main: None,
            main_presentation: None,
            rail_presentation: None,
            panel_presentation: None,
            panel_context: None,
            mobile_context: None,
            main_context: None,
            peek_context: None,
            change: None,
        }
    }
    pub fn side(mut self, side: SidebarSide) -> Self {
        self.side = side;
        self
    }
    pub fn collapse(mut self, collapse: SidebarCollapse) -> Self {
        self.collapse = collapse;
        self
    }
    pub fn peek(mut self, peek: SidebarPeek) -> Self {
        self.peek = peek;
        self
    }
    pub fn shortcut(mut self, shortcut: SidebarShortcut) -> Self {
        self.shortcut = shortcut;
        self
    }
    pub fn breakpoint(mut self, breakpoint: Pixels) -> Self {
        assert!(
            f32::from(breakpoint).is_finite() && breakpoint >= px(0.),
            "Sidebar breakpoint must be finite and nonnegative"
        );
        self.breakpoint = breakpoint;
        self
    }
    pub fn mobile_width(mut self, width: Pixels) -> Self {
        assert!(
            f32::from(width).is_finite() && width > px(0.),
            "Sidebar mobile width must be positive and finite"
        );
        self.mobile_width = width;
        self
    }
    pub fn mobile_focus(mut self, focus: SidebarMobileFocus) -> Self {
        self.mobile_focus = focus;
        self
    }
    pub fn icon_width(mut self, width: Pixels) -> Self {
        assert!(
            f32::from(width).is_finite() && width >= px(0.),
            "Sidebar icon width must be finite and nonnegative"
        );
        self.icon_width = width;
        self
    }
    pub fn resize_limits(mut self, limits: ResizeLimits) -> Self {
        self.limits = limits;
        self
    }
    /// Sets the pointer hit strip centered on the sidebar edge.
    pub fn rail_width(mut self, width: Pixels) -> Self {
        assert!(
            f32::from(width).is_finite() && width > px(0.),
            "Sidebar rail width must be finite and positive"
        );
        self.rail_width = width;
        self
    }
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
    pub fn appearance(mut self, appearance: SidebarAppearance) -> Self {
        self.appearance = appearance;
        self
    }
    /// Supplies a typed render value while evaluating and drawing the panel slot.
    /// The value applies to desktop and narrow-modal panels, without changing their owner.
    pub fn panel_context<T: Clone + PartialEq + 'static>(mut self, value: T) -> Self {
        self.panel_context = Some(slot_context(value));
        self
    }
    /// Supplies a typed render value while evaluating and drawing the main slot.
    pub fn main_context<T: Clone + PartialEq + 'static>(mut self, value: T) -> Self {
        self.main_context = Some(slot_context(value));
        self
    }
    /// Overrides the typed panel render value for the responsive modal branch.
    /// Without an override, mobile panels inherit `panel_context`.
    pub fn mobile_context<T: Clone + PartialEq + 'static>(mut self, value: T) -> Self {
        self.mobile_context = Some(slot_context(value));
        self
    }
    /// Overrides the panel render value for the retained peek card and its pinning handoff.
    /// Without an override, the panel slot keeps its configured context.
    pub fn peek_context<T: Clone + PartialEq + 'static>(mut self, value: T) -> Self {
        self.peek_context = Some(slot_context(value));
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&SidebarChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    pub fn sidebar<E: IntoElement>(
        mut self,
        slot: impl FnOnce(&SidebarFacts, SidebarActions, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.sidebar = Some(Box::new(move |facts, actions, window, cx| {
            slot(facts, actions, window, cx).into_any_element()
        }));
        self
    }
    /// Decorates panel contents inside the selected typed context.
    /// Native placement, width, navigation identity, focus and input ownership remain outside.
    /// Retained peek exits and pinning handoffs use `SidebarPanelKind::Peek`.
    pub fn panel_presentation(
        mut self,
        render: impl FnOnce(
            SidebarPanelKind,
            &SidebarFacts,
            AnyElement,
            &mut Window,
            &mut App,
        ) -> AnyElement
        + 'static,
    ) -> Self {
        self.panel_presentation = Some(Box::new(render));
        self
    }
    /// Decorates the rendered rail while its native role, focus and drag ownership remain intact.
    /// The owner places the returned content on the same eight-pixel boundary strip.
    pub fn rail_presentation(
        mut self,
        render: impl FnOnce(&SidebarFacts, AnyElement, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.rail_presentation = Some(Box::new(render));
        self
    }
    /// Refines the main surface from explicit current-frame sidebar facts.
    pub fn main_presentation(
        mut self,
        style: impl Fn(&SidebarFacts) -> StyleRefinement + 'static,
    ) -> Self {
        self.main_presentation = Some(Rc::new(style));
        self
    }
    pub fn main<E: IntoElement>(
        mut self,
        slot: impl FnOnce(&SidebarFacts, SidebarActions, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.main = Some(Box::new(move |facts, actions, window, cx| {
            slot(facts, actions, window, cx).into_any_element()
        }));
        self
    }
}
impl Styled for Sidebar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Sidebar {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        assert!(
            f32::from(self.state.width).is_finite() && self.state.width >= px(0.),
            "Sidebar width must be finite and nonnegative"
        );
        install_bindings(cx);
        let mobile = window.viewport_size().width < self.breakpoint
            && self.collapse != SidebarCollapse::None;
        let runtime =
            window.use_keyed_state((self.id.clone(), "sidebar-state"), cx, |window, cx| {
                cx.on_release_in(window, |state: &mut Runtime, window, _| state.stop(window))
                    .detach();
                Runtime {
                    accepted: self.state,
                    side: self.side,
                    mobile,
                    collapse: self.collapse,
                    limits: self.limits,
                    shortcut: self.shortcut,
                    resizable: self.resizable,
                    change: None,
                    focus: cx.focus_handle().tab_stop(false),
                    panel_focus: cx.focus_handle().tab_stop(false),
                    previous: None,
                    rail_focus: cx.focus_handle().tab_stop(false),
                    drag: None,
                    peek: self.peek,
                    peeking: false,
                    pending: None,
                    panel_bounds: None,
                    presence: crate::popup::PopupPresence::new(
                        if self.state.open || self.collapse == SidebarCollapse::None {
                            crate::popup::PopupVisibility::Visible
                        } else {
                            crate::popup::PopupVisibility::Hidden
                        },
                    ),
                    motion: None,
                    motion_goal: if mobile {
                        px(0.)
                    } else if self.state.open || self.collapse == SidebarCollapse::None {
                        self.state.width
                    } else if self.collapse == SidebarCollapse::Icon {
                        self.icon_width
                    } else {
                        px(0.)
                    },
                    motion_expanded: self.state.open || self.collapse == SidebarCollapse::None,
                    peek_presence: crate::popup::PopupPresence::new(
                        crate::popup::PopupVisibility::Hidden,
                    ),
                    peek_motion: None,
                    peek_target: false,
                    pinning: false,
                }
            });
        runtime.update(cx, |r, cx| {
            if r.side != self.side || r.mobile != mobile || !self.resizable {
                r.stop(window);
            }
            if !r.mobile
                && mobile
                && !self.state.mobile_open
                && r.panel_focus.contains_focused(window, cx)
            {
                r.focus.focus(window, cx);
            }

            if !r.mobile
                && r.accepted.open
                && !self.state.open
                && r.panel_focus.contains_focused(window, cx)
            {
                if let Some(previous) = r.previous.as_ref().and_then(gpui::WeakFocusHandle::upgrade)
                {
                    previous.focus(window, cx);
                } else {
                    r.focus.focus(window, cx);
                }
            }
            if !r.mobile && !r.accepted.open && self.state.open && !r.peeking {
                r.previous = window.focused(cx).as_ref().map(FocusHandle::downgrade);
            }
            if !r.accepted.open && self.state.open && (r.peeking || r.peek_presence.is_present()) {
                r.pinning = true;
            }
            r.accepted = self.state;
            r.side = self.side;
            r.mobile = mobile;
            r.collapse = self.collapse;
            r.limits = self.limits;
            r.shortcut = self.shortcut;
            r.resizable = self.resizable;
            r.peek = self.peek;
            r.change = self.change.take();
            let now = Instant::now();
            let preview_closed = r
                .drag
                .as_ref()
                .is_some_and(|d| d.moved && d.raw_width < r.limits.min - px(56.));
            let expanded =
                (self.state.open || self.collapse == SidebarCollapse::None) && !preview_closed;
            let target = if mobile {
                px(0.)
            } else if expanded {
                self.state.width
            } else if self.collapse == SidebarCollapse::Icon {
                self.icon_width
            } else {
                px(0.)
            };
            let reduced = cx.reduce_motion();
            let motion_spec = self.appearance.desktop_motion.as_ref();
            let animation = if r.drag.is_some() {
                if expanded != r.motion_expanded {
                    self.appearance.motion.as_ref().map(|motion| {
                        if expanded {
                            motion.enter.clone()
                        } else {
                            motion.exit.clone()
                        }
                    })
                } else {
                    None
                }
            } else {
                motion_spec.map(|motion| {
                    if target >= r.motion_goal {
                        motion.enter.clone()
                    } else {
                        motion.exit.clone()
                    }
                })
            };
            if target != r.motion_goal {
                let from = r.sample_width(now, reduced);
                r.motion = animation.filter(|_| !reduced).map(|animation| {
                    crate::popup::PopupMotionState::new(
                        crate::popup::PopupMotionValue {
                            opacity: 1.,
                            scale: 1.,
                            offset: from,
                            offset_fraction: 0.,
                        },
                        crate::popup::PopupMotionValue {
                            opacity: 1.,
                            scale: 1.,
                            offset: target,
                            offset_fraction: 0.,
                        },
                        animation,
                        now,
                    )
                });
                r.motion_goal = target;
            }
            r.motion_expanded = expanded;
            let visibility = if !mobile && (expanded || self.collapse == SidebarCollapse::Icon) {
                crate::popup::PopupVisibility::Visible
            } else {
                crate::popup::PopupVisibility::Hidden
            };
            let exit = if reduced {
                crate::popup::PopupExit::Immediate
            } else {
                motion_spec
                    .map(|motion| crate::popup::PopupExit::Timed(motion.exit.duration))
                    .unwrap_or(crate::popup::PopupExit::Immediate)
            };
            r.presence = r.presence.with_visibility(visibility, exit, now);

            if self.state.open || mobile || self.peek == SidebarPeek::None {
                r.pending = None;
                r.peeking = false;
            }
            if !self.state.open || mobile || self.peek == SidebarPeek::None {
                r.pinning = false;
            }
            if r.pinning && r.motion.as_ref().is_none_or(|motion| motion.finished(now)) {
                r.pinning = false;
            }
            if r.peek_target != r.peeking {
                let from = r.sample_peek(now, reduced);
                r.peek_motion =
                    self.appearance
                        .motion
                        .as_ref()
                        .filter(|_| !reduced)
                        .map(|motion| {
                            crate::popup::PopupMotionState::new(
                                crate::popup::PopupMotionValue {
                                    opacity: 1.,
                                    scale: 1.,
                                    offset: px(from),
                                    offset_fraction: 0.,
                                },
                                crate::popup::PopupMotionValue {
                                    opacity: 1.,
                                    scale: 1.,
                                    offset: px(if r.peeking { 1. } else { 0. }),
                                    offset_fraction: 0.,
                                },
                                if r.peeking {
                                    motion.enter.clone()
                                } else {
                                    motion.exit.clone()
                                },
                                now,
                            )
                        });
                r.peek_target = r.peeking;
            }
            let peek_exit = if reduced || mobile || self.state.open {
                crate::popup::PopupExit::Immediate
            } else {
                self.appearance
                    .motion
                    .as_ref()
                    .map(|motion| crate::popup::PopupExit::Timed(motion.exit.duration))
                    .unwrap_or(crate::popup::PopupExit::Immediate)
            };
            r.peek_presence = r.peek_presence.with_visibility(
                if r.peeking {
                    crate::popup::PopupVisibility::Visible
                } else {
                    crate::popup::PopupVisibility::Hidden
                },
                peek_exit,
                now,
            );
            if r.drag
                .as_ref()
                .is_some_and(|d| window.captured_hitbox() != Some(d.capture))
            {
                r.stop(window);
                cx.notify();
            }
        });
        let r = runtime.read(cx);
        let preview_collapsed = r
            .drag
            .as_ref()
            .is_some_and(|d| d.moved && d.raw_width < r.limits.min - px(56.));
        let collapsed =
            !self.state.open && self.collapse != SidebarCollapse::None || preview_collapsed;
        let visible_width = r.sample_width(Instant::now(), cx.reduce_motion());
        let present = r.presence.is_present();
        let interactive = r.presence.is_interactive();
        let peek_present = r.peek_presence.is_present();
        let peek_interactive = r.peek_presence.is_interactive();
        let pinning = r.pinning;
        let peek_progress = if pinning {
            1.
        } else {
            r.sample_peek(Instant::now(), cx.reduce_motion())
        };
        let facts = SidebarFacts {
            state: self.state,
            side: self.side,
            mobile,
            collapsed,
            peeking: r.peeking,
            resizing: r.drag.is_some(),
            visible_width,
        };
        let focus = r.focus.clone();
        let rail_focus = r.rail_focus.clone();
        let panel_focus = r.panel_focus.clone();
        let actions = SidebarActions {
            state: runtime.downgrade(),
            controls_id: format!("kinu-sidebar-{:?}", runtime.entity_id()).into(),
        };
        let main_context = self.main_context.take();
        let main = self.main.take().map(|slot| match main_context {
            Some(scope) => scope(slot, &facts, actions.clone(), window, cx),
            None => slot(&facts, actions.clone(), window, cx),
        });
        let panel_kind = if mobile {
            SidebarPanelKind::Mobile
        } else if peek_present || pinning {
            SidebarPanelKind::Peek
        } else {
            SidebarPanelKind::Docked
        };
        let panel_slot = match (self.sidebar.take(), self.panel_presentation.take()) {
            (Some(slot), Some(presentation)) => {
                let wrapped: Slot = Box::new(move |facts, actions, window, cx| {
                    let content = slot(facts, actions, window, cx);
                    presentation(panel_kind, facts, content, window, cx)
                });
                Some(wrapped)
            }
            (slot, None) => slot,
            (None, Some(_)) => None,
        };
        let panel_context = if mobile {
            self.mobile_context
                .take()
                .or_else(|| self.panel_context.take())
        } else if peek_present || pinning {
            self.peek_context
                .take()
                .or_else(|| self.panel_context.take())
        } else {
            self.panel_context.take()
        };
        let content = panel_slot.map(|slot| match panel_context {
            Some(scope) => scope(slot, &facts, actions.clone(), window, cx),
            None => slot(&facts, actions.clone(), window, cx),
        });
        let mut root = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .track_focus(&focus)
            .key_context(match self.side {
                SidebarSide::Left => "KinuSidebar KinuSidebarLeft",
                SidebarSide::Right => "KinuSidebar KinuSidebarRight",
            });
        root.style().refine(&self.appearance.root);
        root.style().refine(&self.style);
        macro_rules! toggle_action {
            ($ty:ty,$shortcut:expr,$side:expr) => {{
                let runtime = runtime.clone();
                root = root.on_action(move |_: &$ty, window, cx| {
                    let expected_side: Option<SidebarSide> = $side;
                    if expected_side.is_some_and(|side| runtime.read(cx).side != side)
                        || runtime.read(cx).shortcut != $shortcut
                        || ($shortcut == SidebarShortcut::Bracket
                            && window
                                .context_stack()
                                .iter()
                                .any(|c| c.contains("KinuTextInput")))
                    {
                        cx.propagate();
                        return;
                    }
                    if window.action_invocation() != Some(gpui::ActionInvocation::KeyRepeat) {
                        runtime.update(cx, |r, cx| {
                            r.toggle(SidebarChangeReason::Keyboard, window, cx)
                        });
                    }
                    cx.stop_propagation();
                });
            }};
        }
        toggle_action!(
            ToggleBracket,
            SidebarShortcut::Bracket,
            Some(SidebarSide::Left)
        );
        toggle_action!(
            ToggleBracketRight,
            SidebarShortcut::Bracket,
            Some(SidebarSide::Right)
        );
        toggle_action!(ToggleCommand, SidebarShortcut::CommandB, None);
        let mut main_box = div()
            .id("main")
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .children(main);
        main_box.style().refine(&self.appearance.main);
        if let Some(presentation) = &self.main_presentation {
            main_box.style().refine(&presentation(&facts));
        }
        let mut column = div()
            .id("column")
            .relative()
            .flex_none()
            .h_full()
            .w(visible_width)
            .min_w(px(0.));
        if let Some(transition) = self
            .appearance
            .transition
            .clone()
            .filter(|_| !facts.resizing && self.appearance.desktop_motion.is_none())
        {
            column = column.transition(transition);
        }
        if mobile {
            let action = actions.clone();
            let mobile_width = self.mobile_width.min(window.viewport_size().width);
            let mut panel = div()
                .id((self.id.clone(), "mobile-content"))
                .accessibility_id(actions.controls_id())
                .role(Role::Navigation)
                .aria_label(self.label.clone())
                .track_focus(&panel_focus)
                .flex()
                .flex_col()
                .h_full()
                .w(mobile_width)
                .min_h(px(0.))
                .children(content);
            panel.style().refine(&self.appearance.panel);
            let mut modal = Dialog::new((self.id.clone(), "mobile"), self.state.mobile_open)
                .edge(match self.side {
                    SidebarSide::Left => PopupEdge::Left,
                    SidebarSide::Right => PopupEdge::Right,
                })
                .title(self.label.clone())
                .content(
                    div()
                        .flex()
                        .flex_col()
                        .w(mobile_width)
                        .h_full()
                        .min_h(px(0.))
                        .child(panel),
                )
                .on_open_change(move |open, _, window, cx| {
                    if let Some(state) = action.state.upgrade() {
                        state.update(cx, |r, cx| {
                            r.request_open(open, SidebarChangeReason::Dismiss, window, cx)
                        });
                    }
                });
            if self.mobile_focus == SidebarMobileFocus::Panel {
                modal = modal.initial_focus(&panel_focus);
            }
            if let Some(motion) = self.appearance.motion.clone() {
                modal = modal.motion(motion);
            }
            if let Some(backdrop) = self.appearance.backdrop {
                modal = modal.backdrop(backdrop);
            }
            root = root.child(main_box).child(modal);
        } else {
            let show_panel = present || peek_present || pinning || facts.resizing;
            if show_panel {
                let width = if self.collapse == SidebarCollapse::Icon && collapsed && !peek_present
                {
                    self.icon_width
                } else {
                    self.state.width
                };
                let mut panel = div()
                    .id("panel")
                    .accessibility_id(actions.controls_id())
                    .role(Role::Navigation)
                    .aria_label(self.label.clone())
                    .track_focus(&panel_focus)
                    .flex()
                    .flex_col()
                    .w(width)
                    .h_full()
                    .min_h(px(0.))
                    .overflow_hidden()
                    .children(content);
                panel.style().refine(&self.appearance.panel);
                panel.style().refine(match self.side {
                    SidebarSide::Left => &self.appearance.panel_left,
                    SidebarSide::Right => &self.appearance.panel_right,
                });
                if peek_present || pinning {
                    panel = panel.absolute().top(px(0.));
                    let travel = self.state.width * 1.08 * (1. - peek_progress);
                    panel = panel.translate_x(
                        travel
                            * if self.side == SidebarSide::Left {
                                -1.
                            } else {
                                1.
                            },
                    );
                    panel = match self.side {
                        SidebarSide::Left => panel.left(px(0.)),
                        SidebarSide::Right => panel.right(px(0.)),
                    };
                    panel.style().refine(&self.appearance.peek);
                    let child = if peek_interactive || pinning {
                        panel.into_any_element()
                    } else {
                        crate::popup::InertContent {
                            child: panel.into_any_element(),
                        }
                        .into_any_element()
                    };
                    column = column.child(gpui::deferred(child).with_priority(1));
                } else {
                    if self.collapse == SidebarCollapse::Offcanvas {
                        let displacement = (self.state.width - visible_width).max(px(0.));
                        panel = panel.translate_x(
                            displacement
                                * if self.side == SidebarSide::Left {
                                    -1.
                                } else {
                                    1.
                                },
                        );
                    }
                    panel = panel.absolute().top(px(0.));
                    panel = match self.side {
                        SidebarSide::Left => panel.left(px(0.)),
                        SidebarSide::Right => panel.right(px(0.)),
                    };
                    let child = if interactive {
                        panel.into_any_element()
                    } else {
                        crate::popup::InertContent {
                            child: panel.into_any_element(),
                        }
                        .into_any_element()
                    };
                    column =
                        column.child(div().relative().size_full().overflow_hidden().child(child));
                }
            }
            if self.collapse != SidebarCollapse::None && (!collapsed || facts.resizing) {
                let mut rail = div()
                    .id("rail")
                    .size_full()
                    .role(if self.resizable {
                        Role::Splitter
                    } else {
                        Role::Button
                    })
                    .aria_label(if self.resizable {
                        "Resize or collapse sidebar"
                    } else {
                        "Toggle sidebar"
                    })
                    .track_focus(&rail_focus)
                    .key_context("KinuSidebarRail");
                rail = if self.resizable {
                    rail.cursor_col_resize()
                        .aria_orientation(gpui::accesskit::Orientation::Vertical)
                        .aria_numeric_value(f64::from(f32::from(self.state.width)))
                        .aria_min_numeric_value(f64::from(f32::from(self.limits.min)))
                        .aria_max_numeric_value(f64::from(f32::from(self.limits.max)))
                } else {
                    rail.cursor_pointer()
                };
                let rail_group: SharedString = format!("kinu-sidebar-rail-{}", self.id).into();
                rail = rail
                    .group(rail_group.clone())
                    .flex()
                    .items_center()
                    .justify_center();
                let mut grip = div().w(px(1.)).h_full();
                grip.style().refine(&self.appearance.rail_grip);
                grip =
                    grip.group_hover(rail_group, move |_| self.appearance.rail_grip_hover.clone());
                rail = rail.child(grip);
                rail.style().refine(&self.appearance.rail);
                rail = rail
                    .hover(move |_| self.appearance.rail_hover.clone())
                    .focus_visible(move |_| self.appearance.rail_focus.clone());
                let action = actions.clone();
                rail = rail.on_action(move |_: &ToggleRail, window, cx| {
                    action.toggle(window, cx);
                    cx.stop_propagation();
                });
                macro_rules! resize_action {
                    ($ty:ty,$width:expr) => {{
                        let runtime = runtime.clone();
                        rail = rail.on_action(move |_: &$ty, window, cx| {
                            runtime.update(cx, |r, cx| {
                                if !r.resizable {
                                    cx.propagate();
                                    return;
                                }
                                let target: Pixels = $width(r);
                                r.resize(target, SidebarChangeReason::Keyboard, window, cx);
                                cx.stop_propagation();
                            });
                        });
                    }};
                }
                resize_action!(ResizeLeft, |r: &Runtime| r.accepted.width
                    + px(if r.side == SidebarSide::Left { -8. } else { 8. }));
                resize_action!(ResizeRight, |r: &Runtime| r.accepted.width
                    + px(if r.side == SidebarSide::Left { 8. } else { -8. }));
                resize_action!(ResizeMinimum, |r: &Runtime| r.limits.min);
                resize_action!(ResizeMaximum, |r: &Runtime| r.limits.max);
                let rail = if self.resizable {
                    Rail {
                        element: rail,
                        state: runtime.clone(),
                    }
                    .into_any_element()
                } else {
                    let mut button = crate::Button::new("rail").track_focus(&rail_focus);
                    button.control.element = rail.key_context("KinuSidebarToggle");
                    button = button.expanded(!facts.collapsed);
                    let action = actions.clone();
                    button
                        .on_click(move |_, window, cx| action.toggle(window, cx))
                        .into_any_element()
                };
                let rail = match self.rail_presentation.take() {
                    Some(render) => render(&facts, rail, window, cx),
                    None => rail,
                };
                // Placement is separate from decorative wrappers; the input rail retains the same bounds.
                let frame = div().absolute().top(px(0.)).h_full().w(self.rail_width);
                let frame = match self.side {
                    SidebarSide::Left => frame.right(-self.rail_width / 2.),
                    SidebarSide::Right => frame.left(-self.rail_width / 2.),
                };
                column = column.child(frame.child(rail));
            }
            if collapsed && self.peek != SidebarPeek::None {
                let open = runtime.clone();
                let hover = runtime.clone();
                let mut strip = crate::Button::new("peek-strip")
                    .absolute()
                    .top(px(0.))
                    .h_full()
                    .w(px(12.))
                    .cursor_pointer()
                    .accessibility_label("Peek sidebar")
                    .expanded(facts.peeking)
                    .on_click(move |_, window, cx| {
                        open.update(cx, |r, cx| r.reveal_peek(window, cx));
                    });
                strip.control.element =
                    strip.control.element.on_hover(move |inside, window, cx| {
                        hover.update(cx, |r, cx| {
                            if r.peek == SidebarPeek::Hover {
                                if *inside {
                                    r.schedule_peek(true, window, cx);
                                } else if !r.peeking {
                                    r.pending = None;
                                }
                            }
                        });
                    });
                strip = match self.side {
                    SidebarSide::Left => strip.left(px(0.)),
                    SidebarSide::Right => strip.right(px(0.)),
                };
                column = column.child(strip);
            }
            root = match self.side {
                SidebarSide::Left => root.child(column).child(main_box),
                SidebarSide::Right => root.child(main_box).child(column),
            };
        }
        Host {
            element: root,
            state: runtime,
        }
    }
}

struct Rail {
    element: Stateful<Div>,
    state: Entity<Runtime>,
}
impl IntoElement for Rail {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Rail {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = (<Stateful<Div> as Element>::PrepaintState, Hitbox);
    fn id(&self) -> Option<ElementId> {
        Element::id(&self.element)
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn a11y_role(&self) -> Option<Role> {
        self.element.a11y_role()
    }
    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        self.element.write_a11y_info(node);
    }
    fn request_layout(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        self.element.request_layout(id, inspector, window, cx)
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
        let paint = self
            .element
            .prepaint(id, inspector, bounds, layout, window, cx);
        let hitbox = window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal);
        self.state.update(cx, |r, _| {
            if let Some(d) = r.drag.as_mut() {
                if window.captured_hitbox() == Some(d.capture) {
                    window.capture_pointer(hitbox.id);
                    d.capture = hitbox.id;
                } else {
                    r.stop(window);
                }
            }
        });
        (paint, hitbox)
    }
    fn paint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        paint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.element
            .paint(id, inspector, bounds, layout, &mut paint.0, window, cx);
        let state = self.state.clone();
        let hitbox = paint.1.clone();
        window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, window, cx| {
            if !phase.bubble()
                || event.button != MouseButton::Left
                || !hitbox.is_hovered_at(event.position, window)
            {
                return;
            }
            state.update(cx, |r, cx| {
                r.rail_focus.focus(window, cx);
                r.drag = Some(Drag {
                    origin: event.position.x,
                    initial: r.accepted,
                    capture: hitbox.id,
                    moved: false,
                    raw_width: r.accepted.width,
                });
                r.pending = None;
                cx.notify();
            });
            window.capture_pointer(hitbox.id);
            window.prevent_default();
            cx.stop_propagation();
        });
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if !phase.capture() {
                return;
            }
            let Some(capture) = state.read(cx).drag.as_ref().map(|d| d.capture) else {
                return;
            };
            if window.captured_hitbox() != Some(capture)
                || event.pressed_button != Some(MouseButton::Left)
            {
                state.update(cx, |r, cx| {
                    r.stop(window);
                    cx.notify();
                });
                return;
            }
            state.update(cx, |r, cx| {
                if r.resizable {
                    r.update_drag(event.position, window, cx);
                } else if let Some(d) = r.drag.as_mut() {
                    d.moved |= (event.position.x - d.origin).abs() >= px(4.);
                }
            });
            window.prevent_default();
            cx.stop_propagation();
        });
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, window, cx| {
            if !phase.capture() || event.button != MouseButton::Left {
                return;
            }
            let Some(capture) = state.read(cx).drag.as_ref().map(|d| d.capture) else {
                return;
            };
            state.update(cx, |r, cx| {
                if window.captured_hitbox() != Some(capture) {
                    r.stop(window);
                    return;
                }
                if r.resizable {
                    r.update_drag(event.position, window, cx);
                }
                r.finish_drag(window, cx);
            });
            window.prevent_default();
            cx.stop_propagation();
        });
    }
}
struct ShortcutOwner {
    state: WeakEntity<Runtime>,
    focus: FocusHandle,
    order: u64,
    side: SidebarSide,
    shortcut: SidebarShortcut,
}
#[derive(Default)]
struct ShortcutRegistry {
    next_order: u64,
    entries: Vec<std::rc::Weak<ShortcutOwner>>,
}
impl ShortcutRegistry {
    fn mount(&mut self) -> u64 {
        let order = self.next_order;
        self.next_order = self
            .next_order
            .checked_add(1)
            .expect("Sidebar shortcut mount order exhausted");
        order
    }
    fn register(&mut self, owner: &Rc<ShortcutOwner>) {
        self.entries.retain(|entry| entry.strong_count() > 0);
        self.entries.push(Rc::downgrade(owner));
    }
    fn winner(
        &mut self,
        shortcut: SidebarShortcut,
        side: Option<SidebarSide>,
        window: &Window,
        cx: &App,
    ) -> Option<Rc<ShortcutOwner>> {
        self.entries.retain(|entry| entry.strong_count() > 0);
        let peers = self
            .entries
            .iter()
            .filter_map(std::rc::Weak::upgrade)
            .filter(|entry| {
                entry.shortcut == shortcut && side.is_none_or(|side| entry.side == side)
            })
            .collect::<Vec<_>>();
        let focused = peers
            .iter()
            .filter(|entry| entry.focus.contains_focused(window, cx))
            .cloned()
            .collect::<Vec<_>>();
        if focused.is_empty() {
            peers
                .iter()
                .filter(|entry| {
                    !peers.iter().any(|other| {
                        other.focus != entry.focus && other.focus.contains(&entry.focus, window)
                    })
                })
                .min_by_key(|entry| entry.order)
                .cloned()
        } else {
            focused
                .iter()
                .filter(|entry| {
                    !focused.iter().any(|other| {
                        other.focus != entry.focus && entry.focus.contains(&other.focus, window)
                    })
                })
                .min_by_key(|entry| entry.order)
                .cloned()
        }
    }
}
struct ShortcutMount {
    order: u64,
}
struct Host {
    element: Stateful<Div>,
    state: Entity<Runtime>,
}
impl IntoElement for Host {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Host {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;
    fn id(&self) -> Option<ElementId> {
        Element::id(&self.element)
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn a11y_role(&self) -> Option<Role> {
        self.element.a11y_role()
    }
    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        self.element.write_a11y_info(node);
    }
    fn request_layout(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        self.element.request_layout(id, inspector, window, cx)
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
        let world_bounds = window.element_to_window(bounds);
        self.state.update(cx, |r, _| {
            let width = r.accepted.width;
            let x = if r.side == SidebarSide::Left {
                world_bounds.left()
            } else {
                world_bounds.right() - width
            };
            r.panel_bounds = Some(Bounds::new(
                gpui::point(x, world_bounds.top()),
                gpui::size(width, world_bounds.size.height),
            ));
        });
        self.element
            .prepaint(id, inspector, bounds, layout, window, cx)
    }
    fn paint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        paint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.element
            .paint(id, inspector, bounds, layout, paint, window, cx);
        let now = Instant::now();
        let animating = {
            let r = self.state.read(cx);
            r.presence.needs_animation_frame()
                || r.peek_presence.needs_animation_frame()
                || r.peek_motion
                    .as_ref()
                    .is_some_and(|motion| !motion.finished(now))
                || r.motion
                    .as_ref()
                    .is_some_and(|motion| !motion.finished(now))
        };
        if animating {
            let state = self.state.downgrade();
            window.on_next_frame(move |_, cx| {
                if let Some(state) = state.upgrade() {
                    state.update(cx, |_, cx| cx.notify());
                }
            });
        }
        if window.is_content_inert() {
            return;
        }
        let registry = window
            .get_or_insert_window_state(|| std::cell::RefCell::new(ShortcutRegistry::default()));
        let order = window.with_element_state(
            id.expect("Sidebar owner has a stable id"),
            |previous: Option<ShortcutMount>, _| {
                let mount = previous.unwrap_or_else(|| ShortcutMount {
                    order: registry.borrow_mut().mount(),
                });
                (mount.order, mount)
            },
        );
        let r = self.state.read(cx);
        let owner = Rc::new(ShortcutOwner {
            state: self.state.downgrade(),
            focus: r.focus.clone(),
            order,
            side: r.side,
            shortcut: r.shortcut,
        });
        registry.borrow_mut().register(&owner);
        macro_rules! window_toggle {
            ($ty:ty,$shortcut:expr,$side:expr) => {{
                let owner = owner.clone();
                let registry = registry.clone();
                window.on_window_action("KinuSidebarWindow", move |_: &$ty, window, cx| {
                    let _live_owner = &owner;
                    if $shortcut == SidebarShortcut::Bracket
                        && window
                            .context_stack()
                            .iter()
                            .any(|c| c.contains("KinuTextInput"))
                    {
                        cx.propagate();
                        return;
                    }
                    let winner = registry.borrow_mut().winner($shortcut, $side, window, cx);
                    let Some(winner) = winner else {
                        cx.propagate();
                        return;
                    };
                    if window.action_invocation() != Some(gpui::ActionInvocation::KeyRepeat) {
                        if let Some(state) = winner.state.upgrade() {
                            state.update(cx, |r, cx| {
                                r.toggle(SidebarChangeReason::Keyboard, window, cx)
                            });
                        } else {
                            cx.propagate();
                        }
                    }
                });
            }};
        }
        window_toggle!(
            ToggleBracket,
            SidebarShortcut::Bracket,
            Some(SidebarSide::Left)
        );
        window_toggle!(
            ToggleBracketRight,
            SidebarShortcut::Bracket,
            Some(SidebarSide::Right)
        );
        window_toggle!(ToggleCommand, SidebarShortcut::CommandB, None);
        let state = self.state.clone();
        window.on_window_action("KinuSidebarPeek", move |_: &DismissPeek, window, cx| {
            if !state.read(cx).peeking {
                cx.propagate();
                return;
            }
            state.update(cx, |r, cx| r.dismiss_peek(window, cx));
        });
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if !phase.capture() {
                return;
            }
            state.update(cx, |r, cx| {
                if !r.peeking || r.peek != SidebarPeek::Hover {
                    return;
                }
                let inside = r
                    .panel_bounds
                    .is_some_and(|b| b.dilate(px(8.)).contains(&event.position));
                if inside {
                    r.pending = None;
                } else if r.pending.is_none() {
                    r.schedule_peek(false, window, cx);
                }
            });
        });
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, window, cx| {
            if !phase.capture() {
                return;
            }
            state.update(cx, |r, cx| {
                if r.peeking && !r.panel_bounds.is_some_and(|b| b.contains(&event.position)) {
                    r.dismiss_peek(window, cx);
                }
            });
        });
    }
}
#[cfg(test)]
mod tests;
