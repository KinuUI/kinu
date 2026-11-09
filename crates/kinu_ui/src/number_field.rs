use crate::{
    DisabledFocus, FieldControl, FieldControlBinding, FieldLabelBehavior, Pressable,
    input::{
        TextBoundary, TextCommand, TextCommandResult, TextComposite, TextControl, TextDirection,
    },
};
use gpui::{
    AnyElement, App, ClickEvent, Context, CursorStyle, Div, ElementId, Entity, FocusHandle,
    HitboxBehavior, InteractiveElement, IntoElement, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Refineable, RenderOnce, SharedString,
    Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Task, Window, canvas, div, px,
    relative,
};
use std::{rc::Rc, time::Duration};

/// The user interaction responsible for a numeric value proposal or commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberFieldChangeReason {
    Input,
    Blur,
    Keyboard,
    Increment,
    Decrement,
    Scrub,
    Wheel,
}
#[derive(Clone, Debug, PartialEq)]
pub struct NumberFieldChange {
    pub value: Option<f64>,
    pub reason: NumberFieldChangeReason,
}
/// Parsing distinguishes an empty field from an unfinished number and invalid text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumberFieldParse {
    Empty,
    Incomplete,
    Value(f64),
    Invalid,
}
/// A matched formatter/parser pair. Parsing must recognize its own formatted output.
/// Custom formats can supply locale separators, currency, units, or percentages.
#[derive(Clone)]
pub struct NumberFieldFormat {
    format: Rc<dyn Fn(f64) -> SharedString>,
    parse: Rc<dyn Fn(&str) -> NumberFieldParse>,
}
impl NumberFieldFormat {
    pub fn new(
        format: impl Fn(f64) -> SharedString + 'static,
        parse: impl Fn(&str) -> NumberFieldParse + 'static,
    ) -> Self {
        Self {
            format: Rc::new(format),
            parse: Rc::new(parse),
        }
    }
    fn text(&self, value: Option<f64>) -> SharedString {
        value.map_or_else(|| "".into(), |v| (self.format)(v))
    }
}
impl Default for NumberFieldFormat {
    fn default() -> Self {
        Self::new(|v| v.to_string().into(), parse_decimal)
    }
}
fn parse_decimal(text: &str) -> NumberFieldParse {
    let text: String = text
        .trim()
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from_u32('0' as u32 + c as u32 - '０' as u32)
                .expect("fullwidth decimal digit"),
            '零' | '〇' => '0',
            '一' => '1',
            '二' => '2',
            '三' => '3',
            '四' => '4',
            '五' => '5',
            '六' => '6',
            '七' => '7',
            '八' => '8',
            '九' => '9',
            '−' | '－' => '-',
            '＋' => '+',
            '．' => '.',
            other => other,
        })
        .collect();
    if text.is_empty() {
        return NumberFieldParse::Empty;
    }
    if let Ok(value) = text.parse::<f64>() {
        return if value.is_finite() {
            NumberFieldParse::Value(value)
        } else {
            NumberFieldParse::Invalid
        };
    }
    if !text
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E'))
    {
        return NumberFieldParse::Invalid;
    }
    if matches!(text.as_str(), "." | "-." | "+.")
        || format!("{text}0").parse::<f64>().is_ok_and(f64::is_finite)
    {
        NumberFieldParse::Incomplete
    } else {
        NumberFieldParse::Invalid
    }
}
#[derive(Clone, Copy)]
struct Constraints {
    min: Option<f64>,
    max: Option<f64>,
    step: f64,
    small: f64,
    large: f64,
    snap: bool,
}
impl Constraints {
    fn validate(self, value: Option<f64>) {
        assert!(
            self.min.is_none_or(f64::is_finite)
                && self.max.is_none_or(f64::is_finite)
                && self.low() <= self.high(),
            "NumberField: invalid bounds min={:?}, max={:?}",
            self.min,
            self.max
        );
        assert!(
            [self.step, self.small, self.large]
                .into_iter()
                .all(|v| v.is_finite() && v > 0.),
            "NumberField: positive finite steps required: step={}, small={}, large={}",
            self.step,
            self.small,
            self.large
        );
        assert!(
            value.is_none_or(f64::is_finite),
            "NumberField: nonfinite controlled value {value:?}"
        );
    }
    fn low(self) -> f64 {
        self.min.unwrap_or(-9_007_199_254_740_991.)
    }
    fn high(self) -> f64 {
        self.max.unwrap_or(9_007_199_254_740_991.)
    }
    fn clamp(self, value: f64) -> f64 {
        value.clamp(self.low(), self.high())
    }
    fn amount(self, m: Modifiers) -> f64 {
        if m.alt {
            self.small
        } else if m.shift {
            self.large
        } else {
            self.step
        }
    }
    fn stepped(self, value: Option<f64>, direction: f64, m: Modifiers) -> f64 {
        let Some(value) = value else {
            return self.clamp(0.);
        };
        let amount = self.amount(m);
        let candidate = value + direction * amount;
        let next = if self.snap {
            let base = self.min.unwrap_or(0.);
            let ticks = (candidate - base) / amount;
            base + if m.alt {
                ticks.round()
            } else if direction > 0. {
                (ticks + 1e-10).floor()
            } else {
                (ticks - 1e-10).ceil()
            } * amount
        } else {
            candidate
        };
        let next = self.clamp(next);
        let rounded = format!("{next:.14e}")
            .parse::<f64>()
            .expect("finite numeric step");
        let tolerance = (f64::EPSILON * next.abs().max(1.)).min(1e-10);
        self.clamp(if (rounded - next).abs() <= tolerance {
            rounded
        } else {
            next
        })
    }
}
type Handler = Rc<dyn Fn(&NumberFieldChange, &mut Window, &mut App)>;
struct Pending {
    proposed: Option<f64>,
    previous: SharedString,
    previous_dirty: bool,
    reason: NumberFieldChangeReason,
    commit: bool,
}
#[derive(Clone, Copy)]
enum PointerKind {
    Step(f64),
    Scrub,
}
struct Gesture {
    owner: ElementId,
    kind: PointerKind,
    x: Pixels,
    residual: f32,
    initial: Option<f64>,
    reason: NumberFieldChangeReason,
}
struct Runtime {
    accepted: Option<f64>,
    draft: SharedString,
    dirty: bool,
    pending: Option<Pending>,
    constraints: Constraints,
    format: NumberFieldFormat,
    disabled: bool,
    read_only: bool,
    focus: FocusHandle,
    change: Option<Handler>,
    commit: Option<Handler>,
    field: Option<FieldControlBinding>,
    implicit_submit: Option<crate::form::Interaction>,
    gesture: Option<Gesture>,
    repeat: Option<Task<()>>,
    wheel: f32,
    finished: Option<(Option<f64>, NumberFieldChangeReason)>,
}
impl Runtime {
    fn editable(&self) -> bool {
        !self.disabled && !self.read_only
    }
    fn reconcile(&mut self, value: Option<f64>) -> Option<NumberFieldChange> {
        let mut commit = None;
        if let Some(p) = self.pending.take() {
            if value == p.proposed {
                if p.commit {
                    commit = Some(NumberFieldChange {
                        value,
                        reason: p.reason,
                    });
                }
            } else if value == self.accepted {
                self.draft = p.previous;
                self.dirty = p.previous_dirty;
            } else {
                self.draft = self.format.text(value);
                self.dirty = false;
            }
        } else if value != self.accepted {
            self.draft = self.format.text(value);
            self.dirty = false;
        }
        self.accepted = value;
        if !self.dirty {
            self.draft = self.format.text(value);
        }
        if let Some((initial, reason)) = self.finished.take() {
            if value != initial {
                commit = Some(NumberFieldChange { value, reason });
            }
        }
        commit
    }
    fn stage(
        &mut self,
        value: Option<f64>,
        reason: NumberFieldChangeReason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        assert!(
            value.is_none_or(f64::is_finite),
            "NumberField: nonfinite numeric proposal {value:?}"
        );
        let value = value.map(|v| self.constraints.clamp(v));
        if let Some(p) = &mut self.pending {
            p.proposed = value;
            p.reason = reason;
            p.commit = false;
        } else {
            self.pending = Some(Pending {
                proposed: value,
                previous: self.draft.clone(),
                previous_dirty: self.dirty,
                reason,
                commit: false,
            });
        }
        if let Some(field) = &self.field {
            field.interacted(window, cx);
        }
        if let Some(change) = self.change.clone() {
            change(&NumberFieldChange { value, reason }, window, cx);
        }
        window.refresh();
        cx.notify();
    }
    fn canonical(
        &mut self,
        value: Option<f64>,
        reason: NumberFieldChangeReason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = value.map(|v| self.constraints.clamp(v));
        self.stage(value, reason, window, cx);
        self.draft = self.format.text(value);
        self.dirty = false;
        self.pending
            .as_mut()
            .expect("numeric proposal staged")
            .commit = self.gesture.is_none();
    }
    fn edit_draft(
        &mut self,
        value: Option<f64>,
        text: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stage(value, NumberFieldChangeReason::Input, window, cx);
        self.draft = text.clone();
        self.dirty = true;
    }
    fn input(&mut self, text: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() {
            return;
        }
        match (self.format.parse)(text) {
            NumberFieldParse::Invalid => {
                window.refresh();
                cx.notify();
            }
            NumberFieldParse::Incomplete => {
                self.draft = text.clone();
                self.dirty = true;
                window.refresh();
                cx.notify();
            }
            NumberFieldParse::Empty => self.edit_draft(None, text, window, cx),
            NumberFieldParse::Value(v) => self.edit_draft(Some(v), text, window, cx),
        }
    }
    fn finish(
        &mut self,
        reason: NumberFieldChangeReason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() || !self.dirty {
            return;
        }
        let value = match (self.format.parse)(&self.draft) {
            NumberFieldParse::Value(v) => Some(v),
            NumberFieldParse::Empty => None,
            NumberFieldParse::Incomplete | NumberFieldParse::Invalid => return,
        };
        self.canonical(value, reason, window, cx);
    }
    fn step(
        &mut self,
        direction: f64,
        m: Modifiers,
        reason: NumberFieldChangeReason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() {
            return;
        }
        let previous = if self.dirty {
            match (self.format.parse)(&self.draft) {
                NumberFieldParse::Value(v) => Some(v),
                NumberFieldParse::Empty => None,
                _ => self.accepted,
            }
        } else {
            self.accepted
        };
        let next = Some(self.constraints.stepped(previous, direction, m));
        if next != self.accepted || self.dirty {
            self.canonical(next, reason, window, cx);
        }
    }
    fn move_to_bound(&mut self, value: Option<f64>, window: &mut Window, cx: &mut Context<Self>) {
        if value != self.accepted || self.dirty {
            self.canonical(value, NumberFieldChangeReason::Keyboard, window, cx);
        }
    }
    fn command(
        &mut self,
        command: &TextCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> TextCommandResult {
        if !self.editable() {
            return TextCommandResult::ContinueToInput;
        }
        let modifiers = match *command {
            TextCommand::MoveVertical { modifiers, .. }
            | TextCommand::MoveToBoundary { modifiers, .. }
            | TextCommand::Submit { modifiers } => modifiers,
            _ => return TextCommandResult::ContinueToInput,
        };
        if modifiers.platform || modifiers.control {
            return TextCommandResult::ContinueToInput;
        }
        match *command {
            TextCommand::MoveVertical { direction, .. } => self.step(
                if direction == TextDirection::Previous {
                    1.
                } else {
                    -1.
                },
                modifiers,
                NumberFieldChangeReason::Keyboard,
                window,
                cx,
            ),
            TextCommand::MoveToBoundary {
                boundary: TextBoundary::Start,
                ..
            } if self.constraints.min.is_some() => {
                self.move_to_bound(self.constraints.min, window, cx);
            }
            TextCommand::MoveToBoundary {
                boundary: TextBoundary::End,
                ..
            } if self.constraints.max.is_some() => {
                self.move_to_bound(self.constraints.max, window, cx);
            }
            TextCommand::Submit { .. } => {
                self.finish(NumberFieldChangeReason::Keyboard, window, cx);
                if let Some(field) = &self.field {
                    field.submit_control(window, cx);
                } else if let Some(submit) = self.implicit_submit.clone() {
                    submit(window, cx);
                }
            }
            _ => return TextCommandResult::ContinueToInput,
        }
        TextCommandResult::Handled
    }
    fn end_gesture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.repeat = None;
        if let Some(g) = self.gesture.take() {
            if self.editable() {
                self.finished = Some((g.initial, g.reason));
            }
        }
        window.release_pointer();
        window.refresh();
        cx.notify();
    }
}

