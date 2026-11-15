use super::*;

mod wrapping_filters {
    use super::*;
    use gpui::{Context, Render, TestAppContext};

    struct Example {
        width: f32,
    }
    impl Render for Example {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let tokens = crate::verification::tokens();
            let mut style = CommandStyle::new(tokens.clone(), SurfaceLevel::Three);
            style.max_height = px(180.);
            let filters = command_filters_with_tokens(
                [
                    div()
                        .debug_selector(|| "filter-first".into())
                        .flex_none()
                        .w(px(100.))
                        .h(px(28.))
                        .into_any_element(),
                    div()
                        .debug_selector(|| "filter-second".into())
                        .flex_none()
                        .w(px(100.))
                        .h(px(28.))
                        .into_any_element(),
                ],
                tokens,
            );
            let mut menu =
                command("wrapping-command", "", style.clone(), window, cx).filters(filters);
            for i in 0..20 {
                menu = menu.item(
                    command_item(i, i, format!("Choice {i}"), IconName::Plus, style.clone())
                        .content_with_state(move |facts, _, _| {
                            div()
                                .debug_selector(move || format!("filter-choice-{i}"))
                                .child(facts.label.clone())
                                .into_any_element()
                        }),
                );
            }
            div()
                .w(px(self.width))
                .flex()
                .flex_col()
                .items_start()
                .child(
                    div()
                        .debug_selector(|| "command-cap".into())
                        .w_full()
                        .flex_none()
                        .child(menu),
                )
        }
    }
    #[gpui::test]
    fn natural_filter_height_reduces_the_list_viewport_when_controls_wrap(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::verification::install_theme(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(|_, _| Example { width: 260. });
        crate::verification::draw(cx);
        let first = cx.debug_bounds("filter-first").unwrap();
        let second = cx.debug_bounds("filter-second").unwrap();
        assert_eq!(first.size.height, px(28.));
        assert_eq!(first.origin.y, second.origin.y);
        assert!(
            cx.debug_bounds("command-cap").unwrap().size.height <= px(180.),
            "cap={:?}, first={first:?}, second={second:?}",
            cx.debug_bounds("command-cap")
        );
        view.update(cx, |view, cx| {
            view.width = 140.;
            cx.notify();
        });
        crate::verification::draw(cx);
        let first = cx.debug_bounds("filter-first").unwrap();
        let second = cx.debug_bounds("filter-second").unwrap();
        assert_eq!(first.size.height, px(28.));
        assert_eq!(second.size.height, px(28.));
        assert!(second.origin.y >= first.bottom());
        assert!(cx.debug_bounds("command-cap").unwrap().size.height <= px(180.));
        cx.simulate_click(gpui::point(px(50.), px(20.)), gpui::Modifiers::default());
        cx.simulate_keystrokes("end");
        crate::verification::draw(cx);
        crate::verification::draw(cx);
        let cap = cx.debug_bounds("command-cap").unwrap();
        let last = cx.debug_bounds("filter-choice-19").unwrap();
        assert!(
            last.origin.y >= second.bottom(),
            "last row must remain below filters: {last:?}"
        );
        assert!(
            last.bottom() <= cap.bottom(),
            "last row must be revealed inside the viewport: {last:?}, cap={cap:?}"
        );
    }
}
#[test]
fn both_size_steps_use_the_pinned_input_row_and_heading_geometry() {
    for (size, input, row, heading) in [
        (ControlSize::Default, 48., 36., 28.),
        (ControlSize::Compact, 40., 28., 24.),
    ] {
        for scheme in [ThemeScheme::Light, ThemeScheme::Dark] {
            let tokens = ComponentTheme {
                size,
                ..crate::verification::tokens()
            };
            let appearance = appearance(CommandStyle::new(tokens, SurfaceLevel::Three), scheme);
            assert_eq!(appearance.input_wrapper.size.height, Some(px(input).into()));
            assert_eq!(appearance.row.size.height, Some(px(row).into()));
            assert_eq!(appearance.heading.size.height, Some(px(heading).into()));
            let addon = appearance.input_group.as_ref().unwrap().addon.clone();
            assert_eq!(
                addon(
                    kinu_ui::InputGroupAddonAlign::Start,
                    kinu_ui::InputGroupAddonKind::Content
                )
                .padding
                .right,
                Some(px(if size == ControlSize::Compact { 8. } else { 10. }).into())
            );
            assert!(appearance.root.box_shadow.is_none());
            assert_eq!(
                appearance.highlighted.text.color,
                Some(gpui::Hsla::from((crate::verification::tokens().extras(scheme)).foreground))
            );
        }
    }
}

