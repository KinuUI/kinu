use super::*;
use crate::test_support::{draw, key};
use gpui::{Context, Render, TestAppContext};
fn date(year: i32, month: u32, day: u32) -> CalendarDate {
    CalendarDate::from_ymd_opt(year, month, day).unwrap()
}
#[test]
fn date_arithmetic_preserves_leap_days_and_clamps_short_months() {
    assert_eq!(shift_month(date(2024, 1, 31), 1), Some(date(2024, 2, 29)));
    assert_eq!(shift_month(date(2024, 2, 29), 12), Some(date(2025, 2, 28)));
    assert_eq!(shift_month(date(2024, 1, 31), -1), Some(date(2023, 12, 31)));
    assert_eq!(weekday_offset(date(2024, 9, 1), CalendarWeekday::Sun), 0);
    assert_eq!(weekday_offset(date(2024, 9, 1), CalendarWeekday::Mon), 6);
}
#[test]
fn optional_single_selection_toggles_and_required_keeps_selected_day() {
    let day = date(2026, 11, 10);
    assert_eq!(
        requested_value(CalendarValue::Single(None), day, false),
        CalendarValue::Single(Some(day))
    );
    assert_eq!(
        requested_value(CalendarValue::Single(Some(day)), day, false),
        CalendarValue::Single(None)
    );
    assert_eq!(
        requested_value(CalendarValue::Single(Some(day)), day, true),
        CalendarValue::Single(Some(day))
    );
}
#[test]
fn range_selection_matches_daypicker_default_extension_and_clear_rules() {
    let tenth = date(2026, 11, 10);
    let fifth = date(2026, 11, 5);
    let twelfth = date(2026, 11, 12);
    let one = requested_value(CalendarValue::Range(None), tenth, false);
    assert_eq!(
        one,
        CalendarValue::Range(Some(CalendarRange::new(tenth, Some(tenth))))
    );
    let earlier = requested_value(one, fifth, false);
    assert_eq!(
        earlier,
        CalendarValue::Range(Some(CalendarRange::new(fifth, Some(tenth))))
    );
    let later = requested_value(earlier, twelfth, false);
    assert_eq!(
        later,
        CalendarValue::Range(Some(CalendarRange::new(fifth, Some(twelfth))))
    );
    assert_eq!(
        requested_value(one, tenth, false),
        CalendarValue::Range(None)
    );
    assert_eq!(requested_value(one, tenth, true), one);
    assert_eq!(
        requested_value(
            CalendarValue::Range(Some(CalendarRange::new(tenth, None))),
            fifth,
            false
        ),
        earlier
    );
}
#[test]
#[should_panic(expected = "precedes start")]
fn inverted_range_is_rejected() {
    CalendarRange::new(date(2026, 11, 10), Some(date(2026, 11, 9)));
}

struct Harness {
    count: NonZeroUsize,
    caption: CalendarCaptionLayout,
    value: CalendarValue,
    month: CalendarDate,
    reject: bool,
    changes: Vec<(CalendarValue, CalendarChangeReason)>,
}
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(
            |this, request: &(CalendarValue, CalendarChangeReason), _, cx| {
                this.changes.push(*request);
                if !this.reject {
                    this.value = request.0;
                }
                cx.notify();
            },
        );
        let month = cx.listener(|this, date: &CalendarDate, _, cx| {
            if !this.reject {
                this.month = *date;
            }
            cx.notify();
        });
        Calendar::new("calendar", self.value, self.month, date(2026, 11, 10))
            .number_of_months(self.count)
            .caption_layout(self.caption)
            .disabled_dates(|date| date.day() == 11)
            .on_change(move |value, reason, window, cx| change(&(value, reason), window, cx))
            .on_month_change(move |date, window, cx| month(&date, window, cx))
    }
}
pub(crate) fn activate(
    window: &mut Window,
    cx: &mut App,
    label: &str,
    action: gpui::accesskit::Action,
) {
    let tree: gpui::private::serde_json::Value =
        gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
    let node = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|node| node["aria"]["label"] == label)
        .unwrap_or_else(|| panic!("Missing calendar AX label {label}"));
    window.simulate_a11y_action(
        gpui::accesskit::ActionRequest {
            action,
            target_tree: gpui::accesskit::TreeId::ROOT,
            target_node: gpui::accesskit::NodeId(
                node["accesskit_id"].as_str().unwrap().parse().unwrap(),
            ),
            data: None,
        },
        cx,
    );
}
#[gpui::test]
fn native_day_selection_disabled_guard_controlled_rejection_and_keyboard(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        count: NonZeroUsize::new(1).unwrap(),
        caption: CalendarCaptionLayout::Label,
        value: CalendarValue::Single(None),
        month: date(2026, 11, 1),
        reject: false,
        changes: Vec::new(),
    });
    cx.update(|window, _| {
        window.simulate_a11y_activation().unwrap();
    });
    draw(cx);
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Tuesday, November 10, 2026",
            gpui::accesskit::Action::Click,
        )
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        CalendarValue::Single(Some(date(2026, 11, 10)))
    );
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Wednesday, November 11, 2026",
            gpui::accesskit::Action::Click,
        )
    });
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.changes.len()), 1);
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Tuesday, November 10, 2026",
            gpui::accesskit::Action::Focus,
        )
    });
    draw(cx);
    key(cx, "right");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        CalendarValue::Single(Some(date(2026, 11, 12)))
    );
    assert_eq!(
        view.read_with(cx, |v, _| v.changes.last().unwrap().1),
        CalendarChangeReason::Keyboard
    );
    view.update(cx, |view, cx| {
        view.reject = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Friday, November 13, 2026",
            gpui::accesskit::Action::Click,
        )
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        CalendarValue::Single(Some(date(2026, 11, 12)))
    );
}
#[gpui::test]
fn page_navigation_requests_month_and_exposes_full_date_grid_semantics(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        count: NonZeroUsize::new(1).unwrap(),
        caption: CalendarCaptionLayout::Label,
        value: CalendarValue::Single(Some(date(2026, 11, 30))),
        month: date(2026, 11, 1),
        reject: false,
        changes: Vec::new(),
    });
    cx.update(|window, _| {
        window.simulate_a11y_activation().unwrap();
    });
    draw(cx);
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Monday, November 30, 2026",
            gpui::accesskit::Action::Focus,
        )
    });
    draw(cx);
    key(cx, "right");
    assert_eq!(view.read_with(cx, |v, _| v.month), date(2026, 12, 1));
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        CalendarValue::Single(Some(date(2026, 12, 1)))
    );
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["role"] == "Grid"
                    && node["aria"]["label"] == "December 2026")
        );
        let focused = &nodes[tree["gpui_focus"].as_str().unwrap()];
        assert_eq!(focused["aria"]["label"], "Tuesday, December 1, 2026");
        assert_eq!(focused["aria"]["role"], "GridCell");
    });
}