/// Presentation for the numeric text entry, independent of the public Input.
pub struct NumberFieldInput {
    style: StyleRefinement,
    focus: Option<StyleRefinement>,
    placeholder: SharedString,
    placeholder_color: Option<gpui::Hsla>,
}
impl NumberFieldInput {
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            focus: None,
            placeholder: "".into(),
            placeholder_color: None,
        }
    }
    pub fn focus(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.focus = Some(style(StyleRefinement::default()));
        self
    }
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }
    pub fn placeholder_color(mut self, color: impl Into<gpui::Hsla>) -> Self {
        self.placeholder_color = Some(color.into());
        self
    }
}
impl Default for NumberFieldInput {
    fn default() -> Self {
        Self::new()
    }
}
impl Styled for NumberFieldInput {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
/// Caller-styled group containing decrement, text entry, and increment parts.
pub struct NumberFieldGroup {
    element: Div,
}
impl NumberFieldGroup {
    pub fn new() -> Self {
        Self { element: div() }
    }
}
impl Default for NumberFieldGroup {
    fn default() -> Self {
        Self::new()
    }
}
impl Styled for NumberFieldGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
/// Appearance and accessible name of a stepper. The root supplies direction.
pub struct NumberFieldStepper {
    element: Div,
    label: SharedString,
    hover: Option<StyleRefinement>,
    active: Option<StyleRefinement>,
    disabled: Option<StyleRefinement>,
}
impl NumberFieldStepper {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            element: div(),
            label: label.into(),
            hover: None,
            active: None,
            disabled: None,
        }
    }
    pub fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.hover = Some(style(StyleRefinement::default()));
        self
    }
    pub fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.active = Some(style(StyleRefinement::default()));
        self
    }
    pub fn when_disabled(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.disabled = Some(style(StyleRefinement::default()));
        self
    }
}
impl Styled for NumberFieldStepper {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for NumberFieldStepper {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements)
    }
}
/// Drag horizontally to step the value; a click focuses the text entry.
pub struct NumberFieldScrubArea {
    element: Div,
    sensitivity: f32,
}
impl NumberFieldScrubArea {
    pub fn new() -> Self {
        Self {
            element: div(),
            sensitivity: 2.,
        }
    }
    pub fn pixel_sensitivity(mut self, value: f32) -> Self {
        assert!(
            value.is_finite() && value > 0.,
            "NumberFieldScrubArea: expected positive sensitivity, got {value}"
        );
        self.sensitivity = value;
        self
    }
}
impl Default for NumberFieldScrubArea {
    fn default() -> Self {
        Self::new()
    }
}
impl Styled for NumberFieldScrubArea {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for NumberFieldScrubArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements)
    }
}

