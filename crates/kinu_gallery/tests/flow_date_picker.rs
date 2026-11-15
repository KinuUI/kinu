use kinu_gallery_components::ui::date_picker::{format_date_label, format_range_label};
use kinu_ui::{CalendarDate, CalendarRange};

fn date(year: i32, month: u32, day: u32) -> CalendarDate {
    CalendarDate::from_ymd_opt(year, month, day).expect("Valid test date")
}

#[test]
fn date_labels_omit_weekday_commas_and_only_add_noncurrent_years() {
    let today = date(2026, 11, 10);
    assert_eq!(format_date_label(today, today), "Tue Nov 10");
    assert_eq!(
        format_date_label(date(2027, 1, 1), today),
        "Fri Jan 1, 2027"
    );
}

#[test]
fn range_labels_keep_partial_selection_and_cross_year_context() {
    let today = date(2026, 11, 10);
    assert_eq!(
        format_range_label(CalendarRange::new(today, None), today),
        "Nov 10 →"
    );
    assert_eq!(
        format_range_label(CalendarRange::new(today, Some(date(2026, 11, 12))), today),
        "Nov 10 → Nov 12"
    );
    assert_eq!(
        format_range_label(
            CalendarRange::new(date(2026, 12, 31), Some(date(2027, 1, 2))),
            today
        ),
        "Dec 31, 2026 → Jan 2, 2027"
    );
}

#[test]
fn displayed_examples_and_anatomy_are_independent_render_views() {
    fn view<V: gpui::Render>(_: fn(&mut gpui::Context<V>) -> V) {}
    view(kinu_gallery_components::date_picker::DatePickerPreview::new);
    view(kinu_gallery_components::date_picker_ghost::DatePickerGhostPreview::new);
    view(kinu_gallery_components::date_picker_compact::DatePickerCompactPreview::new);
    view(kinu_gallery_components::date_picker_anatomy::FlowDatePickerAnatomy::new);
    view(kinu_gallery_components::date_picker_range::DatePickerRangePreview::new);
    view(kinu_gallery_components::date_picker_presets::DatePickerPresetsPreview::new);
    view(kinu_gallery_components::date_picker_booked::DatePickerBookedPreview::new);
    view(kinu_gallery_components::date_picker_time::DatePickerTimePreview::new);
    view(kinu_gallery_components::date_picker_time_range::DatePickerTimeRangePreview::new);
    view(kinu_gallery_components::date_picker_stacked::DatePickerStackedPreview::new);
    view(kinu_gallery_components::date_picker_auto::DatePickerAutoPreview::new);
}

#[gpui::test]
fn styled_time_preview_renders_named_candidates_in_both_schemes(cx: &mut gpui::TestAppContext) {
    for scheme in [kinu_ui::ColorScheme::Light, kinu_ui::ColorScheme::Dark] {
        cx.update(|cx| {
            kinu_gallery_theme::install(cx).expect("Install gallery theme");
            kinu_ui::ColorScheme::set_override(Some(scheme), cx);
        });
        let (_, window) = cx.add_window_view(|_, cx| {
            kinu_gallery_components::date_picker_time::DatePickerTimePreview::new(cx)
        });
        activate_preview(window);
        window.update(|window, cx| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let control = tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .find(|node| node["aria"]["role"] == "ComboBox" && node["aria"]["label"] == "Time")
                .expect("Styled Time field keeps its native accessible role and name");
            window.simulate_a11y_action(
                gpui::accesskit::ActionRequest {
                    action: gpui::accesskit::Action::Focus,
                    target_tree: gpui::accesskit::TreeId::ROOT,
                    target_node: gpui::accesskit::NodeId(
                        control["accesskit_id"].as_str().unwrap().parse().unwrap(),
                    ),
                    data: None,
                },
                cx,
            );
        });
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
        window.update(|window, _| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            assert!(
                tree["nodes"].as_object().unwrap().values().any(|node| {
                    node["aria"]["role"] == "ListBoxOption" && node["aria"]["label"] == "09:00"
                }),
                "Time candidates must render through the styled native owner: {tree}"
            );
        });
    }
}

