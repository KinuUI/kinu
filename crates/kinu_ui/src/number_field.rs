use crate::{
    DisabledFocus, FieldControl, FieldControlBinding, FieldLabelBehavior, Pressable,
    input::{
        TextBoundary, TextCommand, TextCommandResult, TextComposite, TextControl, TextDirection,
        TextDocument, TextInputAppearance, TextInputState, TextStateStyle,
    },
};
use gpui::{
    AnyElement, App, AvailableSpace, Axis, Bounds, ClickEvent, Context, CursorStyle,
    DeferredClipping, Div, ElementId, Entity, FocusHandle, HitboxBehavior, InteractiveElement,
    IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Point, PointerLockId, Refineable, RelativeMouseMoveEvent, RenderOnce,
    SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Subscription,
    Task, Window, canvas, deferred, div, point, px, relative, size,
};
use std::{rc::Rc, time::Duration};

/// Behavior when a numeric proposal crosses its finite range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberFieldRangeBehavior {
    Clamp,
    Wrap,
}

/// Pointer behavior of the numeric text surface. Text preserves ordinary editing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumberFieldInputInteraction {
    Text,
    ScrubThenEdit {
        direction: Axis,
        pixel_sensitivity: f32,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberFieldInputMode {
    Rest,
    Pressed,
    Scrubbing,
    Editing,
}
/// Read-only presentation state; gesture ownership stays in NumberField.
#[derive(Clone, Debug)]
pub struct NumberFieldScrubFacts {
    pub mode: NumberFieldInputMode,
    pub virtual_cursor: Option<Point<Pixels>>,
}
type ScrubCursor = Rc<dyn Fn(&NumberFieldScrubFacts, &mut Window, &mut App) -> AnyElement>;
type InteractionError = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
struct InputScrub {
    session: PointerLockId,
    residual: f32,
    moved: bool,
    position: Point<Pixels>,
}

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
    range_behavior: NumberFieldRangeBehavior,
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
        if self.range_behavior == NumberFieldRangeBehavior::Wrap {
            assert!(
                self.min
                    .zip(self.max)
                    .is_some_and(|(low, high)| high > low && (high - low).is_finite()),
                "NumberField: wrapping requires a finite positive range: min={:?}, max={:?}",
                self.min,
                self.max
            );
        }
        assert!(
            value.is_none_or(f64::is_finite),
            "NumberField: nonfinite controlled value {value:?}"
        );
    }
    fn normalize(self, value: f64) -> f64 {
        match self.range_behavior {
            NumberFieldRangeBehavior::Clamp => self.clamp(value),
            NumberFieldRangeBehavior::Wrap => {
                let low = self.min.expect("validated wrapping minimum");
                let high = self.max.expect("validated wrapping maximum");
                if value >= low && value <= high {
                    value
                } else {
                    (value - low).rem_euclid(high - low) + low
                }
            }
        }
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
            return self.normalize(0.);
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
        let next = self.normalize(next);
        let rounded = format!("{next:.14e}")
            .parse::<f64>()
            .expect("finite numeric step");
        let tolerance = (f64::EPSILON * next.abs().max(1.)).min(1e-10);
        self.normalize(if (rounded - next).abs() <= tolerance {
            rounded
        } else {
            next
        })
    }
}
type Handler = Rc<dyn Fn(&NumberFieldChange, &mut Window, &mut App)>;
type CancelHandler = Rc<dyn Fn(&mut Window, &mut App)>;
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
    edit_finished: Option<Handler>,
    cancel: Option<CancelHandler>,
    edit_finished_for_focus: bool,
    pending_edit_finished: Option<(NumberFieldChangeReason, NumberFieldParse)>,
    _focus_subscription: Subscription,
    field: Option<FieldControlBinding>,
    implicit_submit: Option<crate::form::Interaction>,
    gesture: Option<Gesture>,
    repeat: Option<Task<()>>,
    wheel: f32,
    input_interaction: NumberFieldInputInteraction,
    edit_focus_return: Option<FocusHandle>,
    input_mode: NumberFieldInputMode,
    input_scrub: Option<InputScrub>,
    document: Option<TextDocument>,
    interaction_error: Option<SharedString>,
    report_interaction_error: Option<InteractionError>,
    _release_subscription: Subscription,
    finished: Option<(Option<f64>, NumberFieldChangeReason)>,
}
impl Runtime {
    fn report_pointer_error(
        &mut self,
        operation: &str,
        error: impl std::fmt::Display,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message: SharedString = format!("NumberField {operation}: {error}").into();
        self.interaction_error = Some(message.clone());
        if let Some(report) = self.report_interaction_error.clone() {
            report(&message, window, cx);
        }
        cx.notify();
    }
    fn stop_input_scrub(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(scrub) = self.input_scrub.take() {
            if window.pointer_lock() == Some(scrub.session) {
                if let Err(error) = window.unlock_pointer(scrub.session) {
                    self.report_pointer_error("release pointer lock", error, window, cx);
                }
                window.release_pointer();
            }
            self.gesture = None;
        }
        self.input_mode = NumberFieldInputMode::Rest;
        cx.notify();
    }
    fn complete_input_scrub(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scrub) = self.input_scrub.take() else {
            return;
        };
        if window.pointer_lock() != Some(scrub.session) {
            self.gesture = None;
            self.input_mode = NumberFieldInputMode::Rest;
            cx.notify();
            return;
        }
        if let Err(error) = window.unlock_pointer(scrub.session) {
            self.report_pointer_error("release pointer lock", error, window, cx);
            self.gesture = None;
            self.input_mode = NumberFieldInputMode::Rest;
            window.release_pointer();
            return;
        }
        window.release_pointer();
        if scrub.moved {
            if let Some(gesture) = self.gesture.take() {
                self.finished = Some((gesture.initial, NumberFieldChangeReason::Scrub));
            }
            self.input_mode = NumberFieldInputMode::Rest;
            // Scrubbing already proposed controlled values. Blur must not commit a text draft.
            self.edit_finished_for_focus = true;
            window.blur(cx);
        } else {
            self.gesture = None;
            self.input_mode = NumberFieldInputMode::Editing;
            self.focus.focus(window, cx);
            if let Some(document) = self.document.clone() {
                document.select_all(window, cx);
            }
        }
        window.refresh();
        cx.notify();
    }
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
        self.edit_finished_for_focus = false;
        assert!(
            value.is_none_or(f64::is_finite),
            "NumberField: nonfinite numeric proposal {value:?}"
        );
        let value = value.map(|v| self.constraints.normalize(v));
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
        let value = value.map(|v| self.constraints.normalize(v));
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
        self.edit_finished_for_focus = false;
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
    fn finish_input_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(target) = &self.edit_focus_return {
            target.focus(window, cx);
        } else {
            window.blur(cx);
        }
    }
    fn command(
        &mut self,
        command: &TextCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> TextCommandResult {
        if matches!(command, TextCommand::Cancel { .. }) {
            if !matches!(self.input_interaction, NumberFieldInputInteraction::Text) {
                self.stop_input_scrub(window, cx);
                self.pending = None;
                self.pending_edit_finished = None;
                self.draft = self.format.text(self.accepted);
                self.dirty = false;
                self.edit_finished_for_focus = true;
                if let Some(cancel) = self.cancel.clone() {
                    cancel(window, cx);
                }
                self.finish_input_focus(window, cx);
                return TextCommandResult::Handled;
            }
            let Some(cancel) = self.cancel.clone() else {
                return TextCommandResult::ContinueToInput;
            };
            self.pending = None;
            self.pending_edit_finished = None;
            self.draft = self.format.text(self.accepted);
            self.dirty = false;
            self.edit_finished_for_focus = true;
            self.repeat = None;
            self.gesture = None;
            window.release_pointer();
            cx.notify();
            cancel(window, cx);
            return TextCommandResult::Handled;
        }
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
                self.finish_editing(NumberFieldChangeReason::Keyboard, window, cx);
                if !matches!(self.input_interaction, NumberFieldInputInteraction::Text) {
                    self.input_mode = NumberFieldInputMode::Rest;
                    self.finish_input_focus(window, cx);
                    return TextCommandResult::Handled;
                }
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
    fn finish_editing(
        &mut self,
        reason: NumberFieldChangeReason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let parsed = (self.format.parse)(&self.draft);
        self.finish(reason, window, cx);
        if self.edit_finished.is_some() && !self.edit_finished_for_focus {
            self.edit_finished_for_focus = true;
            self.pending_edit_finished = Some((reason, parsed));
            cx.notify();
        }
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
    text_alignment: crate::InputTextAlignment,
    appearance: Option<TextStateStyle>,
    style: StyleRefinement,
    focus: Option<StyleRefinement>,
    placeholder: SharedString,
    placeholder_color: Option<gpui::Hsla>,
}
impl NumberFieldInput {
    pub fn text_alignment(mut self, alignment: crate::InputTextAlignment) -> Self {
        self.text_alignment = alignment;
        self
    }
    /// Derives presentation from the shared native text control state.
    pub fn appearance(
        mut self,
        appearance: impl Fn(TextInputState, &Window, &App) -> TextInputAppearance + 'static,
    ) -> Self {
        self.appearance = Some(Rc::new(appearance));
        self
    }
    pub fn new() -> Self {
        Self {
            appearance: None,
            text_alignment: crate::InputTextAlignment::LineBox,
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
    disabled_style: Option<StyleRefinement>,
}
impl NumberFieldGroup {
    /// Styles the whole group only when the control is disabled.
    pub fn when_disabled(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.disabled_style = Some(style(StyleRefinement::default()));
        self
    }
    pub fn new() -> Self {
        Self {
            element: div(),
            disabled_style: None,
        }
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
    transition: Option<gpui::StyleTransition>,
    label: SharedString,
    hover: Option<StyleRefinement>,
    active: Option<StyleRefinement>,
    disabled: Option<StyleRefinement>,
}
impl NumberFieldStepper {
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.transition = Some(transition);
        self
    }
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            element: div(),
            transition: None,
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
    select_all_on_focus: bool,
    focus: Option<FocusHandle>,
    label: Option<SharedString>,
    change: Option<Handler>,
    commit: Option<Handler>,
    edit_finished: Option<Handler>,
    cancel: Option<CancelHandler>,
    field: Option<FieldControlBinding>,
    input: NumberFieldInput,
    group: NumberFieldGroup,
    decrement: Option<NumberFieldStepper>,
    increment: Option<NumberFieldStepper>,
    scrub: Option<NumberFieldScrubArea>,
    input_interaction: NumberFieldInputInteraction,
    edit_focus_return: Option<FocusHandle>,
    scrub_cursor: Option<ScrubCursor>,
    interaction_error: Option<InteractionError>,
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
                range_behavior: NumberFieldRangeBehavior::Clamp,
            },
            format: NumberFieldFormat::default(),
            disabled: false,
            read_only: false,
            wheel: false,
            select_all_on_focus: false,
            focus: None,
            label: None,
            change: None,
            commit: None,
            edit_finished: None,
            cancel: None,
            field: None,
            input: NumberFieldInput::new(),
            group: NumberFieldGroup::new(),
            decrement: None,
            increment: None,
            scrub: None,
            input_interaction: NumberFieldInputInteraction::Text,
            edit_focus_return: None,
            scrub_cursor: None,
            interaction_error: None,
        }
    }
    pub fn range_behavior(mut self, behavior: NumberFieldRangeBehavior) -> Self {
        self.constraints.range_behavior = behavior;
        self
    }
    pub fn input_interaction(mut self, interaction: NumberFieldInputInteraction) -> Self {
        if let NumberFieldInputInteraction::ScrubThenEdit {
            pixel_sensitivity, ..
        } = interaction
        {
            assert!(
                pixel_sensitivity.is_finite() && pixel_sensitivity > 0.,
                "NumberField: expected positive finite input scrub sensitivity, got {pixel_sensitivity}"
            );
        }
        self.input_interaction = interaction;
        self
    }
    pub fn scrub_cursor(
        mut self,
        cursor: impl Fn(&NumberFieldScrubFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.scrub_cursor = Some(Rc::new(cursor));
        self
    }
    pub fn on_interaction_error(
        mut self,
        report: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interaction_error = Some(Rc::new(report));
        self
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
    /// Selects the numeric document when the shared text control gains focus.
    pub fn select_all_on_focus(mut self, select: bool) -> Self {
        self.select_all_on_focus = select;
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
    /// Keeps focus within the owning native composite when a scrub editor finishes.
    pub(crate) fn edit_focus_return(mut self, target: &FocusHandle) -> Self {
        self.edit_focus_return = Some(target.clone());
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
    /// Reports Enter or blur after controlled reconciliation, once per editing session.
    /// Re-focusing or editing again begins another session, including unchanged values.
    /// Empty or unfinished text reports no numeric value.
    pub fn on_edit_finished(
        mut self,
        handler: impl Fn(&NumberFieldChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.edit_finished = Some(Rc::new(handler));
        self
    }
    /// Owns Escape only when configured. Discards unfinished text without proposing a value.
    /// Already accepted application-owned values are not rolled back.
    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.cancel = Some(Rc::new(handler));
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
            window.use_keyed_state((self.id.clone(), "number-runtime"), cx, |window, cx| {
                let focus = self.focus.clone().unwrap_or_else(|| cx.focus_handle());
                let focus_subscription =
                    cx.on_focus(&focus, window, |runtime: &mut Runtime, window, cx| {
                        runtime.edit_finished_for_focus = false;
                        if runtime.input_scrub.is_none()
                            && runtime.input_mode == NumberFieldInputMode::Rest
                            && !matches!(
                                runtime.input_interaction,
                                NumberFieldInputInteraction::Text
                            )
                        {
                            runtime.input_mode = NumberFieldInputMode::Editing;
                            if let Some(document) = runtime.document.clone() {
                                document.select_all(window, cx);
                            }
                            cx.notify();
                        }
                    });
                let release_subscription =
                    cx.on_release_in(window, |runtime: &mut Runtime, window, cx| {
                        if let Some(scrub) = runtime.input_scrub.take() {
                            if window.pointer_lock() == Some(scrub.session) {
                                if let Err(error) = window.unlock_pointer(scrub.session) {
                                    if let Some(report) = &runtime.report_interaction_error {
                                        report(
                                            &format!(
                                                "NumberField teardown release pointer lock: {error}"
                                            )
                                            .into(),
                                            window,
                                            cx,
                                        );
                                    } else {
                                        eprintln!(
                                            "NumberField teardown release pointer lock: {error}"
                                        );
                                    }
                                }
                                window.release_pointer();
                            }
                        }
                    });
                Runtime {
                    accepted: self.value,
                    draft: self.format.text(self.value),
                    dirty: false,
                    pending: None,
                    constraints: self.constraints,
                    format: self.format.clone(),
                    disabled: self.disabled,
                    read_only: self.read_only,
                    focus,
                    change: None,
                    commit: None,
                    edit_finished: None,
                    cancel: None,
                    edit_finished_for_focus: false,
                    pending_edit_finished: None,
                    _focus_subscription: focus_subscription,
                    field: None,
                    implicit_submit: None,
                    gesture: None,
                    repeat: None,
                    wheel: 0.,
                    input_interaction: self.input_interaction,
                    edit_focus_return: self.edit_focus_return.clone(),
                    input_mode: NumberFieldInputMode::Rest,
                    input_scrub: None,
                    document: None,
                    interaction_error: None,
                    report_interaction_error: None,
                    _release_subscription: release_subscription,
                    finished: None,
                }
            });
        if (self.disabled || self.read_only)
            && runtime.read(cx).gesture.is_some()
            && runtime.read(cx).input_scrub.is_none()
        {
            window.release_pointer();
        }
        let (committed, edit_finished) = runtime.update(cx, |r, cx| {
            if r.input_scrub
                .as_ref()
                .is_some_and(|scrub| window.pointer_lock() != Some(scrub.session))
                || ((self.disabled
                    || self.read_only
                    || r.input_interaction != self.input_interaction)
                    && r.input_scrub.is_some())
            {
                r.stop_input_scrub(window, cx);
            }
            r.input_interaction = self.input_interaction;
            r.edit_focus_return = self.edit_focus_return.clone();
            r.report_interaction_error = self.interaction_error;
            r.constraints = self.constraints;
            r.format = self.format.clone();
            r.disabled = self.disabled;
            r.read_only = self.read_only;
            r.change = self.change;
            r.commit = self.commit;
            r.edit_finished = self.edit_finished;
            r.cancel = self.cancel;
            r.field = self.field.clone();
            r.implicit_submit = crate::form::submit_action(window, crate::FormSubmitReason::Enter);
            if !r.editable() {
                r.repeat = None;
                r.gesture = None;
                r.finished = None;
            }
            let committed = r.reconcile(self.value);
            let edit_finished =
                r.pending_edit_finished
                    .take()
                    .map(|(reason, parsed)| NumberFieldChange {
                        value: match parsed {
                            NumberFieldParse::Incomplete | NumberFieldParse::Invalid => None,
                            NumberFieldParse::Empty | NumberFieldParse::Value(_) => r.accepted,
                        },
                        reason,
                    });
            (committed, edit_finished)
        });
        if let Some(change) = committed {
            if let Some(handler) = runtime.read(cx).commit.clone() {
                window.defer(cx, move |window, cx| handler(&change, window, cx));
            }
        }
        if let Some(change) = edit_finished {
            if let Some(handler) = runtime.read(cx).edit_finished.clone() {
                window.defer(cx, move |window, cx| handler(&change, window, cx));
            }
        }
        let focus = runtime.read(cx).focus.clone();
        let mut input = TextControl::new(
            (self.id.clone(), "number-input"),
            runtime.read(cx).draft.clone(),
        )
        .select_all_on_focus(
            self.select_all_on_focus
                && matches!(self.input_interaction, NumberFieldInputInteraction::Text),
        )
        .text_alignment(self.input.text_alignment)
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
            decorate: Some(Box::new({
                let runtime = runtime.clone();
                let owner: ElementId = (self.id.clone(), "input-scrub").into();
                move |shell, document, _, cx| {
                    runtime.update(cx, |r, _| r.document = Some(document));
                    if matches!(
                        runtime.read(cx).input_interaction,
                        NumberFieldInputInteraction::Text
                    ) {
                        shell
                    } else {
                        let cursor = if runtime.read(cx).input_scrub.is_some() {
                            CursorStyle::None
                        } else if runtime.read(cx).input_mode == NumberFieldInputMode::Editing {
                            CursorStyle::IBeam
                        } else {
                            CursorStyle::ResizeLeftRight
                        };
                        shell
                            .relative()
                            .cursor(cursor)
                            .child(input_scrub_surface(owner, runtime))
                    }
                }
            })),
        })
        .on_blur({
            let runtime = runtime.clone();
            move |window, cx| {
                runtime.update(cx, |r, cx| {
                    if r.input_scrub.is_some() {
                        r.stop_input_scrub(window, cx);
                        return;
                    }
                    if !matches!(r.input_interaction, NumberFieldInputInteraction::Text) {
                        r.input_mode = NumberFieldInputMode::Rest;
                    }
                    r.finish_editing(NumberFieldChangeReason::Blur, window, cx)
                })
            }
        });
        *input.style() = self.input.style;
        if let Some(appearance) = self.input.appearance {
            input = input.appearance(appearance);
        }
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
        if self.disabled {
            if let Some(style) = self.group.disabled_style {
                group.style().refine(&style);
            }
        }
        let mut decrement_overlay = None;
        if let Some(mut part) = self.decrement {
            let overlay = part.element.style().position == Some(gpui::Position::Absolute);
            let element = stepper(
                part,
                -1.,
                (self.id.clone(), "decrement").into(),
                runtime.clone(),
                window,
                cx,
            );
            if overlay {
                decrement_overlay = Some(element);
            } else {
                group = group.child(element);
            }
        }
        group = group.child(input).children(decrement_overlay);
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
                (self.id.clone(), "scrub").into(),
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
        root = root.child(group);
        if let Some(message) = runtime
            .read(cx)
            .interaction_error
            .clone()
            .filter(|_| runtime.read(cx).report_interaction_error.is_none())
        {
            root = root.child(
                div()
                    .id((self.id.clone(), "interaction-error"))
                    .role(gpui::accesskit::Role::Alert)
                    .aria_label(message.clone())
                    .child(message),
            );
        }
        let cursor_position = runtime
            .read(cx)
            .input_scrub
            .as_ref()
            .map(|scrub| scrub.position);
        if let (Some(cursor), Some(position)) = (self.scrub_cursor, cursor_position) {
            let facts = NumberFieldScrubFacts {
                mode: runtime.read(cx).input_mode,
                virtual_cursor: Some(position),
            };
            let element = cursor(&facts, window, cx);
            root = root.child(
                deferred(scrub_cursor_surface(element, position))
                    .with_clipping(DeferredClipping::Viewport)
                    .priority(usize::MAX),
            );
        }
        root
    }
}

fn input_scrub_surface(owner: ElementId, runtime: Entity<Runtime>) -> impl IntoElement {
    canvas(
        {
            let runtime = runtime.clone();
            move |bounds, window, cx| {
                // Editing has no overlay hitbox: caret/selection/IME stay in TextControl.
                (runtime.read(cx).editable()
                    && runtime.read(cx).input_mode != NumberFieldInputMode::Editing)
                    .then(|| window.insert_hitbox(bounds, HitboxBehavior::Normal))
            }
        },
        move |_, hitbox, window, cx| {
            let Some(hitbox) = hitbox else {
                return;
            };
            if let Some(session) = runtime.read(cx).input_scrub.as_ref().map(|s| s.session) {
                if let Err(error) = window.retain_pointer_lock(session, hitbox.id) {
                    runtime.update(cx, |r, cx| {
                        r.report_pointer_error("retain pointer lock", error, window, cx);
                        r.stop_input_scrub(window, cx);
                    });
                }
            }
            let r = runtime.clone();
            let down_owner = owner.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if !phase.capture()
                    || event.button != MouseButton::Left
                    || !hitbox.is_hovered(window)
                    || !r.read(cx).editable()
                    || r.read(cx).input_mode != NumberFieldInputMode::Rest
                {
                    return;
                }
                window.prevent_default();
                cx.stop_propagation();
                let previous_focus = window.focused(cx);
                r.update(cx, |r, cx| {
                    // A focus change cancels an existing lock. Mark pointer focus first,
                    // then focus before acquiring this gesture's session.
                    r.input_mode = NumberFieldInputMode::Pressed;
                    r.focus.focus(window, cx);
                });
                window.capture_pointer(hitbox.id);
                let session = match window.lock_pointer(hitbox.id) {
                    Ok(session) => session,
                    Err(error) => {
                        window.release_pointer();
                        r.update(cx, |r, cx| {
                            r.input_mode = NumberFieldInputMode::Rest;
                            r.report_pointer_error("acquire pointer lock", error, window, cx)
                        });
                        if let Some(previous_focus) = previous_focus {
                            previous_focus.focus(window, cx);
                        } else {
                            window.blur(cx);
                        }
                        return;
                    }
                };
                r.update(cx, |r, cx| {
                    r.interaction_error = None;
                    r.input_mode = NumberFieldInputMode::Pressed;
                    r.input_scrub = Some(InputScrub {
                        session,
                        residual: 0.,
                        moved: false,
                        position: event.position,
                    });
                    r.gesture = Some(Gesture {
                        owner: down_owner.clone(),
                        kind: PointerKind::Scrub,
                        x: event.position.x,
                        residual: 0.,
                        initial: r.accepted,
                        reason: NumberFieldChangeReason::Scrub,
                    });
                    window.refresh();
                    cx.notify();
                });
            });
            let r = runtime.clone();
            let move_owner = owner.clone();
            window.on_mouse_event(move |event: &RelativeMouseMoveEvent, phase, window, cx| {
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
                    if !r.editable() || event.pressed_button != Some(MouseButton::Left) {
                        r.stop_input_scrub(window, cx);
                        return;
                    }
                    let NumberFieldInputInteraction::ScrubThenEdit {
                        direction,
                        pixel_sensitivity,
                    } = r.input_interaction
                    else {
                        return;
                    };
                    let Some(scrub) = &mut r.input_scrub else {
                        return;
                    };
                    if window.pointer_lock() != Some(scrub.session) {
                        r.stop_input_scrub(window, cx);
                        return;
                    }
                    scrub.position =
                        wrap_cursor(scrub.position + event.delta, window.viewport_size());
                    scrub.residual += f32::from(match direction {
                        Axis::Horizontal => event.delta.x,
                        Axis::Vertical => -event.delta.y,
                    });
                    let ticks = (scrub.residual / pixel_sensitivity).trunc();
                    scrub.residual -= ticks * pixel_sensitivity;
                    if ticks != 0. {
                        scrub.moved = true;
                        r.input_mode = NumberFieldInputMode::Scrubbing;
                        r.step(
                            ticks as f64,
                            event.modifiers,
                            NumberFieldChangeReason::Scrub,
                            window,
                            cx,
                        );
                    }
                    window.refresh();
                    cx.notify();
                });
                cx.stop_propagation();
            });
            let r = runtime;
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase.capture()
                    && event.button == MouseButton::Left
                    && r.read(cx)
                        .gesture
                        .as_ref()
                        .is_some_and(|g| g.owner == owner)
                {
                    r.update(cx, |r, cx| r.complete_input_scrub(window, cx));
                    window.prevent_default();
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

fn wrap_cursor(position: Point<Pixels>, viewport: gpui::Size<Pixels>) -> Point<Pixels> {
    point(
        if viewport.width > px(0.) {
            px(f32::from(position.x).rem_euclid(f32::from(viewport.width)))
        } else {
            px(0.)
        },
        if viewport.height > px(0.) {
            px(f32::from(position.y).rem_euclid(f32::from(viewport.height)))
        } else {
            px(0.)
        },
    )
}

fn scrub_cursor_surface(mut child: AnyElement, position: Point<Pixels>) -> impl IntoElement {
    canvas(
        move |_, window, cx| {
            let natural = child.layout_as_root(
                size(AvailableSpace::MinContent, AvailableSpace::MinContent),
                window,
                cx,
            );
            if natural.width <= px(0.) || natural.height <= px(0.) {
                return None;
            }
            let desired = Bounds::new(
                position - point(natural.width / 2., natural.height / 2.),
                natural,
            );
            let local = window.window_to_element(desired)?;
            let factor = point(
                f32::from(local.size.width) / f32::from(natural.width),
                f32::from(local.size.height) / f32::from(natural.height),
            );
            // Inverse visual scaling, rather than layout constraints, also handles fixed-size icons.
            window.with_element_scale_xy(local.origin, factor, |window| {
                window.with_inert_content(|window| child.prepaint_at(local.origin, window, cx));
            });
            Some((child, local.origin, factor))
        },
        |_, prepared, window, cx| {
            if let Some((mut child, origin, factor)) = prepared {
                window.with_element_scale_xy(origin, factor, |window| {
                    window.with_inert_content(|window| child.paint(window, cx));
                });
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size(px(0.))
}

#[cfg(test)]
mod editing_lifecycle_tests {
    use super::*;
    use crate::{
        Button,
        test_support::{draw, key},
    };
    use gpui::{Context, Render, TestAppContext, VisualTestContext, point};

    gpui::actions!(number_edit_lifecycle, [AncestorEscape]);

    struct Example {
        value: Option<f64>,
        focus: FocusHandle,
        after: FocusHandle,
        cancelled: usize,
        ancestor: usize,
        finished: Vec<NumberFieldChange>,
        owns_cancel: bool,
        rejects: bool,
    }
    impl Render for Example {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut number = NumberField::new("editor", self.value)
                .select_all_on_focus(true)
                .track_focus(&self.focus)
                .input(NumberFieldInput::new().w(px(200.)).h(px(32.)))
                .on_change(cx.listener(|view, change: &NumberFieldChange, _, cx| {
                    if !view.rejects {
                        view.value = change.value;
                    }
                    cx.notify();
                }))
                .on_edit_finished(cx.listener(|view, change: &NumberFieldChange, _, cx| {
                    view.finished.push(change.clone());
                    cx.notify();
                }));
            if self.owns_cancel {
                let cancel = cx.listener(|view, _: &(), _, cx| {
                    view.cancelled += 1;
                    cx.notify();
                });
                number = number.on_cancel(move |window, cx| cancel(&(), window, cx));
            }
            div()
                .id("number-edit-owner")
                .key_context("NumberEditOwner")
                .on_action(cx.listener(|view, _: &AncestorEscape, _, cx| {
                    view.ancestor += 1;
                    cx.notify();
                }))
                .p(px(20.))
                .flex()
                .flex_col()
                .child(number)
                .child(Button::new("after").track_focus(&self.after).child("After"))
        }
    }
    fn frame(cx: &mut VisualTestContext) {
        draw(cx);
        cx.run_until_parked();
        draw(cx);
        cx.run_until_parked();
    }
    fn setup(cx: &mut TestAppContext) -> (Entity<Example>, &mut VisualTestContext) {
        cx.update(|cx| {
            cx.bind_keys([gpui::KeyBinding::new(
                "escape",
                AncestorEscape,
                Some("NumberEditOwner"),
            )])
        });
        let (view, cx) = cx.add_window_view(|_, cx| Example {
            value: Some(12.),
            focus: cx.focus_handle(),
            after: cx.focus_handle(),
            cancelled: 0,
            ancestor: 0,
            finished: Vec::new(),
            owns_cancel: false,
            rejects: false,
        });
        cx.update(|window, cx| {
            window.activate_window();
            view.read(cx).focus.clone().focus(window, cx);
        });
        frame(cx);
        (view, cx)
    }
    fn blur(view: &Entity<Example>, cx: &mut VisualTestContext) {
        cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
        frame(cx);
    }
    fn focus(view: &Entity<Example>, cx: &mut VisualTestContext) {
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        frame(cx);
    }

    #[gpui::test]
    fn select_all_uses_shared_text_focus_for_programmatic_and_pointer_entry(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup(cx);
        cx.simulate_input("3");
        frame(cx);
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(3.));
        blur(&view, cx);
        view.update(cx, |view, cx| {
            view.value = Some(12.);
            cx.notify();
        });
        frame(cx);
        cx.simulate_click(point(px(70.), px(35.)), Modifiers::default());
        frame(cx);
        cx.simulate_input("4");
        frame(cx);
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(4.));
    }

    #[gpui::test]
    fn enter_then_blur_reports_one_finish_and_refocus_allows_another(cx: &mut TestAppContext) {
        let (view, cx) = setup(cx);
        key(cx, "enter");
        frame(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.finished.clone()),
            vec![NumberFieldChange {
                value: Some(12.),
                reason: NumberFieldChangeReason::Keyboard
            }]
        );
        blur(&view, cx);
        assert_eq!(view.read_with(cx, |view, _| view.finished.len()), 1);
        focus(&view, cx);
        cx.simulate_input("5");
        frame(cx);
        key(cx, "enter");
        frame(cx);
        blur(&view, cx);
        assert_eq!(view.read_with(cx, |view, _| view.finished.len()), 2);
        focus(&view, cx);
        cx.simulate_input("6");
        frame(cx);
        blur(&view, cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.finished.last().cloned()),
            Some(NumberFieldChange {
                value: Some(6.),
                reason: NumberFieldChangeReason::Blur
            })
        );
    }

    #[gpui::test]
    fn escape_is_owned_only_when_cancel_is_set_and_cancel_suppresses_blur_finish(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup(cx);
        key(cx, "escape");
        frame(cx);
        assert_eq!(
            view.read_with(cx, |view, _| (view.cancelled, view.ancestor)),
            (0, 1)
        );
        view.update(cx, |view, cx| {
            view.owns_cancel = true;
            cx.notify();
        });
        frame(cx);
        cx.simulate_input("-");
        frame(cx);
        key(cx, "escape");
        frame(cx);
        assert_eq!(
            view.read_with(cx, |view, _| (view.cancelled, view.ancestor)),
            (1, 1)
        );
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(12.));
        blur(&view, cx);
        assert!(view.read_with(cx, |view, _| view.finished.is_empty()));
        view.update(cx, |view, cx| {
            view.owns_cancel = false;
            cx.notify();
        });
        focus(&view, cx);
        key(cx, "escape");
        frame(cx);
        assert_eq!(
            view.read_with(cx, |view, _| (view.cancelled, view.ancestor)),
            (1, 2)
        );
    }

    #[gpui::test]
    fn finish_reports_the_reconciled_controlled_value_when_edits_are_rejected(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup(cx);
        view.update(cx, |view, cx| {
            view.rejects = true;
            cx.notify();
        });
        frame(cx);
        cx.simulate_input("7");
        frame(cx);
        key(cx, "enter");
        frame(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.finished.last().cloned()),
            Some(NumberFieldChange {
                value: Some(12.),
                reason: NumberFieldChangeReason::Keyboard
            })
        );
        blur(&view, cx);
        assert_eq!(view.read_with(cx, |view, _| view.finished.len()), 1);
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
        .aria_label(part.label);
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
    if let Some(transition) = part.transition {
        control.element = control.element.transition(transition);
    }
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
            range_behavior: NumberFieldRangeBehavior::Clamp,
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
    struct OverlayHarness {
        value: Option<f64>,
        focus: FocusHandle,
        disabled: bool,
        state: Rc<std::cell::Cell<Option<TextInputState>>>,
    }
    impl Render for OverlayHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let state = self.state.clone();
            let mut group = NumberFieldGroup::new().relative().w(px(200.)).h(px(36.));
            group.element = group.element.debug_selector(|| "overlay-group".into());
            let mut decrement = NumberFieldStepper::new("Decrease")
                .absolute()
                .right(px(32.))
                .top(px(4.))
                .size(px(28.))
                .child("−");
            decrement.element = decrement
                .element
                .debug_selector(|| "overlay-decrement".into());
            let mut increment = NumberFieldStepper::new("Increase")
                .absolute()
                .right(px(4.))
                .top(px(4.))
                .size(px(28.))
                .child("+");
            increment.element = increment
                .element
                .debug_selector(|| "overlay-increment".into());
            div().p(px(20.)).child(
                NumberField::new("overlay-number", self.value)
                    .min(1.)
                    .max(2.)
                    .track_focus(&self.focus)
                    .disabled(self.disabled)
                    .group(group)
                    .input(NumberFieldInput::new().w(px(200.)).h(px(36.)).appearance(
                        move |observed, _, _| {
                            state.set(Some(observed));
                            TextInputAppearance::default()
                        },
                    ))
                    .decrement(decrement)
                    .increment(increment)
                    .on_change(cx.listener(|this, event: &NumberFieldChange, _, cx| {
                        this.value = event.value;
                        cx.notify();
                    })),
            )
        }
    }
    #[gpui::test]
    fn overlay_steppers_preserve_caller_position_bounds_and_native_focus(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| OverlayHarness {
            value: Some(1.),
            focus: cx.focus_handle(),
            disabled: false,
            state: Rc::new(std::cell::Cell::new(None)),
        });
        draw(cx);
        let group = cx.debug_bounds("overlay-group").unwrap();
        let decrement = cx.debug_bounds("overlay-decrement").unwrap();
        let increment = cx.debug_bounds("overlay-increment").unwrap();
        assert_eq!(increment.right(), group.right() - px(4.));
        assert_eq!(decrement.right(), increment.left());
        assert_eq!(increment.top(), group.top() + px(4.));
        cx.simulate_click(increment.center(), gpui::Modifiers::default());
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(2.));
        assert!(cx.update(|window, cx| view.read(cx).focus.is_focused(window)));
        cx.simulate_click(increment.center(), gpui::Modifiers::default());
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(2.));
        cx.simulate_click(decrement.center(), gpui::Modifiers::default());
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.value), Some(1.));
    }
    #[gpui::test]
    fn numeric_appearance_receives_shared_pointer_focus_and_disabled_state(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| OverlayHarness {
            value: Some(1.),
            focus: cx.focus_handle(),
            disabled: false,
            state: Rc::new(std::cell::Cell::new(None)),
        });
        draw(cx);
        let point =
            cx.debug_bounds("overlay-group").unwrap().origin + gpui::point(px(20.), px(18.));
        cx.simulate_mouse_move(point, None, gpui::Modifiers::default());
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.state.get().unwrap().hovered));
        cx.simulate_click(point, gpui::Modifiers::default());
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.state.get().unwrap().focused));
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        let state = view.read_with(cx, |view, _| view.state.get().unwrap());
        assert!(state.disabled && !state.hovered);
    }
}