#[gpui::test]
fn month_and_year_selects_request_controlled_month_without_changing_selection(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        count: NonZeroUsize::new(1).unwrap(),
        caption: CalendarCaptionLayout::Dropdown {
            start_year: 2020,
            end_year: 2026,
        },
        value: CalendarValue::Single(Some(date(2026, 11, 10))),
        month: date(2026, 11, 1),
        reject: false,
        changes: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, cx| activate(window, cx, "Month", gpui::accesskit::Action::Click));
    draw(cx);
    cx.update(|window, cx| activate(window, cx, "Dec", gpui::accesskit::Action::Click));
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.month), date(2026, 12, 1));
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        CalendarValue::Single(Some(date(2026, 11, 10)))
    );
    assert!(view.read_with(cx, |v, _| v.changes.is_empty()));
    cx.update(|window, cx| activate(window, cx, "Year", gpui::accesskit::Action::Click));
    draw(cx);
    key(cx, "up");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.month), date(2025, 12, 1));
    assert!(view.read_with(cx, |v, _| v.changes.is_empty()));
}

#[gpui::test]
fn two_months_share_selection_and_keep_one_canonical_day_tab_stop(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        count: NonZeroUsize::new(2).unwrap(),
        caption: CalendarCaptionLayout::Label,
        value: CalendarValue::Single(Some(date(2026, 11, 30))),
        month: date(2026, 11, 1),
        reject: false,
        changes: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Monday, November 30, 2026",
            gpui::accesskit::Action::Focus,
        )
    });
    draw(cx);
    key(cx, "right");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.month), date(2026, 11, 1));
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        CalendarValue::Single(Some(date(2026, 12, 1)))
    );
    cx.update(|window,_| {
        let tree:gpui::private::serde_json::Value=gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes=tree["nodes"].as_object().unwrap();
        assert_eq!(nodes.values().filter(|node|node["aria"]["role"]=="Grid").count(),2);
        assert_eq!(tree["frame"]["tab_stop_count"],3,"Two navigation buttons and one canonical date must be tabbable, even with duplicate outside cells");
        assert_eq!(nodes[tree["gpui_focus"].as_str().unwrap()]["aria"]["label"],"Tuesday, December 1, 2026");
    });
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Thursday, December 31, 2026",
            gpui::accesskit::Action::Focus,
        )
    });
    draw(cx);
    key(cx, "right");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.month), date(2026, 12, 1));
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        CalendarValue::Single(Some(date(2027, 1, 1)))
    );
}
#[gpui::test]
fn three_months_keep_leap_day_and_rejected_navigation_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        count: NonZeroUsize::new(3).unwrap(),
        caption: CalendarCaptionLayout::Label,
        value: CalendarValue::Single(Some(date(2024, 2, 29))),
        month: date(2024, 2, 1),
        reject: false,
        changes: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Thursday, February 29, 2024",
            gpui::accesskit::Action::Focus,
        )
    });
    draw(cx);
    key(cx, "right");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.month), date(2024, 2, 1));
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        CalendarValue::Single(Some(date(2024, 3, 1)))
    );
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        assert_eq!(
            tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .filter(|node| node["aria"]["role"] == "Grid")
                .count(),
            3
        );
        assert_eq!(tree["frame"]["tab_stop_count"], 3);
    });
    view.update(cx, |v, cx| {
        v.reject = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Tuesday, April 30, 2024",
            gpui::accesskit::Action::Focus,
        )
    });
    draw(cx);
    key(cx, "right");
    assert_eq!(view.read_with(cx, |v, _| v.month), date(2024, 2, 1));
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        assert_eq!(
            tree["nodes"][tree["gpui_focus"].as_str().unwrap()]["aria"]["label"],
            "Tuesday, April 30, 2024"
        );
    });
}

#[gpui::test]
fn disabled_week_target_preserves_week_navigation_unit(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        count: NonZeroUsize::new(1).unwrap(),
        caption: CalendarCaptionLayout::Label,
        value: CalendarValue::Single(Some(date(2026, 11, 4))),
        month: date(2026, 11, 1),
        reject: false,
        changes: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Wednesday, November 4, 2026",
            gpui::accesskit::Action::Focus,
        )
    });
    draw(cx);
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        CalendarValue::Single(Some(date(2026, 11, 18))),
        "ArrowDown skips disabled11 by another week, not by one day"
    );
}

