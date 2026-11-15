use super::*;
use gpui::{Bounds, Context, Pixels, Render, TestAppContext, VisualTestContext};
use std::cell::Cell;

struct Example {
    value: CalendarValue,
    tokens: ComponentTheme,
    cell_size: Option<Pixels>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}
impl Render for Example {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, value: &CalendarValue, _, cx| {
            this.value = *value;
            cx.notify();
        });
        let day = CalendarDate::from_ymd_opt(2026, 11, 10).unwrap();
        let bounds = self.bounds.clone();
        let calendar = match self.cell_size {
            Some(cell_size) => calendar_with_cell_size_with_tokens(
                "calendar",
                self.value,
                day,
                day,
                cell_size,
                self.tokens.clone(),
                window,
                cx,
            ),
            None => calendar_with_tokens(
                "calendar",
                self.value,
                day,
                day,
                self.tokens.clone(),
                window,
                cx,
            ),
        };
        div()
            .flex()
            .items_start()
            .child(calendar.on_change(move |value, _, window, cx| change(&value, window, cx)))
            .on_children_prepainted(move |children, window, _| {
                bounds.set(window.element_to_window(children[0]));
            })
    }
}
fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}
#[gpui::test]
fn actual_control_preserves_day_names_selection_and_reference_cell_width(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let (view, cx) = cx.add_window_view(|_, _| Example {
        value: CalendarValue::Single(None),
        tokens: crate::verification::tokens(),
        cell_size: None,
        bounds: bounds.clone(),
    });
    cx.update(|window, _| {
        window.simulate_a11y_activation().unwrap();
    });
    draw(cx);
    assert_eq!(bounds.get().size.width, px(36. * 7. + 16.));
    cx.update(|window, cx| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let node = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["label"] == "Tuesday, November 10, 2026")
            .expect("Native day name is retained by the content slot");
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action: gpui::accesskit::Action::Click,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node: gpui::accesskit::NodeId(
                    node["accesskit_id"].as_str().unwrap().parse().unwrap(),
                ),
                data: None,
            },
            cx,
        );
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        CalendarValue::Single(CalendarDate::from_ymd_opt(2026, 11, 10))
    );
    view.update(cx, |view, cx| {
        view.tokens.size = ControlSize::Compact;
        cx.notify();
    });
    draw(cx);
    assert_eq!(bounds.get().size.width, px(32. * 7. + 16.));
}

#[gpui::test]
fn custom_cell_size_updates_caption_weekdays_and_day_grid_together(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let (_, cx) = cx.add_window_view(|_, _| Example {
        value: CalendarValue::Single(None),
        tokens: crate::verification::tokens(),
        cell_size: Some(px(56.)),
        bounds: bounds.clone(),
    });
    draw(cx);
    assert_eq!(bounds.get().size.width, px(56. * 7. + 16.));
    assert_eq!(
        bounds.get().size.height,
        px(56. + 4. + 44. + 56. * 5. + 16.)
    );
}

struct PressExample {
    pressed: bool,
}
impl Render for PressExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tokens = crate::verification::tokens();
        div()
            .relative()
            .w(px(40.))
            .h(px(40.))
            .child(calendar_press_surface(
                self.pressed,
                if self.pressed { tokens.extras(ThemeScheme::Light).active() } else { tokens.extras(ThemeScheme::Light).hover() },
                px(8.),
                &tokens,
            ))
    }
}
#[gpui::test]
fn press_spread_uses_80ms_in_and_180ms_out_without_resizing_the_hover_rect(
    cx: &mut TestAppContext,
) {
    cx.update(crate::verification::install_theme);
    let (view, cx) = cx.add_window_view(|_, _| PressExample { pressed: false });
    draw(cx);
    let radius = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let shadows = window.painted_shadows();
            shadows
                .first()
                .expect("Press spread shadow")
                .corner_radii
                .top_left
                .0
                / window.scale_factor()
        })
    };
    let rest = radius(cx);
    view.update(cx, |view, cx| {
        view.pressed = true;
        cx.notify();
    });
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(80));
    draw(cx);
    let pressed = radius(cx);
    assert!((rest - pressed - 1.).abs() < 0.01);
    view.update(cx, |view, cx| {
        view.pressed = false;
        cx.notify();
    });
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(80));
    draw(cx);
    assert!(radius(cx) < rest);
    cx.executor().advance_clock(Duration::from_millis(100));
    draw(cx);
    assert!((radius(cx) - rest).abs() < 0.01);
}

