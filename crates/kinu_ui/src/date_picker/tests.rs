use super::*;
use crate::test_support::{draw, key};
use gpui::{Context, Render, TestAppContext};
fn date(day: u32) -> CalendarDate {
    CalendarDate::from_ymd_opt(2026, 11, day).unwrap()
}
struct Harness {
    open: bool,
    value: Option<CalendarDate>,
    month: CalendarDate,
    changes: usize,
    requests: Vec<DatePickerOpenChangeReason>,
    behavior: DatePickerSelectionBehavior,
    decorated: Option<Rc<std::cell::Cell<bool>>>,
}
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let value = cx.listener(|this, date: &Option<CalendarDate>, _, cx| {
            this.value = *date;
            this.changes += 1;
            cx.notify();
        });
        let open = cx.listener(
            |this, request: &(bool, DatePickerOpenChangeReason), _, cx| {
                this.open = request.0;
                this.requests.push(request.1);
                cx.notify();
            },
        );
        let month = cx.listener(|this, date: &CalendarDate, _, cx| {
            this.month = *date;
            cx.notify();
        });
        let picker = DatePicker::new(
            "picker",
            self.value,
            self.month,
            date(10),
            self.open,
            Button::new("trigger")
                .accessibility_label("Pick a date")
                .child("Pick a date"),
        )
        .selection_behavior(self.behavior)
        .on_change(move |date, _, window, cx| value(&date, window, cx))
        .on_month_change(move |date, window, cx| month(&date, window, cx))
        .on_open_change(move |value, reason, window, cx| open(&(value, reason), window, cx));
        if let Some(called) = self.decorated.clone() {
            picker.calendar_presentation(move |calendar, _, _| {
                called.set(true);
                calendar.header_layout(crate::CalendarHeaderLayout::Trailing)
            })
        } else {
            picker
        }
    }
}
#[gpui::test]
fn opening_and_escape_use_shared_popup_focus_and_controlled_requests(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        open: false,
        value: None,
        month: date(1),
        changes: 0,
        requests: Vec::new(),
        behavior: DatePickerSelectionBehavior::Close,
        decorated: None,
    });
    cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
        window.focus_next(cx);
    });
    key(cx, "enter");
    assert!(view.read_with(cx, |v, _| v.open));
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, cx| {
        crate::calendar::tests::activate(
            window,
            cx,
            "Tuesday, November 10, 2026",
            gpui::accesskit::Action::Click,
        )
    });
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.open));
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(date(10)));
    assert_eq!(view.read_with(cx, |v, _| v.changes), 1);
    assert!(view.read_with(cx, |v, _| {
        v.requests.contains(&DatePickerOpenChangeReason::Selection)
    }));
    key(cx, "enter");
    assert!(view.read_with(cx, |v, _| v.open));
    key(cx, "escape");
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.open));
    assert_eq!(view.read_with(cx, |v, _| v.changes), 1);
    assert_eq!(
        view.read_with(cx, |v, _| v.requests.first().copied()),
        Some(DatePickerOpenChangeReason::Popover(
            PopoverOpenChangeReason::TriggerPress
        ))
    );
}

#[gpui::test]
fn selection_keeps_popup_open_when_using_reference_behavior(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        open: true,
        value: None,
        month: date(1),
        changes: 0,
        requests: Vec::new(),
        behavior: DatePickerSelectionBehavior::KeepOpen,
        decorated: None,
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, cx| {
        crate::calendar::tests::activate(
            window,
            cx,
            "Tuesday, November 10, 2026",
            gpui::accesskit::Action::Click,
        )
    });
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.open));
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(date(10)));
    assert_eq!(view.read_with(cx, |v, _| v.changes), 1);
    assert!(view.read_with(cx, |v, _| {
        !v.requests.contains(&DatePickerOpenChangeReason::Selection)
    }));
}

#[gpui::test]
fn calendar_presentation_retains_native_selection_and_controlled_callbacks(cx: &mut TestAppContext) {
    let called = Rc::new(std::cell::Cell::new(false));
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        open: true, value: None, month: date(1), changes: 0,
        requests: Vec::new(), behavior: DatePickerSelectionBehavior::KeepOpen,
        decorated: Some(called.clone()),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    assert!(called.get());
    cx.update(|window, cx| crate::calendar::tests::activate(
        window, cx, "Tuesday, November 10, 2026", gpui::accesskit::Action::Click,
    ));
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.value), Some(date(10)));
    assert_eq!(view.read_with(cx, |view, _| view.changes), 1);
    assert!(view.read_with(cx, |view, _| view.open));
}