#[gpui::test]
fn outside_day_activation_selects_without_forcing_month_navigation(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        count: NonZeroUsize::new(1).unwrap(),
        caption: CalendarCaptionLayout::Label,
        value: CalendarValue::Single(None),
        month: date(2026, 12, 1),
        reject: false,
        changes: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, cx| {
        activate(
            window,
            cx,
            "Monday, November 30, 2026",
            gpui::accesskit::Action::Click,
        )
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        CalendarValue::Single(Some(date(2026, 11, 30)))
    );
    assert_eq!(view.read_with(cx, |v, _| v.month), date(2026, 12, 1));
}

struct SlottedCalendar {
    value: CalendarValue,
    samples: Rc<std::cell::RefCell<Vec<(CalendarDate, CalendarDayState)>>>,
}
impl Render for SlottedCalendar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, value: &CalendarValue, _, cx| {
            this.value = *value;
            cx.notify();
        });
        let samples = self.samples.clone();
        Calendar::new("slotted-calendar", self.value, date(2026, 11, 1), date(2026, 11, 10))
            .header_layout(CalendarHeaderLayout::Trailing)
            .day_content(move |day, state, _, _| {
                samples.borrow_mut().push((day, state));
                div().child(day.format("%-d").to_string()).into_any_element()
            })
            .on_change(move |value, _, window, cx| change(&value, window, cx))
    }
}

#[gpui::test]
fn day_content_and_trailing_header_preserve_native_selection_and_accessible_names(cx: &mut TestAppContext) {
    let samples = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|_, _| SlottedCalendar {
        value: CalendarValue::Single(None),
        samples: samples.clone(),
    });
    cx.update(|window, _| { window.simulate_a11y_activation().unwrap(); });
    draw(cx);
    assert!(samples.borrow().iter().any(|(day, state)| *day == date(2026, 11, 10) && state.today && !state.selected));
    cx.update(|window, cx| activate(window, cx, "Tuesday, November 10, 2026", gpui::accesskit::Action::Click));
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.value), CalendarValue::Single(Some(date(2026, 11, 10))));
    assert!(samples.borrow().iter().any(|(day, state)| *day == date(2026, 11, 10) && state.selected));
    assert_eq!(CalendarHeaderLayout::default(), CalendarHeaderLayout::Split);
}

struct FocusCalendar {
    bounds: Rc<std::cell::RefCell<BTreeMap<CalendarDate, gpui::Bounds<Pixels>>>>,
}
impl Render for FocusCalendar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let bounds = self.bounds.clone();
        let mut appearance = CalendarAppearance::default();
        appearance.day_focus = StyleRefinement::default()
            .outline_width(px(1.))
            .outline_offset(px(1.))
            .outline_color(gpui::rgb(0x1678ba));
        Calendar::new("focus-calendar", CalendarValue::Single(None), date(2026, 11, 1), date(2026, 11, 10))
            .appearance(appearance)
            .day_content(move |day, _, _, _| {
                let bounds = bounds.clone();
                div().id(("measured-content", day.num_days_from_ce() as usize))
                    .size_full().child(day.format("%-d").to_string())
                    .on_prepainted(move |bounds_in_element, window, _| {
                        bounds.borrow_mut().insert(day, window.element_to_window(bounds_in_element));
                    }).into_any_element()
            })
    }
}
#[gpui::test]
fn day_focus_ring_is_keyboard_only_and_uses_the_explicit_outline_geometry(cx: &mut TestAppContext) {
    let bounds = Rc::new(std::cell::RefCell::new(BTreeMap::new()));
    let (_view, cx) = cx.add_window_view(|_, _| FocusCalendar { bounds: bounds.clone() });
    draw(cx);
    let today = bounds.borrow()[&date(2026, 11, 10)];
    cx.simulate_click(today.center(), gpui::Modifiers::default());
    draw(cx);
    cx.update(|window, _| assert!(window.painted_quads().iter()
        .all(|quad| quad.border_color != gpui::Hsla::from(gpui::rgb(0x1678ba)))));
    cx.simulate_keystrokes("right");
    draw(cx);
    let next = bounds.borrow()[&date(2026, 11, 11)];
    cx.update(|window, _| {
        let rings = window.painted_quads().into_iter()
            .filter(|quad| quad.border_color == gpui::Hsla::from(gpui::rgb(0x1678ba)))
            .collect::<Vec<_>>();
        let outer = next.dilate(px(2.));
        let scale = window.scale_factor();
        // Border-only quads retain one outer box and use four disjoint clipping strips.
        assert_eq!(rings.len(), 4);
        assert!(rings.iter().all(|quad| quad.bounds == outer.scale(scale)));
        assert!(rings.iter().all(|quad| !quad.content_mask.bounds.contains(&next.center().scale(scale))));
        for sample in [
            gpui::point(outer.center().x, outer.top() + px(0.5)),
            gpui::point(outer.center().x, outer.bottom() - px(0.5)),
            gpui::point(outer.left() + px(0.5), outer.center().y),
            gpui::point(outer.right() - px(0.5), outer.center().y),
        ] {
            assert_eq!(rings.iter().filter(|quad| quad.content_mask.bounds.contains(&sample.scale(scale))).count(), 1,
                "Each visible edge is painted once");
        }
    });
}

