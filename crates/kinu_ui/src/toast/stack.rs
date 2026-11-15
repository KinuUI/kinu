use super::{
    StackItemState, Toast, ToastActions, ToastOpenChangeReason,
    manager::{
        Phase, ToastActionBehavior, ToastDismissReason, ToastId, ToastKind, ToastManager,
        ToastMessage, ToastPriority, ToastSwipeDirection,
    },
};
use crate::Button;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Context, Element, ElementId, Entity, FocusHandle,
    GlobalElementId, Hitbox, InspectorElementId, InteractiveElement, IntoElement, LayoutId,
    MouseButton, ParentElement, Pixels, Point, Refineable, RenderOnce, Size,
    StatefulInteractiveElement, Style, StyleRefinement, Styled, Subscription, Window, div, point,
    px, size,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastGlyph {
    Kind(ToastKind),
    Close,
}
/// The source-owned palette, typography, glyphs, and viewport dimensions.
#[derive(Clone)]
pub struct ToastAppearance {
    pub surface: StyleRefinement,
    pub focus: StyleRefinement,
    pub content: StyleRefinement,
    pub title: StyleRefinement,
    pub description: StyleRefinement,
    pub close: StyleRefinement,
    pub close_hit_slop: Pixels,
    pub close_hover: StyleRefinement,
    pub close_focus: StyleRefinement,
    pub close_active: StyleRefinement,
    pub action: StyleRefinement,
    pub action_hover: StyleRefinement,
    pub action_focus: StyleRefinement,
    pub action_active: StyleRefinement,
    pub control_transition: gpui::StyleTransition,
    pub glyph: Rc<dyn Fn(ToastGlyph) -> AnyElement>,
    pub viewport_width: Pixels,
    pub viewport_inset: Pixels,
}
#[derive(Clone)]
struct Tween {
    from: f32,
    to: f32,
    started: Instant,
    animation: gpui::Animation,
}
impl Tween {
    fn new(from: f32, to: f32, animation: gpui::Animation, now: Instant) -> Self {
        Self {
            from,
            to,
            started: now,
            animation,
        }
    }
    fn value(&self, now: Instant, reduced: bool) -> f32 {
        if reduced || self.finished(now) {
            return self.to;
        }
        let progress = (now.saturating_duration_since(self.started).as_secs_f32()
            / self.animation.duration.as_secs_f32())
        .clamp(0., 1.);
        self.from + (self.to - self.from) * (self.animation.easing)(progress)
    }
    fn target(&mut self, to: f32, animation: gpui::Animation, now: Instant, reduced: bool) {
        if self.to != to {
            self.from = self.value(now, reduced);
            self.to = to;
            self.started = now;
            self.animation = animation;
        }
    }
    fn snap(&mut self, to: f32, now: Instant) {
        self.from = to;
        self.to = to;
        self.started = now - self.animation.duration;
    }
    fn finished(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) >= self.animation.duration
    }
}
struct Visual {
    x: Tween,
    y: Tween,
    scale: Tween,
    height: Tween,
    opacity: Tween,
    content: Tween,
    exit: Option<Point<Pixels>>,
}
struct Drag {
    id: ToastId,
    origin: Point<Pixels>,
    delta: Point<Pixels>,
    base: Point<Pixels>,
    axis: Option<bool>,
    peak: Pixels,
    cancelled: bool,
    capture: gpui::HitboxId,
    factor: f32,
}
impl Drag {
    fn move_to(&mut self, position: Point<Pixels>) {
        let delta = (position - self.origin).map(|v| v / self.factor);
        if self.axis.is_none() && (f32::from(delta.x).hypot(f32::from(delta.y)) >= 1.) {
            self.axis = Some(delta.x.abs() > delta.y.abs());
        }
        self.delta = match self.axis {
            Some(true) => point(
                if delta.x >= px(0.) {
                    delta.x
                } else {
                    -px(f32::from(-delta.x).sqrt())
                },
                px(0.),
            ),
            Some(false) => point(
                px(0.),
                if delta.y >= px(0.) {
                    delta.y
                } else {
                    -px(f32::from(-delta.y).sqrt())
                },
            ),
            None => point(px(0.), px(0.)),
        };
        let distance = match self.axis {
            Some(true) => self.delta.x,
            Some(false) => self.delta.y,
            None => px(0.),
        };
        self.peak = self.peak.max(distance);
        if distance > px(40.) {
            self.cancelled = false;
        } else if self.peak - distance >= px(10.) {
            self.cancelled = true;
        }
    }
    fn direction(&self) -> Option<ToastSwipeDirection> {
        if self.cancelled {
            return None;
        }
        if self.delta.y > px(40.) {
            Some(ToastSwipeDirection::Down)
        } else if self.delta.x > px(40.) {
            Some(ToastSwipeDirection::Right)
        } else {
            None
        }
    }
}
struct Runtime {
    manager: Entity<ToastManager>,
    focus: FocusHandle,
    previous: Option<gpui::WeakFocusHandle>,
    hovered: bool,
    focused: bool,
    visuals: HashMap<ToastId, Visual>,
    actions: HashMap<ToastId, ToastActions>,
    drag: Option<Drag>,
    _subscriptions: Vec<Subscription>,
}
impl Runtime {
    fn expanded(&self) -> bool {
        self.hovered || self.focused || self.drag.is_some()
    }
    fn restore(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(focus) = self.previous.take().and_then(|focus| focus.upgrade()) {
            focus.focus(window, cx);
        } else {
            window.blur(cx);
        }
    }
    fn release(&mut self, window: &mut Window) {
        if let Some(drag) = self.drag.take() {
            if window.captured_hitbox() == Some(drag.capture) {
                window.release_pointer();
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
struct FocusViewport;
#[derive(Clone, Debug, PartialEq, gpui::Action)]
struct FocusNext;
#[derive(Clone, Debug, PartialEq, gpui::Action)]
struct FocusPrevious;
#[derive(Clone, Debug, PartialEq, gpui::Action)]
struct DismissFocused;
struct Bindings;
impl gpui::Global for Bindings {}
fn ensure_bindings(cx: &mut App) {
    if !cx.has_global::<Bindings>() {
        cx.bind_keys([
            gpui::KeyBinding::new("f6", FocusViewport, Some("KinuToastAvailable")),
            gpui::KeyBinding::new("tab", FocusNext, Some("KinuToastViewport")),
            gpui::KeyBinding::new("shift-tab", FocusPrevious, Some("KinuToastViewport")),
            gpui::KeyBinding::new("escape", DismissFocused, Some("KinuToastViewport")),
        ]);
        cx.set_global(Bindings);
    }
}
/// A window-local viewport observing an explicitly caller-owned manager.
#[derive(IntoElement)]
pub struct ToastStack {
    id: ElementId,
    manager: Entity<ToastManager>,
    appearance: ToastAppearance,
}
impl ToastStack {
    pub fn new(
        id: impl Into<ElementId>,
        manager: Entity<ToastManager>,
        appearance: ToastAppearance,
    ) -> Self {
        Self {
            id: id.into(),
            manager,
            appearance,
        }
    }
}
impl RenderOnce for ToastStack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        ensure_bindings(cx);
        let manager = self.manager.clone();
        let state = window.use_keyed_state(
            (self.id.clone(), "toast-stack"),
            cx,
            move |window, cx: &mut Context<Runtime>| {
                let focus = cx.focus_handle().tab_stop(false);
                let subscriptions = vec![
                    cx.observe_in(&manager, window, |_, _, window, cx| {
                        window.refresh();
                        cx.notify();
                    }),
                    cx.on_focus_in(&focus, window, |state, window, cx| {
                        state.focused = window.last_input_was_keyboard();
                        window.refresh();
                        cx.notify();
                    }),
                    cx.on_focus_out(&focus, window, |state, _, window, cx| {
                        state.focused = false;
                        window.refresh();
                        cx.notify();
                    }),
                    cx.on_release_in(window, |state, window, _| state.release(window)),
                ];
                Runtime {
                    manager,
                    focus,
                    previous: None,
                    hovered: false,
                    focused: false,
                    visuals: HashMap::new(),
                    actions: HashMap::new(),
                    drag: None,
                    _subscriptions: subscriptions,
                }
            },
        );
        assert_eq!(
            state.read(cx).manager.entity_id(),
            self.manager.entity_id(),
            "ToastStack {} cannot change its manager while mounted",
            self.id
        );
        let focus = state.read(cx).focus.clone();
        let next = state.clone();
        let previous = state.clone();
        let dismiss = state.clone();
        let announcements = if state.read(cx).focused {
            Vec::new()
        } else {
            self.manager
                .read(cx)
                .entries
                .iter()
                .filter(|entry| entry.message.priority == ToastPriority::High)
                .map(|entry| (entry.id, entry.message.clone()))
                .collect::<Vec<_>>()
        };
        let viewport = div()
            .id(self.id.clone())
            .track_focus(&focus)
            .key_context("KinuToastViewport")
            .on_action(move |_: &FocusNext, window, cx| {
                window.focus_next(cx);
                if !next.read(cx).focus.contains_focused(window, cx) {
                    next.update(cx, |state, cx| state.restore(window, cx));
                }
            })
            .on_action(move |_: &FocusPrevious, window, cx| {
                if previous.read(cx).focus.is_focused(window) {
                    previous.update(cx, |state, cx| state.restore(window, cx));
                } else {
                    window.focus_prev(cx);
                    if !previous.read(cx).focus.contains_focused(window, cx) {
                        previous.update(cx, |state, cx| state.restore(window, cx));
                    }
                }
            })
            .on_action(move |_: &DismissFocused, window, cx| {
                let action = dismiss
                    .read(cx)
                    .actions
                    .values()
                    .find(|actions| {
                        actions
                            .0
                            .borrow()
                            .as_ref()
                            .and_then(|target| target.state.upgrade())
                            .is_some_and(|state| state.read(cx).focus.contains_focused(window, cx))
                    })
                    .cloned();
                if let Some(action) = action {
                    action
                        .close(window, cx)
                        .expect("Focused toast remains mounted");
                } else {
                    cx.propagate();
                }
            })
            .child(
                gpui::deferred(StackElement {
                    id: self.id,
                    state: state.clone(),
                    appearance: self.appearance,
                })
                .with_clipping(gpui::DeferredClipping::Viewport),
            );
        viewport.children(announcements.into_iter().map(|(id, message)| {
            let label = match message.description.as_ref() {
                Some(description) if !message.title.is_empty() => {
                    format!("{} {}", message.title, description)
                }
                Some(description) => description.to_string(),
                None => message.title.to_string(),
            };
            crate::live_region::LiveRegion(
                div()
                    .id(("toast-announcer", id.0))
                    .absolute()
                    .size(px(1.))
                    .overflow_hidden()
                    .role(gpui::Role::Alert)
                    .aria_label(label)
                    .child(message.title)
                    .children(message.description),
                gpui::accesskit::Live::Assertive,
            )
        }))
    }
}
struct StackElement {
    id: ElementId,
    state: Entity<Runtime>,
    appearance: ToastAppearance,
}
struct MeasuredToast {
    id: ToastId,
    phase: Phase,
    rank: usize,
    limited: bool,
    natural: Size<Pixels>,
    element: AnyElement,
    buttons: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    layout: LayoutId,
}
struct StackFrame {
    items: Vec<ItemFrame>,
    hover: Option<Hitbox>,
}
struct ItemFrame {
    element: AnyElement,
    pivot: Point<Pixels>,
    scale: f32,
    opacity: f32,
    active: bool,
    hitbox: Option<Hitbox>,
    bounds: Bounds<Pixels>,
    id: ToastId,
    buttons: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    base: Point<Pixels>,
    factor: f32,
}
impl IntoElement for StackElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for StackElement {
    type RequestLayoutState = ();
    type PrepaintState = StackFrame;
    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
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
        (window.request_layout(Style::default(), [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> StackFrame {
        let now = cx.background_executor().now();
        let reduced = cx.reduce_motion();
        let Some(viewport) = window.window_to_element(window.fully_visible_bounds()) else {
            return StackFrame {
                items: Vec::new(),
                hover: None,
            };
        };
        let (entries, motion, expanded) = {
            let state = self.state.read(cx);
            let manager = state.manager.read(cx);
            (
                manager
                    .entries
                    .iter()
                    .map(|entry| (entry.id, entry.message.clone(), entry.phase))
                    .collect::<Vec<_>>(),
                manager.motion.clone(),
                state.expanded(),
            )
        };
        let keys = entries.iter().map(|(id, _, _)| *id).collect::<Vec<_>>();
        self.state.update(cx, |state, _| {
            state.visuals.retain(|id, _| keys.contains(id));
            state.actions.retain(|id, _| keys.contains(id));
            if state.drag.as_ref().is_some_and(|drag| {
                !entries
                    .iter()
                    .any(|(id, _, phase)| *id == drag.id && matches!(phase, Phase::Active))
            }) {
                state.release(window);
            }
        });
        let width = (viewport.size.width - self.appearance.viewport_inset * 2.)
            .min(self.appearance.viewport_width)
            .max(px(0.));
        if width <= px(0.) {
            self.state.update(cx, |state, _| state.release(window));
            return StackFrame {
                items: Vec::new(),
                hover: None,
            };
        }
        let right = viewport.right() - self.appearance.viewport_inset;
        let bottom = viewport.bottom() - self.appearance.viewport_inset;
        let mut measured = Vec::new();
        for (index, (id, message, phase)) in entries.iter().enumerate() {
            let rank = entries[index + 1..]
                .iter()
                .filter(|(_, _, phase)| matches!(phase, Phase::Active))
                .count();
            let limited = rank >= motion.visible_limit;
            let content_target = if expanded || rank == 0 { 1. } else { 0. };
            let content_opacity = self.state.update(cx, |state, _| {
                if let Some(visual) = state.visuals.get_mut(id) {
                    visual.content.target(
                        content_target,
                        motion.content_transition.clone(),
                        now,
                        reduced,
                    );
                    visual.content.value(now, reduced)
                } else {
                    content_target
                }
            });
            let buttons = Rc::new(RefCell::new(Vec::new()));
            let action = self.state.update(cx, |state, _| {
                state
                    .actions
                    .entry(*id)
                    .or_insert_with(ToastActions::new)
                    .clone()
            });
            let mut element = self
                .toast(
                    *id,
                    message.clone(),
                    *phase,
                    expanded,
                    content_opacity,
                    action,
                    buttons.clone(),
                    cx,
                )
                .w(width)
                .into_any_element();
            let layout = element.request_layout(window, cx);
            let natural = element.layout_as_root(
                size(AvailableSpace::Definite(width), AvailableSpace::MinContent),
                window,
                cx,
            );
            measured.push(MeasuredToast {
                id: *id,
                phase: *phase,
                rank,
                limited,
                natural,
                element,
                buttons,
                layout,
            });
        }
        let front_height = measured
            .iter()
            .rev()
            .find(|entry| matches!(entry.phase, Phase::Active))
            .or_else(|| measured.last())
            .map(|entry| entry.natural.height)
            .unwrap_or(px(0.));
        let mut newer_height = px(0.);
        let mut frames = Vec::new();
        for MeasuredToast {
            id,
            phase,
            rank,
            limited,
            natural,
            element,
            buttons,
            layout,
        } in measured.into_iter().rev()
        {
            let active = matches!(phase, Phase::Active) && !limited;
            let height = if expanded {
                natural.height
            } else {
                front_height
            };
            let scale = if expanded {
                1.
            } else {
                (1. - rank as f32 * motion.scale_step).max(0.)
            };
            let x = right - width;
            let y = if expanded {
                bottom - newer_height - natural.height
            } else {
                bottom - height - motion.peek * rank as f32 - (1. - scale) * height
            };
            if matches!(phase, Phase::Active) && !limited {
                newer_height += natural.height + motion.gap;
            }
            let (draw_x, draw_y, draw_height, draw_scale, opacity, animating) =
                self.state.update(cx, |state, _| {
                    let visual = state.visuals.entry(id).or_insert_with(|| Visual {
                        x: Tween::new(x.into(), x.into(), motion.transition.clone(), now),
                        y: Tween::new(
                            (y + height * 1.5).into(),
                            y.into(),
                            motion.transition.clone(),
                            now,
                        ),
                        height: Tween::new(
                            height.into(),
                            height.into(),
                            motion.height_transition.clone(),
                            now,
                        ),
                        scale: Tween::new(scale, scale, motion.transition.clone(), now),
                        opacity: Tween::new(
                            if limited { 0. } else { 1. },
                            if limited { 0. } else { 1. },
                            motion.transition.clone(),
                            now,
                        ),
                        content: Tween::new(
                            if expanded || rank == 0 { 1. } else { 0. },
                            if expanded || rank == 0 { 1. } else { 0. },
                            motion.content_transition.clone(),
                            now,
                        ),
                        exit: None,
                    });
                    let transition_start = match phase {
                        Phase::Active => now,
                        Phase::Closing { started, .. } => started,
                    };
                    let target = match phase {
                        Phase::Active => point(x, y),
                        Phase::Closing { reason, .. } => *visual.exit.get_or_insert_with(|| {
                            let current = point(
                                px(visual.x.value(now, reduced)),
                                px(visual.y.value(now, reduced)),
                            );
                            match reason {
                                ToastDismissReason::Swipe(ToastSwipeDirection::Left) => {
                                    current - point(width * 1.5, px(0.))
                                }
                                ToastDismissReason::Swipe(ToastSwipeDirection::Right) => {
                                    current + point(width * 1.5, px(0.))
                                }
                                ToastDismissReason::Swipe(ToastSwipeDirection::Up) => {
                                    current - point(px(0.), height * 1.5)
                                }
                                _ => current + point(px(0.), height * 1.5),
                            }
                        }),
                    };
                    if let Some(drag) = state.drag.as_ref().filter(|drag| drag.id == id) {
                        visual.x.snap((drag.base.x + drag.delta.x).into(), now);
                        visual.y.snap((drag.base.y + drag.delta.y).into(), now);
                    } else {
                        visual.x.target(
                            target.x.into(),
                            motion.transition.clone(),
                            transition_start,
                            reduced,
                        );
                        visual.y.target(
                            target.y.into(),
                            motion.transition.clone(),
                            transition_start,
                            reduced,
                        );
                    }
                    visual.height.target(
                        height.into(),
                        motion.height_transition.clone(),
                        now,
                        reduced,
                    );
                    visual
                        .scale
                        .target(scale, motion.transition.clone(), now, reduced);
                    visual.opacity.target(
                        if limited { 0. } else { 1. },
                        motion.transition.clone(),
                        now,
                        reduced,
                    );
                    (
                        px(visual.x.value(now, reduced)),
                        px(visual.y.value(now, reduced)),
                        px(visual.height.value(now, reduced)),
                        visual.scale.value(now, reduced),
                        visual.opacity.value(now, reduced),
                        [
                            &visual.x,
                            &visual.y,
                            &visual.height,
                            &visual.scale,
                            &visual.opacity,
                            &visual.content,
                        ]
                        .iter()
                        .any(|tween| !tween.finished(now)),
                    )
                });
            window.set_layout_constraints(
                layout,
                gpui::LayoutConstraints {
                    minimum: size(Some(width), Some(draw_height)),
                    maximum: size(Some(width), Some(draw_height)),
                    containing_block: viewport.size,
                },
                cx,
            );
            let origin = point(draw_x, draw_y);
            let pivot = point(draw_x + width / 2., draw_y + draw_height);
            let bounds = Bounds::new(origin, size(width, draw_height));
            let factor = f32::from(window.element_to_window(bounds).size.width / width);
            if animating && !reduced {
                window.request_animation_frame();
            }
            frames.push(ItemFrame {
                element,
                pivot,
                scale: draw_scale,
                opacity,
                active,
                hitbox: None,
                bounds,
                id,
                buttons,
                base: origin,
                factor,
            });
        }
        frames.reverse();
        let area = frames
            .iter()
            .filter(|frame| frame.active)
            .map(|frame| {
                Bounds::new(
                    frame.pivot + (frame.bounds.origin - frame.pivot).map(|v| v * frame.scale),
                    frame.bounds.size.map(|v| v * frame.scale),
                )
            })
            .reduce(|left, right| left.union(&right));
        let hover = area.map(|area| window.insert_hitbox(area, gpui::HitboxBehavior::BlockMouse));
        for frame in frames.iter_mut() {
            frame.hitbox = Some(
                window.with_element_scale(frame.pivot, frame.scale, |window| {
                    window.insert_hitbox(frame.bounds, gpui::HitboxBehavior::Normal)
                }),
            );
            window.with_element_scale(frame.pivot, frame.scale, |window| {
                window.with_element_opacity(Some(frame.opacity), |window| {
                    if frame.active {
                        frame.element.prepaint_at(frame.base, window, cx);
                    } else {
                        window.with_inert_content(|window| {
                            frame.element.prepaint_at(frame.base, window, cx);
                        });
                    }
                })
            });
        }
        StackFrame {
            items: frames,
            hover,
        }
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        frame_state: &mut StackFrame,
        window: &mut Window,
        cx: &mut App,
    ) {
        let frames = &mut frame_state.items;
        for frame in frames.iter_mut() {
            window.with_element_scale(frame.pivot, frame.scale, |window| {
                window.with_group_opacity(Some(frame.opacity), |window| {
                    if frame.active {
                        frame.element.paint(window, cx);
                    } else {
                        window.with_inert_content(|window| frame.element.paint(window, cx));
                    }
                })
            });
        }
        if frames.is_empty() {
            return;
        }
        let focus = self.state.clone();
        window.on_window_action(
            "KinuToastAvailable",
            move |_: &FocusViewport, window, cx| {
                focus.update(cx, |state, cx| {
                    if !state.focus.contains_focused(window, cx) {
                        state.previous = window.focused(cx).as_ref().map(FocusHandle::downgrade);
                    }
                    state.focus.focus(window, cx);
                    state.focused = true;
                    window.refresh();
                    cx.notify();
                });
            },
        );
        let moved = self.state.clone();
        let hover = frame_state.hover.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if !phase.capture() {
                return;
            }
            moved.update(cx, |state, cx| {
                let hovered = hover
                    .iter()
                    .any(|hitbox| hitbox.is_hovered_at(event.position, window));
                if hovered != state.hovered {
                    state.hovered = hovered;
                    window.refresh();
                    cx.notify();
                }
                if let Some(drag) = &mut state.drag {
                    if event.pressed_button == Some(MouseButton::Left) {
                        drag.move_to(event.position);
                    } else {
                        state.release(window);
                    }
                    window.refresh();
                    cx.notify();
                }
            });
        });
        if let Some(front) = frames.iter().rev().find(|frame| frame.active) {
            let down = self.state.clone();
            let hitbox = front.hitbox.clone().expect("Toast was prepainted");
            let id = front.id;
            let buttons = front.buttons.clone();
            let base = front.base;
            let factor = front.factor;
            window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, window, cx| {
                if !phase.bubble()
                    || event.button != MouseButton::Left
                    || !hitbox.is_hovered(window)
                    || buttons
                        .borrow()
                        .iter()
                        .any(|bounds| bounds.contains(&event.position))
                {
                    return;
                }
                down.update(cx, |state, cx| {
                    state.release(window);
                    state.drag = Some(Drag {
                        id,
                        origin: event.position,
                        delta: point(px(0.), px(0.)),
                        base,
                        axis: None,
                        peak: px(0.),
                        cancelled: false,
                        capture: hitbox.id,
                        factor,
                    });
                    state.hovered = true;
                    window.capture_pointer(hitbox.id);
                    cx.notify();
                });
                window.prevent_default();
                cx.stop_propagation();
            });
        }
        let released = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, window, cx| {
            if !phase.capture() || event.button != MouseButton::Left {
                return;
            }
            let request = released.update(cx, |state, cx| {
                let result = state.drag.as_mut().map(|drag| {
                    drag.move_to(event.position);
                    (drag.id, drag.direction())
                });
                state.release(window);
                cx.notify();
                result
            });
            if let Some((id, Some(direction))) = request {
                let manager = released.read(cx).manager.clone();
                manager
                    .update(cx, |manager, cx| {
                        manager.dismiss(id, ToastDismissReason::Swipe(direction), window, cx)
                    })
                    .expect("Dragged toast is mounted");
                window.prevent_default();
                cx.stop_propagation();
            }
        });
    }
}
impl StackElement {
    fn toast(
        &self,
        id: ToastId,
        message: ToastMessage,
        phase: Phase,
        paused: bool,
        content_opacity: f32,
        actions: ToastActions,
        buttons: Rc<RefCell<Vec<Bounds<Pixels>>>>,
        cx: &App,
    ) -> Toast {
        let p = &self.appearance;
        let owner = self.state.read(cx).manager.downgrade();
        let close = actions.clone();
        let close_bounds = buttons.clone();
        let close_hit_slop = p.close_hit_slop;
        let mut close_button = Button::new(("toast-close", id.0))
            .accessibility_label("Close toast")
            .flex()
            .items_center()
            .justify_center()
            .child((p.glyph)(ToastGlyph::Close))
            .on_click(move |_, window, cx| {
                close.close(window, cx).expect("Mounted toast close action")
            });
        close_button.style().refine(&p.close);
        close_button = close_button
            .hover(|_| p.close_hover.clone())
            .focus_visible(|_| p.close_focus.clone())
            .active(|_| p.close_active.clone())
            .transition(p.control_transition.clone());
        close_button.control.element = close_button.control.element.hit_slop(gpui::Edges {
            top: p.close_hit_slop,
            right: p.close_hit_slop,
            bottom: p.close_hit_slop,
            left: p.close_hit_slop,
        });
        close_button.control.element =
            close_button
                .control
                .element
                .on_prepainted(move |bounds, window, _| {
                    close_bounds
                        .borrow_mut()
                        .push(window.element_to_window(bounds).dilate(close_hit_slop))
                });
        let mut title = div().child(message.title.clone());
        title.style().refine(&p.title);
        let mut text = div().flex().flex_col().min_w(px(0.)).flex_1().gap(px(4.));
        if !message.title.is_empty() {
            text = text.child(title);
        }
        if let Some(description) = message.description.clone() {
            let mut description = div().child(description);
            description.style().refine(&p.description);
            text = text.child(description);
        }
        let mut body = div();
        body.style().refine(&p.content);
        body = body.opacity(content_opacity);
        if message.kind != ToastKind::Default {
            body = body.child(crate::DecorativeElement::new((p.glyph)(ToastGlyph::Kind(
                message.kind,
            ))));
        }
        body = body.child(text);
        if let Some(action) = message.action {
            let callback = action.activate;
            let close = actions.clone();
            let bounds = buttons.clone();
            let mut button = Button::new(("toast-action", id.0))
                .accessibility_label(action.label.clone())
                .child(action.label)
                .on_click(move |_, window, cx| {
                    callback(window, cx);
                    if action.behavior == ToastActionBehavior::Dismiss {
                        close.close(window, cx).expect("Mounted toast action");
                    }
                });
            button.style().refine(&p.action);
            button = button
                .hover(|_| p.action_hover.clone())
                .focus_visible(|_| p.action_focus.clone())
                .active(|_| p.action_active.clone())
                .transition(p.control_transition.clone());
            button.control.element =
                button
                    .control
                    .element
                    .on_prepainted(move |area, window, _| {
                        bounds.borrow_mut().push(window.element_to_window(area))
                    });
            body = body.child(button);
        }
        body = body.child(close_button);
        let mut surface = div().child(body);
        surface.style().refine(&p.surface);
        let mut toast = Toast::new(("stack-toast", id.0), matches!(phase, Phase::Active))
            .timeout(message.timeout)
            .actions(actions)
            .content(surface)
            .stack_state(StackItemState {
                paused,
                closing: matches!(phase, Phase::Closing { .. }),
                focus_style: p.focus.clone(),
                priority: message.priority,
                viewport_focused: self.state.read(cx).focused,
            })
            .on_open_change(move |open, reason, window, cx| {
                if !open {
                    if let Some(owner) = owner.upgrade() {
                        owner
                            .update(cx, |manager, cx| {
                                manager.dismiss(
                                    id,
                                    match reason {
                                        ToastOpenChangeReason::Timeout => {
                                            ToastDismissReason::Timeout
                                        }
                                        ToastOpenChangeReason::Programmatic => {
                                            ToastDismissReason::Programmatic
                                        }
                                    },
                                    window,
                                    cx,
                                )
                            })
                            .expect("Managed toast exists while mounted");
                    }
                }
            });
        if !message.title.is_empty() {
            toast = toast.title(message.title);
        }
        if let Some(description) = message.description {
            toast = toast.description(description);
        }
        toast
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ToastMotion, ToastTimeout};
    use super::*;
    use crate::test_support::draw;
    use gpui::{Animation, AppContext, Render, TestAppContext};
    use std::time::Duration;

