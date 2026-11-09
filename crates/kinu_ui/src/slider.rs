use gpui::{
    AnyElement, App, AvailableSpace, Axis, Bounds, Div, ElementId, Entity, FocusHandle,
    HitboxBehavior, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, canvas, div, point, px, relative,
    size,
};
use std::rc::Rc;

/// Controlled values, in ascending order. A range has at least two thumbs.
#[derive(Clone, Debug, PartialEq)]
pub enum SliderValue {
    Single(f64),
    Range(Vec<f64>),
}
impl SliderValue {
    pub fn values(&self) -> &[f64] {
        match self {
            Self::Single(value) => std::slice::from_ref(value),
            Self::Range(values) => values,
        }
    }
    fn replaced(&self, values: Vec<f64>) -> Self {
        match self {
            Self::Single(_) => Self::Single(values[0]),
            Self::Range(_) => Self::Range(values),
        }
    }
}

/// Numeric constraints, with the step grid anchored at min.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderScale {
    min: f64,
    max: f64,
    step: f64,
    large_step: f64,
    min_steps_between_values: u32,
}
impl SliderScale {
    pub fn new(min: f64, max: f64, step: f64, large_step: f64) -> Self {
        assert!(
            min.is_finite() && max.is_finite() && min < max && (max - min).is_finite(),
            "SliderScale: expected finite min < max, got min={min}, max={max}"
        );
        assert!(
            step.is_finite() && step > 0. && large_step.is_finite() && large_step > 0.,
            "SliderScale: positive finite increments required, got step={step}, large_step={large_step}"
        );
        Self {
            min,
            max,
            step,
            large_step,
            min_steps_between_values: 0,
        }
    }
    pub fn min_steps_between_values(self, steps: u32) -> Self {
        Self {
            min_steps_between_values: steps,
            ..self
        }
    }
    pub fn fraction(self, value: f64) -> f32 {
        ((value.clamp(self.min, self.max) - self.min) / (self.max - self.min)) as f32
    }
    fn gap(self) -> f64 {
        self.step * self.min_steps_between_values as f64
    }
    fn snap(self, value: f64) -> f64 {
        rounded(
            ((value - self.min) / self.step).round() * self.step + self.min,
            decimal_precision(self.min).max(decimal_precision(self.step)),
        )
        .clamp(self.min, self.max)
    }
    fn normalized(self, value: SliderValue) -> SliderValue {
        let mut values = value.values().to_vec();
        assert!(
            !matches!(&value, SliderValue::Range(values) if values.len() < 2),
            "Slider: a range requires at least two values"
        );
        assert!(
            values.iter().all(|value| value.is_finite()),
            "Slider: nonfinite value {values:?}"
        );
        values
            .iter_mut()
            .for_each(|value| *value = value.clamp(self.min, self.max));
        values.sort_by(f64::total_cmp);
        assert!(
            values
                .windows(2)
                .all(|pair| pair[1] - pair[0] + 1e-10 >= self.gap()),
            "Slider: values {values:?} violate minimum distance {}",
            self.gap()
        );
        value.replaced(values)
    }
}

/// Pointer collision behavior. Keyboard changes always respect neighboring thumbs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderCollision {
    Push,
    Swap,
    None,
}
pub use crate::Direction as SliderDirection;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderChangeReason {
    TrackPress,
    Drag,
    Keyboard,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SliderChange {
    pub value: SliderValue,
    pub active_thumb: usize,
    pub reason: SliderChangeReason,
}
type Handler = Rc<dyn Fn(&SliderChange, &mut Window, &mut App)>;

/// Caller-styled track and selected interval; the slider supplies positioning.
pub struct SliderTrack {
    element: Div,
    indicator: Div,
}
impl SliderTrack {
    pub fn new(indicator: Div) -> Self {
        Self {
            element: div(),
            indicator,
        }
    }
}
impl Styled for SliderTrack {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
/// Caller-styled, individually focusable slider thumb.
pub struct SliderThumb {
    element: Stateful<Div>,
    value_text: Option<SharedString>,
}
impl SliderThumb {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            element: div().id(id).aria_label(label),
            value_text: None,
        }
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.element = self.element.focus_visible(style);
        self
    }
    pub fn value_text(mut self, value: impl Into<SharedString>) -> Self {
        self.value_text = Some(value.into());
        self
    }
}
impl Styled for SliderThumb {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for SliderThumb {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements);
    }
}

#[derive(Clone)]
struct Gesture {
    index: usize,
    offset: Pixels,
    initial: SliderValue,
    changed: bool,
    ended: bool,
    pending: Option<SliderChange>,
    reason: SliderChangeReason,
}
struct Runtime {
    focus: Vec<FocusHandle>,
    gesture: Option<Gesture>,
    keyboard: Option<SliderChange>,
    configuration: (SliderScale, Axis, SliderDirection, SliderCollision),
}
#[derive(Clone)]
struct Interaction {
    value: SliderValue,
    scale: SliderScale,
    axis: Axis,
    direction: SliderDirection,
    collision: SliderCollision,
    change: Option<Handler>,
    runtime: Entity<Runtime>,
    field: Option<crate::FieldControlBinding>,
}
fn decimal_precision(value: f64) -> usize {
    let text = value.abs().to_string();
    if let Some((mantissa, exponent)) = text.split_once('e') {
        let decimals = mantissa
            .split_once('.')
            .map_or(0, |(_, fraction)| fraction.len());
        let exponent = exponent.parse::<i32>().expect("finite f64 exponent");
        (decimals as i32 - exponent).max(0) as usize
    } else {
        text.split_once('.')
            .map_or(0, |(_, fraction)| fraction.len())
    }
}
fn rounded(value: f64, precision: usize) -> f64 {
    format!("{value:.precision$}")
        .parse()
        .expect("rounded finite slider value")
}
fn clean(value: f64) -> f64 {
    rounded(value, 12)
}