fn handover_facts(
    value: CalendarValue,
    display_value: CalendarValue,
    hovered: Option<CalendarDate>,
) -> CalendarVisualFacts {
    CalendarVisualFacts {
        id: "handover".into(),
        bounds: Bounds::default(),
        days: Vec::new(),
        navigation: Vec::new(),
        hovered,
        hovered_navigation: None,
        pressed: false,
        value,
        display_value,
        focus_visible: None,
        strip: None,
    }
}
#[test]
fn committed_preview_endpoint_keeps_an_immediate_fill_until_normal_fades_finish() {
    let start = CalendarDate::from_ymd_opt(2026, 11, 10).unwrap();
    let end = CalendarDate::from_ymd_opt(2026, 11, 13).unwrap();
    let pending = CalendarValue::Range(Some(kinu_ui::CalendarRange::new(start, None)));
    let complete = CalendarValue::Range(Some(kinu_ui::CalendarRange::new(start, Some(end))));
    let now = std::time::Instant::now();
    let hold = Duration::from_millis(200);
    let mut handover = CalendarHandover {
        picking_end: None,
        fill: None,
    };
    assert_eq!(
        handover.update(&handover_facts(pending, complete, None), now, hold),
        None
    );
    assert_eq!(
        handover.update(&handover_facts(complete, complete, Some(end)), now, hold),
        Some(end)
    );
    assert_eq!(
        handover.update(&handover_facts(complete, complete, None), now + hold, hold),
        None
    );
}
#[test]
fn restoring_another_range_does_not_claim_a_commit_handover() {
    let start = CalendarDate::from_ymd_opt(2026, 11, 10).unwrap();
    let end = CalendarDate::from_ymd_opt(2026, 11, 13).unwrap();
    let pending = CalendarValue::Range(Some(kinu_ui::CalendarRange::new(start, None)));
    let proposed = CalendarValue::Range(Some(kinu_ui::CalendarRange::new(start, Some(end))));
    let restored = CalendarValue::Range(Some(kinu_ui::CalendarRange::new(start, Some(start))));
    let now = std::time::Instant::now();
    let hold = Duration::from_millis(200);
    let mut handover = CalendarHandover {
        picking_end: None,
        fill: None,
    };
    handover.update(&handover_facts(pending, proposed, Some(end)), now, hold);
    assert_eq!(
        handover.update(&handover_facts(restored, restored, None), now, hold),
        None
    );
}

struct ContinuityExample {
    month: CalendarDate,
    january: Rc<Cell<Option<Bounds<Pixels>>>>,
}
impl Render for ContinuityExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let month = cx.listener(|this, month: &CalendarDate, _, cx| {
            this.month = *month;
            cx.notify();
        });
        let january = self.january.clone();
        let marker = CalendarDate::from_ymd_opt(2027, 1, 4).unwrap();
        calendar_with_tokens(
            "continuous-calendar",
            CalendarValue::Single(None),
            self.month,
            CalendarDate::from_ymd_opt(2026, 11, 10).unwrap(),
            crate::verification::tokens(),
            window,
            cx,
        )
        .number_of_months(std::num::NonZeroUsize::new(2).unwrap())
        .orientation(kinu_ui::CalendarOrientation::Horizontal)
        .first_weekday(kinu_ui::CalendarWeekday::Mon)
        .on_month_change(move |value, window, cx| month(&value, window, cx))
        .prepared_day_content(move |facts, _, _| {
            let mut content = div().size_full().child(facts.date.to_string());
            if facts.date == marker && !facts.state.outside {
                let january = january.clone();
                content =
                    content
                        .bg(gpui::rgb(0xff00ff))
                        .on_prepainted(move |bounds, window, _| {
                            january.set(Some(window.element_to_window(bounds)));
                        });
            }
            content.into_any_element()
        })
    }
}
fn next_accessible_month(cx: &mut VisualTestContext) {
    accessible_month_control(cx, "Next month");
}
fn accessible_month_control(cx: &mut VisualTestContext, label: &str) {
    cx.update(|window, cx| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let next = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["label"] == label)
            .expect("Current accessible month button");
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action: gpui::accesskit::Action::Click,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node: gpui::accesskit::NodeId(
                    next["accesskit_id"].as_str().unwrap().parse().unwrap(),
                ),
                data: None,
            },
            cx,
        );
    });
    draw(cx);
}
fn january_scene_x(cx: &mut VisualTestContext, observed: Bounds<Pixels>) -> f32 {
    cx.update(|window, _| {
        let color = gpui::Hsla::from(gpui::rgb(0xff00ff));
        let quads = window.painted_quads();
        let same_rgb = |actual: gpui::Hsla| (actual.h - color.h).abs() < 0.0001 && (actual.s - color.s).abs() < 0.0001 && (actual.l - color.l).abs() < 0.0001;
        let candidates = quads.iter().filter(|quad| quad.background.as_solid().is_some_and(same_rgb)).collect::<Vec<_>>();
        let markers = candidates.iter().filter(|quad| quad.background.as_solid().expect("Solid marker").a > 0.).collect::<Vec<_>>();
        assert_eq!(markers.len(), 1, "Only the accessible current January draws its marker; prepaint={observed:?}; scene candidates={candidates:?}");
        markers[0].bounds.origin.x.0 / window.scale_factor()
    })
}
#[gpui::test]
fn overlapping_month_keeps_its_visual_position_on_a_second_navigation(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
    let january = Rc::new(Cell::new(None));
    let (view, cx) = cx.add_window_view(|_, _| ContinuityExample {
        month: CalendarDate::from_ymd_opt(2026, 11, 1).unwrap(),
        january: january.clone(),
    });
    cx.simulate_resize(gpui::size(px(900.), px(600.)));
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    next_accessible_month(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.month),
        CalendarDate::from_ymd_opt(2026, 12, 1).unwrap()
    );
    cx.executor().advance_clock(Duration::from_millis(50));
    draw(cx);
    let before = january.get().expect("Current January marker");
    let scene_before = january_scene_x(cx, before);
    january.set(None);
    next_accessible_month(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.month),
        CalendarDate::from_ymd_opt(2027, 1, 1).unwrap()
    );
    let after = january
        .get()
        .expect("Current January after moving from slot one to zero");
    let scene_after = january_scene_x(cx, after);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        assert_eq!(
            tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .filter(|node| node["aria"]["label"] == "Monday, January 4, 2027")
                .count(),
            1,
            "January remains one current accessible month"
        );
    });
    assert!(
        (f32::from(after.origin.x - before.origin.x)).abs() <= 0.5,
        "January jumped between parent slots: before={before:?}, after={after:?}"
    );
    assert!(
        (scene_after - scene_before).abs() <= 1.,
        "January scene reset on the same frame: before={scene_before}, after={scene_after}"
    );
}