#[gpui::test]
fn time_popup_keeps_its_intrinsic_width_when_the_input_is_focused(cx: &mut gpui::TestAppContext) {
    for scheme in [kinu_ui::ColorScheme::Light, kinu_ui::ColorScheme::Dark] {
        cx.update(|cx| {
            kinu_gallery_theme::install(cx).unwrap();
            cx.set_reduce_motion(true);
            kinu_ui::ColorScheme::set_override(Some(scheme), cx);
        });
        let (_, window) = cx.add_window_view(|_, cx| {
            kinu_gallery_components::date_picker_time::DatePickerTimePreview::new(cx)
        });
        activate_preview(window);
        click_named(window, "Time");
        window.update(|window, _| {
            let scale = window.scale_factor();
            let popup = window
                .painted_quads()
                .into_iter()
                .find(|quad| (quad.corner_radii.top_left.0 / scale - 12.).abs() < 0.01)
                .expect("The actual Time preview opens its candidate surface");
            assert!(
                (popup.bounds.size.width.0 / scale - 112.).abs() < 0.1,
                "The time popup must not inherit the general Combobox control minimum width: {:?}",
                popup.bounds
            );
        });
    }
}

#[gpui::test]
fn time_candidates_have_one_moving_background_after_keyboard_navigation(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        kinu_gallery_theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|_, cx| {
        kinu_gallery_components::date_picker_time_range::DatePickerTimeRangePreview::new(cx)
    });
    activate_preview(window);
    click_named(window, "End time");
    window.simulate_key_press("down");
    window
        .executor()
        .advance_clock(std::time::Duration::from_secs(1));
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.update(|window, _| {
        let scale = window.scale_factor();
        let rows: Vec<_> = window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                (quad.bounds.size.width.0 / scale - 172.).abs() < 0.1
                    && (quad.bounds.size.height.0 / scale - 36.).abs() < 0.1
            })
            .collect();
        assert_eq!(
            rows.len(),
            1,
            "Time selection uses typography; only the active candidate owns a background: {rows:?}"
        );
    });
}

fn activate_preview(window: &mut gpui::VisualTestContext) {
    window.update(|window, _| window.activate_window());
    window.run_until_parked();
    window.update(|window, cx| {
        window.simulate_a11y_activation().unwrap();
        window.draw(cx).clear(cx);
    });
}

#[gpui::test]
fn opened_single_date_popup_uses_the_calendar_intrinsic_width(cx: &mut gpui::TestAppContext) {
    check_opened_popup_width(
        cx,
        kinu_gallery_components::date_picker::DatePickerPreview::new,
        276.,
    );
}

#[gpui::test]
fn opened_compact_date_popup_uses_compact_cells(cx: &mut gpui::TestAppContext) {
    check_opened_popup_width(
        cx,
        kinu_gallery_components::date_picker_compact::DatePickerCompactPreview::new,
        248.,
    );
}

#[gpui::test]
fn opened_weekday_cells_do_not_paint_a_separate_page_background(cx: &mut gpui::TestAppContext) {
    for scheme in [kinu_ui::ColorScheme::Light, kinu_ui::ColorScheme::Dark] {
        cx.update(|cx| {
            kinu_gallery_theme::install(cx).unwrap();
            cx.set_reduce_motion(true);
            kinu_ui::ColorScheme::set_override(Some(scheme), cx);
        });
        let (_, window) = cx.add_window_view(|_, cx| {
            kinu_gallery_components::date_picker::DatePickerPreview::new(cx)
        });
        activate_preview(window);
        window.update(|window, cx| window.focus_next(cx));
        window.simulate_key_press("enter");
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
        window.update(|window, _| {
            let scale = window.scale_factor();
            let cells: Vec<_> = window.painted_quads().into_iter().filter(|quad| {
                (quad.bounds.size.width.0 / scale - 36.).abs() < 0.01
                    && (quad.bounds.size.height.0 / scale - 28.).abs() < 0.01
            }).collect();
            assert!(cells.is_empty(), "Weekday cells inherit the elevated popup surface instead of painting seven base-background patches: {:?}", cells);
        });
    }
}

fn accessible_target(window: &gpui::Window, label: &str) -> gpui::accesskit::NodeId {
    let tree: gpui::private::serde_json::Value =
        gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
    let node = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|node| node["aria"]["label"] == label)
        .unwrap_or_else(|| panic!("Missing accessible control {label}: {tree}"));
    gpui::accesskit::NodeId(node["accesskit_id"].as_str().unwrap().parse().unwrap())
}