#[test]
fn footer_hints_follow_native_tabs_and_dialog_facts() {
    let facts = CommandFooterFacts {
        active_id: Some("calendar".into()),
        active_label: Some("Calendar".into()),
        active_action: Some("Go to Calendar".into()),
        tabs_present: true,
        dialog: true,
    };
    assert_eq!(
        resolved_footer_hints(&facts, &CommandFooter::Default),
        vec![
            CommandHint::new("Select", vec!["up".into(), "down".into()]),
            CommandHint::new("Tabs", vec!["left".into(), "right".into()]),
            CommandHint::new("Close", vec!["esc".into()]),
        ]
    );
    let custom = vec![CommandHint::new("Open", vec!["enter".into()])];
    assert_eq!(
        resolved_footer_hints(&facts, &CommandFooter::Hints(custom.clone())),
        custom
    );
    let inline = CommandFooterFacts {
        active_id: None,
        active_label: None,
        active_action: None,
        tabs_present: false,
        dialog: false,
    };
    assert_eq!(
        resolved_footer_hints(&inline, &CommandFooter::Default),
        vec![CommandHint::new("Select", vec!["up".into(), "down".into()])]
    );
}
#[test]
fn shortcut_caps_keep_separate_arrows_and_preformatted_combinations() {
    assert_eq!(
        shortcut_caps(&["up".into(), "down".into(), "left".into(), "right".into()]),
        vec![SharedString::from("↑"), "↓".into(), "←".into(), "→".into()]
    );
    assert_eq!(
        shortcut_caps(&["⌘⇧P".into()]),
        vec![SharedString::from("⌘"), "⇧".into(), "P".into()]
    );
    assert_eq!(shortcut_tokens("mod++"), vec!["mod", "+"]);
    assert!(shortcut_caps(&["".into()]).is_empty());
    let expected: Vec<SharedString> = if cfg!(target_os = "macos") {
        vec!["⌘".into(), "⇧".into(), "P".into()]
    } else {
        vec!["Ctrl".into(), "Shift".into(), "P".into()]
    };
    assert_eq!(shortcut_caps(&["mod+shift+p".into()]), expected);
}

#[test]
fn dialog_geometry_uses_the_reference_top_and_cap_without_pinning_to_filtered_height() {
    for (height, top, cap) in [(400., 48., 304.), (600., 80., 440.), (1000., 280., 440.)] {
        for (step, width) in [(ControlSize::Default, 540.), (ControlSize::Compact, 480.)] {
            let geometry = command_dialog_geometry(gpui::size(px(1200.), px(height)), step);
            assert_eq!(geometry.width, px(width));
            assert_eq!(geometry.maximum_height, px(cap));
            assert!((height * geometry.anchor.viewport.y - top).abs() < 0.001);
            assert_eq!(geometry.anchor.surface.y, 0.);
        }
    }
    let narrow = command_dialog_geometry(gpui::size(px(300.), px(400.)), ControlSize::Default);
    assert_eq!(narrow.width, px(268.));
    let empty = command_dialog_geometry(gpui::size(px(0.), px(0.)), ControlSize::Default);
    assert_eq!(empty.width, px(0.));
    assert_eq!(empty.maximum_height, px(0.));
    assert!(empty.anchor.viewport.y.is_finite());
}