struct AutoMotionExample {
    month: CalendarDate,
    width: Pixels,
    rendered: Rc<std::cell::RefCell<Vec<String>>>,
}
impl Render for AutoMotionExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let month = cx.listener(|this, date: &CalendarDate, _, cx| {
            this.month = *date;
            cx.notify();
        });
        let rendered = self.rendered.clone();
        let calendar = calendar_with_tokens(
            "auto-motion-calendar",
            CalendarValue::Single(None),
            self.month,
            CalendarDate::from_ymd_opt(2026, 11, 10).unwrap(),
            crate::verification::tokens(),
            window,
            cx,
        )
        .number_of_months(std::num::NonZeroUsize::new(2).unwrap())
        .orientation(kinu_ui::CalendarOrientation::Auto)
        .on_month_change(move |value, window, cx| month(&value, window, cx))
        .prepared_day_content(move |facts, _, _| {
            if !facts.state.outside && facts.date.format("%d").to_string() == "15" {
                rendered
                    .borrow_mut()
                    .push(facts.date.format("%Y-%m").to_string());
            }
            div()
                .size_full()
                .child(facts.date.format("%-d").to_string())
                .into_any_element()
        });
        div().w(self.width).flex().items_start().child(calendar)
    }
}
#[gpui::test]
fn actual_flow_auto_month_motion_releases_outgoing_after_selected_branch_settles(
    cx: &mut TestAppContext,
) {
    cx.update(crate::verification::install_theme);
    for width in [px(300.), px(700.)] {
        let rendered = Rc::new(std::cell::RefCell::new(Vec::new()));
        let (view, visual) = cx.add_window_view(|_, _| AutoMotionExample {
            month: CalendarDate::from_ymd_opt(2026, 11, 1).unwrap(),
            width,
            rendered: rendered.clone(),
        });
        visual.simulate_resize(gpui::size(px(900.), px(900.)));
        visual.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(visual);
        rendered.borrow_mut().clear();
        next_accessible_month(visual);
        assert!(
            rendered.borrow().iter().any(|month| month == "2026-11"),
            "The old native month is rendered while its exit is active"
        );
        visual.executor().advance_clock(Duration::from_millis(600));
        draw(visual);
        draw(visual);
        rendered.borrow_mut().clear();
        draw(visual);
        assert!(
            !rendered.borrow().iter().any(|month| month == "2026-11"),
            "Unselected Auto branch cannot keep the outgoing month alive"
        );
        assert_eq!(
            view.read_with(visual, |view, _| view.month),
            CalendarDate::from_ymd_opt(2026, 12, 1).unwrap()
        );
        visual.update(|window, _| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let nodes = tree["nodes"].as_object().unwrap();
            assert_eq!(
                nodes
                    .values()
                    .filter(|node| node["aria"]["role"] == "Grid")
                    .count(),
                2
            );
            assert!(
                !nodes
                    .values()
                    .any(|node| node["aria"]["label"] == "November 2026")
            );
        });
        accessible_month_control(visual, "Previous month");
        visual.executor().advance_clock(Duration::from_millis(600));
        draw(visual);
        draw(visual);
        rendered.borrow_mut().clear();
        draw(visual);
        assert!(!rendered.borrow().iter().any(|month| month == "2027-01"));
        assert_eq!(
            view.read_with(visual, |view, _| view.month),
            CalendarDate::from_ymd_opt(2026, 11, 1).unwrap()
        );
    }
}