fn activate_named(window: &mut gpui::Window, cx: &mut gpui::App, label: &str) {
    let target = accessible_target(window, label);
    window.simulate_a11y_action(
        gpui::accesskit::ActionRequest {
            action: gpui::accesskit::Action::Click,
            target_tree: gpui::accesskit::TreeId::ROOT,
            target_node: target,
            data: None,
        },
        cx,
    );
}

fn click_named(window: &mut gpui::VisualTestContext, label: &str) {
    window.update(|window, cx| activate_named(window, cx, label));
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn selecting_the_same_single_date_preserves_the_selected_value(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        kinu_gallery_theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    let (_, window) =
        cx.add_window_view(|_, cx| kinu_gallery_components::date_picker::DatePickerPreview::new(cx));
    activate_preview(window);
    window.update(|window, cx| window.focus_next(cx));
    window.simulate_key_press("enter");
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    click_named(window, "Tuesday, November 10, 2026");
    window
        .executor()
        .advance_clock(std::time::Duration::from_secs(1));
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    click_named(window, "Tue Nov 10");
    click_named(window, "Tuesday, November 10, 2026");
    window.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
            &window.debug_a11y_tree_json().unwrap(),
        ).unwrap();
        assert!(tree["nodes"].as_object().unwrap().values()
            .any(|node| node["aria"]["label"] == "Tue Nov 10"),
            "The reference's required single selection cannot be cleared by reselecting its day: {tree}");
    });
}

#[gpui::test]
fn narrow_range_popup_stacks_months_within_the_reference_height_limit(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        kinu_gallery_theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|_, cx| {
        kinu_gallery_components::date_picker_range::DatePickerRangePreview::new(cx)
    });
    window.simulate_resize(gpui::size(gpui::px(380.), gpui::px(900.)));
    activate_preview(window);
    window.update(|window, cx| window.focus_next(cx));
    window.simulate_key_press("enter");
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.update(|window, _| {
        let scale = window.scale_factor();
        let surfaces: Vec<_> = window.painted_quads().into_iter().filter(|quad| {
            (quad.corner_radii.top_left.0 / scale - 12.).abs() < 0.01
        }).collect();
        assert!(!surfaces.is_empty());
        for surface in surfaces {
            assert!((surface.bounds.size.width.0 / scale - 276.).abs() < 0.1);
            assert!(surface.bounds.size.height.0 / scale <= 560.1,
                "Stacked calendar must scroll within 560px rather than growing past the reference limit: {:?}", surface.bounds);
        }
    });
}

struct ScrollingDatePicker {
    preview: gpui::Entity<kinu_gallery_components::date_picker::DatePickerPreview>,
    scroll: gpui::ScrollHandle,
}

impl gpui::Render for ScrollingDatePicker {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{InteractiveElement, ParentElement, StatefulInteractiveElement, Styled};
        use kinu_gallery_components::ui::utils::presentation::{ThemeScheme, ComponentTheme};
        let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        };
        gpui::div()
            .size_full()
            .bg(gpui::Hsla::from((ComponentTheme::current(cx).extras(scheme)).background))
            .child(
                gpui::div()
                    .id("date-scroll-test")
                    .w(gpui::px(600.))
                    .h(gpui::px(400.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(
                        gpui::div()
                            .h(gpui::px(1600.))
                            .pt(gpui::px(200.))
                            .child(self.preview.clone()),
                    ),
            )
    }
}

