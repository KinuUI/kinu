use super::*;
use crate::test_support::{draw, key};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, TestAppContext,
    Window, div, px,
};

fn time(hour: u8, minute: u8) -> TimeOfDay {
    TimeOfDay::new(hour, minute).unwrap()
}

#[test]
fn parses_reference_time_grammar_and_rejects_invalid_clock_values() {
    for (source, expected) in [
        ("1130", time(11, 30)),
        ("11:30", time(11, 30)),
        ("11.30", time(11, 30)),
        ("9h30", time(9, 30)),
        ("9h", time(9, 0)),
        ("9:", time(9, 0)),
        ("9.", time(9, 0)),
        ("930", time(9, 30)),
        ("123", time(1, 23)),
        ("9", time(9, 0)),
        ("11:30am", time(11, 30)),
        ("9pm", time(21, 0)),
        ("12am", time(0, 0)),
        ("12pm", time(12, 0)),
        (" 9 : 30 P M ", time(21, 30)),
        ("0000", time(0, 0)),
    ] {
        assert_eq!(TimeOfDay::parse(source), Some(expected), "{source}");
    }
    for source in [
        "",
        "24:00",
        "23:60",
        "0am",
        "13pm",
        "12:3",
        "12345",
        "-1",
        "9::30",
        "9h3",
        "9:30:00",
        "9pmm",
        "١٢:٣٠",
    ] {
        assert_eq!(TimeOfDay::parse(source), None, "{source}");
    }
    assert!(TimeOfDay::from_minutes(1440).is_err());
    assert!(TimeOfDay::new(23, 60).is_err());
}
#[test]
fn formats_hour_cycles_and_duration_without_changing_the_value() {
    assert_eq!(time(0, 0).format(HourCycle::H12), "12:00 AM");
    assert_eq!(time(12, 5).format(HourCycle::H12), "12:05 PM");
    assert_eq!(time(21, 30).format(HourCycle::H12), "9:30 PM");
    assert_eq!(time(9, 5).format(HourCycle::H24), "09:05");
    assert_eq!(format_time_duration(15), "15min");
    assert_eq!(format_time_duration(60), "1h");
    assert_eq!(format_time_duration(75), "1h 15min");
}
#[test]
fn slot_generation_matches_reference_same_day_boundaries() {
    let slots = time_slots(30, None);
    assert_eq!(slots.len(), 48);
    assert_eq!(slots.first().unwrap().time, time(0, 0));
    assert_eq!(slots.last().unwrap().time, time(23, 30));
    assert!(slots.iter().all(|slot| slot.duration_minutes.is_none()));
    let slots = time_slots(30, Some(time(9, 10)));
    assert_eq!(
        slots[0],
        TimeSlot {
            time: time(9, 40),
            duration_minutes: Some(30)
        }
    );
    assert_eq!(nearest_time_slot(&slots, time(9, 55)), Some(0));
    assert_eq!(
        time_slots(30, Some(time(23, 50))),
        [TimeSlot {
            time: time(23, 59),
            duration_minutes: Some(9)
        }]
    );
    assert!(time_slots(30, Some(time(23, 59))).is_empty());
    assert_eq!(time_slots(0, None).len(), 1440);
    assert_eq!(nearest_time_slot(&[], time(9, 0)), None);
}
#[test]
fn moving_start_preserves_duration_and_caps_at_day_end() {
    let range = TimeRange::new(time(9, 0), time(10, 30)).unwrap();
    assert_eq!(range.shifted_end(time(10, 0)), time(11, 30));
    assert_eq!(range.shifted_end(time(23, 0)), time(23, 59));
    assert!(TimeRange::new(time(10, 0), time(9, 0)).is_err());
    assert_eq!(
        TimeRange::new(time(9, 0), time(9, 0))
            .unwrap()
            .shifted_end(time(23, 59)),
        time(23, 59)
    );
    assert!(TimeRange::new(time(23, 59), time(23, 59)).is_ok());
}