struct RangeHarness {
    visible: bool,
    delay: Duration,
    value: CalendarValue,
    open: bool,
    behavior: DatePickerSelectionBehavior,
    changes: Vec<CalendarValue>,
    reasons: Vec<CalendarChangeReason>,
    requests: Vec<DatePickerOpenChangeReason>,
}
impl Render for RangeHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.visible { return gpui::div().into_any_element(); }
        let change = cx.listener(|this, value: &(CalendarValue, CalendarChangeReason), _, cx| {
            this.value = value.0;
            this.changes.push(value.0);
            this.reasons.push(value.1);
            cx.notify();
        });
        let open = cx.listener(|this, request: &(bool, DatePickerOpenChangeReason), _, cx| {
            this.open = request.0;
            this.requests.push(request.1);
            cx.notify();
        });
        DatePicker::new_value("range-picker", self.value, date(1), date(10), self.open,
            Button::new("range-trigger").accessibility_label("Pick dates").child("Pick dates"))
            .selection_behavior(self.behavior)
            .selection_acknowledgement(self.delay)
            .clear_button(Button::new("clear").accessibility_label("Clear dates").child("Clear"))
            .clear_motion(crate::popup::PopupFade {
                enter: gpui::Animation::new(Duration::from_millis(200)),
                exit: gpui::Animation::new(Duration::from_millis(200)),
                initial_opacity: 0.,
            })
            .on_value_change(move |value, reason, window, cx| change(&(value, reason), window, cx))
            .on_open_change(move |value, reason, window, cx| open(&(value, reason), window, cx))
            .into_any_element()
    }
}
fn pick(cx: &mut gpui::VisualTestContext, label: &str) {
    cx.update(|window, cx| crate::calendar::tests::activate(window, cx, label, gpui::accesskit::Action::Click));
    draw(cx);
}
#[gpui::test]
fn range_closes_only_after_the_second_selection(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| RangeHarness {
        visible: true,
        delay: Duration::ZERO,
        value: CalendarValue::Range(None), open: true,
        behavior: DatePickerSelectionBehavior::Close, changes: Vec::new(), reasons: Vec::new(), requests: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    pick(cx, "Thursday, November 12, 2026");
    assert_eq!(view.read_with(cx, |v, _| v.value), CalendarValue::Range(None));
    assert!(view.read_with(cx, |v, _| v.changes.is_empty()));
    assert!(view.read_with(cx, |v, _| v.open && v.requests.is_empty()));
    pick(cx, "Tuesday, November 10, 2026");
    assert_eq!(view.read_with(cx, |v, _| v.value), CalendarValue::Range(Some(crate::CalendarRange::new(date(10), Some(date(12))))));
    assert!(view.read_with(cx, |v, _| !v.open && v.changes.len() == 1 && v.requests == [DatePickerOpenChangeReason::Selection]));
}
#[gpui::test]
fn range_cancellation_restores_shared_endpoint_without_closing(cx: &mut TestAppContext) {
    let original = CalendarValue::Range(Some(crate::CalendarRange::new(date(8), Some(date(12)))));
    let (view, cx) = cx.add_window_view(|_, _| RangeHarness {
        visible: true,
        delay: Duration::ZERO,
        value: original, open: true, behavior: DatePickerSelectionBehavior::Close,
        changes: Vec::new(), reasons: Vec::new(), requests: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    pick(cx, "Sunday, November 8, 2026");
    key(cx, "escape");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value), original);
    assert!(view.read_with(cx, |v, _| v.open && v.requests.is_empty() && v.changes.is_empty()));
    key(cx, "escape");
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.open));
    assert_eq!(view.read_with(cx, |v, _| v.changes.len()), 0);
}
#[gpui::test]
fn completed_range_can_remain_open(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| RangeHarness {
        visible: true,
        delay: Duration::ZERO,
        value: CalendarValue::Range(None), open: true,
        behavior: DatePickerSelectionBehavior::KeepOpen, changes: Vec::new(), reasons: Vec::new(), requests: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    pick(cx, "Tuesday, November 10, 2026");
    pick(cx, "Thursday, November 12, 2026");
    assert!(view.read_with(cx, |v, _| v.open && v.requests.is_empty() && v.changes.len() == 1));
}

fn advance(cx: &mut gpui::VisualTestContext, duration: Duration) {
    cx.run_until_parked();
    cx.executor().advance_clock(duration);
    cx.run_until_parked();
    draw(cx);
}
#[gpui::test]
fn completed_selection_acknowledges_before_closing(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| RangeHarness {
        visible: true,
        delay: Duration::from_millis(200), value: CalendarValue::Single(None), open: true,
        behavior: DatePickerSelectionBehavior::Close, changes: Vec::new(), reasons: Vec::new(), requests: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    pick(cx, "Tuesday, November 10, 2026");
    assert!(view.read_with(cx, |v, _| v.open && v.changes.len() == 1));
    advance(cx, Duration::from_millis(199));
    assert!(view.read_with(cx, |v, _| v.open));
    advance(cx, Duration::from_millis(1));
    assert!(view.read_with(cx, |v, _| !v.open && v.requests == [DatePickerOpenChangeReason::Selection]));
}
#[gpui::test]
fn external_close_and_reopen_cancel_previous_acknowledgement(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| RangeHarness {
        visible: true,
        delay: Duration::from_millis(200), value: CalendarValue::Single(None), open: true,
        behavior: DatePickerSelectionBehavior::Close, changes: Vec::new(), reasons: Vec::new(), requests: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    pick(cx, "Tuesday, November 10, 2026");
    view.update(cx, |v, cx| { v.open = false; cx.notify(); });
    draw(cx);
    view.update(cx, |v, cx| { v.open = true; cx.notify(); });
    draw(cx);
    advance(cx, Duration::from_millis(300));
    assert!(view.read_with(cx, |v, _| v.open && v.requests.is_empty()));
}
#[gpui::test]
fn clear_resets_controlled_value_and_cancels_pending_close(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| RangeHarness {
        visible: true,
        delay: Duration::from_millis(200), value: CalendarValue::Single(None), open: true,
        behavior: DatePickerSelectionBehavior::Close, changes: Vec::new(), reasons: Vec::new(), requests: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    pick(cx, "Tuesday, November 10, 2026");
    pick(cx, "Clear dates");
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        assert!(!tree["nodes"].as_object().unwrap().values().any(|node| node["aria"]["label"] == "Clear dates"), "closing clear must leave the accessibility tree immediately");
    });
    advance(cx, Duration::from_millis(300));
    assert_eq!(view.read_with(cx, |v, _| v.value), CalendarValue::Single(None));
    view.read_with(cx, |v, _| assert!(v.open && v.requests.is_empty() && v.changes.len() == 2,
        "clear state: open={}, requests={:?}, changes={:?}", v.open, v.requests, v.changes));
}
#[gpui::test]
fn removing_picker_cancels_pending_acknowledgement(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| RangeHarness {
        visible: true, delay: Duration::from_millis(200), value: CalendarValue::Single(None), open: true,
        behavior: DatePickerSelectionBehavior::Close, changes: Vec::new(), reasons: Vec::new(), requests: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    pick(cx, "Tuesday, November 10, 2026");
    view.update(cx, |v, cx| { v.visible = false; cx.notify(); });
    draw(cx);
    advance(cx, Duration::from_millis(300));
    assert!(view.read_with(cx, |v, _| v.requests.is_empty()));
}

#[test]
#[should_panic(expected = "on_change requires a single-date picker")]
fn single_callback_rejects_range_values() {
    DatePicker::new_value("range-adapter", CalendarValue::Range(None), date(1), date(10), false,
        Button::new("trigger").child("Dates"))
        .on_change(|_, _, _, _| {});
}
#[gpui::test]
fn keyboard_clear_reports_keyboard_reason_and_restores_trigger_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| RangeHarness {
        visible: true, delay: Duration::ZERO, value: CalendarValue::Single(Some(date(10))), open: false,
        behavior: DatePickerSelectionBehavior::Close, changes: Vec::new(), reasons: Vec::new(), requests: Vec::new(),
    });
    let trigger = cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
        window.blur(cx);
        window.focus_next(cx);
        window.focused(cx).expect("trigger is the first tab stop")
    });
    draw(cx);
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    cx.update(|window, _| assert!(!trigger.is_focused(window)));
    key(cx, "space");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value), CalendarValue::Single(None));
    assert_eq!(view.read_with(cx, |v, _| v.reasons.clone()), [CalendarChangeReason::Keyboard]);
    assert!(view.read_with(cx, |v, _| !v.open && v.requests.is_empty()));
    cx.update(|window, _| assert!(trigger.is_focused(window)));
}