#[gpui::test]
fn open_date_popup_tracks_its_scrolled_trigger_without_extra_translation(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::AppContext;
    cx.update(|cx| {
        kinu_gallery_theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    let scroll = gpui::ScrollHandle::new();
    let (view, window) = cx.add_window_view(|_, cx| ScrollingDatePicker {
        preview: cx.new(kinu_gallery_components::date_picker::DatePickerPreview::new),
        scroll: scroll.clone(),
    });
    activate_preview(window);
    click_named(window, "Pick a date");
    let popup_top = |window: &mut gpui::VisualTestContext| {
        window.update(|window, _| {
            let scale = window.scale_factor();
            window
                .painted_quads()
                .into_iter()
                .find(|quad| (quad.corner_radii.top_left.0 / scale - 12.).abs() < 0.01)
                .expect("Date popup is open")
                .bounds
                .top()
                .0
                / scale
        })
    };
    let before = popup_top(window);
    view.update(window, |_, cx| {
        scroll.set_offset(gpui::point(gpui::px(0.), gpui::px(-80.)));
        cx.notify();
    });
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    let after = popup_top(window);
    assert!(
        (after - before + 80.).abs() < 0.1,
        "An 80px ancestor scroll must move the anchored popup exactly once: before={before}, after={after}"
    );
    view.update(window, |_, cx| {
        scroll.set_offset(gpui::point(gpui::px(0.), gpui::px(-280.)));
        cx.notify();
    });
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    let outside = popup_top(window);
    assert!(
        (outside - before + 280.).abs() < 0.1,
        "A non-sticky date popup stays attached to its trigger instead of following the viewport's top edge: before={before}, outside={outside}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn native_metal_date_picker_scroll_frames_render_with_real_text() -> anyhow::Result<()> {
    use gpui::{AppContext, HeadlessAppContext, PlatformHeadlessRenderer};
    let mut cx = HeadlessAppContext::with_platform(
        std::sync::Arc::new(gpui_apple::AppleTextSystem::new()),
        std::sync::Arc::new(()),
        || {
            Ok(Some(
                Box::new(gpui_apple::metal_renderer::MetalHeadlessRenderer::new())
                    as Box<dyn PlatformHeadlessRenderer>,
            ))
        },
    );
    cx.update(|cx| {
        kinu_gallery_theme::install(cx).unwrap();
        kinu_gallery_components::ui::utils::presentation::install_fonts(cx).unwrap();
        kinu_ui::ColorScheme::set_override(Some(kinu_ui::ColorScheme::Light), cx);
        cx.set_reduce_motion(true);
    });
    let scroll = gpui::ScrollHandle::new();
    let window = cx.open_window(gpui::size(gpui::px(700.), gpui::px(900.)), |_, cx| {
        let preview = cx.new(kinu_gallery_components::date_picker::DatePickerPreview::new);
        cx.new(|_| ScrollingDatePicker {
            preview,
            scroll: scroll.clone(),
        })
    })?;
    cx.update_window(window.into(), |_, window, cx| {
        window.activate_window();
        window.simulate_a11y_activation().unwrap();
        window.draw(cx).clear(cx);
    })?;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.draw(cx).clear(cx);
        activate_named(window, cx, "Pick a date");
    })?;
    cx.run_until_parked();
    for (scheme, suffix) in [
        (kinu_ui::ColorScheme::Light, "light"),
        (kinu_ui::ColorScheme::Dark, "dark"),
    ] {
        cx.update(|cx| kinu_ui::ColorScheme::set_override(Some(scheme), cx));
        for (offset, name) in [(0., "open"), (-80., "scroll"), (-280., "outside")] {
            cx.update_window(window.into(), |view, window, cx| {
                scroll.set_offset(gpui::point(gpui::px(0.), gpui::px(offset)));
                cx.notify(view.entity_id());
                window.draw(cx).clear(cx);
                assert!(
                    window
                        .painted_quads()
                        .iter()
                        .any(
                            |quad| (quad.corner_radii.top_left.0 / window.scale_factor() - 12.)
                                .abs()
                                < 0.01
                        ),
                    "Captured frame must include the actual open calendar"
                );
            })?;
            cx.run_until_parked();
            let image = cx.capture_screenshot(window.into())?;
            assert!(image.width() > 0 && image.height() > 0);
            image.save(format!("/tmp/kinu-datepicker-native-{suffix}-{name}.png"))?;
        }
    }
    struct CalendarFrame<V: gpui::Render>(gpui::Entity<V>);
    impl<V: gpui::Render> gpui::Render for CalendarFrame<V> {
        fn render(
            &mut self,
            window: &mut gpui::Window,
            cx: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            use gpui::{ParentElement, Styled};
            use kinu_gallery_components::ui::utils::presentation::{ThemeScheme, ComponentTheme};
            let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark
            {
                ThemeScheme::Dark
            } else {
                ThemeScheme::Light
            };
            gpui::div()
                .size_full()
                .p(gpui::px(32.))
                .flex()
                .flex_col()
                .items_start()
                .bg(gpui::Hsla::from((ComponentTheme::current(cx).extras(scheme)).background))
                .child(self.0.clone())
        }
    }
    fn capture_calendar<V: gpui::Render>(
        cx: &mut HeadlessAppContext,
        create: fn(&mut gpui::Context<V>) -> V,
        name: &str,
    ) -> anyhow::Result<()> {
        let calendar = cx.open_window(gpui::size(gpui::px(700.), gpui::px(700.)), |_, cx| {
            let preview = cx.new(create);
            cx.new(|_| CalendarFrame(preview))
        })?;
        for (scheme, suffix) in [
            (kinu_ui::ColorScheme::Light, "light"),
            (kinu_ui::ColorScheme::Dark, "dark"),
        ] {
            cx.update(|cx| kinu_ui::ColorScheme::set_override(Some(scheme), cx));
            cx.update_window(calendar.into(), |view, window, cx| {
                cx.notify(view.entity_id());
                window.draw(cx).clear(cx);
            })?;
            cx.run_until_parked();
            let image = cx.capture_screenshot(calendar.into())?;
            image.save(format!("/tmp/kinu-calendar-native-{name}-{suffix}.png"))?;
            if name == "range" {
                let scale = image.width() as f32 / 700.;
                for (start, center) in [(76., 166.), (352., 442.)] {
                    let mut left = u32::MAX;
                    let mut right = 0;
                    for y in (40. * scale) as u32..(76. * scale) as u32 {
                        for x in (start * scale) as u32..((start + 180.) * scale) as u32 {
                            let pixel = image.get_pixel(x, y).0;
                            let ink = if suffix == "dark" {
                                pixel[..3].iter().all(|value| *value > 200)
                            } else {
                                pixel[..3].iter().all(|value| *value < 55)
                            };
                            if pixel[3] > 127 && ink {
                                left = left.min(x);
                                right = right.max(x);
                            }
                        }
                    }
                    assert!(
                        left < right,
                        "The real caption glyphs must render in the header"
                    );
                    let actual_center = (left + right) as f32 / (2. * scale);
                    assert!(
                        (actual_center - center).abs() < 2.,
                        "Two-month captions must remain centered over their day columns, outside the navigation fade: {name}/{suffix}, center={actual_center}, expected={center}"
                    );
                }
            }
        }
        Ok(())
    }
    capture_calendar(
        &mut cx,
        kinu_gallery_components::calendar::CalendarPreview::new,
        "basic",
    )?;
    capture_calendar(
        &mut cx,
        kinu_gallery_components::calendar_range::CalendarRangePreview::new,
        "range",
    )?;
    capture_calendar(
        &mut cx,
        kinu_gallery_components::calendar_stacked::CalendarStackedPreview::new,
        "stacked",
    )?;
    capture_calendar(
        &mut cx,
        kinu_gallery_components::calendar_booked::CalendarBookedPreview::new,
        "booked",
    )?;
    capture_calendar(
        &mut cx,
        kinu_gallery_components::calendar_available::CalendarAvailablePreview::new,
        "available",
    )?;
    capture_calendar(
        &mut cx,
        kinu_gallery_components::calendar_detail::CalendarDetailPreview::new,
        "detail",
    )?;
    capture_calendar(
        &mut cx,
        kinu_gallery_components::calendar_week_numbers::CalendarWeekNumbersPreview::new,
        "week-numbers",
    )?;
    let time = cx.open_window(gpui::size(gpui::px(700.), gpui::px(700.)), |_, cx| {
        let preview = cx.new(kinu_gallery_components::date_picker_time::DatePickerTimePreview::new);
        cx.new(|_| CalendarFrame(preview))
    })?;
    cx.update_window(time.into(), |_, window, cx| {
        window.activate_window();
        window.simulate_a11y_activation().unwrap();
        window.draw(cx).clear(cx);
    })?;
    cx.run_until_parked();
    cx.update_window(time.into(), |_, window, cx| {
        window.draw(cx).clear(cx);
        let target = accessible_target(window, "Time");
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action: gpui::accesskit::Action::Focus,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node: target,
                data: None,
            },
            cx,
        );
    })?;
    cx.run_until_parked();
    cx.update_window(time.into(), |_, window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let popup = window.painted_quads().into_iter().find(|quad| (quad.corner_radii.top_left.0 / scale - 12.).abs() < 0.01).expect("The actual time popup must open");
        let mut digit_rows = std::collections::BTreeMap::<i32, usize>::new();
        for sprite in window.painted_monochrome_sprites() {
            let bounds = sprite.bounds;
            if popup.bounds.contains(&bounds.center())
                && bounds.size.height.0 / scale > 9.
                && bounds.top().0 > popup.bounds.top().0 + 36. * scale
                && bounds.bottom().0 < popup.bounds.bottom().0 - 36. * scale
            {
                *digit_rows.entry(bounds.top().0.round() as i32).or_default() += 1;
            }
        }
        assert!(!digit_rows.is_empty(), "Real time candidate digits must be painted");
        assert!(digit_rows.values().all(|count| *count == 4),
            "Each H24 candidate keeps all four digits on one text line; the colon is shorter and excluded: {digit_rows:?}");
    })?;
    cx.capture_screenshot(time.into())?
        .save("/tmp/kinu-time-candidates-native.png")?;
    Ok(())
}