    struct Harness {
        manager: Entity<ToastManager>,
        focus: FocusHandle,
    }
    fn motion() -> ToastMotion {
        ToastMotion {
            transition: Animation::new(Duration::from_millis(500)),
            height_transition: Animation::new(Duration::from_millis(150)),
            content_transition: Animation::new(Duration::from_millis(250)),
            gap: px(12.),
            peek: px(12.),
            scale_step: 0.1,
            visible_limit: 3,
        }
    }
    fn appearance() -> ToastAppearance {
        let mut surface = StyleRefinement::default();
        surface.refine(&div().h_full().style().clone());
        let mut content = StyleRefinement::default();
        content.refine(&div().flex().p(px(16.)).gap(px(12.)).style().clone());
        let mut close = StyleRefinement::default();
        close.refine(&div().size(px(24.)).style().clone());
        ToastAppearance {
            surface,
            content,
            close,
            close_hit_slop: px(8.),
            focus: StyleRefinement::default(),
            title: StyleRefinement::default(),
            description: StyleRefinement::default(),
            close_hover: StyleRefinement::default(),
            close_focus: StyleRefinement::default(),
            close_active: StyleRefinement::default(),
            action: div().w(px(80.)).h(px(24.)).style().clone(),
            action_hover: StyleRefinement::default(),
            action_focus: StyleRefinement::default(),
            action_active: StyleRefinement::default(),
            control_transition: gpui::StyleTransition::new(Animation::new(Duration::from_millis(
                150,
            ))),
            glyph: Rc::new(|glyph| {
                let element = div().size(px(16.));
                if glyph == ToastGlyph::Close {
                    element
                        .debug_selector(|| "stack-close".into())
                        .into_any_element()
                } else {
                    element.into_any_element()
                }
            }),
            viewport_width: px(384.),
            viewport_inset: px(16.),
        }
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(
                    Button::new("origin")
                        .track_focus(&self.focus)
                        .child("Origin"),
                )
                .child(ToastStack::new(
                    "test-stack",
                    self.manager.clone(),
                    appearance(),
                ))
        }
    }
    #[gpui::test]
    fn mounted_stack_retains_closing_message_until_motion_finishes(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Harness {
            manager: cx.new(|_| ToastManager::new(motion())),
            focus: cx.focus_handle(),
        });
        cx.update(|window, _| window.activate_window());
        let manager = view.read_with(cx, |view, _| view.manager.clone());
        let id = manager.update(cx, |manager, cx| {
            manager.add(
                ToastMessage::new(
                    "Saved",
                    Some("Your changes were saved.".into()),
                    ToastKind::Default,
                    ToastTimeout::Persistent,
                ),
                cx,
            )
        });
        draw(cx);
        cx.update(|window, cx| {
            manager.update(cx, |manager, cx| {
                manager
                    .dismiss(id, ToastDismissReason::Programmatic, window, cx)
                    .unwrap()
            })
        });
        draw(cx);
        assert_eq!(manager.read_with(cx, |manager, _| manager.len()), 1);
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(501));
        cx.run_until_parked();
        draw(cx);
        assert!(manager.read_with(cx, |manager, _| manager.is_empty()));
    }
    #[test]
    fn reduced_motion_finishes_without_waiting_and_retarget_preserves_position() {
        let now = Instant::now();
        let animation = Animation::new(Duration::from_secs(1)).with_easing(|p| p);
        let mut tween = Tween::new(0., 100., animation.clone(), now);
        let half = now + Duration::from_millis(500);
        assert_eq!(tween.value(half, false), 50.);
        tween.target(200., animation, half, false);
        assert_eq!(tween.value(half, false), 50.);
        assert_eq!(tween.value(half, true), 200.);
    }
    fn setup(cx: &mut TestAppContext) -> (Entity<Harness>, &mut gpui::VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Harness {
            manager: cx.new(|_| ToastManager::new(motion())),
            focus: cx.focus_handle(),
        });
        cx.update(|window, _| window.activate_window());
        draw(cx);
        (view, cx)
    }
    fn advance(cx: &mut gpui::VisualTestContext, duration: Duration) {
        cx.run_until_parked();
        cx.executor().advance_clock(duration);
        cx.run_until_parked();
        draw(cx);
    }
    fn add(
        view: &Entity<Harness>,
        cx: &mut gpui::VisualTestContext,
        timeout: ToastTimeout,
    ) -> (Entity<ToastManager>, ToastId) {
        let manager = view.read_with(cx, |view, _| view.manager.clone());
        let id = manager.update(cx, |manager, cx| {
            manager.add(
                ToastMessage::new("Saved", None, ToastKind::Default, timeout),
                cx,
            )
        });
        draw(cx);
        advance(cx, Duration::from_millis(501));
        (manager, id)
    }
    #[gpui::test]
    fn f6_enters_viewport_tab_enters_toast_and_escape_closes(cx: &mut TestAppContext) {
        let (view, cx) = setup(cx);
        let focus = view.read_with(cx, |view, _| view.focus.clone());
        cx.update(|window, cx| focus.focus(window, cx));
        let (manager, id) = add(&view, cx, ToastTimeout::Persistent);
        cx.update(|window, _| assert!(focus.is_focused(window)));
        cx.simulate_key_press("f6");
        draw(cx);
        cx.simulate_key_press("tab");
        draw(cx);
        cx.simulate_key_press("escape");
        draw(cx);
        assert!(manager.read_with(cx, |manager, _| {
            matches!(
                manager
                    .entries
                    .iter()
                    .find(|entry| entry.id == id)
                    .unwrap()
                    .phase,
                Phase::Closing { .. }
            )
        }));
        cx.simulate_key_press("shift-tab");
        draw(cx);
        cx.update(|window, _| assert!(focus.is_focused(window)));
    }
    #[gpui::test]
    fn hover_pauses_all_stack_timeouts_and_leaving_resumes(cx: &mut TestAppContext) {
        let (view, cx) = setup(cx);
        let (manager, _) = add(&view, cx, ToastTimeout::After(Duration::from_secs(2)));
        manager.update(cx, |manager, cx| {
            manager.add(
                ToastMessage::new(
                    "Second",
                    None,
                    ToastKind::Default,
                    ToastTimeout::After(Duration::from_secs(2)),
                ),
                cx,
            );
        });
        draw(cx);
        advance(cx, Duration::from_millis(501));
        let position = cx.debug_bounds("stack-close").unwrap().center();
        cx.simulate_mouse_move(position, None, gpui::Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_secs(3));
        assert!(manager.read_with(cx, |manager, _| {
            manager
                .entries
                .iter()
                .all(|entry| matches!(entry.phase, Phase::Active))
        }));
        cx.simulate_mouse_move(point(px(1.), px(1.)), None, gpui::Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_secs(3));
        assert!(manager.read_with(cx, |manager, _| {
            manager
                .entries
                .iter()
                .all(|entry| matches!(entry.phase, Phase::Closing { .. }))
        }));
    }
    #[gpui::test]
    fn down_and_right_swipes_dismiss_without_capturing_close_click(cx: &mut TestAppContext) {
        let (view, cx) = setup(cx);
        for delta in [point(px(0.), px(60.)), point(px(60.), px(0.))] {
            let (manager, id) = add(&view, cx, ToastTimeout::Persistent);
            let close = cx.debug_bounds("stack-close").unwrap().center();
            let start = close - point(px(100.), px(0.));
            cx.simulate_mouse_move(start, None, gpui::Modifiers::default());
            draw(cx);
            cx.simulate_mouse_down(start, MouseButton::Left, gpui::Modifiers::default());
            cx.simulate_mouse_move(
                start + delta,
                Some(MouseButton::Left),
                gpui::Modifiers::default(),
            );
            draw(cx);
            cx.simulate_mouse_up(start + delta, MouseButton::Left, gpui::Modifiers::default());
            draw(cx);
            assert!(manager.read_with(cx, |manager, _| {
                matches!(
                    manager
                        .entries
                        .iter()
                        .find(|entry| entry.id == id)
                        .unwrap()
                        .phase,
                    Phase::Closing {
                        reason: ToastDismissReason::Swipe(_),
                        ..
                    }
                )
            }));
            cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
            advance(cx, Duration::from_millis(501));
        }
        let (manager, id) = add(&view, cx, ToastTimeout::Persistent);
        let close = cx.debug_bounds("stack-close").unwrap().center();
        cx.simulate_mouse_move(close, None, gpui::Modifiers::default());
        cx.simulate_mouse_down(close, MouseButton::Left, gpui::Modifiers::default());
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
        cx.simulate_mouse_up(close, MouseButton::Left, gpui::Modifiers::default());
        draw(cx);
        assert!(manager.read_with(cx, |manager, _| {
            matches!(
                manager
                    .entries
                    .iter()
                    .find(|entry| entry.id == id)
                    .unwrap()
                    .phase,
                Phase::Closing {
                    reason: ToastDismissReason::Programmatic,
                    ..
                }
            )
        }));
    }
    #[derive(gpui::private::serde::Deserialize)]
    #[serde(crate = "gpui::private::serde")]
    struct ActionTree {
        nodes: std::collections::BTreeMap<String, ActionNode>,
    }
    #[derive(gpui::private::serde::Deserialize)]
    #[serde(crate = "gpui::private::serde")]
    struct ActionNode {
        aria: ActionSemantics,
    }
    #[derive(gpui::private::serde::Deserialize)]
    #[serde(crate = "gpui::private::serde")]
    struct ActionSemantics {
        role: String,
        label: Option<String>,
    }
    #[gpui::test]
    fn action_click_fires_once_and_does_not_capture_swipe(cx: &mut TestAppContext) {
        let (view, cx) = setup(cx);
        cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
        let calls = Rc::new(std::cell::Cell::new(0));
        let called = calls.clone();
        let manager = view.read_with(cx, |view, _| view.manager.clone());
        let id = manager.update(cx, |manager, cx| {
            manager.add(
                ToastMessage::new("Saved", None, ToastKind::Default, ToastTimeout::Persistent)
                    .action(super::super::ToastAction::new(
                        "Undo",
                        ToastActionBehavior::Dismiss,
                        move |_, _| called.set(called.get() + 1),
                    )),
                cx,
            )
        });
        draw(cx);
        advance(cx, Duration::from_millis(501));
        let json = cx.update(|window, _| window.debug_a11y_tree_json().expect("AX tree"));
        let tree: ActionTree = gpui::private::serde_json::from_str(&json).expect("valid AX tree");
        assert!(
            tree.nodes.values().any(
                |node| node.aria.role == "Button" && node.aria.label.as_deref() == Some("Undo")
            ),
            "Toast action must expose its visible label as its accessible name"
        );
        let close = cx.debug_bounds("stack-close").unwrap().center();
        let action = close - point(px(64.), px(0.));
        cx.simulate_mouse_move(action, None, gpui::Modifiers::default());
        draw(cx);
        cx.simulate_mouse_down(action, MouseButton::Left, gpui::Modifiers::default());
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
        cx.simulate_mouse_up(action, MouseButton::Left, gpui::Modifiers::default());
        draw(cx);
        assert_eq!(calls.get(), 1);
        assert!(manager.read_with(cx, |manager, _| {
            matches!(
                manager
                    .entries
                    .iter()
                    .find(|entry| entry.id == id)
                    .unwrap()
                    .phase,
                Phase::Closing { .. }
            )
        }));
    }
}