struct PresetHarness {
    value: CalendarValue,
    month: CalendarDate,
    open: bool,
    changes: Vec<CalendarValue>,
    requests: Vec<DatePickerOpenChangeReason>,
}
impl Render for PresetHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, value: &CalendarValue, _, cx| {
            this.value = *value;
            this.changes.push(*value);
            cx.notify();
        });
        let month = cx.listener(|this, month: &CalendarDate, _, cx| {
            this.month = *month;
            cx.notify();
        });
        let open = cx.listener(|this, request: &(bool, DatePickerOpenChangeReason), _, cx| {
            this.open = request.0;
            this.requests.push(request.1);
            cx.notify();
        });
        let start = CalendarDate::from_ymd_opt(2026, 12, 2).unwrap();
        let end = CalendarDate::from_ymd_opt(2026, 12, 5).unwrap();
        DatePicker::new_value("presets-picker", self.value, self.month, date(10), self.open,
            Button::new("presets-trigger").accessibility_label("Pick dates").child("Pick dates"))
            .selection_behavior(DatePickerSelectionBehavior::Close)
            .selection_acknowledgement(Duration::from_millis(200))
            .preset(DatePickerPreset::new("December trip", crate::CalendarRange::new(start, Some(end))),
                Button::new("december-preset").child("December trip"))
            .presets_presentation(|calendar, presets, _, _| gpui::div().child(calendar).children(presets).into_any_element())
            .on_value_change(move |value, _, window, cx| change(&value, window, cx))
            .on_month_change(move |value, window, cx| month(&value, window, cx))
            .on_open_change(move |value, reason, window, cx| open(&(value, reason), window, cx))
    }
}
#[gpui::test]
fn preset_commits_range_and_month_without_closing_or_restoring_draft(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| PresetHarness {
        value: CalendarValue::Range(None), month: date(1), open: true,
        changes: Vec::new(), requests: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    pick(cx, "Tuesday, November 10, 2026");
    assert!(view.read_with(cx, |v, _| v.changes.is_empty()));
    pick(cx, "December trip");
    advance(cx, Duration::from_millis(300));
    let start = CalendarDate::from_ymd_opt(2026, 12, 2).unwrap();
    let end = CalendarDate::from_ymd_opt(2026, 12, 5).unwrap();
    assert_eq!(view.read_with(cx, |v, _| v.value), CalendarValue::Range(Some(crate::CalendarRange::new(start, Some(end)))));
    assert_eq!(view.read_with(cx, |v, _| v.month), start);
    assert!(view.read_with(cx, |v, _| v.open && v.changes.len() == 1 && v.requests.is_empty()));
    key(cx, "escape");
    draw(cx);
    assert!(view.read_with(cx, |v, _| !v.open && v.changes.len() == 1));
}
#[test]
#[should_panic(expected = "DatePickerPreset requires a complete range")]
fn partial_range_cannot_be_registered_as_a_preset() {
    DatePickerPreset::new("Incomplete", crate::CalendarRange::new(date(10), None));
}
#[test]
#[should_panic(expected = "DatePicker presets require range selection")]
fn presets_require_a_range_picker() {
    DatePicker::new("single", None, date(1), date(10), false, Button::new("trigger"))
        .preset(DatePickerPreset::new("Trip", crate::CalendarRange::new(date(10), Some(date(12)))), Button::new("preset"));
}
#[test]
fn clear_presence_fades_and_excludes_input_as_soon_as_value_is_cleared() {
    let now = std::time::Instant::now();
    let animation = gpui::Animation::new(Duration::from_millis(200));
    let motion = crate::popup::PopupFade { enter: animation.clone(), exit: animation, initial_opacity: 0. };
    let mut clear = ClearPresence::new();
    assert_eq!(clear.synchronize(false, Some(&motion), false, now), (false, false, 0., false));
    assert_eq!(clear.synchronize(true, Some(&motion), false, now), (true, true, 0., true));
    assert_eq!(clear.synchronize(true, Some(&motion), false, now + Duration::from_millis(200)), (true, true, 1., false));
    assert_eq!(clear.synchronize(false, Some(&motion), false, now + Duration::from_millis(200)), (true, false, 1., true));
    assert_eq!(clear.synchronize(false, Some(&motion), false, now + Duration::from_millis(400)), (false, false, 0., false));
}
#[test]
fn clear_presence_reversal_preserves_opacity_and_reduced_motion_is_immediate() {
    let now = std::time::Instant::now();
    let animation = gpui::Animation::new(Duration::from_millis(200));
    let motion = crate::popup::PopupFade { enter: animation.clone(), exit: animation, initial_opacity: 0. };
    let mut clear = ClearPresence::new();
    clear.synchronize(true, Some(&motion), false, now);
    clear.synchronize(true, Some(&motion), false, now + Duration::from_millis(200));
    clear.synchronize(false, Some(&motion), false, now + Duration::from_millis(200));
    let sampled = clear.synchronize(false, Some(&motion), false, now + Duration::from_millis(300));
    let reversed = clear.synchronize(true, Some(&motion), false, now + Duration::from_millis(300));
    assert_eq!(sampled.2, reversed.2);
    assert!(reversed.1);
    assert_eq!(clear.synchronize(false, Some(&motion), true, now + Duration::from_millis(301)), (false, false, 0., false));
}

fn time(hour: u8, minute: u8) -> TimeOfDay { TimeOfDay::new(hour, minute).unwrap() }
#[test]
fn integrated_time_rules_preserve_duration_clip_end_and_reject_nonpositive_end_edits() {
    let empty = TimeRules { value: DatePickerTimeValue::Range(None), change: None };
    assert_eq!(empty.requested(DatePickerTimePart::Start, time(9, 0)), Some(DatePickerTimeValue::Range(Some(TimeRange::new(time(9, 0), time(10, 0)).unwrap()))));
    assert_eq!(empty.requested(DatePickerTimePart::End, time(0, 30)), Some(DatePickerTimeValue::Range(Some(TimeRange::new(time(0, 0), time(0, 30)).unwrap()))));
    let rules = TimeRules { value: DatePickerTimeValue::Range(Some(TimeRange::new(time(9, 0), time(10, 30)).unwrap())), change: None };
    assert_eq!(rules.requested(DatePickerTimePart::Start, time(11, 0)), Some(DatePickerTimeValue::Range(Some(TimeRange::new(time(11, 0), time(12, 30)).unwrap()))));
    assert_eq!(rules.requested(DatePickerTimePart::Start, time(23, 30)), Some(DatePickerTimeValue::Range(Some(TimeRange::new(time(23, 30), time(23, 59)).unwrap()))));
    assert_eq!(rules.requested(DatePickerTimePart::Start, time(23, 59)), Some(DatePickerTimeValue::Range(Some(TimeRange::new(time(23, 59), time(23, 59)).unwrap()))));
    assert_eq!(rules.requested(DatePickerTimePart::End, time(9, 0)), None);
    assert_eq!(rules.requested(DatePickerTimePart::End, time(8, 59)), None);
}
struct IntegratedTimeHarness {
    date: Option<CalendarDate>,
    time: DatePickerTimeValue,
    times: Vec<DatePickerTimeValue>,
    date_changes: usize,
    decorations: Rc<std::cell::RefCell<Vec<DatePickerTimePart>>>,
    duration_notes: Rc<std::cell::RefCell<Vec<gpui::SharedString>>>,
}
impl Render for IntegratedTimeHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let date_change = cx.listener(|this, value: &Option<CalendarDate>, _, cx| { this.date = *value; this.date_changes += 1; cx.notify(); });
        let time_change = cx.listener(|this, value: &DatePickerTimeValue, _, cx| { this.time = *value; this.times.push(*value); cx.notify(); });
        let decorations = self.decorations.clone();
        let duration_notes = self.duration_notes.clone();
        DatePicker::new("integrated-time", self.date, date(1), date(10), false,
            Button::new("date-trigger").child("Date").accessibility_label("Date"))
            .time_value(self.time, TimeFieldOptions { hour_cycle: HourCycle::H24, step_minutes: 30, after: None, initial_reference: time(9, 0) })
            .time_presentation(move |part, field, _, _| { decorations.borrow_mut().push(part); field })
            .duration_presentation(move |label, _, _| { duration_notes.borrow_mut().push(label.clone()); gpui::div().child(label).into_any_element() })
            .clear_button(Button::new("clear-time").child("Clear all").accessibility_label("Clear all"))
            .on_change(move |value, _, window, cx| date_change(&value, window, cx))
            .on_time_change(move |value, window, cx| time_change(&value, window, cx))
    }
}
#[gpui::test]
fn integrated_time_field_commits_and_clear_resets_date_and_time(cx: &mut TestAppContext) {
    let decorations = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|_, _| IntegratedTimeHarness {
        date: Some(date(10)), time: DatePickerTimeValue::Single(None), times: Vec::new(), date_changes: 0,
        decorations: decorations.clone(), duration_notes: Rc::new(std::cell::RefCell::new(Vec::new())),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
        window.focus_next(cx);
        window.focus_next(cx);
    });
    draw(cx);
    key(cx, "cmd-a");
    cx.simulate_input("9h17");
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.time), DatePickerTimeValue::Single(Some(time(9, 17))));
    assert_eq!(view.read_with(cx, |v, _| v.times.len()), 1);
    assert!(decorations.borrow().contains(&DatePickerTimePart::Single));
    pick(cx, "Clear all");
    assert_eq!(view.read_with(cx, |v, _| (v.date, v.time)), (None, DatePickerTimeValue::Single(None)));
    assert_eq!(view.read_with(cx, |v, _| (v.date_changes, v.times.len())), (1, 2));
}
#[gpui::test]
fn integrated_range_fields_share_shift_and_end_constraints(cx: &mut TestAppContext) {
    let decorations = Rc::new(std::cell::RefCell::new(Vec::new()));
    let duration_notes = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|_, _| IntegratedTimeHarness {
        date: Some(date(10)), time: DatePickerTimeValue::Range(Some(TimeRange::new(time(9, 0), time(10, 30)).unwrap())),
        times: Vec::new(), date_changes: 0, decorations: decorations.clone(), duration_notes: duration_notes.clone(),
    });
    cx.update(|window, cx| {
        window.activate_window(); window.draw(cx).clear(cx);
        window.focus_next(cx); window.focus_next(cx);
    });
    draw(cx);
    key(cx, "cmd-a"); cx.simulate_input("11:00"); key(cx, "enter"); draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.time), DatePickerTimeValue::Range(Some(TimeRange::new(time(11, 0), time(12, 30)).unwrap())));
    assert!(decorations.borrow().contains(&DatePickerTimePart::Start));
    assert!(decorations.borrow().contains(&DatePickerTimePart::End));
    assert!(duration_notes.borrow().iter().any(|label| label.as_ref() == "1h 30min"));
    cx.update(|window, cx| window.focus_next(cx)); draw(cx);
    key(cx, "cmd-a"); cx.simulate_input("10:59"); key(cx, "enter"); draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.times.len()), 1, "end before the controlled start must not commit");
    key(cx, "cmd-a"); cx.simulate_input("13:00"); key(cx, "enter"); draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.time), DatePickerTimeValue::Range(Some(TimeRange::new(time(11, 0), time(13, 0)).unwrap())));
    assert!(duration_notes.borrow().iter().any(|label| label.as_ref() == "2h"));
}