struct TimeHarness {
    value: Option<TimeOfDay>,
    commits: Vec<TimeOfDay>,
    disabled: bool,
    after: Option<TimeOfDay>,
    accept: bool,
    focus: gpui::FocusHandle,
}
impl Render for TimeHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, value: &TimeOfDay, _, cx| {
            this.commits.push(*value);
            if this.accept {
                this.value = Some(*value);
            }
            cx.notify();
        });
        let focus = self.focus.clone();
        div()
            .p(px(30.))
            .child(
                TimeField::new(
                    "time",
                    self.value,
                    TimeFieldOptions {
                        hour_cycle: HourCycle::H24,
                        step_minutes: 30,
                        after: self.after,
                        initial_reference: time(9, 0),
                    },
                )
                .disabled(self.disabled)
                .frame(|control, _, _| div().child(control).into_any_element())
                .presentation(move |control, _, _| {
                    control
                        .input(crate::Input::new("time-test-input", "").track_focus(&focus))
                        .content(div().debug_selector(|| "time-candidates".into()))
                })
                .on_commit(move |value, window, cx| change(&value, window, cx)),
            )
            .child(crate::Button::new("after").child("After"))
    }
}
fn setup(cx: &mut TestAppContext) -> (gpui::Entity<TimeHarness>, &mut gpui::VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| TimeHarness {
        value: Some(time(9, 0)),
        commits: Vec::new(),
        disabled: false,
        after: None,
        accept: true,
        focus: cx.focus_handle(),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.update(|window, cx| {
        assert!(window.is_window_active());
        window.draw(cx).clear(cx);
        let focus = view.read(cx).focus.clone();
        focus.focus(window, cx);
        assert!(view.read(cx).focus.is_focused(window));
    });
    draw(cx);
    cx.run_until_parked();
    draw(cx);
    (view, cx)
}
fn replace(cx: &mut gpui::VisualTestContext, text: &str) {
    key(cx, "cmd-a");
    cx.simulate_input(text);
    draw(cx);
}
#[gpui::test]
fn freeform_enter_accepts_off_grid_time_and_escape_discards_draft(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    replace(cx, "9h17");
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(time(9, 17)));
    assert_eq!(view.read_with(cx, |v, _| v.commits.clone()), [time(9, 17)]);
    replace(cx, "10:12");
    key(cx, "escape");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(time(9, 17)));
    assert_eq!(view.read_with(cx, |v, _| v.commits.len()), 1);
}
#[gpui::test]
fn invalid_or_out_of_range_drafts_do_not_emit_values(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    replace(cx, "99:99");
    key(cx, "enter");
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.commits.is_empty()));
    view.update(cx, |v, cx| {
        v.after = Some(time(9, 0));
        cx.notify();
    });
    draw(cx);
    replace(cx, "08:59");
    key(cx, "enter");
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.commits.is_empty()));
}
#[gpui::test]
fn valid_draft_commits_on_blur_and_controlled_rejection_is_preserved(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    replace(cx, "10:07");
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.commits.clone()), [time(10, 7)]);
    cx.update(|window, cx| window.focus_prev(cx));
    draw(cx);
    view.update(cx, |v, _| v.accept = false);
    replace(cx, "11:15");
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(time(10, 7)));
    assert_eq!(
        view.read_with(cx, |v, _| v.commits.last().copied()),
        Some(time(11, 15))
    );
}
#[gpui::test]
fn navigation_updates_draft_and_disabled_field_cannot_commit(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    key(cx, "down");
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(time(9, 30)));
    view.update(cx, |v, cx| {
        v.disabled = true;
        cx.notify();
    });
    draw(cx);
    cx.simulate_input("1200");
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.commits.len()), 1);
}

#[gpui::test]
fn focus_selects_the_complete_time_for_typing_and_refocus(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.simulate_input("1017");
    draw(cx);
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(time(10, 17)));
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    cx.update(|window, cx| window.focus_prev(cx));
    draw(cx);
    cx.simulate_input("1112");
    draw(cx);
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(time(11, 12)));
}

#[gpui::test]
fn mounting_and_focusing_in_one_update_opens_the_time_candidates(cx: &mut TestAppContext) {
    let (_, cx) = setup(cx);
    assert!(
        cx.debug_bounds("time-candidates").is_some(),
        "focused time input must open its candidates without a second action"
    );
}