#[test]
fn booking_range_restarts_completes_and_rejects_blocked_spans() {
    let start = date(2026, 11, 10);
    let end = date(2026, 11, 15);
    let rules = BookingRules { min_nights: 2, max_nights: Some(7), booked: Rc::new(|date| date.day() == 12), available: Rc::new(|_| true) };
    assert_eq!(rules.request(CalendarValue::Range(None), start, false, &|_| true), CalendarValue::Range(Some(CalendarRange::new(start, None))));
    let pending = CalendarValue::Range(Some(CalendarRange::new(start, None)));
    assert_eq!(rules.request(pending, end, false, &|_| true), CalendarValue::Range(Some(CalendarRange::new(end, None))));
    let unrestricted = BookingRules { min_nights: 2, max_nights: Some(7), booked: Rc::new(|_| false), available: Rc::new(|_| true) };
    assert_eq!(unrestricted.request(pending, end, false, &|_| true), CalendarValue::Range(Some(CalendarRange::new(start, Some(end)))));
    assert_eq!(unrestricted.request(pending, start.succ_opt().unwrap(), false, &|_| true), CalendarValue::Range(Some(CalendarRange::new(start.succ_opt().unwrap(), None))));
    assert_eq!(unrestricted.request(pending, date(2026, 11, 20), false, &|_| true), CalendarValue::Range(Some(CalendarRange::new(date(2026, 11, 20), None))));
    assert_eq!(unrestricted.request(CalendarValue::Range(Some(CalendarRange::new(start, Some(end)))), end, false, &|_| true), CalendarValue::Range(Some(CalendarRange::new(end, None))));
}


struct BookingHarness {
    value: CalendarValue,
    changes: Vec<CalendarValue>,
}
impl Render for BookingHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, value: &CalendarValue, _, cx| {
            this.value = *value;
            this.changes.push(*value);
            cx.notify();
        });
        Calendar::new("booking-calendar", self.value, date(2026, 11, 1), date(2026, 11, 10))
            .restart_range_on_select()
            .range_nights(2, Some(7))
            .booked_dates(|day| day == date(2026, 11, 12))
            .available_dates(|day| day.weekday() != CalendarWeekday::Sun)
            .show_week_numbers()
            .number_of_months(NonZeroUsize::new(2).unwrap())
            .on_change(move |value, _, window, cx| change(&value, window, cx))
    }
}
#[gpui::test]
fn booking_constraints_and_escape_restore_the_controlled_range(cx: &mut TestAppContext) {
    let previous = CalendarValue::Range(Some(CalendarRange::new(date(2026, 11, 16), Some(date(2026, 11, 18)))));
    let (view, cx) = cx.add_window_view(|_, _| BookingHarness { value: previous, changes: Vec::new() });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, cx| activate(window, cx, "Tuesday, November 10, 2026", gpui::accesskit::Action::Click));
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.value), CalendarValue::Range(Some(CalendarRange::new(date(2026, 11, 10), None))));
    key(cx, "escape");
    assert_eq!(view.read_with(cx, |view, _| view.value), previous);
    cx.update(|window, cx| activate(window, cx, "Tuesday, November 10, 2026", gpui::accesskit::Action::Click));
    draw(cx);
    cx.update(|window, cx| activate(window, cx, "Friday, November 13, 2026", gpui::accesskit::Action::Click));
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.value), CalendarValue::Range(Some(CalendarRange::new(date(2026, 11, 13), None))));
    let count = view.read_with(cx, |view, _| view.changes.len());
    cx.update(|window, cx| activate(window, cx, "Thursday, November 12, 2026, booked", gpui::accesskit::Action::Click));
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.changes.len()), count);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert!(nodes.values().any(|node| node["aria"]["role"] == "RowHeader" && node["aria"]["label"] == "Week 45"));
        assert_eq!(nodes.values().filter(|node| node["aria"]["label"] == "Tuesday, December 1, 2026").count(), 1, "Multi-month booking hides duplicate outside dates");
    });
}

#[test]
fn booking_span_checks_reversed_dates_and_calendar_boundaries() {
    let rules = BookingRules { min_nights: 0, max_nights: None, booked: Rc::new(|_| false), available: Rc::new(|_| true) };
    let start = date(2026, 12, 31);
    let pending = CalendarValue::Range(Some(CalendarRange::new(start, None)));
    assert_eq!(rules.request(pending, date(2026, 12, 29), false, &|_| true), CalendarValue::Range(Some(CalendarRange::new(date(2026, 12, 29), Some(start)))));
    assert_eq!(rules.request(pending, date(2027, 1, 2), false, &|day| day != date(2027, 1, 1)), CalendarValue::Range(Some(CalendarRange::new(date(2027, 1, 2), None))));
    assert!(rules.span_enabled(CalendarDate::MAX, CalendarDate::MAX, &|_| true));
    assert!(!rules.span_enabled(CalendarDate::MAX, CalendarDate::MAX, &|_| false));
    assert_eq!(rules.request(CalendarValue::Single(Some(start)), start, false, &|_| true), CalendarValue::Single(None), "Single mode retains the optional toggle rule");
}

#[test]
fn preview_keeps_the_new_day_when_the_previous_day_leaves_in_either_direction() {
    let a = date(2026, 11, 10);
    let b = date(2026, 11, 11);
    for (previous, next) in [(a, b), (b, a)] {
        let hovered = hover_target(Some(previous), DayHover::Enter(next));
        assert_eq!(hover_target(hovered, DayHover::Leave(previous)), Some(next));
        assert_eq!(hover_target(hovered, DayHover::Leave(next)), None);
        let cleared = hover_target(Some(previous), DayHover::Leave(previous));
        assert_eq!(hover_target(cleared, DayHover::Enter(next)), Some(next));
    }
}