struct DateToTimeHarness { open: bool, show_clear: bool, clear_bounds: Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>> }
impl Render for DateToTimeHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, value: &bool, _, cx| { this.open = *value; cx.notify(); });
        let clear_bounds = self.clear_bounds.clone();
        let picker = DatePicker::new("date-to-time", Some(date(10)), date(1), date(10), self.open,
            Button::new("date-to-time-trigger").child("Date").accessibility_label("Date").w(gpui::px(80.)).h(gpui::px(32.)))
            .time_value(DatePickerTimeValue::Single(Some(time(9, 0))), TimeFieldOptions {
                hour_cycle: HourCycle::H24, step_minutes: 30, after: None, initial_reference: time(9, 0),
            })
            .time_presentation(|_, field, _, _| field.w(gpui::px(120.)).h(gpui::px(32.)).presentation(|combo, _, _| {
                combo.control_frame(|shell, _, _, _| shell.debug_selector(|| "date-to-time-field".into()))
            }))
            .on_open_change(move |value, _, window, cx| open(&value, window, cx));
        if self.show_clear {
            picker.clear_button(Button::new("time-clear").child("Clear").accessibility_label("Clear dates and times")
                .w(gpui::px(40.)).h(gpui::px(32.))
                .on_prepainted(move |bounds, window, _| clear_bounds.set(Some(window.element_to_window(bounds)))))
        } else { picker }
    }
}
#[gpui::test]
fn clicking_time_field_closes_date_popup_and_opens_time_candidates(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| DateToTimeHarness { open: true, show_clear: true, clear_bounds: Rc::new(std::cell::Cell::new(None)) });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.update(|window, cx| { window.activate_window(); window.draw(cx).clear(cx); });
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.open));
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        assert!(tree["nodes"].as_object().unwrap().values().any(|node| node["aria"]["role"] == "Grid"));
    });
    let bounds = cx.debug_bounds("date-to-time-field").expect("prepared time control must be measured");
    assert!(bounds.size.width > gpui::px(0.) && bounds.size.height > gpui::px(0.));
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
    draw(cx);
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.open), "time input is outside the date popup's logical focus ownership");
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert!(nodes.values().any(|node| node["aria"]["role"] == "ListBox"), "time candidates must open: {tree}");
        assert!(!nodes.values().any(|node| node["aria"]["role"] == "Grid"), "date calendar must close: {tree}");
    });
}