struct MaskedCalendarExample {
    month: CalendarDate,
    width: Pixels,
}
impl Render for MaskedCalendarExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let month = cx.listener(|this, month: &CalendarDate, _, cx| {
            this.month = *month;
            cx.notify();
        });
        let calendar = calendar_with_tokens(
            "masked-calendar",
            CalendarValue::Single(None),
            self.month,
            CalendarDate::from_ymd_opt(2026, 11, 10).unwrap(),
            crate::verification::tokens(),
            window,
            cx,
        )
        .number_of_months(std::num::NonZeroUsize::new(2).unwrap())
        .orientation(kinu_ui::CalendarOrientation::Auto)
        .on_month_change(move |value, window, cx| month(&value, window, cx))
        .prepared_day_content(|facts, _, _| {
            let mut content = div()
                .size_full()
                .child(facts.date.format("%-d").to_string());
            let marker = if facts.state.outside {
                None
            } else if facts.date == CalendarDate::from_ymd_opt(2026, 11, 11).unwrap() {
                Some(gpui::rgb(0xff00ff))
            } else if facts.date == CalendarDate::from_ymd_opt(2026, 12, 11).unwrap() {
                Some(gpui::rgb(0x00ffff))
            } else {
                None
            };
            if let Some(color) = marker {
                content = content.bg(color).shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(0.), color.into()).spread_radius(px(1.)),
                ]);
            }
            content.into_any_element()
        });
        div().w(self.width).flex().items_start().child(calendar)
    }
}
fn assert_masked_shadow_scene(
    cx: &mut VisualTestContext,
    color: gpui::Hsla,
    width: Pixels,
    phase: &str,
) {
    cx.update(|window, _| {
        let shadows = window.painted_shadows();
        let depths = window.painted_shadow_mask_depths();
        assert_eq!(shadows.len(), depths.len());
        let markers = shadows.iter().zip(depths.iter()).filter(|(shadow, _)| shadow.color.h == color.h && shadow.color.s == color.s && shadow.color.l == color.l && shadow.color.a > 0.).collect::<Vec<_>>();
        let mask_quads = window.painted_alpha_mask_quads();
        let marker_quads = window.painted_quads().into_iter().filter(|quad| {
            quad.background.as_solid().is_some_and(|fill| fill.h == color.h && fill.s == color.s && fill.l == color.l)
        }).map(|quad| (quad.bounds, quad.content_mask.bounds)).collect::<Vec<_>>();
        let shadow_geometry = shadows.iter().zip(depths.iter()).map(|(shadow, depth)| {
            (shadow.color, shadow.bounds, *depth)
        }).collect::<Vec<_>>();
        let mask_geometry = mask_quads.iter().map(|quad| {
            (quad.bounds, quad.content_mask.bounds, quad.background)
        }).collect::<Vec<_>>();
        let diagnostic = format!("width={width:?}, phase={phase}, requested_color={color:?}, marker_quads={marker_quads:?}, shadows={shadow_geometry:?}, mask_quads={mask_geometry:?}");
        assert_eq!(markers.len(), 1, "A current or outgoing month paints its marker exactly once; {diagnostic}");
        let (shadow, depth) = markers[0];
        assert!(*depth > 0, "Focused and ordinary day content must stay inside the alpha scene; {diagnostic}");
        assert!(shadow.bounds.size.width.0 > 0. && shadow.bounds.size.height.0 > 0.);
        let center = shadow.bounds.center();
        assert!(window.painted_alpha_mask_quads().iter().any(|quad| quad.background.as_solid() == Some(gpui::black()) && quad.bounds.contains(&center)), "An opaque region of the prepared mask covers the day marker; {diagnostic}");
    });
}
#[gpui::test]
fn shared_strip_masks_focused_current_and_outgoing_day_scenes(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
    for width in [px(300.), px(700.)] {
        let (_, visual) = cx.add_window_view(|_, _| MaskedCalendarExample {
            month: CalendarDate::from_ymd_opt(2026, 11, 1).unwrap(),
            width,
        });
        visual.simulate_resize(gpui::size(px(900.), px(900.)));
        visual.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(visual);
        visual.update(|window, cx| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let day = tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .find(|node| node["aria"]["label"] == "Tuesday, November 10, 2026")
                .unwrap();
            window.simulate_a11y_action(
                gpui::accesskit::ActionRequest {
                    action: gpui::accesskit::Action::Focus,
                    target_tree: gpui::accesskit::TreeId::ROOT,
                    target_node: gpui::accesskit::NodeId(
                        day["accesskit_id"].as_str().unwrap().parse().unwrap(),
                    ),
                    data: None,
                },
                cx,
            );
        });
        visual.simulate_keystrokes("right");
        draw(visual);
        visual.executor().advance_clock(Duration::from_millis(80));
        draw(visual);
        assert_masked_shadow_scene(visual, gpui::rgb(0xff00ff).into(), width, "focused-initial");
        visual.update(|window, cx| {
            let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light };
            let accent = gpui::Hsla::from((crate::verification::tokens().extras(scheme)).brand);
            assert_eq!(window.painted_quads().iter().filter(|quad| quad.border_color == accent).count(), 4, "One native outline command produces four edge quads without a duplicate day outline");
        });
        next_accessible_month(visual);
        assert_masked_shadow_scene(
            visual,
            gpui::rgb(0xff00ff).into(),
            width,
            "outgoing-next-initial-frame",
        );
        assert_masked_shadow_scene(
            visual,
            gpui::rgb(0x00ffff).into(),
            width,
            "current-next-initial-frame",
        );
        visual.executor().advance_clock(Duration::from_millis(50));
        draw(visual);
        assert_masked_shadow_scene(
            visual,
            gpui::rgb(0x00ffff).into(),
            width,
            "current-after-next-50ms",
        );
        visual.update(|window, _| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let nodes = tree["nodes"].as_object().unwrap();
            assert_eq!(
                nodes
                    .values()
                    .filter(|node| node["aria"]["label"] == "Wednesday, November 11, 2026")
                    .count(),
                0,
                "Retained outgoing November stays outside the accessibility tree; width={width:?}"
            );
            assert_eq!(
                nodes
                    .values()
                    .filter(|node| node["aria"]["label"] == "Friday, December 11, 2026")
                    .count(),
                1,
                "Current December exposes its marker once; width={width:?}"
            );
        });
    }
}