struct DetailCalendar;
impl Render for DetailCalendar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Calendar::new("detail-calendar", CalendarValue::Single(None), date(2026, 11, 1), date(2026, 11, 10))
            .cell_size(px(56.))
            .day_underlay(|_, _, _, _| Button::new("decoration").accessibility_label("Decoration action").size_full().child("Decoration").on_click(|_, _, _| panic!("Decorations must be inert")).into_any_element())
            .day_content(|_, _, _, _| panic!("The last content setter must replace this renderer"))
            .prepared_day_content(|facts, _, _| {
                let mut content = div().size_full().flex().flex_col().child(facts.date.format("%-d").to_string());
                if let Some(detail) = facts.detail { content = content.child(detail.into_content()); }
                content.into_any_element()
            })
            .day_detail(|day, state, _, _| if state.outside { None } else { Some(CalendarDayDetail::new(format!("${}", 99 + day.day()), div().child(format!("${}", 99 + day.day())))) })
    }
}
#[gpui::test]
fn detail_and_underlay_keep_one_native_control_per_day(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| DetailCalendar);
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert_eq!(nodes.values().filter(|node| node["aria"]["role"] == "GridCell").count(), 35);
        assert!(!nodes.values().any(|node| node["aria"]["label"] == "Decoration action"));
        assert_eq!(tree["frame"]["tab_stop_count"], 3, "Underlays cannot add focus stops");
        assert_eq!(nodes.values().filter(|node| node["aria"]["label"] == "Tuesday, November 10, 2026").count(), 1);
        let today = nodes.values().find(|node| node["aria"]["label"] == "Tuesday, November 10, 2026").unwrap();
        assert!(!today["aria"]["described_by"].as_array().unwrap().is_empty());
        assert!(nodes.values().any(|node| node["aria"]["label"] == "$109"));
        let outside = nodes.values().find(|node| node["aria"]["label"] == "Tuesday, December 1, 2026").unwrap();
        assert!(outside["aria"].get("described_by").is_none());
    });
}

#[test]
fn custom_cell_size_rejects_nonfinite_and_nonpositive_dimensions() {
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0., -1.] {
        let result = std::panic::catch_unwind(|| Calendar::new("invalid-size", CalendarValue::Single(None), date(2026, 11, 1), date(2026, 11, 10)).cell_size(px(invalid)));
        assert!(result.is_err(), "Invalid cell size {invalid:?} must be rejected");
    }
}

