use crate::{
    Button, Calendar, CalendarAppearance, CalendarChangeReason, CalendarDate, CalendarRange, CalendarValue,
    Popover, PopoverOpenChangeReason, PopoverPopup, PopoverPositioner, PopoverTrigger, PopupMotion,
};
use gpui::{
    App, AnyElement, Context, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement, Refineable, RenderOnce, StyleRefinement, Styled, Task, SharedString,
    Window,
};
use std::{rc::Rc, time::{Duration, Instant}};
use crate::popup::{InertContent, PopupExit, PopupFade, PopupFadeState, PopupPresence, PopupVisibility};

mod time;
pub use time::{
    TimeOfDay, InvalidTime, HourCycle, TimeRange, TimeSlot, time_slots, nearest_time_slot,
    format_time_duration, TimeField, TimeFieldOptions,
};

/// Controlled time mode. Dates and wall-clock times remain independently owned by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerTimeValue {
    None,
    Single(Option<TimeOfDay>),
    Range(Option<TimeRange>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerTimePart { Single, Start, End }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerLayout { Inline, Stacked, Auto }
/// Resolved, read-only geometry for the current picker subtree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatePickerLayoutFacts {
    pub layout: DatePickerLayout,
    pub available_width: gpui::Pixels,
}
/// Editable layout chrome applied after the component's base presentation.
#[derive(Default)]
pub struct DatePickerLayoutChrome {
    pub root: StyleRefinement,
    pub trigger: StyleRefinement,
    pub clear: StyleRefinement,
    pub time: StyleRefinement,
    pub separator: StyleRefinement,
}
type LayoutPresentation = Box<dyn FnOnce(DatePickerLayoutFacts, &mut Window, &mut App) -> DatePickerLayoutChrome>;
mod layout;
pub use layout::DatePickerAutoMetrics;
type TimeChange = Rc<dyn Fn(DatePickerTimeValue, &mut Window, &mut App)>;
type TimePresentation = Box<dyn FnMut(DatePickerTimePart, TimeField, &mut Window, &mut App) -> TimeField>;
type DurationPresentation = Box<dyn FnOnce(SharedString, &mut Window, &mut App) -> AnyElement>;
#[derive(Clone)]
struct TimeRules {
    value: DatePickerTimeValue,
    change: Option<TimeChange>,
}
impl TimeRules {
    fn requested(&self, part: DatePickerTimePart, time: TimeOfDay) -> Option<DatePickerTimeValue> {
        match (self.value, part) {
            (DatePickerTimeValue::Single(_), DatePickerTimePart::Single) => Some(DatePickerTimeValue::Single(Some(time))),
            (DatePickerTimeValue::Range(previous), DatePickerTimePart::Start) => {
                let end = previous.map_or_else(
                    || TimeOfDay::from_minutes((time.minutes() + 60).min(1439)).expect("clamped time is valid"),
                    |previous| previous.shifted_end(time),
                );
                TimeRange::new(time, end).ok().map(|range| DatePickerTimeValue::Range(Some(range)))
            }
            (DatePickerTimeValue::Range(previous), DatePickerTimePart::End) => {
                let start = previous.map_or_else(
                    || TimeOfDay::from_minutes(time.minutes().saturating_sub(60)).expect("subtracted time is valid"),
                    |previous| previous.start,
                );
                if time <= start { return None; }
                TimeRange::new(start, time).ok().map(|range| DatePickerTimeValue::Range(Some(range)))
            }
            _ => None,
        }
    }
    fn commit(&self, part: DatePickerTimePart, time: TimeOfDay, window: &mut Window, cx: &mut App) {
        if let Some(value) = self.requested(part, time) && let Some(change) = &self.change {
            change(value, window, cx);
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerSelectionBehavior {
    KeepOpen,
    Close,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePickerOpenChangeReason {
    Popover(PopoverOpenChangeReason),
    Selection,
}
/// A complete date range offered as a controlled picker shortcut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatePickerPreset {
    pub label: SharedString,
    pub range: CalendarRange,
}
impl DatePickerPreset {
    pub fn new(label: impl Into<SharedString>, range: CalendarRange) -> Self {
        assert!(range.end().is_some(), "DatePickerPreset requires a complete range");
        Self { label: label.into(), range }
    }
}
type PresetsPresentation = Box<dyn FnOnce(Calendar, Vec<Button>, &mut Window, &mut App) -> AnyElement>;
struct ClearPresence {
    presence: PopupPresence,
    visible: bool,
    fade: Option<PopupFadeState>,
}
impl ClearPresence {
    fn new() -> Self {
        Self { presence: PopupPresence::new(PopupVisibility::Hidden), visible: false, fade: None }
    }
    fn synchronize(&mut self, visible: bool, motion: Option<&PopupFade>, reduced: bool, now: Instant) -> (bool, bool, f32, bool) {
        let opacity = if visible && !self.presence.at(now).is_present() {
            motion.map_or(1., |motion| motion.initial_opacity)
        } else {
            self.fade.as_ref().map_or(if self.visible { 1. } else { 0. }, |fade| fade.value(now, reduced))
        };
        if self.visible != visible {
            self.fade = if reduced { None } else { motion.map(|motion| PopupFadeState::new(opacity, if visible { 1. } else { 0. }, if visible { motion.enter.clone() } else { motion.exit.clone() }, now)) };
            self.visible = visible;
        }
        let exit = if reduced { PopupExit::Immediate } else { motion.map_or(PopupExit::Immediate, |motion| PopupExit::Timed(motion.exit.duration)) };
        let visibility = if visible { PopupVisibility::Visible } else { PopupVisibility::Hidden };
        self.presence = if reduced || motion.is_none() { self.fade = None; PopupPresence::new(visibility) } else { self.presence.with_visibility(visibility, exit, now) };
        let opacity = self.fade.as_ref().map_or(if visible { 1. } else { 0. }, |fade| fade.value(now, reduced));
        let animating = !reduced && self.fade.as_ref().is_some_and(|fade| !fade.finished(now));
        (self.presence.is_present(), self.presence.is_interactive(), opacity, animating)
    }
}
type CalendarPresentation = Box<dyn FnOnce(Calendar, &mut Window, &mut App) -> Calendar>;
type DateChange = Rc<dyn Fn(CalendarValue, CalendarChangeReason, &mut Window, &mut App)>;
type MonthChange = Rc<dyn Fn(CalendarDate, &mut Window, &mut App)>;
type OpenChange = Rc<dyn Fn(bool, DatePickerOpenChangeReason, &mut Window, &mut App)>;
struct Runtime {
    committed: CalendarValue,
    draft: Option<CalendarValue>,
    open: bool,
    focus: FocusHandle,
    pending: Option<Task<()>>,
    clear: ClearPresence,
}
impl Runtime {
    fn close_after(&mut self, delay: Duration, change: Option<OpenChange>, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = None;
        let Some(change) = change else { return; };
        if delay.is_zero() {
            change(false, DatePickerOpenChangeReason::Selection, window, cx);
            return;
        }
        self.pending = Some(cx.spawn_in(window, async move |state, cx| {
            cx.background_executor().timer(delay).await;
            let _ = state.update_in(cx, |state, window, cx| {
                state.pending = None;
                if state.open {
                    change(false, DatePickerOpenChangeReason::Selection, window, cx);
                }
            });
        }));
    }
}
struct Prepared {
    state: gpui::Entity<Runtime>,
    clear: Option<(bool, bool, f32, bool)>,
}
/// A controlled date picker using the shared native popup and calendar rules.
#[derive(IntoElement)]
pub struct DatePicker {
    selection_behavior: DatePickerSelectionBehavior,
    id: ElementId,
    value: CalendarValue,
    time_value: DatePickerTimeValue,
    time_options: Option<TimeFieldOptions>,
    time_change: Option<TimeChange>,
    time_presentation: Option<TimePresentation>,
    duration_presentation: Option<DurationPresentation>,
    time_content_style: StyleRefinement,
    layout: DatePickerLayout,
    auto_metrics: Option<DatePickerAutoMetrics>,
    layout_presentation: Option<LayoutPresentation>,
    month: CalendarDate,
    today: CalendarDate,
    open: bool,
    trigger: Button,
    clear_button: Option<Button>,
    clear_motion: Option<PopupFade>,
    presets: Vec<(DatePickerPreset, Button)>,
    presets_presentation: Option<PresetsPresentation>,
    calendar_configuration: Option<CalendarPresentation>,
    trigger_layer: Option<AnyElement>,
    acknowledgement: Duration,
    appearance: CalendarAppearance,
    calendar_presentation: Option<CalendarPresentation>,
    popup: StyleRefinement,
    style: StyleRefinement,
    positioner: PopoverPositioner,
    motion: Option<PopupMotion>,
    motion_axes: crate::PopupMotionAxes,
    change: Option<DateChange>,
    month_change: Option<MonthChange>,
    open_change: Option<OpenChange>,
    disabled: bool,
    min: Option<CalendarDate>,
    max: Option<CalendarDate>,
}
impl DatePicker {
    pub fn new(
        id: impl Into<ElementId>,
        selected: Option<CalendarDate>,
        month: CalendarDate,
        today: CalendarDate,
        open: bool,
        trigger: Button,
    ) -> Self {
        Self::new_value(id, CalendarValue::Single(selected), month, today, open, trigger)
    }
    /// Creates a controlled single-date or date-range picker.
    pub fn new_value(
        id: impl Into<ElementId>,
        value: CalendarValue,
        month: CalendarDate,
        today: CalendarDate,
        open: bool,
        trigger: Button,
    ) -> Self {
        Self {
            selection_behavior: DatePickerSelectionBehavior::KeepOpen,
            id: id.into(),
            value,
            time_value: DatePickerTimeValue::None,
            time_options: None,
            time_change: None,
            time_presentation: None,
            duration_presentation: None,
            time_content_style: StyleRefinement::default(),
            layout: DatePickerLayout::Inline,
            auto_metrics: None,
            layout_presentation: None,
            month,
            today,
            open,
            trigger,
            clear_button: None,
            clear_motion: None,
            presets: Vec::new(),
            presets_presentation: None,
            calendar_configuration: None,
            trigger_layer: None,
            acknowledgement: Duration::ZERO,
            appearance: CalendarAppearance::default(),
            calendar_presentation: None,
            popup: StyleRefinement::default(),
            style: StyleRefinement::default(),
            positioner: PopoverPositioner::new(),
            motion: None,
            motion_axes: crate::PopupMotionAxes::Both,
            change: None,
            month_change: None,
            open_change: None,
            disabled: false,
            min: None,
            max: None,
        }
    }
    /// Enables controlled time fields. The picker derives end-time constraints from the start value.
    pub fn time_value(mut self, value: DatePickerTimeValue, options: TimeFieldOptions) -> Self {
        assert!(options.after.is_none(), "DatePicker derives time constraints; TimeFieldOptions.after must be None");
        assert!(options.step_minutes > 0, "DatePicker time step must be positive");
        self.time_value = value;
        self.time_options = Some(options);
        self
    }
    pub fn on_time_change(mut self, change: impl Fn(DatePickerTimeValue, &mut Window, &mut App) + 'static) -> Self {
        self.time_change = Some(Rc::new(change));
        self
    }
    pub fn time_presentation(mut self, render: impl FnMut(DatePickerTimePart, TimeField, &mut Window, &mut App) -> TimeField + 'static) -> Self {
        self.time_presentation = Some(Box::new(render));
        self
    }
    pub fn duration_presentation(mut self, render: impl FnOnce(SharedString, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.duration_presentation = Some(Box::new(render));
        self
    }
    pub fn time_content_style(mut self, style: StyleRefinement) -> Self {
        self.time_content_style = style;
        self
    }
    /// Supplies full border-box measurements without changing the chosen layout mode.
    pub fn auto_layout(mut self, metrics: DatePickerAutoMetrics) -> Self {
        metrics.validate();
        self.auto_metrics = Some(metrics);
        self
    }
    pub fn layout_presentation(mut self, render: impl FnOnce(DatePickerLayoutFacts, &mut Window, &mut App) -> DatePickerLayoutChrome + 'static) -> Self {
        self.layout_presentation = Some(Box::new(render));
        self
    }
    pub fn layout(mut self, layout: DatePickerLayout) -> Self {
        self.layout = layout;
        self
    }
    /// Adds a range shortcut while the picker retains selection and cancellation rules.
    pub fn preset(mut self, preset: DatePickerPreset, button: Button) -> Self {
        assert!(matches!(self.value, CalendarValue::Range(_)), "DatePicker presets require range selection");
        assert!(preset.range.end().is_some(), "DatePickerPreset requires a complete range");
        self.presets.push((preset, button));
        self
    }
    pub fn presets_presentation(mut self, render: impl FnOnce(Calendar, Vec<Button>, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.presets_presentation = Some(Box::new(render));
        self
    }
    /// Configures calendar constraints independently from its visual presentation.
    pub fn calendar_configuration(mut self, configure: impl FnOnce(Calendar, &mut Window, &mut App) -> Calendar + 'static) -> Self {
        self.calendar_configuration = Some(Box::new(configure));
        self
    }
    pub fn clear_motion(mut self, motion: PopupFade) -> Self {
        self.clear_motion = Some(motion);
        self
    }
    /// Places an independently focusable clear control beside the trigger.
    pub fn clear_button(mut self, button: Button) -> Self {
        self.clear_button = Some(button);
        self
    }
    /// Supplies a noninteractive visual layer behind the trigger and clear control.
    pub fn trigger_layer(mut self, layer: impl IntoElement) -> Self {
        self.trigger_layer = Some(layer.into_any_element());
        self
    }
    /// Keeps a committed selection visible before requesting a close.
    pub fn selection_acknowledgement(mut self, duration: Duration) -> Self {
        self.acknowledgement = duration;
        self
    }
    pub fn selection_behavior(mut self, behavior: DatePickerSelectionBehavior) -> Self {
        self.selection_behavior = behavior;
        self
    }
    /// Decorates the prepared native calendar while retaining its controlled input callbacks.
    pub fn calendar_presentation(
        mut self,
        render: impl FnOnce(Calendar, &mut Window, &mut App) -> Calendar + 'static,
    ) -> Self {
        self.calendar_presentation = Some(Box::new(render));
        self
    }
    pub fn calendar_appearance(mut self, appearance: CalendarAppearance) -> Self {
        self.appearance = appearance;
        self
    }
    pub fn popup_style(mut self, style: StyleRefinement) -> Self {
        self.popup = style;
        self
    }
    pub fn positioner(mut self, positioner: PopoverPositioner) -> Self {
        self.positioner = positioner;
        self
    }
    pub fn motion_axes(mut self, axes: crate::PopupMotionAxes) -> Self {
        self.motion_axes = axes;
        self
    }
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.motion = Some(motion);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn min_date(mut self, date: CalendarDate) -> Self {
        self.min = Some(date);
        self
    }
    pub fn max_date(mut self, date: CalendarDate) -> Self {
        self.max = Some(date);
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(Option<CalendarDate>, CalendarChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        assert!(matches!(self.value, CalendarValue::Single(_)), "on_change requires a single-date picker; use on_value_change for ranges");
        self.change = Some(Rc::new(move |value, reason, window, cx| {
            let CalendarValue::Single(date) = value else { unreachable!("single-date callback received a range") };
            change(date, reason, window, cx);
        }));
        self
    }
    /// Reports committed values. An unfinished range remains a transient calendar draft.
    pub fn on_value_change(
        mut self,
        change: impl Fn(CalendarValue, CalendarChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    pub fn on_month_change(
        mut self,
        change: impl Fn(CalendarDate, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.month_change = Some(Rc::new(change));
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, DatePickerOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.open_change = Some(Rc::new(change));
        self
    }
}
impl Styled for DatePicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl DatePicker {
    fn prepare(&self, window: &mut Window, cx: &mut App) -> Prepared {
        let state = window.use_keyed_state((self.id.clone(), "date-picker-state"), cx, |_, cx| Runtime {
            committed: self.value, draft: None, open: self.open,
            focus: cx.focus_handle(), pending: None, clear: ClearPresence::new(),
        });
        state.update(cx, |runtime, _| {
            if runtime.committed != self.value || runtime.open != self.open || self.disabled {
                runtime.draft = None;
                runtime.pending = None;
            }
            runtime.committed = self.value;
            runtime.open = self.open;
        });
        let clear = if self.clear_button.is_some() {
            let has_date = match self.value { CalendarValue::Single(date) => date.is_some(), CalendarValue::Range(range) => range.is_some() };
            let has_time = match self.time_value { DatePickerTimeValue::None => false, DatePickerTimeValue::Single(time) => time.is_some(), DatePickerTimeValue::Range(range) => range.is_some() };
            let reduced = cx.reduce_motion();
            Some(state.update(cx, |runtime, _| runtime.clear.synchronize(has_date || has_time, self.clear_motion.as_ref(), reduced, Instant::now())))
        } else { None };
        if clear.is_some_and(|sample| sample.3) { window.request_animation_frame(); }
        Prepared { state, clear }
    }
    fn render_prepared(mut self, prepared: Prepared, facts: DatePickerLayoutFacts, window: &mut Window, cx: &mut App) -> AnyElement {
        let mut separator_style = StyleRefinement::default();
        if let Some(presentation) = self.layout_presentation.take() {
            let chrome = presentation(facts, window, cx);
            self.style.refine(&chrome.root);
            self.trigger.style().refine(&chrome.trigger);
            if let Some(clear) = &mut self.clear_button { clear.style().refine(&chrome.clear); }
            self.time_content_style.refine(&chrome.time);
            separator_style = chrome.separator;
        }
        let state = prepared.state;
        let focus = state.read(cx).focus.clone();
        let displayed = state.read(cx).draft.unwrap_or(self.value);
        let change = self.change.clone();
        let selection_behavior = self.selection_behavior;
        let close = self.open_change.clone();
        let acknowledgement = self.acknowledgement;
        let selected = state.clone();
        let mut calendar = Calendar::new(
            (self.id.clone(), "calendar"), displayed, self.month, self.today,
        )
        .appearance(self.appearance)
        .disabled(self.disabled)
        .on_change(move |value, reason, window, cx| {
            if matches!(value, CalendarValue::Range(Some(range)) if range.end().is_none()) {
                selected.update(cx, |runtime, cx| {
                    runtime.pending = None;
                    runtime.draft = Some(value);
                    cx.notify();
                });
                return;
            }
            selected.update(cx, |runtime, cx| { runtime.draft = None; runtime.pending = None; runtime.committed = value; cx.notify(); });
            if let Some(change) = &change { change(value, reason, window, cx); }
            if selection_behavior == DatePickerSelectionBehavior::Close {
                selected.update(cx, |runtime, cx| runtime.close_after(acknowledgement, close.clone(), window, cx));
            }
        });
        if matches!(self.value, CalendarValue::Range(_)) {
            let cancel = state.clone();
            calendar = calendar.restart_range_on_select().on_range_cancel(move |_, _, cx| {
                cancel.update(cx, |runtime, cx| {
                    runtime.draft = None;
                    runtime.pending = None;
                    cx.notify();
                });
            });
        }
        if let Some(min) = self.min {
            calendar = calendar.min_date(min);
        }
        if let Some(max) = self.max {
            calendar = calendar.max_date(max);
        }
        if let Some(change) = self.month_change.clone() {
            calendar = calendar.on_month_change(move |month, window, cx| change(month, window, cx));
        }
        if let Some(configuration) = self.calendar_configuration {
            calendar = configuration(calendar, window, cx);
        }
        if let Some(presentation) = self.calendar_presentation {
            calendar = presentation(calendar, window, cx);
        }
        let mut presets = Vec::with_capacity(self.presets.len());
        for (preset, button) in self.presets {
            let state = state.clone();
            let change = self.change.clone();
            let month_change = self.month_change.clone();
            let selected = self.value == CalendarValue::Range(Some(preset.range));
            presets.push(button.accessibility_label(preset.label).pressed(Some(selected)).disabled(self.disabled).on_click(move |event, window, cx| {
                state.update(cx, |runtime, cx| { runtime.draft = None; runtime.pending = None; cx.notify(); });
                let reason = if matches!(event, gpui::ClickEvent::Keyboard(_)) { CalendarChangeReason::Keyboard } else { CalendarChangeReason::Pointer };
                if let Some(change) = &change { change(CalendarValue::Range(Some(preset.range)), reason, window, cx); }
                if let Some(change) = &month_change { change(preset.range.start(), window, cx); }
            }));
        }
        let content = if let Some(presentation) = self.presets_presentation {
            presentation(calendar, presets, window, cx)
        } else if presets.is_empty() {
            calendar.into_any_element()
        } else {
            gpui::div().child(calendar).children(presets).into_any_element()
        };
        let mut popup = PopoverPopup::new((self.id.clone(), "popup"))
            .accessibility_label("Choose a date")
            .child(content);
        popup.style().refine(&self.popup);
        let trigger = self
            .trigger
            .disabled(self.disabled)
            .has_popup(Some(gpui::accesskit::HasPopup::Dialog))
            .expanded(self.open);
        let mut root = Popover::new(self.id.clone(), self.open)
            .trigger_focus(focus.clone())
            .trigger(PopoverTrigger::from(trigger))
            .positioner(self.positioner)
            .motion_axes(self.motion_axes)
            .popup(popup);
        if let Some(motion) = self.motion {
            root = root.motion(motion);
        }
        if let Some(change) = self.open_change.clone() {
            let dismiss = state.clone();
            root = root.on_open_change(move |open, reason, window, cx| {
                dismiss.update(cx, |runtime, cx| { runtime.pending = None; runtime.draft = None; cx.notify(); });
                change(
                    open,
                    DatePickerOpenChangeReason::Popover(reason),
                    window,
                    cx,
                )
            });
        }
        let mut duration = if let DatePickerTimeValue::Range(Some(range)) = self.time_value && range.end > range.start {
            let label: SharedString = format_time_duration(range.end.minutes() - range.start.minutes()).into();
            Some(if let Some(presentation) = self.duration_presentation { presentation(label, window, cx) } else { gpui::div().child(label).into_any_element() })
        } else { None };
        let mut time_fields = Vec::new();
        if let Some(options) = self.time_options {
            let rules = TimeRules { value: self.time_value, change: self.time_change.clone() };
            let mut presentation = self.time_presentation;
            let parts = match self.time_value {
                DatePickerTimeValue::None => Vec::new(),
                DatePickerTimeValue::Single(value) => vec![(DatePickerTimePart::Single, value, options)],
                DatePickerTimeValue::Range(value) => {
                    let start = value.map(|value| value.start);
                    let end = value.map(|value| value.end);
                    let after = start.unwrap_or_else(|| TimeOfDay::from_minutes(options.initial_reference.minutes() - options.initial_reference.minutes() % options.step_minutes).expect("rounded time is valid"));
                    let reference = TimeOfDay::from_minutes((start.unwrap_or(options.initial_reference).minutes() + 60).min(1439)).expect("clamped reference is valid");
                    vec![
                        (DatePickerTimePart::Start, start, options),
                        (DatePickerTimePart::End, end, TimeFieldOptions { after: Some(after), initial_reference: reference, ..options }),
                    ]
                }
            };
            for (part, value, options) in parts {
                let rules = rules.clone();
                let (key, label, placeholder) = match part {
                    DatePickerTimePart::Single => ("time", "Time", "Time"),
                    DatePickerTimePart::Start => ("start-time", "Start time", "Start"),
                    DatePickerTimePart::End => ("end-time", "End time", "End"),
                };
                let mut field = TimeField::new((self.id.clone(), key), value, options)
                    .disabled(self.disabled).accessibility_label(label).placeholder(placeholder)
                    .on_commit(move |value, window, cx| rules.commit(part, value, window, cx));
                if part == DatePickerTimePart::End && let Some(suffix) = duration.take() {
                    field = field.content_suffix(suffix);
                }
                if let Some(presentation) = &mut presentation { field = presentation(part, field, window, cx); }
                time_fields.push(field);
            }
        }
        let mut time_content = gpui::div().flex().items_center().children(time_fields);
        time_content.style().refine(&self.time_content_style);
        let mut clear_content = None;
        if let Some(clear) = self.clear_button {
            let (present, interactive, opacity, _) = prepared.clear.expect("prepared clear button must retain its presence sample");
            let change = self.change;
            let time_change = self.time_change;
            let empty = match self.value { CalendarValue::Single(_) => CalendarValue::Single(None), CalendarValue::Range(_) => CalendarValue::Range(None) };
            let empty_time = match self.time_value { DatePickerTimeValue::None => DatePickerTimeValue::None, DatePickerTimeValue::Single(_) => DatePickerTimeValue::Single(None), DatePickerTimeValue::Range(_) => DatePickerTimeValue::Range(None) };
            let clear = clear.disabled(self.disabled).on_click(move |event, window, cx| {
                state.update(cx, |runtime, cx| { runtime.pending = None; runtime.draft = None; cx.notify(); });
                if let Some(change) = &change {
                    let reason = if matches!(event, gpui::ClickEvent::Keyboard(_)) { CalendarChangeReason::Keyboard } else { CalendarChangeReason::Pointer };
                    change(empty, reason, window, cx);
                }
                if empty_time != DatePickerTimeValue::None && let Some(change) = &time_change { change(empty_time, window, cx); }
                focus.focus(window, cx);
            }).opacity(opacity);
            if present {
                clear_content = Some(if interactive { clear.into_any_element() } else { InertContent { child: clear.into_any_element() }.into_any_element() });
            }
        }
        if self.time_value != DatePickerTimeValue::None {
            let layout = self.layout;
            let mut separator = gpui::div();
            separator.style().refine(&separator_style);
            let separator = InertContent { child: separator.into_any_element() };
            if let Some(clear) = clear_content { root = root.trigger_suffix(clear); }
            root = root.trigger_frame_with_suffix(move |trigger, clear_content| match layout {
                DatePickerLayout::Inline => gpui::div().flex().items_center().child(trigger).child(separator).child(time_content).children(clear_content),
                DatePickerLayout::Stacked => gpui::div().flex().flex_col()
                    .child(gpui::div().flex().items_center().child(trigger).children(clear_content))
                    .child(separator).child(time_content),
                DatePickerLayout::Auto => unreachable!("auto DatePicker layout must be resolved before rendering"),
            });
        } else if let Some(clear) = clear_content {
            root = root.trigger_suffix(clear);
        }
        if let Some(layer) = self.trigger_layer {
            let mut wrapper = gpui::div().relative().flex().items_center()
                .child(gpui::div().absolute().inset_0().pointer_events(false).child(layer))
                .child(root);
            wrapper.style().refine(&self.style);
            wrapper.into_any_element()
        } else {
            root.style().refine(&self.style);
            root.into_any_element()
        }
    }
}
impl RenderOnce for DatePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let prepared = self.prepare(window, cx);
        if self.layout == DatePickerLayout::Auto {
            let metrics = self.auto_metrics.expect("DatePicker Auto requires explicit presentation metrics");
            let clear_present = prepared.clear.is_some_and(|sample| sample.0);
            let style = self.style.clone();
            layout::AutoDatePicker { picker: Some(self), prepared: Some(prepared), metrics, clear_present, style }.into_any_element()
        } else {
            let facts = DatePickerLayoutFacts { layout: self.layout, available_width: gpui::px(0.) };
            window.with_element_context(facts, |window| gpui::ElementContextScope::new(facts, self.render_prepared(prepared, facts, window, cx)).into_any_element())
        }
    }
}
#[cfg(test)]
mod tests;