#[cfg(test)]
mod scrub_input_tests {
    use super::*;
    use crate::test_support::{draw, key};
    use gpui::{Context, Render, TestAppContext, VisualTestContext};

    struct Example {
        value: Option<f64>,
        focus: FocusHandle,
        accept: bool,
        disabled: bool,
        visible: bool,
        changes: Vec<NumberFieldChange>,
        commits: Vec<NumberFieldChange>,
        errors: Vec<SharedString>,
    }
    impl Render for Example {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut root = div().p(px(20.));
            if self.visible {
                let mut field = NumberField::new("scrub-editor", self.value)
                    .w(px(120.))
                    .h(px(32.))
                    .track_focus(&self.focus)
                    .disabled(self.disabled)
                    .input_interaction(NumberFieldInputInteraction::ScrubThenEdit {
                        direction: Axis::Horizontal,
                        pixel_sensitivity: 1.,
                    })
                    .input(NumberFieldInput::new().w(px(120.)).h(px(32.)))
                    .on_change(cx.listener(|this, event: &NumberFieldChange, _, cx| {
                        this.changes.push(event.clone());
                        if this.accept {
                            this.value = event.value;
                        }
                        cx.notify();
                    }))
                    .on_value_committed(cx.listener(|this, event: &NumberFieldChange, _, cx| {
                        this.commits.push(event.clone());
                        cx.notify();
                    }));
                let error = cx.listener(|this, message: &SharedString, _, cx| {
                    this.errors.push(message.clone());
                    cx.notify();
                });
                field = field
                    .on_interaction_error(move |message, window, cx| error(message, window, cx));
                field.element = field.element.debug_selector(|| "scrub-input".into());
                root = root.child(field);
            }
            root
        }
    }
    fn frame(cx: &mut VisualTestContext) {
        draw(cx);
        cx.run_until_parked();
        draw(cx);
        cx.run_until_parked();
    }
    fn mount(
        cx: &mut TestAppContext,
        supported: bool,
    ) -> (Entity<Example>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Example {
            value: Some(12.),
            focus: cx.focus_handle(),
            accept: true,
            disabled: false,
            visible: true,
            changes: Vec::new(),
            commits: Vec::new(),
            errors: Vec::new(),
        });
        let handle = cx.update(|window, _| {
            window.activate_window();
            window.window_handle()
        });
        cx.cx
            .test_window(handle)
            .simulate_pointer_lock_support(supported);
        frame(cx);
        (view, cx)
    }
    fn press(cx: &mut VisualTestContext) -> Point<Pixels> {
        let bounds = cx.debug_bounds("scrub-input").unwrap();
        assert_eq!(bounds.size, size(px(120.), px(32.)));
        let p = bounds.center();
        cx.simulate_mouse_move(p, None, Modifiers::default());
        cx.simulate_mouse_down(p, MouseButton::Left, Modifiers::default());
        p
    }
    fn motion(cx: &mut VisualTestContext, dx: f32, dy: f32, modifiers: Modifiers) {
        cx.simulate_event(RelativeMouseMoveEvent {
            delta: point(px(dx), px(dy)),
            pressed_button: Some(MouseButton::Left),
            modifiers,
        });
    }
    #[gpui::test]
    fn no_motion_click_enters_selected_text_editing(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, true);
        let p = press(cx);
        assert!(cx.update(|window, _| window.pointer_lock().is_some()));
        cx.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
        frame(cx);
        assert!(cx.update(|window, _| window.pointer_lock().is_none()));
        cx.simulate_input("9");
        frame(cx);
        assert_eq!(view.read_with(cx, |v, _| v.value), Some(9.));
        key(cx, "escape");
        frame(cx);
        assert!(cx.update(|window, cx| !view.read(cx).focus.is_focused(window)));
    }
    #[gpui::test]
    fn cumulative_relative_motion_commits_once_and_rejection_stays_controlled(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = mount(cx, true);
        let p = press(cx);
        assert!(cx.update(|window, _| window.pointer_lock().is_some()));
        motion(cx, 0.4, 4., Modifiers::default());
        frame(cx);
        assert!(view.read_with(cx, |v, _| v.changes.is_empty()));
        motion(cx, 0.7, 0., Modifiers::default());
        frame(cx);
        assert_eq!(view.read_with(cx, |v, _| v.value), Some(13.));
        cx.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
        frame(cx);
        assert_eq!(view.read_with(cx, |v, _| v.commits.len()), 1);
        assert_eq!(
            view.read_with(cx, |v, _| v.commits[0].reason),
            NumberFieldChangeReason::Scrub
        );
        view.update(cx, |v, cx| {
            v.accept = false;
            v.changes.clear();
            v.commits.clear();
            cx.notify();
        });
        frame(cx);
        let p = press(cx);
        motion(cx, 10., 0., Modifiers::default());
        frame(cx);
        cx.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
        frame(cx);
        assert_eq!(view.read_with(cx, |v, _| v.value), Some(13.));
        assert!(view.read_with(cx, |v, _| v.commits.is_empty()));
    }
    #[gpui::test]
    fn disable_unmount_and_lock_loss_cancel_without_commit(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, true);
        press(cx);
        assert!(cx.update(|window, _| window.pointer_lock().is_some()));
        motion(cx, 2., 0., Modifiers::default());
        frame(cx);
        view.update(cx, |v, cx| {
            v.disabled = true;
            cx.notify();
        });
        frame(cx);
        assert!(cx.update(|window, _| window.pointer_lock().is_none()));
        assert!(view.read_with(cx, |v, _| v.commits.is_empty()));
        view.update(cx, |v, cx| {
            v.disabled = false;
            cx.notify();
        });
        frame(cx);
        press(cx);
        let handle = cx.update(|window, _| window.window_handle());
        cx.cx.test_window(handle).simulate_pointer_lock_loss();
        frame(cx);
        assert!(cx.update(|window, _| window.pointer_lock().is_none()));
        press(cx);
        view.update(cx, |v, cx| {
            v.visible = false;
            cx.notify();
        });
        frame(cx);
        assert!(cx.update(|window, _| window.pointer_lock().is_none()));
        assert!(view.read_with(cx, |v, _| v.commits.is_empty()));
    }
    #[gpui::test]
    fn unsupported_lock_is_explicit_and_never_becomes_bounded_scrub(cx: &mut TestAppContext) {
        let (view, cx) = mount(cx, false);
        let p = press(cx);
        cx.simulate_mouse_move(
            p + point(px(20.), px(0.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.simulate_mouse_up(p, MouseButton::Left, Modifiers::default());
        frame(cx);
        assert!(view.read_with(cx, |v, _| !v.errors.is_empty()));
        assert!(view.read_with(cx, |v, _| v.changes.is_empty()));
        assert!(cx.update(|window, _| window.pointer_lock().is_none()));
    }
    #[test]
    fn wrapping_preserves_inclusive_endpoints_and_normalizes_every_proposal() {
        let c = Constraints {
            min: Some(0.),
            max: Some(360.),
            step: 1.,
            small: 0.1,
            large: 10.,
            snap: false,
            range_behavior: NumberFieldRangeBehavior::Wrap,
        };
        for (value, expected) in [
            (0., 0.),
            (360., 360.),
            (361., 1.),
            (-1., 359.),
            (720., 0.),
            (721., 1.),
        ] {
            assert_eq!(c.normalize(value), expected);
        }
        assert_eq!(c.stepped(Some(360.), 1., Modifiers::default()), 1.);
        assert_eq!(c.stepped(Some(0.), -1., Modifiers::default()), 359.);
        assert!(
            std::panic::catch_unwind(|| Constraints { max: None, ..c }.validate(None)).is_err()
        );
    }
    #[test]
    fn virtual_cursor_wraps_both_axes_including_negative_coordinates() {
        assert_eq!(
            wrap_cursor(point(px(-1.), px(102.)), size(px(100.), px(100.))),
            point(px(99.), px(2.))
        );
    }
}