// Adapted from Base UI v1.9.0 slider collision utilities; see LICENSE-BASE-UI-MIT.
fn pushed(
    values: &[f64],
    baseline: &[f64],
    index: usize,
    next: f64,
    scale: SliderScale,
) -> Vec<f64> {
    let mut values = values.to_vec();
    let last = values.len() - 1;
    let gap = scale.gap();
    values[index] = next.clamp(
        scale.min + index as f64 * gap,
        scale.max - (last - index) as f64 * gap,
    );
    for i in index + 1..=last {
        let low = values[i - 1] + gap;
        let high = scale.max - (last - i) as f64 * gap;
        let candidate = values[i].max(low);
        values[i] = clean(
            if baseline[i] < candidate {
                baseline[i].max(low)
            } else {
                candidate
            }
            .clamp(low, high),
        );
    }
    for i in (0..index).rev() {
        let high = values[i + 1] - gap;
        let low = scale.min + i as f64 * gap;
        let candidate = values[i].min(high);
        values[i] = clean(
            if baseline[i] > candidate {
                baseline[i].min(high)
            } else {
                candidate
            }
            .clamp(low, high),
        );
    }
    values[index] = clean(values[index]);
    values
}
fn neighbor_bounds(values: &[f64], index: usize, scale: SliderScale) -> (f64, f64) {
    (
        if index == 0 {
            scale.min
        } else {
            values[index - 1] + scale.gap()
        },
        if index + 1 == values.len() {
            scale.max
        } else {
            values[index + 1] - scale.gap()
        },
    )
}
fn pointer_value(
    value: &SliderValue,
    baseline: &SliderValue,
    index: usize,
    next: f64,
    scale: SliderScale,
    collision: SliderCollision,
) -> (SliderValue, usize) {
    let values = value.values();
    if values.len() == 1 {
        return (SliderValue::Single(next), 0);
    }
    if collision == SliderCollision::Push {
        return (
            value.replaced(pushed(values, values, index, next, scale)),
            index,
        );
    }
    let (low, high) = neighbor_bounds(values, index, scale);
    let clamped = clean(next.clamp(low, high));
    let mut result = values.to_vec();
    result[index] = clamped;
    if collision == SliderCollision::None {
        return (value.replaced(result), index);
    }
    let target =
        if next > values[index] && index + 1 < values.len() && next >= values[index + 1] - 1e-7 {
            Some(index + 1)
        } else if next < values[index] && index > 0 && next <= values[index - 1] + 1e-7 {
            Some(index - 1)
        } else {
            None
        };
    let Some(target) = target else {
        return (value.replaced(result), index);
    };
    let initial = baseline
        .values()
        .iter()
        .enumerate()
        .map(|(i, v)| if i == index { clamped } else { *v })
        .collect::<Vec<_>>();
    result = pushed(&result, &initial, target, next, scale);
    let (low, high) = neighbor_bounds(&result, index, scale);
    result[index] = clean(clamped.clamp(
        low.max(scale.min + index as f64 * scale.gap()),
        high.min(scale.max - (values.len() - 1 - index) as f64 * scale.gap()),
    ));
    (value.replaced(result), target)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SliderCommand {
    Increment,
    Decrement,
    MoveLeft,
    MoveRight,
    Minimum,
    Maximum,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SliderStep {
    Small,
    Large,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct SliderKeyAction {
    command: SliderCommand,
    step: SliderStep,
}
struct SliderKeyboardBindings;
impl gpui::Global for SliderKeyboardBindings {}
fn ensure_slider_keyboard_bindings(cx: &mut App) {
    if cx.has_global::<SliderKeyboardBindings>() {
        return;
    }
    for (key, command, step) in [
        ("up", SliderCommand::Increment, SliderStep::Small),
        ("down", SliderCommand::Decrement, SliderStep::Small),
        ("left", SliderCommand::MoveLeft, SliderStep::Small),
        ("right", SliderCommand::MoveRight, SliderStep::Small),
        ("home", SliderCommand::Minimum, SliderStep::Small),
        ("end", SliderCommand::Maximum, SliderStep::Small),
        ("pageup", SliderCommand::Increment, SliderStep::Large),
        ("pagedown", SliderCommand::Decrement, SliderStep::Large),
    ] {
        for (prefix, step) in [
            ("", step),
            ("fn-", step),
            ("shift-", SliderStep::Large),
            ("fn-shift-", SliderStep::Large),
        ] {
            cx.bind_keys([gpui::KeyBinding::new(
                &format!("{prefix}{key}"),
                SliderKeyAction { command, step },
                Some("KinuSliderThumb"),
            )]);
        }
    }
    cx.set_global(SliderKeyboardBindings);
}

fn command_value(
    value: &SliderValue,
    index: usize,
    command: SliderCommand,
    step: SliderStep,
    scale: SliderScale,
    direction: SliderDirection,
) -> SliderValue {
    let values = value.values();
    let (low, high) = neighbor_bounds(values, index, scale);
    let increment = if step == SliderStep::Large {
        scale.large_step
    } else {
        scale.step
    };
    let delta = match command {
        SliderCommand::Increment => 1.,
        SliderCommand::Decrement => -1.,
        SliderCommand::MoveRight => {
            if direction == SliderDirection::Ltr {
                1.
            } else {
                -1.
            }
        }
        SliderCommand::MoveLeft => {
            if direction == SliderDirection::Ltr {
                -1.
            } else {
                1.
            }
        }
        SliderCommand::Minimum | SliderCommand::Maximum => 0.,
    };
    let next = match command {
        SliderCommand::Minimum => low,
        SliderCommand::Maximum => high,
        _ => rounded(
            scale.snap(values[index]) + increment * delta,
            decimal_precision(values[index])
                .max(decimal_precision(increment))
                .max(decimal_precision(scale.min)),
        )
        .clamp(scale.min, scale.max),
    };
    let next = next.clamp(
        if index == 0 {
            scale.min
        } else {
            values[index - 1]
        },
        if index + 1 == values.len() {
            scale.max
        } else {
            values[index + 1]
        },
    );
    // Ignore an increment that would break the minimum distance between thumbs.
    if next < low - 1e-10 || next > high + 1e-10 {
        return value.clone();
    }
    let mut result = values.to_vec();
    result[index] = next.clamp(low, high);
    value.replaced(result)
}
fn axis_position(position: Point<Pixels>, axis: Axis) -> Pixels {
    match axis {
        Axis::Horizontal => position.x,
        Axis::Vertical => position.y,
    }
}
impl Interaction {
    fn value_at(&self, position: Point<Pixels>, bounds: Bounds<Pixels>, offset: Pixels) -> f64 {
        let length = match self.axis {
            Axis::Horizontal => bounds.size.width,
            Axis::Vertical => bounds.size.height,
        };
        if length <= px(0.) {
            return self.scale.min;
        }
        let start = axis_position(bounds.origin, self.axis);
        let fraction =
            ((axis_position(position, self.axis) - offset - start) / length).clamp(0., 1.);
        let fraction = if self.axis == Axis::Vertical || self.direction == SliderDirection::Rtl {
            1. - fraction
        } else {
            fraction
        };
        self.scale
            .snap(self.scale.min + fraction as f64 * (self.scale.max - self.scale.min))
    }
    fn propose(&self, change: SliderChange, window: &mut Window, cx: &mut App) {
        if change.value == self.value {
            return;
        }
        if let Some(handler) = &self.change {
            if let Some(field) = &self.field {
                field.interacted(window, cx);
            }
            self.runtime.update(cx, |runtime, _| {
                if change.reason == SliderChangeReason::Keyboard {
                    runtime.keyboard = Some(change.clone());
                } else if let Some(gesture) = &mut runtime.gesture {
                    gesture.pending = Some(change.clone());
                }
            });
            handler(&change, window, cx);
            window.refresh();
        }
    }
    fn move_pointer(
        &self,
        position: Point<Pixels>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(gesture) = self.runtime.read(cx).gesture.clone() else {
            return;
        };
        if gesture.ended {
            return;
        }
        let next = self.value_at(position, bounds, gesture.offset);
        let (value, index) = pointer_value(
            &self.value,
            &gesture.initial,
            gesture.index,
            next,
            self.scale,
            self.collision,
        );
        self.propose(
            SliderChange {
                value,
                active_thumb: index,
                reason: SliderChangeReason::Drag,
            },
            window,
            cx,
        );
    }
    fn request_command(
        &self,
        index: usize,
        command: SliderCommand,
        step: SliderStep,
        window: &mut Window,
        cx: &mut App,
    ) {
        let value = command_value(
            &self.value,
            index,
            command,
            step,
            self.scale,
            self.direction,
        );
        self.propose(
            SliderChange {
                value,
                active_thumb: index,
                reason: SliderChangeReason::Keyboard,
            },
            window,
            cx,
        );
    }
    fn end_pointer(&self, window: &mut Window, cx: &mut App) {
        let ending = self.runtime.update(cx, |runtime, _| {
            if let Some(gesture) = &mut runtime.gesture {
                if !gesture.ended {
                    gesture.ended = true;
                    return true;
                }
            }
            false
        });
        if ending {
            window.release_pointer();
            window.refresh();
        }
    }
}

/// A presentation-independent controlled slider. Each thumb is an individual Tab stop.
/// Track presses choose the nearest thumb; pointer capture keeps drags active outside
/// the control. Arrows, Shift+Arrows, PageUp/PageDown, Home and End move the focused thumb.
/// on_commit fires after an accepted keyboard change or when an accepted drag ends.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    element: Stateful<Div>,
    value: SliderValue,
    scale: SliderScale,
    axis: Axis,
    direction: SliderDirection,
    collision: SliderCollision,
    disabled: bool,
    track: SliderTrack,
    thumbs: Vec<SliderThumb>,
    change: Option<Handler>,
    commit: Option<Handler>,
    field: Option<crate::FieldControlBinding>,
}
impl Slider {
    pub fn new(
        id: impl Into<ElementId>,
        value: SliderValue,
        scale: SliderScale,
        track: SliderTrack,
    ) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            value: scale.normalized(value),
            scale,
            track,
            axis: Axis::Horizontal,
            direction: SliderDirection::Ltr,
            collision: SliderCollision::Push,
            disabled: false,
            thumbs: Vec::new(),
            change: None,
            commit: None,
            field: None,
        }
    }
    pub fn thumb(mut self, thumb: SliderThumb) -> Self {
        self.thumbs.push(thumb);
        self
    }
    pub fn orientation(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }
    pub fn direction(mut self, direction: SliderDirection) -> Self {
        self.direction = direction;
        self
    }
    pub fn collision(mut self, collision: SliderCollision) -> Self {
        self.collision = collision;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
    pub fn on_change(
        mut self,
        handler: impl Fn(&SliderChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(handler));
        self
    }
    pub fn on_commit(
        mut self,
        handler: impl Fn(&SliderChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.commit = Some(Rc::new(handler));
        self
    }
}
impl Styled for Slider {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl RenderOnce for Slider {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        ensure_slider_keyboard_bindings(cx);
        self.disabled |= crate::fieldset::controls_disabled(window);
        assert_eq!(
            self.thumbs.len(),
            self.value.values().len(),
            "Slider {}: supply one thumb per value",
            self.id
        );
        let count = self.thumbs.len();
        let configuration = (self.scale, self.axis, self.direction, self.collision);
        let runtime =
            window.use_keyed_state((self.id.clone(), "slider-runtime"), cx, |_, _| Runtime {
                focus: Vec::new(),
                gesture: None,
                keyboard: None,
                configuration,
            });
        let accepted_changes = runtime.update(cx, |runtime, cx| {
            if self.disabled
                || runtime.configuration != configuration
                || runtime.focus.len() != count
            {
                if runtime.gesture.take().is_some() {
                    window.release_pointer();
                }
                runtime.configuration = configuration;
            }
            if runtime.focus.len() != count {
                runtime.focus = (0..count).map(|_| cx.focus_handle()).collect();
                runtime.gesture = None;
            }
            if self.disabled {
                runtime.gesture = None;
            }
            if let Some(gesture) = &mut runtime.gesture {
                if let Some(pending) = gesture.pending.take() {
                    if pending.value == self.value {
                        gesture.changed = true;
                        gesture.index = pending.active_thumb;
                        gesture.reason = pending.reason;
                        window.focus(&runtime.focus[gesture.index], cx);
                    }
                }
            }
            let keyboard = runtime
                .keyboard
                .take()
                .filter(|change| change.value == self.value && !self.disabled);
            let pointer = if runtime
                .gesture
                .as_ref()
                .is_some_and(|gesture| gesture.ended)
            {
                runtime
                    .gesture
                    .take()
                    .filter(|gesture| gesture.changed)
                    .map(|gesture| SliderChange {
                        value: self.value.clone(),
                        active_thumb: gesture.index,
                        reason: gesture.reason,
                    })
            } else {
                None
            };
            keyboard.into_iter().chain(pointer).collect::<Vec<_>>()
        });
        if let Some(commit) = self.commit.clone() {
            for change in accepted_changes {
                let commit = commit.clone();
                window.defer(cx, move |window, cx| commit(&change, window, cx));
            }
        }
        let interaction = Interaction {
            value: self.value.clone(),
            scale: self.scale,
            axis: self.axis,
            direction: self.direction,
            collision: self.collision,
            change: self.change,
            runtime: runtime.clone(),
            field: self.field.clone(),
        };
        let mut thumbs = Vec::new();
        for (index, thumb) in self.thumbs.into_iter().enumerate() {
            let focus = runtime.read(cx).focus[index].clone().tab_stop(true);
            let mut element = super::progress::range_semantics(
                thumb.element.role(Role::Slider),
                super::ProgressState::new(
                    Some(self.value.values()[index]),
                    self.scale.min,
                    self.scale.max,
                ),
                thumb.value_text,
            )
            .aria_numeric_value_step(self.scale.step)
            .aria_orientation(match self.axis {
                Axis::Horizontal => gpui::accesskit::Orientation::Horizontal,
                Axis::Vertical => gpui::accesskit::Orientation::Vertical,
            });
            if let Some(field) = &self.field {
                element = field.for_item().decorate(element);
                if !self.disabled {
                    field.register_focus(&focus);
                }
            }
            if !self.disabled {
                element = element.track_focus(&focus);
                if focus.is_focused(window) {
                    let key_interaction = interaction.clone();
                    let key_focus = focus.clone();
                    element = element.key_context("KinuSliderThumb").on_action(
                        move |action: &SliderKeyAction, window, cx| {
                            if !key_focus.is_focused(window) {
                                cx.propagate();
                                return;
                            }
                            window.prevent_default();
                            key_interaction.request_command(
                                index,
                                action.command,
                                action.step,
                                window,
                                cx,
                            );
                        },
                    );
                }
                for (action, command) in [
                    (gpui::accesskit::Action::Increment, SliderCommand::Increment),
                    (gpui::accesskit::Action::Decrement, SliderCommand::Decrement),
                ] {
                    let interaction = interaction.clone();
                    element = element.on_a11y_action(action, move |_, window, cx| {
                        interaction.request_command(index, command, SliderStep::Small, window, cx);
                    });
                }
            }
            thumbs.push(element.into_any_element());
        }
        let values = self.value.values();
        let start = if values.len() == 1 {
            0.
        } else {
            self.scale.fraction(values[0])
        };
        let end = self.scale.fraction(*values.last().unwrap());
        let indicator = match self.axis {
            Axis::Horizontal => self
                .track
                .indicator
                .absolute()
                .h_full()
                .left(relative(if self.direction == SliderDirection::Rtl {
                    1. - end
                } else {
                    start
                }))
                .w(relative(end - start)),
            Axis::Vertical => self
                .track
                .indicator
                .absolute()
                .w_full()
                .bottom(relative(start))
                .h(relative(end - start)),
        };
        let track = self.track.element.relative().child(indicator);
        let disabled = self.disabled;
        let axis = self.axis;
        let direction = self.direction;
        let scale = self.scale;
        let value = self.value;
        self.element
            .relative()
            .role(Role::Group)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(track),
            )
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let mut input_bounds = bounds;
                        let mut thumb_bounds = Vec::new();
                        for (index, thumb) in thumbs.iter_mut().enumerate() {
                            let dimensions = thumb.layout_as_root(
                                size(AvailableSpace::MinContent, AvailableSpace::MinContent),
                                window,
                                cx,
                            );
                            let fraction = scale.fraction(value.values()[index]);
                            let center = match axis {
                                Axis::Horizontal => point(
                                    bounds.left()
                                        + bounds.size.width
                                            * if direction == SliderDirection::Rtl {
                                                1. - fraction
                                            } else {
                                                fraction
                                            },
                                    bounds.center().y,
                                ),
                                Axis::Vertical => point(
                                    bounds.center().x,
                                    bounds.bottom() - bounds.size.height * fraction,
                                ),
                            };
                            let origin =
                                center - point(dimensions.width / 2., dimensions.height / 2.);
                            thumb.prepaint_at(origin, window, cx);
                            let thumb_bounds_value = Bounds::new(origin, dimensions);
                            input_bounds = input_bounds.union(&thumb_bounds_value);
                            thumb_bounds.push(window.element_to_window(thumb_bounds_value));
                        }
                        let hitbox = window.insert_hitbox(input_bounds, HitboxBehavior::Normal);
                        (
                            thumbs,
                            thumb_bounds,
                            window.element_to_window(bounds),
                            hitbox,
                        )
                    },
                    move |_, (mut thumbs, thumb_bounds, bounds, hitbox), window, cx| {
                        for thumb in &mut thumbs {
                            thumb.paint(window, cx);
                        }
                        if disabled {
                            return;
                        }
                        let down = interaction.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if !phase.bubble()
                                || event.button != MouseButton::Left
                                || !hitbox.is_hovered(window)
                            {
                                return;
                            }
                            let pressed = thumb_bounds
                                .iter()
                                .rposition(|bounds| bounds.contains(&event.position));
                            let mut index = pressed.unwrap_or_else(|| {
                                thumb_bounds
                                    .iter()
                                    .enumerate()
                                    .min_by(|(ai, a), (bi, b)| {
                                        let ad = (axis_position(a.center(), down.axis)
                                            - axis_position(event.position, down.axis))
                                        .abs();
                                        let bd = (axis_position(b.center(), down.axis)
                                            - axis_position(event.position, down.axis))
                                        .abs();
                                        ad.partial_cmp(&bd).unwrap().then(bi.cmp(ai))
                                    })
                                    .unwrap()
                                    .0
                            });
                            // Several thumbs on the maximum: start at the first so an overlapped range can separate.
                            if down.value.values()[index] == down.scale.max {
                                while index > 0 && down.value.values()[index - 1] == down.scale.max
                                {
                                    index -= 1;
                                }
                            }
                            let offset = if pressed.is_some() {
                                axis_position(event.position, down.axis)
                                    - axis_position(thumb_bounds[index].center(), down.axis)
                            } else {
                                px(0.)
                            };
                            down.runtime.update(cx, |runtime, _| {
                                runtime.gesture = Some(Gesture {
                                    index,
                                    offset,
                                    initial: down.value.clone(),
                                    changed: false,
                                    ended: false,
                                    pending: None,
                                    reason: SliderChangeReason::TrackPress,
                                })
                            });
                            let focus = down.runtime.read(cx).focus[index].clone();
                            window.focus(&focus, cx);
                            window.capture_pointer(hitbox.id);
                            window.prevent_default();
                            cx.stop_propagation();
                            if pressed.is_none() {
                                let next = down.value_at(event.position, bounds, offset);
                                let (value, index) = pointer_value(
                                    &down.value,
                                    &down.value,
                                    index,
                                    next,
                                    down.scale,
                                    down.collision,
                                );
                                down.propose(
                                    SliderChange {
                                        value,
                                        active_thumb: index,
                                        reason: SliderChangeReason::TrackPress,
                                    },
                                    window,
                                    cx,
                                );
                            }
                            window.refresh();
                        });
                        let moving = interaction.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if !phase.capture() || moving.runtime.read(cx).gesture.is_none() {
                                return;
                            }
                            if event.pressed_button != Some(MouseButton::Left) {
                                moving.end_pointer(window, cx);
                                return;
                            }
                            moving.move_pointer(event.position, bounds, window, cx);
                            cx.stop_propagation();
                        });
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                            if phase.capture()
                                && event.button == MouseButton::Left
                                && interaction.runtime.read(cx).gesture.is_some()
                            {
                                interaction.end_pointer(window, cx);
                                cx.stop_propagation();
                            }
                        });
                    },
                )
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Button,
        test_support::{draw, key},
    };
    use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext};

    fn scale() -> SliderScale {
        SliderScale::new(0., 100., 1., 10.)
    }
    struct Harness {
        value: SliderValue,
        axis: Axis,
        direction: SliderDirection,
        disabled: bool,
        reject: bool,
        changes: Vec<SliderChange>,
        commits: Vec<SliderChange>,
        after: usize,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let vertical = self.axis == Axis::Vertical;
            let track = SliderTrack::new(div().bg(gpui::rgb(0x000000)))
                .w(if vertical { px(4.) } else { px(200.) })
                .h(if vertical { px(200.) } else { px(4.) });
            let mut slider = Slider::new("slider", self.value.clone(), scale(), track)
                .orientation(self.axis)
                .direction(self.direction)
                .disabled(self.disabled)
                .w(if vertical { px(28.) } else { px(200.) })
                .h(if vertical { px(200.) } else { px(28.) })
                .on_change(cx.listener(|view, change: &SliderChange, _, cx| {
                    view.changes.push(change.clone());
                    if !view.reject {
                        view.value = change.value.clone();
                    }
                    cx.notify();
                }))
                .on_commit(cx.listener(|view, change: &SliderChange, _, cx| {
                    view.commits.push(change.clone());
                    cx.notify();
                }));
            slider.element = slider.element.debug_selector(|| "slider".into());
            for index in 0..self.value.values().len() {
                let mut thumb =
                    SliderThumb::new(("thumb", index), format!("Thumb {index}")).size(px(16.));
                thumb.element = thumb
                    .element
                    .debug_selector(move || format!("thumb-{index}"));
                slider = slider.thumb(thumb);
            }
            div()
                .id("root")
                .tab_group()
                .flex()
                .flex_col()
                .p(px(20.))
                .child(slider)
                .child(Button::new("after").size(px(30.)).on_click(cx.listener(
                    |view, _, _, cx| {
                        view.after += 1;
                        cx.notify();
                    },
                )))
        }
    }
    fn harness(value: SliderValue) -> Harness {
        Harness {
            value,
            axis: Axis::Horizontal,
            direction: SliderDirection::Ltr,
            disabled: false,
            reject: false,
            changes: Vec::new(),
            commits: Vec::new(),
            after: 0,
        }
    }
    fn down(cx: &mut VisualTestContext, position: Point<Pixels>) {
        cx.simulate_mouse_move(position, None, Modifiers::default());
        cx.simulate_mouse_down(position, MouseButton::Left, Modifiers::default());
        draw(cx);
    }
    fn up(cx: &mut VisualTestContext, position: Point<Pixels>) {
        cx.simulate_mouse_up(position, MouseButton::Left, Modifiers::default());
        draw(cx);
        cx.run_until_parked();
    }
    struct ScaledPointerSlider {
        value: SliderValue,
        factor: f32,
        visual_bounds: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
        commits: usize,
    }

    impl Render for ScaledPointerSlider {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let measured = self.visual_bounds.clone();
            let mut slider = Slider::new(
                "scaled-slider",
                self.value.clone(),
                scale(),
                SliderTrack::new(div()).w(px(200.)).h(px(4.)),
            )
            .w(px(200.))
            .h(px(28.))
            .thumb(SliderThumb::new("thumb", "Value").size(px(16.)))
            .on_change(cx.listener(|view, change: &SliderChange, _, cx| {
                view.value = change.value.clone();
                cx.notify();
            }))
            .on_commit(cx.listener(|view, _, _, cx| {
                view.commits += 1;
                cx.notify();
            }));
            slider.element = slider.element.on_prepainted(move |bounds, window, _| {
                measured.set(Some(window.element_to_window(bounds)));
            });
            div().w(px(400.)).h(px(200.)).p(px(60.)).child(
                div()
                    .w(px(200.))
                    .h(px(28.))
                    .scale(self.factor)
                    .child(slider),
            )
        }
    }

    #[gpui::test]
    fn element_scale_keeps_visual_track_and_thumb_pointer_mapping_aligned(cx: &mut TestAppContext) {
        for factor in [1., 1.25] {
            let measured = Rc::new(std::cell::Cell::new(None));
            let (view, cx) = cx.add_window_view(|_, _| ScaledPointerSlider {
                value: SliderValue::Single(0.),
                factor,
                visual_bounds: measured.clone(),
                commits: 0,
            });
            draw(cx);
            let bounds = measured
                .get()
                .expect("visual slider bounds from actual prepaint");
            assert_eq!(bounds.size.width, px(200. * factor));
            let three_quarters = point(bounds.left() + bounds.size.width * 0.75, bounds.center().y);
            down(cx, three_quarters);
            cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Single(75.)));
            up(cx, three_quarters);
            draw(cx);
            cx.run_until_parked();
            cx.update(|_, cx| assert_eq!(view.read(cx).commits, 1));
            down(cx, three_quarters);
            cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Single(75.)));
            let outside = point(bounds.right() + px(30.), bounds.center().y);
            cx.simulate_mouse_move(outside, Some(MouseButton::Left), Modifiers::default());
            draw(cx);
            up(cx, outside);
            draw(cx);
            cx.run_until_parked();
            cx.update(|window, cx| {
                assert_eq!(view.read(cx).value, SliderValue::Single(100.));
                assert_eq!(view.read(cx).commits, 2);
                assert!(window.captured_hitbox().is_none());
            });
        }
    }

    #[gpui::test]
    fn track_drag_capture_offset_and_one_commit(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness(SliderValue::Single(25.)));
        draw(cx);
        let bounds = cx.debug_bounds("slider").unwrap();
        down(cx, point(bounds.left() + px(100.), bounds.center().y));
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).value, SliderValue::Single(50.));
            assert!(view.read(cx).commits.is_empty());
            assert!(window.captured_hitbox().is_some());
        });
        cx.simulate_mouse_move(
            point(bounds.right() + px(80.), bounds.top() - px(30.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        draw(cx);
        cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Single(100.)));
        up(cx, point(bounds.right() + px(80.), bounds.top() - px(30.)));
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).commits.len(), 1);
            assert!(window.captured_hitbox().is_none());
        });
        let thumb = cx.debug_bounds("thumb-0").unwrap();
        down(cx, point(thumb.center().x - px(4.), thumb.center().y));
        cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Single(100.)));
        up(cx, thumb.center());
        cx.update(|_, cx| assert_eq!(view.read(cx).commits.len(), 1));
    }
    #[gpui::test]
    fn overlapping_maximum_thumbs_can_separate_by_pointer(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness(SliderValue::Range(vec![100., 100.])));
        draw(cx);
        let thumb = cx.debug_bounds("thumb-0").unwrap();
        let bounds = cx.debug_bounds("slider").unwrap();
        down(cx, thumb.center());
        cx.simulate_mouse_move(
            bounds.center(),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        up(cx, bounds.center());
        cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Range(vec![50., 100.])));
    }
    #[gpui::test]
    fn pointer_commit_survives_move_and_release_before_redraw(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness(SliderValue::Single(25.)));
        draw(cx);
        let thumb = cx.debug_bounds("thumb-0").unwrap();
        let bounds = cx.debug_bounds("slider").unwrap();
        down(cx, thumb.center());
        let end = point(bounds.right() + px(40.), bounds.center().y);
        cx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::MouseMove(MouseMoveEvent {
                    position: end,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }),
                cx,
            );
            window.dispatch_event(
                gpui::PlatformInput::MouseUp(MouseUpEvent {
                    position: end,
                    button: MouseButton::Left,
                    click_count: 1,
                    modifiers: Modifiers::default(),
                }),
                cx,
            );
        });
        draw(cx);
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).value, SliderValue::Single(100.));
            assert_eq!(view.read(cx).commits.len(), 1);
            assert_eq!(view.read(cx).commits[0].value, SliderValue::Single(100.));
        });
    }
    #[gpui::test]
    fn keyboard_steps_boundaries_individual_tab_and_rejection(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness(SliderValue::Range(vec![25., 75.])));
        draw(cx);
        let thumb = cx.debug_bounds("thumb-0").unwrap();
        down(cx, thumb.center());
        up(cx, thumb.center());
        key(cx, "right");
        cx.run_until_parked();
        draw(cx);
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).value, SliderValue::Range(vec![26., 75.]));
            assert_eq!(view.read(cx).commits.len(), 1);
        });
        key(cx, "shift-right");
        key(cx, "pageup");
        cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Range(vec![46., 75.])));
        key(cx, "end");
        cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Range(vec![75., 75.])));
        key(cx, "home");
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        key(cx, "home");
        cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Range(vec![0., 0.])));
        key(cx, "end");
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).after, 1));
        view.update(cx, |view, cx| {
            view.reject = true;
            cx.notify();
        });
        draw(cx);
        let thumb = cx.debug_bounds("thumb-0").unwrap();
        down(cx, thumb.center());
        up(cx, thumb.center());
        cx.run_until_parked();
        let committed = cx.update(|_, cx| view.read(cx).commits.len());
        key(cx, "right");
        draw(cx);
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).value, SliderValue::Range(vec![0., 100.]));
            assert_eq!(view.read(cx).commits.len(), committed);
        });
    }
    #[gpui::test]
    fn disabled_and_mid_drag_reconfiguration_cancel_input(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness(SliderValue::Single(25.)));
        draw(cx);
        let bounds = cx.debug_bounds("slider").unwrap();
        down(cx, bounds.center());
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
        cx.simulate_mouse_move(
            point(bounds.right(), bounds.center().y),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        draw(cx);
        up(cx, bounds.center());
        down(cx, bounds.center());
        up(cx, bounds.center());
        key(cx, "right");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).value, SliderValue::Single(50.));
            assert!(view.read(cx).commits.is_empty());
        });
    }
    #[gpui::test]
    fn vertical_and_rtl_pointer_geometry(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness(SliderValue::Single(25.)));
        draw(cx);
        view.update(cx, |view, cx| {
            view.direction = SliderDirection::Rtl;
            cx.notify();
        });
        draw(cx);
        let bounds = cx.debug_bounds("slider").unwrap();
        down(cx, point(bounds.left() + px(50.), bounds.center().y));
        up(cx, bounds.center());
        cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Single(75.)));
        key(cx, "right");
        cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Single(74.)));
        view.update(cx, |view, cx| {
            view.axis = Axis::Vertical;
            view.value = SliderValue::Single(25.);
            cx.notify();
        });
        draw(cx);
        let bounds = cx.debug_bounds("slider").unwrap();
        down(cx, point(bounds.center().x, bounds.top() + px(50.)));
        up(cx, bounds.center());
        cx.update(|_, cx| assert_eq!(view.read(cx).value, SliderValue::Single(75.)));
        let thumb = cx.debug_bounds("thumb-0").unwrap();
        assert!((thumb.center().y - bounds.top() - px(50.)).abs() < px(0.1));
    }
    #[test]
    fn decimal_steps_and_numeric_constraints() {
        let scale = SliderScale::new(-0.3, 0.8, 0.1, 0.2);
        assert_eq!(scale.snap(0.26), 0.3);
        assert_eq!(SliderScale::new(0., 1., 1e-13, 1e-12).snap(3.1e-13), 3e-13);
        assert_eq!(
            command_value(
                &SliderValue::Single(0.2),
                0,
                SliderCommand::MoveRight,
                SliderStep::Small,
                scale,
                SliderDirection::Ltr
            ),
            SliderValue::Single(0.3)
        );
        assert_eq!(
            scale.normalized(SliderValue::Range(vec![2., -2.])),
            SliderValue::Range(vec![-0.3, 0.8])
        );
        for args in [(1., 1., 1., 10.), (0., 1., 0., 10.), (0., 1., 1., f64::NAN)] {
            assert!(
                std::panic::catch_unwind(|| SliderScale::new(args.0, args.1, args.2, args.3))
                    .is_err()
            );
        }
        assert!(
            std::panic::catch_unwind(|| scale.normalized(SliderValue::Single(f64::NAN))).is_err()
        );
    }
    #[test]
    fn range_collision_push_swap_stop_and_minimum_distance() {
        let scale = scale().min_steps_between_values(10);
        let value = SliderValue::Range(vec![20., 60., 80.]);
        assert_eq!(
            pointer_value(&value, &value, 0, 95., scale, SliderCollision::Push),
            (SliderValue::Range(vec![80., 90., 100.]), 0)
        );
        assert_eq!(
            pointer_value(&value, &value, 0, 70., scale, SliderCollision::None),
            (SliderValue::Range(vec![50., 60., 80.]), 0)
        );
        let (swapped, index) = pointer_value(&value, &value, 0, 70., scale, SliderCollision::Swap);
        assert_eq!(index, 1);
        assert_eq!(swapped, SliderValue::Range(vec![50., 70., 80.]));
        let pushed_value = SliderValue::Range(vec![80., 90., 100.]);
        assert_eq!(
            pointer_value(&pushed_value, &value, 0, 30., scale, SliderCollision::Push),
            (SliderValue::Range(vec![30., 90., 100.]), 0)
        );
        assert_eq!(
            command_value(
                &value,
                0,
                SliderCommand::Maximum,
                SliderStep::Small,
                scale,
                SliderDirection::Ltr
            ),
            SliderValue::Range(vec![50., 60., 80.])
        );
        for collision in [
            SliderCollision::Push,
            SliderCollision::Swap,
            SliderCollision::None,
        ] {
            for index in 0..3 {
                for next in 0..=100 {
                    let (output, _) =
                        pointer_value(&value, &value, index, next as f64, scale, collision);
                    assert!(
                        output
                            .values()
                            .windows(2)
                            .all(|v| v[1] - v[0] >= 10. - 1e-10)
                    );
                    assert!(output.values().iter().all(|v| (0. ..=100.).contains(v)));
                }
            }
        }
    }
    use gpui::AppContext as _;

    gpui::actions!(
        slider_owner_fixture,
        [SliderAncestorKey, SliderUnrelatedKey]
    );
    struct SliderOwnerFixture {
        slider: gpui::Entity<Harness>,
        outside: FocusHandle,
        ancestor: usize,
        unrelated: usize,
    }
    impl Render for SliderOwnerFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .key_context("SliderOwnerFixture")
                .on_action(cx.listener(|view, _: &SliderAncestorKey, _, cx| {
                    view.ancestor += 1;
                    cx.notify();
                }))
                .on_action(cx.listener(|view, _: &SliderUnrelatedKey, _, cx| {
                    view.unrelated += 1;
                    cx.notify();
                }))
                .child(self.slider.clone())
                .child(
                    Button::new("outside-slider")
                        .track_focus(&self.outside)
                        .size(px(32.))
                        .child("Outside"),
                )
        }
    }
    fn slider_owner_key(cx: &mut VisualTestContext, command: &str) {
        key(cx, command);
        cx.run_until_parked();
        draw(cx);
        cx.run_until_parked();
    }
    #[gpui::test]
    fn slider_owned_keys_precede_ancestor_bindings_without_moving_focus_or_stealing_shortcuts(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            cx.bind_keys(
                [
                    "right",
                    "left",
                    "up",
                    "down",
                    "home",
                    "end",
                    "pageup",
                    "pagedown",
                    "shift-right",
                    "fn-right",
                    "ctrl-right",
                ]
                .map(|key| {
                    gpui::KeyBinding::new(key, SliderAncestorKey, Some("SliderOwnerFixture"))
                }),
            );
            cx.bind_keys([gpui::KeyBinding::new(
                "ctrl-k",
                SliderUnrelatedKey,
                Some("SliderOwnerFixture"),
            )]);
        });
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let slider = cx.new(|_| {
                let mut view = harness(SliderValue::Range(vec![25., 75.]));
                view.axis = axis;
                view
            });
            let (owner, window) = cx.add_window_view(|_, cx| SliderOwnerFixture {
                slider: slider.clone(),
                outside: cx.focus_handle(),
                ancestor: 0,
                unrelated: 0,
            });
            draw(window);
            window.update(|window, _| window.activate_window());
            let thumb = window
                .debug_bounds("thumb-0")
                .expect("first thumb is rendered");
            down(window, thumb.center());
            up(window, thumb.center());
            window.update(|window, cx| {
                assert!(!owner.read(cx).outside.is_focused(window));
            });
            draw(window);
            let first_focus =
                window.update(|window, cx| window.focused(cx).expect("first thumb is a Tab stop"));
            for (command, expected) in [
                ("right", 26.),
                ("left", 25.),
                ("up", 26.),
                ("down", 25.),
                ("shift-right", 35.),
                ("pageup", 45.),
                ("pagedown", 35.),
                ("fn-right", 36.),
            ] {
                slider_owner_key(window, command);
                assert_eq!(
                    slider.read_with(window, |view, _| view.value.clone()),
                    SliderValue::Range(vec![expected, 75.]),
                    "owned command {command} must adjust the focused thumb"
                );
            }
            slider_owner_key(window, "home");
            assert_eq!(
                slider.read_with(window, |view, _| view.value.clone()),
                SliderValue::Range(vec![0., 75.])
            );
            slider_owner_key(window, "end");
            assert_eq!(
                slider.read_with(window, |view, _| view.value.clone()),
                SliderValue::Range(vec![75., 75.])
            );
            let changes = slider.read_with(window, |view, _| view.changes.len());
            let commits = slider.read_with(window, |view, _| view.commits.len());
            slider_owner_key(window, "end");
            assert_eq!(
                slider.read_with(window, |view, _| view.changes.len()),
                changes
            );
            assert_eq!(
                slider.read_with(window, |view, _| view.commits.len()),
                commits
            );
            assert_eq!(
                owner.read_with(window, |view, _| view.ancestor),
                0,
                "an unchanged bound still belongs to its thumb"
            );
            window.update(|window, cx| assert_eq!(window.focused(cx), Some(first_focus)));
            slider.update(window, |view, cx| {
                view.reject = true;
                cx.notify();
            });
            draw(window);
            slider_owner_key(window, "left");
            assert_eq!(
                slider.read_with(window, |view, _| view.value.clone()),
                SliderValue::Range(vec![75., 75.])
            );
            assert_eq!(
                slider.read_with(window, |view, _| view.commits.len()),
                commits
            );
            assert_eq!(owner.read_with(window, |view, _| view.ancestor), 0);
            slider.update(window, |view, cx| {
                view.reject = false;
                cx.notify();
            });
            draw(window);
            slider_owner_key(window, "ctrl-right");
            assert_eq!(owner.read_with(window, |view, _| view.ancestor), 1);
            slider_owner_key(window, "ctrl-k");
            assert_eq!(owner.read_with(window, |view, _| view.unrelated), 1);
            window.update(|window, cx| owner.read(cx).outside.clone().focus(window, cx));
            draw(window);
            window.update(|window, _| window.simulate_a11y_activation().unwrap());
            window.run_until_parked();
            draw(window);
            let target = window.update(|window, _| {
                let tree: gpui::private::serde_json::Value =
                    gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                        .unwrap();
                tree["nodes"]
                    .as_object()
                    .unwrap()
                    .values()
                    .find(|node| {
                        node["aria"]["role"] == "Slider" && node["aria"]["label"] == "Thumb 1"
                    })
                    .expect("upper thumb has actual AX semantics")["accesskit_id"]
                    .as_str()
                    .unwrap()
                    .parse()
                    .unwrap()
            });
            window.update(|window, cx| {
                window.simulate_a11y_action(
                    gpui::accesskit::ActionRequest {
                        action: gpui::accesskit::Action::Increment,
                        target_tree: gpui::accesskit::TreeId::ROOT,
                        target_node: gpui::accesskit::NodeId(target),
                        data: None,
                    },
                    cx,
                )
            });
            window.run_until_parked();
            draw(window);
            assert_eq!(
                slider.read_with(window, |view, _| view.value.clone()),
                SliderValue::Range(vec![75., 76.])
            );
            window.update(|window, cx| {
                assert!(
                    owner.read(cx).outside.is_focused(window),
                    "AX increments do not require or steal keyboard thumb focus"
                )
            });
            slider_owner_key(window, "home");
            assert_eq!(
                owner.read_with(window, |view, _| view.ancestor),
                2,
                "another focused control keeps the ancestor binding"
            );
        }
    }
    struct NestedSliderInputFixture {
        value: SliderValue,
        text: SharedString,
        input: FocusHandle,
        changes: usize,
        shortcuts: usize,
    }
    impl Render for NestedSliderInputFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let input = crate::Input::new("thumb-input", self.text.clone())
                .track_focus(&self.input)
                .w(px(120.))
                .h(px(28.))
                .on_change(cx.listener(|view, text: &SharedString, _, cx| {
                    view.text = text.clone();
                    cx.notify();
                }));
            let slider = Slider::new(
                "nested-slider",
                self.value.clone(),
                scale(),
                SliderTrack::new(div()).w(px(200.)).h(px(4.)),
            )
            .w(px(200.))
            .h(px(40.))
            .thumb(
                SliderThumb::new("with-input", "Value")
                    .w(px(160.))
                    .h(px(32.))
                    .child(input),
            )
            .on_change(cx.listener(|view, change: &SliderChange, _, cx| {
                view.value = change.value.clone();
                view.changes += 1;
                cx.notify();
            }));
            div()
                .key_context("NestedSliderInputFixture")
                .on_action(cx.listener(|view, _: &SliderUnrelatedKey, _, cx| {
                    view.shortcuts += 1;
                    cx.notify();
                }))
                .child(slider)
        }
    }
    #[gpui::test]
    fn slider_thumb_does_not_adjust_from_a_focused_native_child_input(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.bind_keys([gpui::KeyBinding::new(
                "ctrl-k",
                SliderUnrelatedKey,
                Some("NestedSliderInputFixture"),
            )])
        });
        let (view, cx) = cx.add_window_view(|_, cx| NestedSliderInputFixture {
            value: SliderValue::Single(50.),
            text: "abc".into(),
            input: cx.focus_handle(),
            changes: 0,
            shortcuts: 0,
        });
        draw(cx);
        cx.update(|window, cx| {
            window.activate_window();
            view.read(cx).input.clone().focus(window, cx);
        });
        draw(cx);
        slider_owner_key(cx, "up");
        assert_eq!(
            view.read_with(cx, |view, _| view.value.clone()),
            SliderValue::Single(50.)
        );
        assert_eq!(view.read_with(cx, |view, _| view.changes), 0);
        slider_owner_key(cx, "home");
        cx.simulate_input("X");
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.text.to_string()), "Xabc");
        assert_eq!(view.read_with(cx, |view, _| view.changes), 0);
        slider_owner_key(cx, "ctrl-k");
        assert_eq!(view.read_with(cx, |view, _| view.shortcuts), 1);
    }
}

impl crate::FieldControl for Slider {
    type Value = SliderValue;
    fn field_value(&self) -> Self::Value {
        self.value.clone()
    }
    fn field_filled(&self) -> bool {
        true
    }
    fn field_disabled(&self) -> bool {
        self.disabled
    }
    fn field_label_behavior(&self) -> crate::FieldLabelBehavior {
        crate::FieldLabelBehavior::Focus
    }
    fn with_field(mut self, binding: crate::FieldControlBinding) -> Self {
        self.disabled |= binding.disabled();
        self.element = binding.decorate(self.element);
        self.field = Some(binding);
        self
    }
}