#[gpui::test]
fn date_clear_companion_stays_inside_and_removed_geometry_is_not_reused(cx: &mut TestAppContext) {
    let clear_bounds = Rc::new(std::cell::Cell::new(None));
    let (view, cx) = cx.add_window_view(|_, _| DateToTimeHarness { open: true, show_clear: true, clear_bounds: clear_bounds.clone() });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.update(|window, cx| { window.activate_window(); window.draw(cx).clear(cx); });
    draw(cx);
    let bounds = clear_bounds.get().expect("clear companion must be measured");
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.open), "registered clear companion must not dismiss date popup");
    view.update(cx, |v, cx| { v.show_clear = false; cx.notify(); });
    draw(cx);
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.open), "removed companion must no longer accept inside clicks");
}

fn auto_metrics() -> DatePickerAutoMetrics {
    DatePickerAutoMetrics { inline_width: gpui::px(300.), clear_width: gpui::px(30.), inline_height: gpui::px(32.), stacked_height: gpui::px(71.), min_width: gpui::px(160.) }
}
#[test]
fn auto_metrics_allow_a_zero_minimum_without_losing_natural_width() {
    let metrics = DatePickerAutoMetrics { min_width: gpui::px(0.), ..auto_metrics() };
    metrics.validate();
    assert_eq!(metrics.measure(gpui::size(None, None), gpui::size(gpui::AvailableSpace::MaxContent, gpui::AvailableSpace::MaxContent), false), gpui::size(gpui::px(300.), gpui::px(32.)));
    assert_eq!(metrics.measure(gpui::size(None, None), gpui::size(gpui::AvailableSpace::Definite(gpui::px(120.)), gpui::AvailableSpace::MaxContent), false), gpui::size(gpui::px(120.), gpui::px(71.)));
}
#[test]
#[should_panic(expected = "DatePicker minimum width must be finite and nonnegative")]
fn auto_metrics_reject_a_negative_minimum() {
    DatePickerAutoMetrics { min_width: gpui::px(-1.), ..auto_metrics() }.validate();
}
#[test]
#[should_panic(expected = "DatePicker auto dimensions must be finite and positive")]
fn auto_metrics_still_reject_a_zero_height() {
    DatePickerAutoMetrics { inline_height: gpui::px(0.), ..auto_metrics() }.validate();
}
#[test]
fn auto_layout_measurement_uses_same_clear_presence_for_breakpoint_and_height() {
    let metrics = auto_metrics();
    let known = gpui::size(None, None);
    let available = gpui::size(gpui::AvailableSpace::Definite(gpui::px(320.)), gpui::AvailableSpace::MaxContent);
    assert_eq!(metrics.measure(known, available, false), gpui::size(gpui::px(300.), gpui::px(32.)));
    assert_eq!(metrics.measure(known, available, true), gpui::size(gpui::px(320.), gpui::px(71.)));
    assert_eq!(metrics.resolve(gpui::px(330.), true), DatePickerLayout::Inline);
    assert_eq!(metrics.resolve(gpui::px(329.), true), DatePickerLayout::Stacked);
    assert_eq!(metrics.resolve(gpui::px(329.5), true), DatePickerLayout::Inline);
    assert_eq!(metrics.resolve(gpui::px(329.49), true), DatePickerLayout::Stacked);
    assert_eq!(metrics.measure(known, gpui::size(gpui::AvailableSpace::MinContent, gpui::AvailableSpace::MaxContent), true).height, gpui::px(71.));
}
struct AutoHarness {
    width: gpui::Pixels,
    time: DatePickerTimeValue,
    commits: Vec<DatePickerTimeValue>,
    builds: Rc<std::cell::Cell<usize>>,
    renders: Rc<std::cell::Cell<usize>>,
    first_after: Rc<std::cell::Cell<Option<gpui::Pixels>>>,
}
impl Render for AutoHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let first_after = self.first_after.clone();
        let change = cx.listener(|this, value: &DatePickerTimeValue, _, cx| { this.time = *value; this.commits.push(*value); cx.notify(); });
        let builds = self.builds.clone();
        gpui::div().flex().flex_col().w(self.width)
            .child(DatePicker::new("auto-picker", None, date(1), date(10), false,
                Button::new("auto-trigger").child("Date").w(gpui::px(100.)).h(gpui::px(26.)))
                .time_value(self.time, TimeFieldOptions { hour_cycle: HourCycle::H24, step_minutes: 30, after: None, initial_reference: time(9, 0) })
                .layout(DatePickerLayout::Auto).auto_layout(auto_metrics())
                .calendar_presentation(move |calendar, _, _| { builds.set(builds.get() + 1); calendar })
                .layout_presentation(|facts, _, _| {
                    DatePickerLayoutChrome { root: StyleRefinement::default().h(if facts.layout == DatePickerLayout::Stacked { gpui::px(71.) } else { gpui::px(32.) }), ..DatePickerLayoutChrome::default() }
                })
                .time_presentation(|_, field, _, _| field.w(gpui::px(140.)).h(gpui::px(26.)))
                .on_time_change(move |value, window, cx| change(&value, window, cx)))
            .child(gpui::div().h(gpui::px(10.)).debug_selector(|| "after-auto-picker".into())
                .on_prepainted(move |bounds, _, _| { if first_after.get().is_none() { first_after.set(Some(bounds.origin.y)); } }))
    }
}
#[gpui::test]
fn auto_layout_contributes_natural_height_on_the_first_frame_and_builds_one_tree(cx: &mut TestAppContext) {
    let builds = Rc::new(std::cell::Cell::new(0));
    let renders = Rc::new(std::cell::Cell::new(0));
    let first_after = Rc::new(std::cell::Cell::new(None));
    let (_, cx) = cx.add_window_view(|_, _| AutoHarness { width: gpui::px(200.), time: DatePickerTimeValue::Single(None), commits: Vec::new(), builds: builds.clone(), renders: renders.clone(), first_after: first_after.clone() });
    draw(cx);
    let after = cx.debug_bounds("after-auto-picker").expect("following content must be laid out on the first frame");
    assert_eq!(after.origin.y, gpui::px(71.));
    assert_eq!(first_after.get(), Some(gpui::px(71.)), "natural height must be correct before any later frame");
    assert!(renders.get() > 0);
    assert_eq!(builds.get(), renders.get(), "each view render constructs exactly one resolved native tree");
}
#[gpui::test]
fn auto_layout_resize_keeps_the_time_input_draft_and_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| AutoHarness { width: gpui::px(400.), time: DatePickerTimeValue::Single(Some(time(9, 0))), commits: Vec::new(), builds: Rc::new(std::cell::Cell::new(0)), renders: Rc::new(std::cell::Cell::new(0)), first_after: Rc::new(std::cell::Cell::new(None)) });
    cx.update(|window, cx| { window.activate_window(); window.draw(cx).clear(cx); window.focus_next(cx); window.focus_next(cx); });
    draw(cx);
    key(cx, "cmd-a"); cx.simulate_input("10:15"); draw(cx);
    view.update(cx, |v, cx| { v.width = gpui::px(200.); cx.notify(); });
    draw(cx);
    assert_eq!(cx.debug_bounds("after-auto-picker").unwrap().origin.y, gpui::px(71.));
    key(cx, "enter"); draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.time), DatePickerTimeValue::Single(Some(time(10, 15))));
    assert_eq!(view.read_with(cx, |v, _| v.commits.len()), 1);
}