#[test]
fn calendar_world_motion_keeps_position_and_velocity_when_a_month_changes_slots() {
    let month = CalendarDate::from_ymd_opt(2027, 1, 1).unwrap();
    let now = std::time::Instant::now();
    let config = crate::verification::tokens().motion.moderate.spring;
    for axis in [MonthAxis::Horizontal, MonthAxis::Vertical] {
        let mut motion = CalendarWorldMotion::default();
        let scale = gpui::point(1., 1.);
        let origin = gpui::point(px(0.), px(0.));
        let spec = MonthWorldSpec {
            month,
            part: MonthPart::Grid,
            axis,
            slot: 1,
            presence: MonthPresence::Entering,
            travel: 276.,
            direction: 1.,
            opacity: MonthOpacity::Solid,
        };
        motion.begin(axis, origin, scale);
        motion.sample(spec, 276., config, now, false);
        motion.finish();
        let advanced = now + Duration::from_millis(50);
        motion.begin(axis, origin, scale);
        let before = motion.sample(spec, 276., config, advanced, false);
        let velocity = motion.tracks[&(MonthPart::Grid, axis, month)]
            .motion
            .velocity;
        assert!(velocity.abs() > 1.);
        motion.finish();
        motion.begin(axis, origin, scale);
        let after = motion.sample(
            MonthWorldSpec { slot: 0, ..spec },
            0.,
            config,
            advanced,
            false,
        );
        assert!((before.position - after.position).abs() < 0.001);
        assert_eq!(
            velocity,
            motion.tracks[&(MonthPart::Grid, axis, month)]
                .motion
                .velocity
        );
        motion.finish();
        let anchor = gpui::point(px(100.), px(40.));
        motion.begin(axis, anchor, scale);
        let shifted = motion.sample(
            MonthWorldSpec { slot: 0, ..spec },
            axis.coordinate(anchor),
            config,
            advanced,
            false,
        );
        assert!((shifted.position - after.position - axis.coordinate(anchor)).abs() < 0.001);
        assert_eq!(
            velocity,
            motion.tracks[&(MonthPart::Grid, axis, month)]
                .motion
                .velocity
        );
    }
}
#[test]
fn calendar_world_motion_waits_for_the_actual_spring_and_prunes_departed_months() {
    let month = CalendarDate::from_ymd_opt(2027, 1, 1).unwrap();
    let now = std::time::Instant::now();
    let config = crate::verification::tokens().motion.moderate.spring;
    let mut motion = CalendarWorldMotion::default();
    let axis = MonthAxis::Horizontal;
    let origin = gpui::point(px(0.), px(0.));
    let scale = gpui::point(1., 1.);
    let spec = MonthWorldSpec {
        month,
        part: MonthPart::Grid,
        axis,
        slot: 0,
        presence: MonthPresence::Entering,
        travel: 8_000.,
        direction: 1.,
        opacity: MonthOpacity::Crossfade,
    };
    motion.begin(axis, origin, scale);
    motion.sample(spec, 0., config, now, false);
    motion.begin(axis, origin, scale);
    let early = motion.sample(spec, 0., config, now + Duration::from_millis(220), false);
    assert!(
        !early.settled,
        "Month retention cannot use the unrelated range-ghost timer"
    );
    motion.begin(axis, origin, scale);
    let settled = motion.sample(spec, 0., config, now + Duration::from_secs(1), false);
    assert!(settled.settled);
    assert_eq!(settled.position, 0.);
    assert_eq!(settled.opacity, 1.);
    motion.finish();
    motion.begin(axis, origin, scale);
    motion.finish();
    assert!(motion.tracks.is_empty());
    assert!(motion.parents.is_empty());
}

