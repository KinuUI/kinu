use crate::{FieldControlBinding, SelectionHandler};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Entity, FocusHandle, HitboxBehavior, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Subscription,
    TouchDragEvent, TouchPhase, Window, canvas, prelude::*, px,
};
use std::{ops::RangeInclusive, rc::Rc};

/// Horizontal switch-drag geometry in untransformed layout pixels.
/// The current position may be outside the pressed range while a shape spring is moving.
#[derive(Clone)]
pub struct SwitchDrag {
    position: Pixels,
    range: RangeInclusive<Pixels>,
    dead_zone: Pixels,
}
impl SwitchDrag {
    /// Uses the pressed thumb range and a layout-pixel threshold that keeps small tap wobble clickable.
    pub fn new(position: Pixels, range: RangeInclusive<Pixels>, dead_zone: Pixels) -> Self {
        assert!(
            f32::from(position).is_finite()
                && f32::from(*range.start()).is_finite()
                && f32::from(*range.end()).is_finite()
                && range.start() < range.end()
                && f32::from(dead_zone).is_finite()
                && dead_zone >= px(0.),
            "SwitchDrag requires a finite position, increasing range, and nonnegative dead zone: position={position:?}, range={range:?}, dead_zone={dead_zone:?}"
        );
        Self {
            position,
            range,
            dead_zone,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// The pointer source that owns a gesture.
pub enum SwitchPointerKind {
    /// A primary mouse-button gesture.
    Mouse,
    /// A claimed direct-touch gesture.
    Touch,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// The lifecycle phase of a switch pointer gesture.
pub enum SwitchDragPhase {
    /// An accepted pointer press, before crossing the dead zone.
    Pressed,
    /// A drag position after crossing the dead zone.
    Moved,
    /// A normal pointer release; value proposals are delivered separately.
    Released,
    /// Cancellation without a checked-value proposal.
    Cancelled,
}
/// Pointer presentation facts. Checked-value changes are reported separately by Switch::on_change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchDragEvent {
    /// The current lifecycle event.
    pub phase: SwitchDragPhase,
    /// The layout-pixel position, clamped during dragging.
    pub position: Pixels,
    /// The input source; keyboard activation never emits drag events.
    pub pointer: SwitchPointerKind,
}
pub(super) type Observer = Rc<dyn Fn(&SwitchDragEvent, &mut Window, &mut App)>;
struct Gesture {
    start: Point<Pixels>,
    origin: Pixels,
    current: Pixels,
    dragged: bool,
    pointer: SwitchPointerKind,
}
struct Runtime {
    gesture: Option<Gesture>,
    capture: Option<gpui::HitboxId>,
    generation: u64,
    suppress_mouse_click: bool,
    observer: Option<Observer>,
    focus: Option<FocusHandle>,
    focus_out: Option<Subscription>,
    activation: Option<Subscription>,
    release: Option<Subscription>,
}
impl Runtime {
    fn new() -> Self {
        Self {
            gesture: None,
            capture: None,
            generation: 0,
            suppress_mouse_click: false,
            observer: None,
            focus: None,
            focus_out: None,
            activation: None,
            release: None,
        }
    }
    fn cancel(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(gesture) = self.gesture.take() {
            self.generation = self
                .generation
                .checked_add(1)
                .expect("Switch gesture generation overflow");
            self.suppress_mouse_click = true;
            if self
                .capture
                .take()
                .is_some_and(|id| window.captured_hitbox() == Some(id))
            {
                window.release_pointer();
            }
            if let Some(observer) = self.observer.clone() {
                observer(
                    &SwitchDragEvent {
                        phase: SwitchDragPhase::Cancelled,
                        position: gesture.current,
                        pointer: gesture.pointer,
                    },
                    window,
                    cx,
                );
            }
        }
    }
}

#[derive(Clone)]
pub(super) struct Controller {
    runtime: Entity<Runtime>,
    config: SwitchDrag,
    checked: bool,
    disabled: bool,
    read_only: bool,
    focus: FocusHandle,
    change: Option<SelectionHandler<bool>>,
    field: Option<FieldControlBinding>,
}
impl Controller {
    pub(super) fn prepare(
        id: gpui::ElementId,
        config: SwitchDrag,
        checked: bool,
        disabled: bool,
        read_only: bool,
        focus: FocusHandle,
        change: Option<SelectionHandler<bool>>,
        field: Option<FieldControlBinding>,
        observer: Option<Observer>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let runtime = window.use_keyed_state((id, "switch-drag"), cx, |window, cx| {
            let mut runtime = Runtime::new();
            runtime.activation = Some(cx.observe_window_activation(
                window,
                |runtime: &mut Runtime, window, cx| {
                    if !window.is_window_active() {
                        runtime.cancel(window, cx);
                    }
                },
            ));
            runtime.release =
                Some(cx.on_release_in(window, |runtime, window, cx| runtime.cancel(window, cx)));
            runtime
        });
        runtime.update(cx, |runtime, cx| {
            runtime.observer = observer;
            if disabled || read_only {
                runtime.cancel(window, cx);
            }
            if runtime.focus.as_ref() != Some(&focus) {
                runtime.cancel(window, cx);
                runtime.focus = Some(focus.clone());
                runtime.focus_out =
                    Some(cx.on_focus_out(&focus, window, |runtime, _, window, cx| {
                        runtime.cancel(window, cx)
                    }));
            }
        });
        Self {
            runtime,
            config,
            checked,
            disabled,
            read_only,
            focus,
            change,
            field,
        }
    }
    pub(super) fn wrap_activation(&self, activation: crate::Activation) -> crate::Activation {
        let runtime = self.runtime.clone();
        Rc::new(move |event, window, cx| {
            if matches!(event, ClickEvent::Mouse(_))
                && runtime.update(cx, |runtime, _| {
                    std::mem::take(&mut runtime.suppress_mouse_click)
                })
            {
                return;
            }
            activation(event, window, cx);
        })
    }
    fn active(&self, pointer: SwitchPointerKind, cx: &App) -> bool {
        self.runtime
            .read(cx)
            .gesture
            .as_ref()
            .is_some_and(|gesture| gesture.pointer == pointer)
    }
    fn emit(&self, event: SwitchDragEvent, window: &mut Window, cx: &mut App) {
        let observer = self.runtime.read(cx).observer.clone();
        if let Some(observer) = observer {
            observer(&event, window, cx);
        }
    }
    fn begin(
        &self,
        pointer: SwitchPointerKind,
        point: Point<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.disabled || self.read_only {
            return;
        }
        self.runtime.update(cx, |runtime, _| {
            runtime.generation = runtime
                .generation
                .checked_add(1)
                .expect("Switch gesture generation overflow");
            runtime.suppress_mouse_click = false;
            runtime.gesture = Some(Gesture {
                start: point,
                origin: self.config.position,
                current: self.config.position,
                dragged: false,
                pointer,
            });
        });
        self.emit(
            SwitchDragEvent {
                phase: SwitchDragPhase::Pressed,
                position: self.config.position,
                pointer,
            },
            window,
            cx,
        );
    }
    fn move_pointer(&self, point: Point<Pixels>, scale: f32, window: &mut Window, cx: &mut App) {
        let event = self.runtime.update(cx, |runtime, _| {
            let gesture = runtime.gesture.as_mut()?;
            let delta = (point.x - gesture.start.x) / scale;
            if !gesture.dragged && delta.abs() < self.config.dead_zone {
                return None;
            }
            gesture.dragged = true;
            gesture.current = (gesture.origin + delta)
                .clamp(*self.config.range.start(), *self.config.range.end());
            Some(SwitchDragEvent {
                phase: SwitchDragPhase::Moved,
                position: gesture.current,
                pointer: gesture.pointer,
            })
        });
        if let Some(event) = event {
            self.emit(event, window, cx);
        }
    }
    fn end(&self, window: &mut Window, cx: &mut App) {
        let gesture = self.runtime.update(cx, |runtime, _| {
            let gesture = runtime.gesture.take()?;
            runtime.suppress_mouse_click =
                gesture.dragged || gesture.pointer == SwitchPointerKind::Touch;
            Some((gesture, runtime.capture.take()))
        });
        let Some((gesture, capture)) = gesture else {
            return;
        };
        if capture.is_some_and(|id| window.captured_hitbox() == Some(id)) {
            window.release_pointer();
        }
        self.emit(
            SwitchDragEvent {
                phase: SwitchDragPhase::Released,
                position: gesture.current,
                pointer: gesture.pointer,
            },
            window,
            cx,
        );
        if !self.disabled && !self.read_only {
            let proposed = if gesture.dragged {
                Some(gesture.current > (*self.config.range.start() + *self.config.range.end()) / 2.)
            } else if gesture.pointer == SwitchPointerKind::Touch {
                Some(!self.checked)
            } else {
                None
            };
            if let Some(on) = proposed.filter(|on| *on != self.checked) {
                if let Some(change) = &self.change {
                    if let Some(field) = &self.field {
                        field.interacted(window, cx);
                    }
                    change(&on, window, cx);
                }
            }
        }
    }

    fn clear_suppression_after_release(&self, window: &mut Window, cx: &App) {
        if !self.runtime.read(cx).suppress_mouse_click {
            return;
        }
        let generation = self.runtime.read(cx).generation;
        let runtime = self.runtime.downgrade();
        window.on_next_frame(move |_, cx| {
            if let Some(runtime) = runtime.upgrade() {
                runtime.update(cx, |runtime, _| {
                    if runtime.generation == generation && runtime.gesture.is_none() {
                        runtime.suppress_mouse_click = false;
                    }
                });
            }
        });
    }
    fn capture(&self, id: gpui::HitboxId, window: &mut Window, cx: &mut App) {
        self.runtime
            .update(cx, |runtime, _| runtime.capture = Some(id));
        window.capture_pointer(id);
    }
    pub(super) fn overlay(&self) -> AnyElement {
        let measuring = self.clone();
        let painting = self.clone();
        canvas(
            move |bounds: Bounds<Pixels>, window, cx| {
                let visual = window.element_to_window(bounds);
                let scale = (bounds.size.width > px(0.) && visual.size.width > px(0.))
                    .then(|| visual.size.width / bounds.size.width);
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                if measuring.runtime.read(cx).gesture.is_some() {
                    measuring.capture(hitbox.id, window, cx);
                }
                (hitbox, scale)
            },
            move |_, (hitbox, scale), window, _cx| {
                let Some(scale) = scale else {
                    return;
                };
                let down = painting.clone();
                let down_hitbox = hitbox.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase.capture()
                        && !down.disabled
                        && !down.read_only
                        && event.button == MouseButton::Left
                        && down_hitbox.is_hovered(window)
                    {
                        down.begin(SwitchPointerKind::Mouse, event.position, window, cx);
                        down.capture(down_hitbox.id, window, cx);
                    }
                });
                let moving = painting.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase.capture() && moving.active(SwitchPointerKind::Mouse, cx) {
                        if event.pressed_button == Some(MouseButton::Left) {
                            moving.move_pointer(event.position, scale, window, cx);
                            if moving
                                .runtime
                                .read(cx)
                                .gesture
                                .as_ref()
                                .is_some_and(|gesture| gesture.dragged)
                            {
                                window.prevent_default();
                                cx.stop_propagation();
                            }
                        } else {
                            moving
                                .runtime
                                .update(cx, |runtime, cx| runtime.cancel(window, cx));
                        }
                    }
                });
                let up = painting.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase.capture() && event.button == MouseButton::Left {
                        if up.active(SwitchPointerKind::Mouse, cx) {
                            up.end(window, cx);
                        }
                        up.clear_suppression_after_release(window, cx);
                    }
                });
                window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                    if !phase.capture() {
                        return;
                    }
                    match event.phase {
                        TouchPhase::Started
                            if !painting.disabled
                                && !painting.read_only
                                && hitbox.is_hovered_at(event.start_position, window) =>
                        {
                            painting.focus.focus(window, cx);
                            painting.begin(
                                SwitchPointerKind::Touch,
                                event.start_position,
                                window,
                                cx,
                            );
                            painting.capture(hitbox.id, window, cx);
                            window.prevent_default();
                            cx.stop_propagation();
                        }
                        TouchPhase::Moved if painting.active(SwitchPointerKind::Touch, cx) => {
                            painting.move_pointer(event.position, scale, window, cx);
                            cx.stop_propagation();
                        }
                        TouchPhase::Ended if painting.active(SwitchPointerKind::Touch, cx) => {
                            painting.end(window, cx);
                            painting.clear_suppression_after_release(window, cx);
                            cx.stop_propagation();
                        }
                        TouchPhase::Cancelled if painting.active(SwitchPointerKind::Touch, cx) => {
                            painting
                                .runtime
                                .update(cx, |runtime, cx| runtime.cancel(window, cx));
                        }
                        _ => {}
                    }
                });
            },
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }
}

#[cfg(test)]
#[path = "switch_drag/tests.rs"]
mod tests;