struct MeasuredCalendar {
    scale: f32,
    facts: Rc<std::cell::RefCell<Option<CalendarVisualFacts>>>,
}
impl Render for MeasuredCalendar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let facts = self.facts.clone();
        let calendar = Calendar::new("visual-calendar", CalendarValue::Range(Some(CalendarRange::new(date(2026, 11, 10), None))), date(2026, 11, 1), date(2026, 11, 10))
            .restart_range_on_select()
            .number_of_months(NonZeroUsize::new(2).unwrap())
            .presentation(CalendarPresentation::new(
                move |snapshot, _, _| {
                    *facts.borrow_mut() = Some(snapshot.clone());
                    Button::new("decorative-background").accessibility_label("Decorative background action").size_full().on_click(|_, _, _| panic!("Inert layers cannot activate")).into_any_element()
                },
                |_, _, _| Button::new("decorative-overlay").accessibility_label("Decorative overlay action").into_any_element(),
                |_, _, button, _, _| gpui::deferred(button).with_priority(2).into_any_element(),
            ));
        div().scale(self.scale).child(calendar)
    }
}
#[gpui::test]
fn current_frame_calendar_facts_include_all_days_and_observe_bidirectional_hover_and_press(cx: &mut TestAppContext) {
    let facts = Rc::new(std::cell::RefCell::new(None));
    let (_, cx) = cx.add_window_view(|_, _| MeasuredCalendar { scale: 1., facts: facts.clone() });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    let snapshot = facts.borrow().as_ref().unwrap().clone();
    assert_eq!(snapshot.days.len(), 61, "Focused/deferred and ordinary days are measured in the same frame");
    assert_eq!(snapshot.navigation.len(), 2, "Prepared navigation facts must exist before the deferred decorator paints its native buttons");
    assert!(snapshot.bounds.size.width > px(0.));
    let a = date(2026, 11, 10);
    let b = date(2026, 12, 1);
    let a_bounds = snapshot.days.iter().find(|day| day.date == a).unwrap().bounds;
    let b_bounds = snapshot.days.iter().find(|day| day.date == b).unwrap().bounds;
    for (point, expected) in [(a_bounds.center(), a), (b_bounds.center(), b), (a_bounds.center(), a)] {
        cx.simulate_mouse_move(point, None, gpui::Modifiers::default());
        draw(cx);
        assert_eq!(facts.borrow().as_ref().unwrap().hovered, Some(expected));
    }
    cx.simulate_mouse_down(a_bounds.center(), gpui::MouseButton::Left, gpui::Modifiers::default());
    draw(cx);
    assert!(facts.borrow().as_ref().unwrap().pressed);
    let outside = gpui::point(snapshot.bounds.right() + px(10.), snapshot.bounds.bottom() + px(10.));
    cx.simulate_mouse_up(outside, gpui::MouseButton::Left, gpui::Modifiers::default());
    draw(cx);
    assert!(!facts.borrow().as_ref().unwrap().pressed);
    assert_eq!(facts.borrow().as_ref().unwrap().value, CalendarValue::Range(Some(CalendarRange::new(a, None))));
    key(cx, "right");
    assert_eq!(facts.borrow().as_ref().unwrap().display_value, CalendarValue::Range(Some(CalendarRange::new(a, Some(date(2026, 11, 11))))));
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert!(!nodes.values().any(|node| node["aria"]["label"] == "Decorative background action" || node["aria"]["label"] == "Decorative overlay action"));
        assert_eq!(tree["frame"]["tab_stop_count"], 3);
    });
}
#[gpui::test]
fn deferred_navigation_facts_match_same_frame_native_button_bounds_under_ancestor_scale(cx: &mut TestAppContext) {
    for scale in [1., 1.5] {
        let facts = Rc::new(RefCell::new(None));
        let (_, visual) = cx.add_window_view(|_, _| MeasuredCalendar { scale, facts: facts.clone() });
        visual.update(|window, _| { window.simulate_a11y_activation().unwrap(); });
        draw(visual);
        let snapshot = facts.borrow().as_ref().unwrap().clone();
        assert_eq!(snapshot.navigation.len(), 2, "The first prepared snapshot includes deferred native navigation; ancestor_scale={scale}");
        visual.update(|window, _| {
            let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
            for observed in &snapshot.navigation {
                let label = match observed.direction { CalendarNavigation::Previous => "Previous month", CalendarNavigation::Next => "Next month" };
                let node = tree["nodes"].as_object().unwrap().values().find(|node| node["aria"]["label"] == label).unwrap();
                let id = node["accesskit_id"].as_str().unwrap().parse::<u64>().unwrap();
                let actual = window.debug_a11y_node(gpui::accesskit::NodeId(id)).unwrap().bounds().unwrap();
                let expected = observed.bounds.scale(window.scale_factor());
                for (actual, expected) in [(actual.x0, expected.left().0), (actual.y0, expected.top().0), (actual.width(), expected.size.width.0), (actual.height(), expected.size.height.0)] {
                    assert!((actual - f64::from(expected)).abs() < 1., "Prepared navigation matches the actual native control in the same frame; label={label}, ancestor_scale={scale}, observed={:?}", observed.bounds);
                }
            }
        });
    }
}
struct ResponsiveCalendar {
    parent_width: Pixels,
    value: CalendarValue,
    bounds: Rc<std::cell::RefCell<BTreeMap<CalendarDate, gpui::Bounds<Pixels>>>>,
}
impl Render for ResponsiveCalendar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bounds = self.bounds.clone();
        let change = cx.listener(|this, value: &CalendarValue, _, cx| {
            this.value = *value;
            cx.notify();
        });
        div().w(self.parent_width).child(
            Calendar::new(
                "responsive-calendar",
                self.value,
                date(2026, 11, 1),
                date(2026, 11, 10),
            )
            .restart_range_on_select()
            .number_of_months(NonZeroUsize::new(2).unwrap())
            .orientation(CalendarOrientation::Auto)
            .day_content(move |day, _, _, _| {
                let bounds = bounds.clone();
                div()
                    .size_full()
                    .child(day.format("%-d").to_string())
                    .on_prepainted(move |measured, window, _| {
                        bounds
                            .borrow_mut()
                            .insert(day, window.element_to_window(measured));
                    })
                    .into_any_element()
            })
            .on_change(move |value, _, window, cx| change(&value, window, cx)),
        )
    }
}
#[gpui::test]
fn auto_orientation_follows_parent_width_without_changing_window_or_native_selection(
    cx: &mut TestAppContext,
) {
    let bounds = Rc::new(std::cell::RefCell::new(BTreeMap::new()));
    let (view, cx) = cx.add_window_view(|_, _| ResponsiveCalendar {
        parent_width: px(600.),
        value: CalendarValue::Single(Some(date(2026, 11, 10))),
        bounds: bounds.clone(),
    });
    cx.update(|window, _| {
        window.simulate_a11y_activation().unwrap();
    });
    draw(cx);
    let first = bounds.borrow()[&date(2026, 11, 10)];
    let second = bounds.borrow()[&date(2026, 12, 8)];
    assert!(
        second.left() > first.left(),
        "wide parent places months side by side"
    );
    cx.simulate_click(first.center(), gpui::Modifiers::default());
    draw(cx);
    view.update(cx, |view, cx| {
        view.parent_width = px(300.);
        cx.notify();
    });
    draw(cx);
    let first = bounds.borrow()[&date(2026, 11, 10)];
    let second = bounds.borrow()[&date(2026, 12, 8)];
    assert_eq!(
        second.left(),
        first.left(),
        "narrow parent stacks equal month columns"
    );
    assert!(second.top() > first.top());
    key(cx, "right");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        CalendarValue::Single(Some(date(2026, 11, 11)))
    );
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let headers = tree["nodes"].as_object().unwrap().values().filter(|node| node["aria"]["role"] == "ColumnHeader").count();
        assert_eq!(headers, 14, "both native month grids retain their own semantic weekday headers; the sticky copy is decorative");
    });
    view.update(cx, |view, cx| {
        view.parent_width = px(600.);
        cx.notify();
    });
    draw(cx);
    assert!(
        bounds.borrow()[&date(2026, 12, 8)].left() > bounds.borrow()[&date(2026, 11, 10)].left()
    );
}