struct FillExample {
    width: Pixels,
    week_numbers: bool,
    orientation: kinu_ui::CalendarOrientation,
    month: CalendarDate,
    marker: Rc<Cell<Bounds<Pixels>>>,
    root: Rc<Cell<Bounds<Pixels>>>,
}
impl Render for FillExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, date: &CalendarDate, _, cx| {
            this.month = *date;
            cx.notify();
        });
        let marker = self.marker.clone();
        let root = self.root.clone();
        let calendar = calendar_with_tokens(
            "fill-calendar",
            CalendarValue::Single(None),
            self.month,
            self.month,
            crate::verification::tokens(),
            window,
            cx,
        )
        .fill(true)
        .orientation(self.orientation)
        .number_of_months(std::num::NonZeroUsize::new(2).unwrap())
        .on_month_change(move |value, window, cx| change(&value, window, cx))
        .prepared_day_content(move |facts, _, _| {
            let mut content = div()
                .size_full()
                .child(facts.date.format("%-d").to_string());
            if !facts.state.outside && kinu_ui::Datelike::day(&facts.date) == 11 {
                let marker = marker.clone();
                content = content.on_prepainted(move |bounds, window, _| {
                    marker.set(window.element_to_window(bounds))
                });
            }
            content.into_any_element()
        });
        let calendar = if self.week_numbers {
            calendar.show_week_numbers()
        } else {
            calendar
        };
        div()
            .w(self.width)
            .flex()
            .items_start()
            .child(calendar)
            .on_children_prepainted(move |children, window, _| {
                root.set(window.element_to_window(children[0]))
            })
    }
}
#[gpui::test]
fn actual_flow_fill_stretches_columns_caps_buttons_and_keeps_month_motion(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
    for (width, week_numbers, orientation) in [
        (px(140.), false, kinu_ui::CalendarOrientation::Vertical),
        (px(420.), true, kinu_ui::CalendarOrientation::Vertical),
        (px(700.), false, kinu_ui::CalendarOrientation::Horizontal),
    ] {
        let marker = Rc::new(Cell::new(Bounds::default()));
        let root = Rc::new(Cell::new(Bounds::default()));
        let (view, visual) = cx.add_window_view(|_, _| FillExample {
            width,
            week_numbers,
            orientation,
            month: CalendarDate::from_ymd_opt(2026, 11, 1).unwrap(),
            marker: marker.clone(),
            root: root.clone(),
        });
        visual.simulate_resize(gpui::size(px(900.), px(1200.)));
        visual.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(visual);
        let check = || {
            assert!(
                (f32::from(root.get().size.width - width)).abs() < 0.5,
                "Fill must use the parent width: {:?}",
                root.get()
            );
            let button = marker.get();
            let panel_width = if orientation == kinu_ui::CalendarOrientation::Horizontal {
                (width - px(40.)) / 2.
            } else {
                width - px(16.)
            };
            let column = (panel_width - if week_numbers { px(27.) } else { px(0.) }) / 7.;
            let expected = column.min(px(36.));
            assert!(
                (f32::from(button.size.width - expected)).abs() < 0.75,
                "Fill button width must cap at the cell size: {button:?}, column={column:?}"
            );
            assert!(
                (f32::from(button.size.height - expected)).abs() < 0.75,
                "Fill button must remain square: {button:?}"
            );
        };
        check();
        visual.update(|window, _| {
            let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
            let panel_width = if orientation == kinu_ui::CalendarOrientation::Horizontal { (width - px(40.)) / 2. } else { width - px(16.) };
            let column = (panel_width - if week_numbers { px(27.) } else { px(0.) }) / 7.;
            let expected = f64::from(f32::from(column.min(px(36.))));
            for node in tree["nodes"].as_object().unwrap().values().filter(|node| node["aria"]["label"] == "Previous month" || node["aria"]["label"] == "Next month") {
                let id = node["accesskit_id"].as_str().unwrap().parse::<u64>().unwrap();
                let bounds = window.debug_a11y_node(gpui::accesskit::NodeId(id)).unwrap().bounds().unwrap();
                let scale = f64::from(window.scale_factor());
                assert!((bounds.width() / scale - expected).abs() < 0.75 && (bounds.height() / scale - expected).abs() < 0.75,
                    "Flow tooltip must preserve the native square navigation button: {bounds:?}, expected={expected}");
            }
        });
        next_accessible_month(visual);
        visual.executor().advance_clock(Duration::from_millis(50));
        draw(visual);
        visual.executor().advance_clock(Duration::from_secs(2));
        draw(visual);
        check();
        view.update(visual, |view, cx| {
            view.month = CalendarDate::from_ymd_opt(2026, 11, 1).unwrap();
            cx.notify();
        });
        draw(visual);
        visual.executor().advance_clock(Duration::from_secs(2));
        draw(visual);
        check();
    }
}