/// An application-controlled numeric field. Number parsing, bounds, stepping,
/// commits, and Field integration are separate from shared text-editing mechanics.
/// Caller-owned parts supply layout, borders, icons, colors, and scrub label.
#[derive(IntoElement)]
pub struct NumberField {
    id: ElementId,
    element: Stateful<Div>,
    value: Option<f64>,
    constraints: Constraints,
    format: NumberFieldFormat,
    disabled: bool,
    read_only: bool,
    wheel: bool,
    focus: Option<FocusHandle>,
    label: Option<SharedString>,
    change: Option<Handler>,
    commit: Option<Handler>,
    field: Option<FieldControlBinding>,
    input: NumberFieldInput,
    group: NumberFieldGroup,
    decrement: Option<NumberFieldStepper>,
    increment: Option<NumberFieldStepper>,
    scrub: Option<NumberFieldScrubArea>,
}
impl NumberField {
    pub fn new(id: impl Into<ElementId>, value: Option<f64>) -> Self {
        let id = id.into();
        Self {
            id: id.clone(),
            element: div().id(id),
            value,
            constraints: Constraints {
                min: None,
                max: None,
                step: 1.,
                small: 0.1,
                large: 10.,
                snap: false,
            },
            format: NumberFieldFormat::default(),
            disabled: false,
            read_only: false,
            wheel: false,
            focus: None,
            label: None,
            change: None,
            commit: None,
            field: None,
            input: NumberFieldInput::new(),
            group: NumberFieldGroup::new(),
            decrement: None,
            increment: None,
            scrub: None,
        }
    }
    pub fn min(mut self, value: f64) -> Self {
        self.constraints.min = Some(value);
        self
    }
    pub fn max(mut self, value: f64) -> Self {
        self.constraints.max = Some(value);
        self
    }
    pub fn step(mut self, value: f64) -> Self {
        self.constraints.step = value;
        self
    }
    pub fn small_step(mut self, value: f64) -> Self {
        self.constraints.small = value;
        self
    }
    pub fn large_step(mut self, value: f64) -> Self {
        self.constraints.large = value;
        self
    }
    pub fn snap_on_step(mut self, value: bool) -> Self {
        self.constraints.snap = value;
        self
    }
    pub fn format(mut self, value: NumberFieldFormat) -> Self {
        self.format = value;
        self
    }
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    pub fn read_only(mut self, value: bool) -> Self {
        self.read_only = value;
        self
    }
    pub fn allow_wheel_scrub(mut self, value: bool) -> Self {
        self.wheel = value;
        self
    }
    pub fn track_focus(mut self, value: &FocusHandle) -> Self {
        self.focus = Some(value.clone());
        self
    }
    pub fn accessibility_label(mut self, value: impl Into<SharedString>) -> Self {
        self.label = Some(value.into());
        self
    }
    pub fn input(mut self, value: NumberFieldInput) -> Self {
        self.input = value;
        self
    }
    pub fn group(mut self, value: NumberFieldGroup) -> Self {
        self.group = value;
        self
    }
    pub fn decrement(mut self, value: NumberFieldStepper) -> Self {
        self.decrement = Some(value);
        self
    }
    pub fn increment(mut self, value: NumberFieldStepper) -> Self {
        self.increment = Some(value);
        self
    }
    pub fn scrub_area(mut self, value: NumberFieldScrubArea) -> Self {
        self.scrub = Some(value);
        self
    }
    pub fn on_change(
        mut self,
        handler: impl Fn(&NumberFieldChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(handler));
        self
    }
    pub fn on_value_committed(
        mut self,
        handler: impl Fn(&NumberFieldChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.commit = Some(Rc::new(handler));
        self
    }
}
impl Styled for NumberField {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl FieldControl for NumberField {
    type Value = Option<f64>;
    fn field_value(&self) -> Self::Value {
        self.value
    }
    fn field_filled(&self) -> bool {
        self.value.is_some()
    }
    fn field_disabled(&self) -> bool {
        self.disabled
    }
    fn field_requires_value(&self) -> bool {
        !self.read_only
    }
    fn field_label_behavior(&self) -> FieldLabelBehavior {
        FieldLabelBehavior::Focus
    }
    fn with_field(mut self, binding: FieldControlBinding) -> Self {
        self.disabled |= binding.disabled();
        self.field = Some(binding);
        self
    }
}
impl RenderOnce for NumberField {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.disabled |= crate::fieldset::controls_disabled(window);
        self.constraints.validate(self.value);
        let runtime =
            window.use_keyed_state((self.id.clone(), "number-runtime"), cx, |_, cx| Runtime {
                accepted: self.value,
                draft: self.format.text(self.value),
                dirty: false,
                pending: None,
                constraints: self.constraints,
                format: self.format.clone(),
                disabled: self.disabled,
                read_only: self.read_only,
                focus: self.focus.clone().unwrap_or_else(|| cx.focus_handle()),
                change: None,
                commit: None,
                field: None,
                implicit_submit: None,
                gesture: None,
                repeat: None,
                wheel: 0.,
                finished: None,
            });
        if (self.disabled || self.read_only) && runtime.read(cx).gesture.is_some() {
            window.release_pointer();
        }
        let committed = runtime.update(cx, |r, _| {
            r.constraints = self.constraints;
            r.format = self.format.clone();
            r.disabled = self.disabled;
            r.read_only = self.read_only;
            r.change = self.change;
            r.commit = self.commit;
            r.field = self.field.clone();
            r.implicit_submit = crate::form::submit_action(window, crate::FormSubmitReason::Enter);
            if !r.editable() {
                r.repeat = None;
                r.gesture = None;
                r.finished = None;
            }
            r.reconcile(self.value)
        });
        if let Some(change) = committed {
            if let Some(handler) = runtime.read(cx).commit.clone() {
                window.defer(cx, move |window, cx| handler(&change, window, cx));
            }
        }
        let focus = runtime.read(cx).focus.clone();
        let mut input = TextControl::new(
            (self.id.clone(), "number-input"),
            runtime.read(cx).draft.clone(),
        )
        .placeholder(self.input.placeholder)
        .composite(TextComposite {
            value: runtime.read(cx).draft.clone(),
            focus: focus.clone(),
            disabled: self.disabled,
            read_only: self.read_only,
            on_edit: Rc::new({
                let runtime = runtime.clone();
                move |text, _, window, cx| runtime.update(cx, |r, cx| r.input(text, window, cx))
            }),
            on_command: Rc::new({
                let runtime = runtime.clone();
                move |command, window, cx| {
                    runtime.update(cx, |r, cx| r.command(command, window, cx))
                }
            }),
            decorate: None,
        })
        .on_blur({
            let runtime = runtime.clone();
            move |window, cx| {
                runtime.update(cx, |r, cx| {
                    r.finish(NumberFieldChangeReason::Blur, window, cx)
                })
            }
        });
        *input.style() = self.input.style;
        if let Some(style) = self.input.focus {
            input = input.focus(|_| style);
        }
        if let Some(color) = self.input.placeholder_color {
            input = input.placeholder_color(color);
        }
        if let Some(label) = self.label {
            input = input.accessibility_label(label);
        }
        if let Some(binding) = self.field {
            input = input.with_field(binding);
        }
        if self.wheel {
            let runtime = runtime.clone();
            input.element = input.element.on_scroll(move |event, window, cx| {
                if !runtime.read(cx).focus.is_focused(window) || !runtime.read(cx).editable() {
                    return;
                }
                runtime.update(cx, |r, cx| {
                    r.wheel += f32::from(event.delta.pixel_delta(px(20.)).y);
                    let ticks = (r.wheel / 20.).trunc();
                    r.wheel -= ticks * 20.;
                    if ticks != 0. {
                        r.step(
                            ticks as f64,
                            event.modifiers,
                            NumberFieldChangeReason::Wheel,
                            window,
                            cx,
                        );
                    }
                });
                cx.stop_propagation();
            });
        }
        let mut group = self.group.element;
        if let Some(part) = self.decrement {
            group = group.child(stepper(
                part,
                -1.,
                (self.id.clone(), "decrement").into(),
                runtime.clone(),
                window,
                cx,
            ));
        }
        group = group.child(input);
        if let Some(part) = self.increment {
            group = group.child(stepper(
                part,
                1.,
                (self.id.clone(), "increment").into(),
                runtime.clone(),
                window,
                cx,
            ));
        }
        let mut root = self.element;
        if let Some(part) = self.scrub {
            let pointer = pointer_surface(
                (self.id, "scrub").into(),
                PointerKind::Scrub,
                part.sensitivity,
                runtime.clone(),
                runtime.read(cx).editable(),
            );
            root = root.child(
                part.element
                    .relative()
                    .cursor(CursorStyle::ResizeLeftRight)
                    .child(pointer),
            );
        }
        root.child(group)
    }
}
fn stepper(
    part: NumberFieldStepper,
    direction: f64,
    id: ElementId,
    runtime: Entity<Runtime>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let r = runtime.read(cx);
    let next = Some(
        r.constraints
            .stepped(r.accepted, direction, Modifiers::default()),
    );
    let disabled = !r.editable() || next == r.accepted;
    let mut control = Pressable::new(id.clone())
        .disabled(disabled)
        .tab_stop(false);
    control.element = part
        .element
        .id(id.clone())
        .role(gpui::Role::Button)
        .aria_label(part.label)
        .relative();
    if disabled {
        if let Some(style) = part.disabled {
            control.element.style().refine(&style);
        }
    }
    if let Some(style) = part.hover {
        control = control.hover(|_| style);
    }
    if let Some(style) = part.active {
        control = control.active(|_| style);
    }
    let action = runtime.clone();
    control = control.on_click(move |event, window, cx| {
        if !matches!(event, ClickEvent::Mouse(_)) {
            action.update(cx, |r, cx| {
                r.focus.focus(window, cx);
                r.step(
                    direction,
                    event.modifiers(),
                    step_reason(direction),
                    window,
                    cx,
                );
            });
        }
    });
    control.element = control.element.child(pointer_surface(
        id,
        PointerKind::Step(direction),
        2.,
        runtime,
        !disabled,
    ));
    control.render(DisabledFocus::RetainCurrent, window, cx)
}
fn step_reason(direction: f64) -> NumberFieldChangeReason {
    if direction > 0. {
        NumberFieldChangeReason::Increment
    } else {
        NumberFieldChangeReason::Decrement
    }
}
fn pointer_surface(
    owner: ElementId,
    kind: PointerKind,
    sensitivity: f32,
    runtime: Entity<Runtime>,
    enabled: bool,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let r = runtime.clone();
            let down_owner = owner.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if !enabled
                    || !phase.bubble()
                    || event.button != MouseButton::Left
                    || !hitbox.is_hovered(window)
                {
                    return;
                }
                r.update(cx, |r, cx| {
                    r.focus.focus(window, cx);
                    r.gesture = Some(Gesture {
                        owner: down_owner.clone(),
                        kind,
                        x: event.position.x,
                        residual: 0.,
                        initial: r.accepted,
                        reason: match kind {
                            PointerKind::Step(d) => step_reason(d),
                            PointerKind::Scrub => NumberFieldChangeReason::Scrub,
                        },
                    });
                    if let PointerKind::Step(direction) = kind {
                        r.step(
                            direction,
                            event.modifiers,
                            step_reason(direction),
                            window,
                            cx,
                        );
                        let modifiers = event.modifiers;
                        r.repeat = Some(cx.spawn_in(window, async move |r, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(400))
                                .await;
                            loop {
                                let keep = r
                                    .update_in(cx, |r, window, cx| {
                                        if !r.editable() || r.gesture.is_none() {
                                            return false;
                                        }
                                        r.step(
                                            direction,
                                            modifiers,
                                            step_reason(direction),
                                            window,
                                            cx,
                                        );
                                        true
                                    })
                                    .expect("NumberField hold window remains alive");
                                if !keep {
                                    return;
                                }
                                cx.background_executor()
                                    .timer(Duration::from_millis(60))
                                    .await;
                            }
                        }));
                    }
                });
                window.capture_pointer(hitbox.id);
                window.prevent_default();
                cx.stop_propagation();
            });
            let r = runtime.clone();
            let move_owner = owner.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.capture()
                    || !r
                        .read(cx)
                        .gesture
                        .as_ref()
                        .is_some_and(|g| g.owner == move_owner)
                {
                    return;
                }
                r.update(cx, |r, cx| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        r.end_gesture(window, cx);
                        return;
                    }
                    let g = r.gesture.as_mut().expect("active number gesture");
                    if matches!(g.kind, PointerKind::Scrub) {
                        g.residual += f32::from(event.position.x - g.x);
                        g.x = event.position.x;
                        let ticks = (g.residual / sensitivity).trunc();
                        g.residual -= ticks * sensitivity;
                        if ticks != 0. {
                            r.step(
                                ticks as f64,
                                event.modifiers,
                                NumberFieldChangeReason::Scrub,
                                window,
                                cx,
                            );
                        }
                    }
                });
                cx.stop_propagation();
            });
            let r = runtime.clone();
            let up_owner = owner;
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase.capture()
                    && event.button == MouseButton::Left
                    && r.read(cx)
                        .gesture
                        .as_ref()
                        .is_some_and(|g| g.owner == up_owner)
                {
                    r.update(cx, |r, cx| r.end_gesture(window, cx));
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size(relative(1.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Button, Field, FieldError, FieldErrorMatch, FieldLabel, FieldState, FieldValidationMode,
        FieldValidity,
        test_support::{draw, key},
    };
    use gpui::{Context, Render, TestAppContext, VisualTestContext, point};
    struct Harness {
        value: Option<f64>,
        reject: bool,
        disabled: bool,
        read_only: bool,
        formatted: bool,
        required: bool,
        wheel: bool,
        focus: FocusHandle,
        commits: Vec<NumberFieldChange>,
        proposals: Vec<NumberFieldChange>,
        state: Option<FieldState>,
    }
    fn money() -> NumberFieldFormat {
        NumberFieldFormat::new(
            |v| format!("${v:.2}").into(),
            |s| parse_decimal(s.trim_start_matches('$')),
        )
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut decrement = NumberFieldStepper::new("Decrease").size(px(32.)).child("−");
            decrement.element = decrement.element.debug_selector(|| "decrement".into());
            let mut increment = NumberFieldStepper::new("Increase").size(px(32.)).child("+");
            increment.element = increment.element.debug_selector(|| "increment".into());
            let mut scrub = NumberFieldScrubArea::new()
                .w(px(100.))
                .h(px(20.))
                .child("Amount");
            scrub.element = scrub.element.debug_selector(|| "scrub".into());
            let control = NumberField::new("number", self.value)
                .min(-10.)
                .max(10.)
                .step(0.1)
                .small_step(0.01)
                .large_step(1.)
                .track_focus(&self.focus)
                .allow_wheel_scrub(self.wheel)
                .disabled(self.disabled)
                .read_only(self.read_only)
                .format(if self.formatted {
                    money()
                } else {
                    NumberFieldFormat::default()
                })
                .group(NumberFieldGroup::new().flex().h(px(32.)))
                .input(
                    NumberFieldInput::new()
                        .w(px(100.))
                        .h(px(32.))
                        .text_size(px(14.))
                        .line_height(px(20.)),
                )
                .decrement(decrement)
                .increment(increment)
                .scrub_area(scrub)
                .flex()
                .flex_col()
                .on_change(cx.listener(|v, c: &NumberFieldChange, _, cx| {
                    v.proposals.push(c.clone());
                    if !v.reject {
                        v.value = c.value;
                    }
                    cx.notify();
                }))
                .on_value_committed(cx.listener(|v, c: &NumberFieldChange, _, cx| {
                    v.commits.push(c.clone());
                    cx.notify();
                }));
            let field = Field::new("amount", control)
                .label(FieldLabel::new("Amount"))
                .error(FieldError::new(FieldErrorMatch::Invalid))
                .validation_mode(FieldValidationMode::OnSubmit)
                .on_state_change(cx.listener(|v, s: &FieldState, _, cx| {
                    v.state = Some(s.clone());
                    cx.notify();
                }));
            let field = if self.required {
                field.required("An amount is required")
            } else {
                field
            };
            div()
                .tab_group()
                .flex()
                .flex_col()
                .child(field)
                .child(Button::new("after").size(px(32.)).child("After"))
        }
    }
    fn setup(
        cx: &mut TestAppContext,
        value: Option<f64>,
    ) -> (Entity<Harness>, &mut VisualTestContext) {
        let (v, cx) = cx.add_window_view(|_, cx| Harness {
            value,
            reject: false,
            disabled: false,
            read_only: false,
            formatted: false,
            required: false,
            wheel: false,
            focus: cx.focus_handle(),
            commits: Vec::new(),
            proposals: Vec::new(),
            state: None,
        });
        cx.update(|w, cx| {
            w.activate_window();
            v.read(cx).focus.clone().focus(w, cx);
        });
        frame(cx);
        (v, cx)
    }
    fn frame(cx: &mut VisualTestContext) {
        draw(cx);
        cx.run_until_parked();
        draw(cx);
        cx.run_until_parked();
    }
    fn primary(key: &str) -> String {
        format!(
            "{}-{key}",
            if cfg!(target_os = "macos") {
                "cmd"
            } else {
                "ctrl"
            }
        )
    }
    fn value(v: &Entity<Harness>, cx: &mut VisualTestContext) -> Option<f64> {
        cx.update(|_, cx| v.read(cx).value)
    }
    #[test]
    fn decimal_grammar_bounds_seeding_snapping_and_precision() {
        assert_eq!(parse_decimal("－１２．５"), NumberFieldParse::Value(-12.5));
        for s in ["-", "+", ".", "-.", "1e", "1e-"] {
            assert_eq!(parse_decimal(s), NumberFieldParse::Incomplete, "{s}");
        }
        for s in ["NaN", "inf", "1e999", "1..2", "abc", "--"] {
            assert_eq!(parse_decimal(s), NumberFieldParse::Invalid, "{s}");
        }
        let c = Constraints {
            min: Some(-10.),
            max: Some(10.),
            step: 0.1,
            small: 0.01,
            large: 1.,
            snap: false,
        };
        assert_eq!(c.stepped(None, 1., Modifiers::default()), 0.);
        assert_eq!(c.stepped(Some(0.2), 1., Modifiers::default()), 0.3);
        assert_eq!(c.stepped(Some(10.), 1., Modifiers::default()), 10.);
        assert_eq!(
            Constraints { min: Some(5.), ..c }.stepped(None, -1., Modifiers::default()),
            5.
        );
        assert_eq!(
            Constraints {
                max: Some(-5.),
                ..c
            }
            .stepped(None, 1., Modifiers::default()),
            -5.
        );
        let snap = Constraints {
            step: 1.,
            snap: true,
            ..c
        };
        assert_eq!(snap.stepped(Some(0.3), 1., Modifiers::default()), 1.);
        assert_eq!(snap.stepped(Some(0.3), -1., Modifiers::default()), 0.);
        let value = 1_000_000.123456789;
        assert_eq!(c.clamp(0.12345678912345678), 0.12345678912345678);
        let big = Constraints {
            min: None,
            max: None,
            ..c
        };
        assert!((big.stepped(Some(value), 1., Modifiers::default()) - value - 0.1).abs() < 1e-9);
        assert!(std::panic::catch_unwind(|| Constraints { step: 0., ..c }.validate(None)).is_err());
        assert!(
            std::panic::catch_unwind(|| Constraints {
                min: Some(20.),
                ..c
            }
            .validate(None))
            .is_err()
        );
    }
    #[gpui::test]
    fn direct_input_partial_numbers_clamping_and_commit(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx, None);
        cx.simulate_input("-");
        frame(cx);
        assert_eq!(value(&v, cx), None);
        cx.simulate_input("１２.５");
        frame(cx);
        assert_eq!(value(&v, cx), Some(-10.));
        key(cx, "enter");
        frame(cx);
        cx.update(|_, cx| {
            let v = v.read(cx);
            assert_eq!(v.commits.last().unwrap().value, Some(-10.));
        });
        key(cx, &primary("a"));
        cx.simulate_input("0.12345678912345678");
        frame(cx);
        assert_eq!(value(&v, cx), Some(0.12345678912345678));
        cx.update(|window, cx| window.focus_next(cx));
        frame(cx);
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx).commits.last().unwrap().reason,
                NumberFieldChangeReason::Blur
            )
        });
    }
    #[gpui::test]
    fn arrows_modifiers_boundaries_and_controlled_rejection(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx, Some(0.2));
        key(cx, "up");
        frame(cx);
        assert_eq!(value(&v, cx), Some(0.3));
        key(cx, "shift-up");
        frame(cx);
        assert_eq!(value(&v, cx), Some(1.3));
        key(cx, "alt-down");
        frame(cx);
        assert_eq!(value(&v, cx), Some(1.29));
        key(cx, "home");
        frame(cx);
        assert_eq!(value(&v, cx), Some(-10.));
        key(cx, "end");
        frame(cx);
        assert_eq!(value(&v, cx), Some(10.));
        let boundary_commits = cx.update(|_, cx| v.read(cx).commits.len());
        key(cx, "end");
        frame(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).commits.len(), boundary_commits));
        v.update(cx, |v, cx| {
            v.reject = true;
            cx.notify();
        });
        frame(cx);
        let count = cx.update(|_, cx| v.read(cx).commits.len());
        key(cx, "down");
        frame(cx);
        assert_eq!(value(&v, cx), Some(10.));
        key(cx, &primary("a"));
        cx.simulate_input("5");
        frame(cx);
        assert_eq!(value(&v, cx), Some(10.));
        cx.update(|_, cx| assert_eq!(v.read(cx).commits.len(), count));
    }
    #[gpui::test]
    fn private_editor_preserves_selection_clipboard_and_custom_format(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx, Some(2.5));
        v.update(cx, |v, cx| {
            v.formatted = true;
            cx.notify();
        });
        frame(cx);
        key(cx, &primary("a"));
        key(cx, &primary("c"));
        cx.update(|_, cx| {
            assert_eq!(
                cx.read_from_clipboard().unwrap().text(),
                Some("$2.50".into())
            )
        });
        cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("$4.25".into())));
        key(cx, &primary("v"));
        frame(cx);
        assert_eq!(value(&v, cx), Some(4.25));
        key(cx, "up");
        frame(cx);
        assert_eq!(value(&v, cx), Some(4.35));
        v.update(cx, |v, cx| {
            v.value = Some(7.);
            cx.notify();
        });
        frame(cx);
        key(cx, &primary("a"));
        key(cx, &primary("c"));
        cx.update(|_, cx| {
            assert_eq!(
                cx.read_from_clipboard().unwrap().text(),
                Some("$7.00".into())
            )
        });
    }
    #[gpui::test]
    fn readonly_disabled_and_required_field(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx, None);
        v.update(cx, |v, cx| {
            v.required = true;
            cx.notify();
        });
        frame(cx);
        key(cx, "enter");
        frame(cx);
        cx.update(|_, cx| assert!(v.read(cx).state.as_ref().unwrap().invalid()));
        cx.simulate_input("3");
        frame(cx);
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx).state.as_ref().unwrap().validity,
                FieldValidity::Valid
            )
        });
        v.update(cx, |v, cx| {
            v.read_only = true;
            cx.notify();
        });
        frame(cx);
        key(cx, "up");
        cx.simulate_input("9");
        frame(cx);
        assert_eq!(value(&v, cx), Some(3.));
        key(cx, &primary("a"));
        key(cx, &primary("c"));
        cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text(), Some("3".into())));
        v.update(cx, |v, cx| {
            v.disabled = true;
            cx.notify();
        });
        frame(cx);
        key(cx, "down");
        key(cx, &primary("x"));
        frame(cx);
        assert_eq!(value(&v, cx), Some(3.));
        cx.update(|window, cx| window.focus_next(cx));
        frame(cx);
        cx.update(|w, cx| assert!(!v.read(cx).focus.is_focused(w)));
    }
    #[gpui::test]
    fn pointer_buttons_scrub_and_fast_release_commit_accepted_values(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx, Some(0.));
        let p = cx.debug_bounds("increment").unwrap().center();
        cx.simulate_mouse_move(p, None, Modifiers::default());
        cx.simulate_mouse_down(p, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
        frame(cx);
        assert_eq!(value(&v, cx), Some(0.1));
        cx.update(|_, cx| assert_eq!(v.read(cx).commits.last().unwrap().value, Some(0.1)));
        let p = cx.debug_bounds("scrub").unwrap().center();
        cx.simulate_mouse_down(p, MouseButton::Left, Modifiers::default());
        frame(cx);
        let end = point(p.x + px(20.), p.y);
        cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
        frame(cx);
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        frame(cx);
        assert_eq!(value(&v, cx), Some(1.1));
        cx.update(|_, cx| {
            assert_eq!(
                v.read(cx).commits.last().unwrap().reason,
                NumberFieldChangeReason::Scrub
            )
        });
        v.update(cx, |v, cx| {
            v.reject = true;
            cx.notify();
        });
        frame(cx);
        let count = cx.update(|_, cx| v.read(cx).commits.len());
        let p = cx.debug_bounds("decrement").unwrap().center();
        cx.simulate_click(p, Modifiers::default());
        frame(cx);
        assert_eq!(value(&v, cx), Some(1.1));
        cx.update(|_, cx| assert_eq!(v.read(cx).commits.len(), count));
    }
    #[gpui::test]
    fn hold_repeats_until_release_and_disabled_cancels(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx, Some(0.));
        let p = cx.debug_bounds("increment").unwrap().center();
        cx.simulate_mouse_move(p, None, Modifiers::default());
        cx.simulate_mouse_down(p, MouseButton::Left, Modifiers::default());
        frame(cx);
        assert_eq!(value(&v, cx), Some(0.1));
        cx.executor().advance_clock(Duration::from_millis(400));
        frame(cx);
        assert_eq!(value(&v, cx), Some(0.2));
        cx.executor().advance_clock(Duration::from_millis(60));
        frame(cx);
        assert_eq!(value(&v, cx), Some(0.3));
        cx.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
        frame(cx);
        cx.update(|_, cx| assert_eq!(v.read(cx).commits.len(), 1));
        cx.executor().advance_clock(Duration::from_millis(500));
        frame(cx);
        assert_eq!(value(&v, cx), Some(0.3));
        cx.simulate_mouse_down(p, MouseButton::Left, Modifiers::default());
        frame(cx);
        v.update(cx, |v, cx| {
            v.disabled = true;
            cx.notify();
        });
        frame(cx);
        let previous = value(&v, cx);
        cx.executor().advance_clock(Duration::from_millis(800));
        frame(cx);
        assert_eq!(value(&v, cx), previous);
        cx.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
        frame(cx);
    }
    #[gpui::test]
    fn wheel_requires_opt_in_and_focus(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx, Some(0.));
        let p = cx.debug_bounds("increment").unwrap().center() - point(px(50.), px(0.));
        let event = gpui::ScrollEvent {
            position: p,
            delta: gpui::ScrollDelta::Lines(point(0., 1.)),
            ..Default::default()
        };
        cx.simulate_mouse_move(p, None, Modifiers::default());
        cx.simulate_event(event.clone());
        frame(cx);
        assert_eq!(value(&v, cx), Some(0.));
        v.update(cx, |v, cx| {
            v.wheel = true;
            cx.notify();
        });
        frame(cx);
        cx.simulate_event(event.clone());
        frame(cx);
        assert_eq!(value(&v, cx), Some(0.1));
        cx.update(|window, cx| window.focus_next(cx));
        frame(cx);
        cx.simulate_event(event);
        frame(cx);
        assert_eq!(value(&v, cx), Some(0.1));
    }
    #[gpui::test]
    fn incomplete_input_remains_editable_without_a_numeric_commit(cx: &mut TestAppContext) {
        let (v, cx) = setup(cx, Some(5.));
        key(cx, &primary("a"));
        cx.simulate_input("-");
        frame(cx);
        cx.update(|window, cx| window.focus_next(cx));
        frame(cx);
        assert_eq!(value(&v, cx), Some(5.));
        cx.update(|_, cx| assert!(v.read(cx).commits.is_empty()));
        cx.update(|w, cx| v.read(cx).focus.clone().focus(w, cx));
        frame(cx);
        key(cx, &primary("a"));
        key(cx, &primary("c"));
        cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text(), Some("-".into())));
        cx.simulate_input("-2");
        frame(cx);
        assert_eq!(value(&v, cx), Some(-2.));
    }

    // Insert inside number_field.rs's existing tests module.
    gpui::actions!(number_owner_regression, [NumberAncestor, NumberUnrelated]);
    struct NumberOwnerRegression {
        value: Option<f64>,
        focus: FocusHandle,
        ancestor: usize,
        unrelated: usize,
    }
    impl Render for NumberOwnerRegression {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .key_context("NumberOwnerRegression")
                .on_action(cx.listener(|view, _: &NumberAncestor, _, cx| {
                    view.ancestor += 1;
                    cx.notify();
                }))
                .on_action(cx.listener(|view, _: &NumberUnrelated, _, cx| {
                    view.unrelated += 1;
                    cx.notify();
                }))
                .child(
                    NumberField::new("number-owner", self.value)
                        .min(0.)
                        .max(10.)
                        .step(1.)
                        .track_focus(&self.focus)
                        .input(NumberFieldInput::new().w(px(180.)).h(px(28.)))
                        .on_change(cx.listener(|view, change: &NumberFieldChange, _, cx| {
                            view.value = change.value;
                            cx.notify();
                        })),
                )
        }
    }
    #[gpui::test]
    fn numeric_commands_own_only_editable_focused_input_before_ancestor_bindings(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            cx.bind_keys(["up", "down", "home", "end"].map(|key| {
                gpui::KeyBinding::new(key, NumberAncestor, Some("NumberOwnerRegression"))
            }));
            cx.bind_keys([gpui::KeyBinding::new(
                "ctrl-k",
                NumberUnrelated,
                Some("NumberOwnerRegression"),
            )]);
        });
        let (view, cx) = cx.add_window_view(|_, cx| NumberOwnerRegression {
            value: Some(5.),
            focus: cx.focus_handle(),
            ancestor: 0,
            unrelated: 0,
        });
        frame(cx);
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        frame(cx);
        key(cx, "up");
        frame(cx);
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(6.));
        assert_eq!(view.read_with(cx, |view, _| view.ancestor), 0);
        key(cx, "home");
        frame(cx);
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(0.));
        key(cx, "end");
        frame(cx);
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(10.));
        assert_eq!(view.read_with(cx, |view, _| view.ancestor), 0);
        key(cx, "ctrl-k");
        assert_eq!(view.read_with(cx, |view, _| view.unrelated), 1);
    }
    fn numeric_native(
        cx: &mut VisualTestContext,
        inspect: impl FnOnce(&mut gpui::PlatformInputHandler),
    ) {
        use gpui::PlatformWindow as _;
        let handle = cx.update(|window, _| window.window_handle());
        let mut window = cx.cx.test_window(handle);
        let mut handler = window
            .take_input_handler()
            .expect("numeric input owns native text services");
        inspect(&mut handler);
        window.set_input_handler(handler);
        frame(cx);
    }
    #[gpui::test]
    fn numeric_typed_commands_keep_composition_and_read_only_guards(cx: &mut TestAppContext) {
        let (view, cx) = setup(cx, Some(5.));
        let commits = view.read_with(cx, |view, _| view.commits.len());
        numeric_native(cx, |input| {
            input.replace_and_mark_text_in_range(Some(0..1), "５", Some(1..1))
        });
        numeric_native(cx, |input| {
            assert_eq!(input.marked_text_range(), Some(0..1))
        });
        key(cx, "up");
        key(cx, "enter");
        frame(cx);
        assert_eq!(value(&view, cx), Some(5.));
        assert_eq!(view.read_with(cx, |view, _| view.commits.len()), commits);
        numeric_native(cx, |input| input.replace_text_in_range(Some(0..1), "5"));
        key(cx, "up");
        frame(cx);
        assert!((value(&view, cx).unwrap() - 5.1).abs() < 1e-10);
        let proposals = view.read_with(cx, |view, _| view.proposals.len());
        view.update(cx, |view, cx| {
            view.read_only = true;
            cx.notify();
        });
        frame(cx);
        key(cx, "up");
        key(cx, "enter");
        frame(cx);
        assert!((value(&view, cx).unwrap() - 5.1).abs() < 1e-10);
        assert_eq!(
            view.read_with(cx, |view, _| view.proposals.len()),
            proposals
        );
        key(cx, &primary("a"));
        numeric_native(cx, |input| {
            let selection = input.selected_text_range(false).unwrap();
            assert_eq!(selection.range.start, 0);
            assert!(
                selection.range.end > 0,
                "read-only still permits native selection"
            );
        });
    }

    #[gpui::test]
    fn numeric_han_preedit_survives_redraw_and_commands_preserve_the_live_value(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup(cx, Some(5.));
        numeric_native(cx, |input| {
            input.replace_and_mark_text_in_range(Some(0..1), "二", Some(1..1))
        });
        view.update(cx, |_, cx| cx.notify());
        frame(cx);
        numeric_native(cx, |input| {
            assert_eq!(input.marked_text_range(), Some(0..1));
            assert_eq!(input.text_for_range(0..1, &mut None), Some("二".into()));
        });
        let preedit_proposals = view.read_with(cx, |view, _| view.proposals.clone());
        assert_eq!(
            preedit_proposals,
            [NumberFieldChange {
                value: Some(2.),
                reason: NumberFieldChangeReason::Input
            }]
        );
        key(cx, "up");
        key(cx, "enter");
        frame(cx);
        assert_eq!(value(&view, cx), Some(2.));
        assert_eq!(
            view.read_with(cx, |view, _| view.proposals.clone()),
            preedit_proposals
        );
        assert!(view.read_with(cx, |view, _| view.commits.is_empty()));
        numeric_native(cx, |input| input.replace_text_in_range(Some(0..1), "2"));
        assert_eq!(value(&view, cx), Some(2.));
        assert_eq!(
            view.read_with(cx, |view, _| view.proposals.clone()),
            [
                NumberFieldChange {
                    value: Some(2.),
                    reason: NumberFieldChangeReason::Input
                },
                NumberFieldChange {
                    value: Some(2.),
                    reason: NumberFieldChangeReason::Input
                }
            ]
        );
        numeric_native(cx, |input| assert_eq!(input.marked_text_range(), None));
    }
    #[gpui::test]
    fn numeric_non_numeric_preedit_survives_redraw_without_numeric_change_until_commit(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup(cx, Some(5.));
        numeric_native(cx, |input| {
            input.replace_and_mark_text_in_range(Some(0..1), "n", Some(1..1))
        });
        view.update(cx, |_, cx| cx.notify());
        frame(cx);
        numeric_native(cx, |input| {
            assert_eq!(input.marked_text_range(), Some(0..1));
            assert_eq!(input.text_for_range(0..1, &mut None), Some("n".into()));
        });
        key(cx, "up");
        key(cx, "enter");
        frame(cx);
        assert_eq!(value(&view, cx), Some(5.));
        assert!(view.read_with(cx, |view, _| view.proposals.is_empty()));
        assert!(view.read_with(cx, |view, _| view.commits.is_empty()));
        numeric_native(cx, |input| input.replace_text_in_range(Some(0..1), "2"));
        assert_eq!(value(&view, cx), Some(2.));
        assert_eq!(
            view.read_with(cx, |view, _| view.proposals.clone()),
            [NumberFieldChange {
                value: Some(2.),
                reason: NumberFieldChangeReason::Input
            }]
        );
        numeric_native(cx, |input| assert_eq!(input.marked_text_range(), None));
    }
    #[gpui::test]
    fn han_digit_aliases_preserve_decimal_grammar_and_custom_format_order(cx: &mut TestAppContext) {
        for (text, value) in [
            ("零", 0.),
            ("〇", 0.),
            ("一", 1.),
            ("二", 2.),
            ("三", 3.),
            ("四", 4.),
            ("五", 5.),
            ("六", 6.),
            ("七", 7.),
            ("八", 8.),
            ("九", 9.),
            ("九八七六五四三二一〇", 9876543210.),
            ("一二．五", 12.5),
            ("－一二．五", -12.5),
            ("1二.５e一", 125.),
            ("二e一", 20.),
        ] {
            assert_eq!(
                parse_decimal(text),
                NumberFieldParse::Value(value),
                "{text}"
            );
        }
        for text in ["一e", "一e－", "－．"] {
            assert_eq!(parse_decimal(text), NumberFieldParse::Incomplete, "{text}");
        }
        for text in [
            "十二",
            "壹",
            "二%",
            "一,二三四",
            "一..二",
            "二三abc",
            "一e九九九",
            "$二",
        ] {
            assert_eq!(parse_decimal(text), NumberFieldParse::Invalid, "{text}");
        }
        assert_eq!((money().parse)("$一二．五"), NumberFieldParse::Value(12.5));
        struct RawParserView {
            value: Option<f64>,
            focus: FocusHandle,
            seen: Rc<std::cell::RefCell<Vec<String>>>,
        }
        impl Render for RawParserView {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let capture = self.seen.clone();
                NumberField::new("raw-custom-parser", self.value)
                    .format(NumberFieldFormat::new(
                        |value| value.to_string().into(),
                        move |text| {
                            capture.borrow_mut().push(text.to_owned());
                            parse_decimal(text)
                        },
                    ))
                    .track_focus(&self.focus)
                    .input(NumberFieldInput::new().w(px(180.)).h(px(28.)))
                    .on_change(cx.listener(|view, change: &NumberFieldChange, _, cx| {
                        view.value = change.value;
                        cx.notify();
                    }))
            }
        }
        let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
        let (view, cx) = cx.add_window_view(|_, cx| RawParserView {
            value: Some(5.),
            focus: cx.focus_handle(),
            seen: seen.clone(),
        });
        frame(cx);
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        frame(cx);
        numeric_native(cx, |input| input.replace_text_in_range(Some(0..1), "二"));
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(2.));
        assert_eq!(
            &*seen.borrow(),
            &[String::from("二")],
            "the caller parser receives the original native input glyph exactly once"
        );
    }
}