#[test]
fn retained_month_lifetime_restarts_on_navigation_and_clears_on_resize_or_expiry() {
    let now = Instant::now();
    let duration = MotionDuration::from_millis(100);
    let november = CalendarViewport { month: date(2026, 11, 1), count: NonZeroUsize::new(2).unwrap() };
    let december = CalendarViewport { month: date(2026, 12, 1), count: november.count };
    assert!(retained_month(november, november, None, Some(duration), now).is_none());
    let retained = retained_month(november, december, None, Some(duration), now);
    assert_eq!(retained.unwrap().month, november.month);
    assert_eq!(retained_month(december, december, retained, Some(duration), now + duration / 2).unwrap().month, november.month);
    assert!(retained_month(december, december, retained, Some(duration), now + duration).is_none());
    let january = CalendarViewport { month: date(2027, 1, 1), count: november.count };
    let interrupted = retained_month(december, january, retained, Some(duration), now + duration / 2).unwrap();
    assert_eq!(interrupted.month, december.month);
    assert_eq!(interrupted.expires, now + duration + duration / 2);
    let resized = CalendarViewport { month: december.month, count: NonZeroUsize::new(1).unwrap() };
    assert!(retained_month(december, resized, retained, Some(duration), now).is_none());
    assert!(retained_month(november, december, retained, None, now).is_none());
    assert!(retained_month(november, december, retained, Some(MotionDuration::ZERO), now).is_none());
}
struct RetainedCalendar {
    month: CalendarDate,
    value: CalendarValue,
    frames: Rc<std::cell::RefCell<Vec<(CalendarDate, Option<CalendarDate>, bool)>>>,
    visible_days: Rc<std::cell::Cell<usize>>,
}
impl Render for RetainedCalendar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let month = cx.listener(|this, month: &CalendarDate, _, cx| { this.month = *month; cx.notify(); });
        let value = cx.listener(|this, value: &CalendarValue, _, cx| { this.value = *value; cx.notify(); });
        let frames = self.frames.clone();
        let visible_days = self.visible_days.clone();
        Calendar::new("retained-calendar", self.value, self.month, date(2026, 11, 10))
            .restart_range_on_select()
            .number_of_months(NonZeroUsize::new(2).unwrap())
            .presentation(CalendarPresentation::new(
                move |facts, _, _| { visible_days.set(facts.days.len()); gpui::Empty.into_any_element() },
                |_, _, _| gpui::Empty.into_any_element(),
                |_, _, button, _, _| button.into_any_element(),
            ).month_motion(CalendarMonthMotion::new(
                MotionDuration::from_millis(100),
                |frame, _, _| {
                    let mut caption = div().id("motion-caption").relative().flex_1().child(div().id("current-caption").child(frame.current));
                    if let Some(previous) = frame.previous { caption = caption.child(div().id("previous-caption").absolute().inset_0().child(previous)); }
                    caption.into_any_element()
                },
                move |frame, _, _| {
                    frames.borrow_mut().push((frame.month, frame.previous_month, frame.previous.is_some()));
                    let mut grid = div().id("motion-grid").relative().child(div().id("current-grid").child(frame.current));
                    if let Some(previous) = frame.previous { grid = grid.child(div().id("previous-grid").absolute().inset_0().child(previous)); }
                    grid.into_any_element()
                },
            )))
            .on_month_change(move |date, window, cx| month(&date, window, cx))
            .on_change(move |date, _, window, cx| value(&date, window, cx))
    }
}
#[gpui::test]
fn retained_overlapping_months_exclude_outgoing_input_ax_and_measurement(cx: &mut TestAppContext) {
    let frames = Rc::new(std::cell::RefCell::new(Vec::new()));
    let visible_days = Rc::new(std::cell::Cell::new(0));
    let (view, cx) = cx.add_window_view(|_, _| RetainedCalendar {
        month: date(2026, 11, 1), value: CalendarValue::Single(None), frames: frames.clone(), visible_days: visible_days.clone(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    assert_eq!(visible_days.get(), 61);
    cx.update(|window, cx| activate(window, cx, "Next month", gpui::accesskit::Action::Click));
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.month), date(2026, 12, 1));
    assert_eq!(visible_days.get(), 62, "Old November measurements cannot enter the current December/January snapshot");
    assert!(frames.borrow().iter().any(|frame| *frame == (date(2026, 12, 1), Some(date(2026, 11, 1)), true)));
    assert!(frames.borrow().iter().any(|frame| *frame == (date(2027, 1, 1), Some(date(2026, 12, 1)), false)), "The overlapping December month is drawn by its incoming slot only");
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert_eq!(nodes.values().filter(|node| node["aria"]["role"] == "Grid").count(), 2);
        assert!(!nodes.values().any(|node| node["aria"]["label"] == "November 2026"));
        assert_eq!(tree["frame"]["tab_stop_count"], 3);
    });
    cx.update(|window, cx| activate(window, cx, "Sunday, January 10, 2027", gpui::accesskit::Action::Click));
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.value), CalendarValue::Single(Some(date(2027, 1, 10))));
    cx.update(|window, cx| activate(window, cx, "Previous month", gpui::accesskit::Action::Click));
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.month), date(2026, 11, 1));
    assert_eq!(visible_days.get(), 61);
    cx.executor().advance_clock(MotionDuration::from_millis(110));
    frames.borrow_mut().clear();
    draw(cx);
    assert!(frames.borrow().iter().all(|frame| frame.1.is_none() && !frame.2), "Expired old-month subtrees and handles must leave the rendering path");
}