#[gpui::test]
fn actual_flow_navigation_hover_uses_the_same_frame_button_outside_strip_masks(
    cx: &mut TestAppContext,
) {
    cx.update(crate::verification::install_theme);
    for orientation in [
        kinu_ui::CalendarOrientation::Horizontal,
        kinu_ui::CalendarOrientation::Vertical,
    ] {
        let (_, visual) = cx.add_window_view(|_, _| FillExample {
            width: px(700.),
            week_numbers: true,
            orientation,
            month: CalendarDate::from_ymd_opt(2026, 11, 1).unwrap(),
            marker: Rc::new(Cell::new(Bounds::default())),
            root: Rc::new(Cell::new(Bounds::default())),
        });
        visual.simulate_resize(gpui::size(px(900.), px(1200.)));
        visual.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(visual);
        for label in ["Previous month", "Next month", "Previous month"] {
            let button = visual.update(|window, _| {
                let tree: gpui::private::serde_json::Value =
                    gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                        .unwrap();
                let node = tree["nodes"]
                    .as_object()
                    .unwrap()
                    .values()
                    .find(|node| node["aria"]["label"] == label)
                    .unwrap();
                let id = gpui::accesskit::NodeId(
                    node["accesskit_id"].as_str().unwrap().parse().unwrap(),
                );
                let bounds = window.debug_a11y_node(id).unwrap().bounds().unwrap();
                let scale = f64::from(window.scale_factor());
                Bounds::new(
                    gpui::point(
                        px((bounds.x0 / scale) as f32),
                        px((bounds.y0 / scale) as f32),
                    ),
                    gpui::size(
                        px((bounds.width() / scale) as f32),
                        px((bounds.height() / scale) as f32),
                    ),
                )
            });
            visual.simulate_mouse_move(button.center(), None, gpui::Modifiers::default());
            draw(visual);
            visual.executor().advance_clock(Duration::from_secs(1));
            draw(visual);
            visual.update(|window, _| {
                let color = (crate::verification::tokens().extras(ThemeScheme::Light)).hover();
                let quads = window.painted_quads_with_mask_depths();
                let highlights = quads.iter().filter(|(quad, depth)| {
                    let scale = window.scale_factor();
                    let bounds = Bounds::new(
                        gpui::point(px(quad.bounds.origin.x.as_f32() / scale), px(quad.bounds.origin.y.as_f32() / scale)),
                        gpui::size(px(quad.bounds.size.width.as_f32() / scale), px(quad.bounds.size.height.as_f32() / scale)),
                    );
                    *depth == 0 && quad.background.as_solid().is_some_and(|actual| {
                    (actual.h - color.h).abs() < 0.001 && (actual.s - color.s).abs() < 0.001 && (actual.l - color.l).abs() < 0.001 && (actual.a - color.a).abs() < 0.001
                }) && (f32::from(bounds.left() - button.left())).abs() < 0.75 && (f32::from(bounds.top() - button.top())).abs() < 0.75 && (f32::from(bounds.size.width - button.size.width)).abs() < 0.75 && (f32::from(bounds.size.height - button.size.height)).abs() < 0.75
                }).count();
                assert_eq!(highlights, 1, "Shared navigation hover must paint once outside alpha masks at the actual button: {orientation:?}, {label}, {button:?}");
            });
        }
    }
}