#[gpui::test]
fn opened_range_date_popup_fits_two_months(cx: &mut gpui::TestAppContext) {
    check_opened_popup_width(
        cx,
        kinu_gallery_components::date_picker_range::DatePickerRangePreview::new,
        552.,
    );
}

#[gpui::test]
fn opened_preset_date_popup_adds_the_reference_rail_width(cx: &mut gpui::TestAppContext) {
    check_opened_popup_width(
        cx,
        kinu_gallery_components::date_picker_presets::DatePickerPresetsPreview::new,
        704.,
    );
}

fn check_opened_popup_width<V: gpui::Render>(
    cx: &mut gpui::TestAppContext,
    create: fn(&mut gpui::Context<V>) -> V,
    expected_width: f32,
) {
    cx.update(|cx| {
        kinu_gallery_theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
        kinu_ui::ColorScheme::set_override(Some(kinu_ui::ColorScheme::Light), cx);
    });
    let (_, window) = cx.add_window_view(|_, cx| create(cx));
    activate_preview(window);
    window.update(|window, cx| window.focus_next(cx));
    window.simulate_key_press("enter");
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.update(|window, _| {
        let scale = window.scale_factor();
        let surfaces: Vec<_> = window.painted_quads().into_iter().filter(|quad| (quad.corner_radii.top_left.0 - 12. * scale).abs() < 0.01).collect();
        assert!(!surfaces.is_empty(), "Opened date popup must paint its 12px container corners");
        for surface in surfaces {
            assert!((surface.bounds.size.width.0 / scale - expected_width).abs() < 0.1, "Popup must use reference cell, calendar padding and preset dimensions; expected {expected_width}px: {:?}", surface.bounds);
        }
    });
}

#[gpui::test]
fn styled_auto_preview_keeps_the_narrow_parent_and_reference_two_row_height(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        kinu_gallery_theme::install(cx).expect("Install gallery theme");
        kinu_ui::ColorScheme::set_override(Some(kinu_ui::ColorScheme::Light), cx);
    });
    let (_, window) = cx.add_window_view(|_, cx| {
        kinu_gallery_components::date_picker_auto::DatePickerAutoPreview::new(cx)
    });
    activate_preview(window);
    window.update(|window, _| {
        let scale = window.scale_factor();
        let quads = window.painted_quads();
        let border = quads.iter().find(|quad| {
            quad.border_widths.top.0 == scale &&
            (quad.bounds.size.width.0 - 280. * scale).abs() < 0.01
        }).unwrap_or_else(|| panic!("Date picker border fits the 280px parent at scale {scale}; bordered bounds: {:?}", quads.iter().filter(|quad|quad.border_widths.top.0>0.).map(|quad| (quad.bounds, quad.border_widths)).collect::<Vec<_>>()));
        assert!((border.bounds.size.height.0 - 79. * scale).abs() < 0.01,
            "Two 30px rows, 9px separator spacing, 8px padding and 2px border: {:?}", border.bounds);
    });
}