#[test]
fn month_completion_waits_for_every_rendered_segment_and_can_be_retargeted() {
    let completion = CalendarMonthCompletion::default();
    assert!(!completion.is_complete());
    completion.mark_pending("caption");
    completion.mark_pending("grid");
    completion.mark_finished("caption");
    assert!(!completion.is_complete());
    completion.mark_finished("grid");
    assert!(completion.is_complete());
    completion.mark_pending("grid");
    assert!(!completion.is_complete());
}
struct FillCalendar {
    width: Pixels,
    week_numbers: bool,
    value: CalendarValue,
    bounds: Rc<RefCell<BTreeMap<CalendarDate, Bounds<Pixels>>>>,
}
impl Render for FillCalendar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let observed = self.bounds.clone();
        let change = cx.listener(|this, value: &CalendarValue, _, cx| {
            this.value = *value;
            cx.notify();
        });
        let mut calendar = Calendar::new(
            "fill-calendar",
            self.value,
            date(2026, 11, 1),
            date(2026, 11, 10),
        )
        .fill(true)
        .day_content(move |day, _, _, _| {
            let observed = observed.clone();
            div()
                .size_full()
                .child(day.format("%-d").to_string())
                .on_prepainted(move |bounds, window, _| {
                    observed
                        .borrow_mut()
                        .insert(day, window.element_to_window(bounds));
                })
                .into_any_element()
        })
        .on_change(move |value, _, window, cx| change(&value, window, cx));
        if self.week_numbers {
            calendar = calendar.show_week_numbers();
        }
        div().w(self.width).min_w(px(0.)).child(calendar)
    }
}
#[gpui::test]
fn fill_uses_parent_width_keeps_week_column_fixed_and_caps_rows_with_native_hit_and_ax(
    cx: &mut TestAppContext,
) {
    for week_numbers in [false, true] {
        let bounds = Rc::new(RefCell::new(BTreeMap::new()));
        let (view, visual) = cx.add_window_view(|_, _| FillCalendar {
            width: px(140.),
            week_numbers,
            value: CalendarValue::Single(None),
            bounds: bounds.clone(),
        });
        visual.update(|window, _| {
            window.simulate_a11y_activation().unwrap();
        });
        for width in [140., 420.] {
            view.update(visual, |view, cx| {
                view.width = px(width);
                view.value = CalendarValue::Single(None);
                cx.notify();
            });
            draw(visual);
            let first = bounds.borrow()[&date(2026, 11, 2)];
            let next = bounds.borrow()[&date(2026, 11, 3)];
            let following_week = bounds.borrow()[&date(2026, 11, 9)];
            let expected_column = (width - if week_numbers { 24. } else { 0. }) / 7.;
            let expected_height = expected_column.min(32.);
            let row_headers = visual.update(|window, _| {
                let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
                tree["nodes"].as_object().unwrap().values().filter(|node| node["aria"]["role"] == "RowHeader").map(|node| {
                    let id = node["accesskit_id"].as_str().unwrap().parse::<u64>().unwrap();
                    (node["aria"]["label"].as_str().unwrap().to_owned(), window.debug_a11y_node(gpui::accesskit::NodeId(id)).unwrap().bounds())
                }).collect::<Vec<_>>()
            });
            assert!(
                (f32::from(next.center().x - first.center().x) - expected_column).abs() < 1.,
                "day columns divide the actual parent width; width={width}, week_numbers={week_numbers}, expected_column={expected_column}, first={first:?}, next={next:?}, following_week={following_week:?}"
            );
            assert!(
                (f32::from(following_week.top() - first.top()) - expected_height).abs() < 1.,
                "row height follows the narrow column and caps at cell_size; width={width}, week_numbers={week_numbers}, expected_column={expected_column}, expected_height={expected_height}, first={first:?}, next={next:?}, following_week={following_week:?}, row_headers={row_headers:?}"
            );
            assert!(
                (f32::from(first.size.width) - expected_height).abs() < 1.,
                "native day button stays a capped square inside the wide day column"
            );
            assert!((f32::from(first.size.height) - expected_height).abs() < 1.);
            visual.simulate_click(next.center(), gpui::Modifiers::default());
            draw(visual);
            assert_eq!(
                view.read_with(visual, |view, _| view.value),
                CalendarValue::Single(Some(date(2026, 11, 3)))
            );
            visual.update(|window, _| {
                let tree: gpui::private::serde_json::Value =
                    gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                        .unwrap();
                let nodes = tree["nodes"].as_object().unwrap();
                let selected = nodes
                    .values()
                    .filter(|node| {
                        node["aria"]["role"] == "GridCell" && node["aria"]["selected"] == true
                    })
                    .collect::<Vec<_>>();
                assert_eq!(selected.len(), 1);
                assert_eq!(selected[0]["aria"]["label"], "Tuesday, November 3, 2026");
                let navigation = nodes.values().find(|node| node["aria"]["label"] == "Next month").unwrap();
                let id = navigation["accesskit_id"].as_str().unwrap().parse::<u64>().unwrap();
                let actual = window.debug_a11y_node(gpui::accesskit::NodeId(id)).unwrap().bounds().unwrap();
                let scale = f64::from(window.scale_factor());
                assert!((actual.width() / scale - f64::from(expected_height)).abs() < 1., "native navigation width is min(column, cell): {actual:?}");
                assert!((actual.height() / scale - f64::from(expected_height)).abs() < 1., "native navigation height is min(column, cell): {actual:?}");
                if week_numbers {
                    let node = nodes
                        .values()
                        .find(|node| node["aria"]["role"] == "RowHeader")
                        .unwrap();
                    let id = node["accesskit_id"]
                        .as_str()
                        .unwrap()
                        .parse::<u64>()
                        .unwrap();
                    let actual = window
                        .debug_a11y_node(gpui::accesskit::NodeId(id))
                        .unwrap()
                        .bounds()
                        .unwrap();
                    assert!(
                        (actual.width() / f64::from(window.scale_factor()) - 24.).abs() < 1.,
                        "week-number width stays cell_size * .75"
                    );
                }
            });
        }
    }
}

struct CancelHarness {
    value: CalendarValue,
    selections: usize,
    cancellations: usize,
}
impl Render for CancelHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, value: &CalendarValue, _, cx| {
            this.value = *value;
            this.selections += 1;
            cx.notify();
        });
        let cancel = cx.listener(|this, value: &Option<CalendarRange>, _, cx| {
            this.value = CalendarValue::Range(*value);
            this.cancellations += 1;
            cx.notify();
        });
        Calendar::new("cancel-calendar", self.value, date(2026, 11, 1), date(2026, 11, 10))
            .restart_range_on_select()
            .on_change(move |value, _, window, cx| change(&value, window, cx))
            .on_range_cancel(move |value, window, cx| cancel(&value, window, cx))
    }
}
#[gpui::test]
fn explicit_range_cancellation_does_not_emit_a_selection(cx: &mut TestAppContext) {
    let previous = CalendarValue::Range(Some(CalendarRange::new(date(2026, 11, 8), Some(date(2026, 11, 12)))));
    let (view, cx) = cx.add_window_view(|_, _| CancelHarness {
        value: previous, selections: 0, cancellations: 0,
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, cx| activate(window, cx, "Sunday, November 8, 2026", gpui::accesskit::Action::Click));
    draw(cx);
    key(cx, "escape");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value), previous);
    assert_eq!(view.read_with(cx, |v, _| (v.selections, v.cancellations)), (1, 1));
}