#[gpui::test]
fn pill_large_cells_keep_circular_selected_days(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
    let mut tokens = crate::verification::tokens();
    tokens.shape = Shape::Pill;
    let (_, cx) = cx.add_window_view(|_, _| Example {
        value: CalendarValue::Single(CalendarDate::from_ymd_opt(2026, 11, 10)),
        tokens,
        cell_size: Some(px(56.)),
        bounds: Rc::new(Cell::new(Bounds::default())),
    });
    draw(cx);
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let days = window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                (quad.bounds.size.width.0 / scale - 56.).abs() < 0.01
                    && (quad.bounds.size.height.0 / scale - 56.).abs() < 0.01
                    && quad.background.as_solid().is_some_and(|color| color.a > 0.)
            })
            .collect::<Vec<_>>();
        assert!(!days.is_empty(), "The selected 56px day must paint");
        for day in days {
            assert!(
                (day.corner_radii.top_left.0 / scale - 28.).abs() < 0.01,
                "Pill days must stay circular when the caller enlarges cellSize: {day:?}"
            );
        }
    });
}

struct DisabledToday;
impl Render for DisabledToday {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let day = CalendarDate::from_ymd_opt(2026, 11, 10).unwrap();
        calendar_with_tokens(
            "disabled-today",
            CalendarValue::Single(None),
            day,
            day,
            crate::verification::tokens(),
            window,
            cx,
        )
        .disabled_dates(move |date| date == day)
    }
}

#[gpui::test]
fn disabled_today_dot_uses_its_muted_number_color(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
    let expected = gpui::Hsla::from((crate::verification::tokens()
        .extras(ThemeScheme::Light)).muted_foreground);
    cx.update(|cx| ColorScheme::set_override(Some(ColorScheme::Light), cx));
    let (_, cx) = cx.add_window_view(|_, _| DisabledToday);
    draw(cx);
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let dots = window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                (quad.bounds.size.width.0 / scale - 4.).abs() < 0.01
                    && (quad.bounds.size.height.0 / scale - 4.).abs() < 0.01
            })
            .collect::<Vec<_>>();
        assert_eq!(dots.len(), 1);
        let actual = dots[0].background.as_solid().expect("Today dot is solid");
        assert_eq!(
            (actual.h, actual.s, actual.l),
            (expected.h, expected.s, expected.l),
            "Today marker inherits the same muted color as the unavailable day's number"
        );
    });
}

#[gpui::test]
fn actual_calendar_month_motion_stops_requesting_frames_after_settling(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
    cx.update(|cx| cx.set_reduce_motion(false));
    for width in [px(300.), px(700.)] {
        let rendered = Rc::new(std::cell::RefCell::new(Vec::new()));
        let (_, visual) = cx.add_window_view(|_, _| AutoMotionExample {
            month: CalendarDate::from_ymd_opt(2026, 11, 1).unwrap(),
            width,
            rendered: rendered.clone(),
        });
        visual.simulate_resize(gpui::size(px(900.), px(900.)));
        visual.update(|window, _| window.activate_window());
        visual.run_until_parked();
        visual.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(visual);
        next_accessible_month(visual);
        let mut tail = Vec::new();
        let mut total = 0;
        for frame in 0..180 {
            visual
                .executor()
                .advance_clock(Duration::from_micros(16_667));
            let callbacks = visual.update(|window, cx| window.simulate_next_frame(cx));
            total += callbacks;
            draw(visual);
            if frame >= 168 {
                tail.push(callbacks);
            }
        }
        assert!(
            total > 0,
            "The test must exercise actual month animation at width {width:?}"
        );
        assert!(
            tail.iter().all(|callbacks| *callbacks == 0),
            "The selected Auto layout must stop requesting frames once month and hover motion settle; width={width:?}, tail={tail:?}"
        );
        rendered.borrow_mut().clear();
        draw(visual);
        assert!(
            !rendered.borrow().iter().any(|month| month == "2026-11"),
            "Idle must not retain the departed month"
        );
    }
}
