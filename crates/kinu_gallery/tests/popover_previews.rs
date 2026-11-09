use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::popover::{NOTIFICATIONS_SOURCE, SCHEDULE_SOURCE};
use kinu_ui::ColorScheme;
use std::collections::BTreeMap;

#[path = "support/view.rs"]
pub mod view;

mod notifications_example {
    include!("../src/previews/popover/notifications.rs");
    impl NotificationsPopover {
        pub(super) fn is_open(&self) -> bool {
            self.open
        }
    }
}
mod schedule_example {
    include!("../src/previews/popover/notification_schedule.rs");
    impl NotificationSchedulePopover {
        pub(super) fn snapshot(&self) -> (bool, &'static str) {
            (self.open, self.delivery.label())
        }
        pub(super) fn option_focus(&self) -> (gpui::FocusHandle, gpui::FocusHandle) {
            (self.daily_focus.clone(), self.weekly_focus.clone())
        }
    }
}

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
    }
}
fn control(cx: &mut VisualTestContext, height: f32) -> gpui::Quad {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .find(|quad| {
                quad.border_widths.top.0 == scale
                    && quad.bounds.size.height.0 == height * scale
                    && !quad.border_color.is_transparent()
            })
            .expect("The visible control has its documented border and height")
    })
}
fn click(cx: &mut VisualTestContext, quad: gpui::Quad) {
    let scale = cx.update(|window, _| window.scale_factor());
    let center = quad.bounds.center();
    cx.simulate_click(
        point(px(center.x.0 / scale), px(center.y.0 / scale)),
        gpui::Modifiers::default(),
    );
    frames(cx);
}
fn key(cx: &mut VisualTestContext, key: &str) {
    cx.simulate_key_press(key);
    frames(cx);
}
#[derive(serde::Deserialize)]
struct AccessibilityTree {
    nodes: BTreeMap<String, AccessibilityNode>,
}
#[derive(serde::Deserialize)]
struct AccessibilityNode {
    accesskit_id: String,
    aria: Semantics,
}
#[derive(serde::Deserialize)]
struct Semantics {
    role: String,
    label: Option<String>,
    #[serde(default)]
    labelled_by: Vec<String>,
    #[serde(default)]
    described_by: Vec<String>,
}
fn accessibility(cx: &mut VisualTestContext) -> AccessibilityTree {
    let json = cx.update(|window, _| window.debug_a11y_tree_json().expect("Active accessibility"));
    serde_json::from_str(&json).expect("Valid accessibility tree")
}
fn activate_accessibility(cx: &mut VisualTestContext) {
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("Accessibility activation callback")
    });
    frames(cx);
}
fn assert_appearance(
    cx: &mut VisualTestContext,
    quad: gpui::Quad,
    foreground: gpui::Hsla,
    background: gpui::Hsla,
) {
    assert_eq!(quad.border_color, foreground);
    assert!(cx.update(|window, _| {
        window.painted_quads().iter().any(|paint| {
            paint.bounds == quad.bounds && paint.background.as_solid() == Some(background)
        })
    }));
}

#[test]
fn displayed_sources_are_complete_independently_compiled_files() {
    assert_eq!(
        NOTIFICATIONS_SOURCE,
        include_str!("../src/previews/popover/notifications.rs")
    );
    assert_eq!(
        SCHEDULE_SOURCE,
        include_str!("../src/previews/popover/notification_schedule.rs")
    );
    for source in [NOTIFICATIONS_SOURCE, SCHEDULE_SOURCE] {
        for forbidden in [
            "kinu_gallery",
            "PreviewTheme",
            "PageTheme",
            "debug_selector",
            "RenderingDemo",
        ] {
            assert!(
                !source.contains(forbidden),
                "Copyable source contains {forbidden}"
            );
        }
        assert!(source.contains("pub fn new("));
        assert!(source.contains("ColorScheme::current(window, cx)"));
    }
    fn compiled<V: Render>(_: fn() -> V) {}
    compiled(kinu_button_consumer::popover_notifications::NotificationsPopover::new);
    fn compiled_with_context<V: Render>(_: fn(&mut gpui::Context<V>) -> V) {}
    compiled_with_context(kinu_button_consumer::popover_schedule::NotificationSchedulePopover::new);
    let _ = kinu_button_consumer::popover_anatomy::anatomy();
}

#[gpui::test]
fn notifications_use_documented_geometry_and_light_dark_colors(cx: &mut TestAppContext) {
    let mut rasterized = view::text_context(cx);
    let (example, cx) = view::host_with_width(
        &mut rasterized,
        notifications_example::NotificationsPopover::new,
        px(500.),
    );
    for (scheme, ink, paper, muted) in [
        (ColorScheme::Light, 0.145, 1., 0.439),
        (ColorScheme::Dark, 1., 0.145, 0.708),
    ] {
        cx.update(|window, cx| {
            window.blur(cx);
            ColorScheme::set_override(Some(scheme), cx);
        });
        cx.simulate_mouse_move(point(px(700.), px(700.)), None, gpui::Modifiers::default());
        frames(cx);
        let foreground: gpui::Hsla = gpui::Oklcha::new(ink, 0., 0., 1.).into();
        let background: gpui::Hsla = gpui::Oklcha::new(paper, 0., 0., 1.).into();
        let muted: gpui::Hsla = gpui::Oklcha::new(muted, 0., 0., 1.).into();
        let trigger = control(cx, 32.);
        assert_appearance(cx, trigger, foreground, background);
        let scale = cx.update(|window, _| window.scale_factor());
        assert_eq!(trigger.bounds.center().x.0, 250. * scale);
        click(cx, trigger);
        assert!(example.read_with(cx, |view, _| view.is_open()));
        let popup = control(cx, 70.);
        assert_appearance(cx, popup, foreground, background);
        assert_eq!(
            popup.bounds.origin.y.0 - trigger.bounds.bottom().0,
            8. * scale
        );
        assert!(popup.bounds.size.width.0 <= 500. * scale);
        let colors = cx.update(|window, _| {
            window
                .painted_monochrome_sprites()
                .into_iter()
                .filter(|sprite| popup.bounds.contains(&sprite.bounds.center()))
                .map(|sprite| sprite.color)
                .chain(
                    window
                        .painted_subpixel_sprites()
                        .into_iter()
                        .filter(|sprite| popup.bounds.contains(&sprite.bounds.center()))
                        .map(|sprite| sprite.color),
                )
                .collect::<Vec<_>>()
        });
        assert!(
            colors.contains(&foreground),
            "Title uses the foreground color"
        );
        assert!(colors.contains(&muted), "Description uses the muted color");
        key(cx, "escape");
        assert!(!example.read_with(cx, |view, _| view.is_open()));
    }
}

#[gpui::test]
fn notifications_name_and_describe_the_live_dialog_and_dismiss_outside(cx: &mut TestAppContext) {
    let (example, cx) = view::host_with_width(
        cx,
        notifications_example::NotificationsPopover::new,
        px(500.),
    );
    activate_accessibility(cx);
    let trigger = control(cx, 32.);
    click(cx, trigger);
    let tree = accessibility(cx);
    let dialog = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "Dialog")
        .expect("Open dialog");
    let title = tree
        .nodes
        .values()
        .find(|node| {
            node.aria.label.as_deref() == Some("Notifications") && node.aria.role != "Button"
        })
        .expect("Title node");
    let description = tree
        .nodes
        .values()
        .find(|node| node.aria.label.as_deref() == Some("You are all caught up. Good job!"))
        .expect("Description node");
    assert_eq!(dialog.aria.labelled_by, vec![title.accesskit_id.clone()]);
    assert_eq!(
        dialog.aria.described_by,
        vec![description.accesskit_id.clone()]
    );
    assert!(
        !tree
            .nodes
            .values()
            .any(|node| node.aria.label.as_deref() == Some("Close")),
        "The notification example does not add a close button"
    );
    cx.simulate_click(point(px(700.), px(400.)), gpui::Modifiers::default());
    frames(cx);
    assert!(!example.read_with(cx, |view, _| view.is_open()));
    assert!(
        !accessibility(cx)
            .nodes
            .values()
            .any(|node| node.aria.role == "Dialog")
    );
}

#[gpui::test]
fn schedule_autofocus_tab_selection_close_and_theme_preserve_the_preference(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| ColorScheme::set_override(Some(ColorScheme::Light), cx));
    let (example, cx) =
        cx.add_window_view(|_, cx| schedule_example::NotificationSchedulePopover::new(cx));
    cx.update(|window, _| window.activate_window());
    frames(cx);
    let trigger_focus = cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
        window.focused(cx).expect("Trigger is the first tab stop")
    });
    frames(cx);
    key(cx, "enter");
    let (daily_focus, weekly_focus) = example.read_with(cx, |view, _| view.option_focus());
    cx.update(|window, _| {
        assert!(
            daily_focus.is_focused(window),
            "Initial selection receives focus"
        )
    });
    assert_eq!(
        example.read_with(cx, |view, _| view.snapshot()),
        (true, "Daily")
    );
    key(cx, "enter");
    assert_eq!(
        example.read_with(cx, |view, _| view.snapshot()),
        (false, "Daily"),
        "The first action receives opening focus"
    );
    let trigger = control(cx, 32.);
    click(cx, trigger);
    key(cx, "tab");
    key(cx, "enter");
    assert_eq!(
        example.read_with(cx, |view, _| view.snapshot()),
        (false, "Weekly")
    );
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    frames(cx);
    let trigger = control(cx, 32.);
    click(cx, trigger);
    assert_eq!(
        example.read_with(cx, |view, _| view.snapshot()),
        (true, "Weekly")
    );
    cx.update(|window, _| {
        assert!(
            weekly_focus.is_focused(window),
            "Reopening focuses the selected Weekly option"
        )
    });
    key(cx, "enter");
    assert_eq!(
        example.read_with(cx, |view, _| view.snapshot()),
        (false, "Weekly")
    );
    let trigger = control(cx, 32.);
    click(cx, trigger);
    cx.update(|window, _| assert!(weekly_focus.is_focused(window)));
    key(cx, "shift-tab");
    cx.update(|window, _| {
        assert!(
            daily_focus.is_focused(window),
            "Backward Tab from Weekly reaches Daily"
        )
    });
    key(cx, "shift-tab");
    cx.update(|window, _| {
        assert!(
            trigger_focus.is_focused(window),
            "Backward boundary returns to the trigger"
        )
    });
    key(cx, "tab");
    key(cx, "tab");
    key(cx, "tab");
    key(cx, "enter");
    assert_eq!(
        example.read_with(cx, |view, _| view.snapshot()),
        (false, "Weekly"),
        "Close keeps the chosen preference"
    );
    cx.update(|window, _| {
        assert!(
            trigger_focus.is_focused(window),
            "Close restores the trigger focus"
        )
    });
    key(cx, "enter");
    key(cx, "escape");
    assert_eq!(
        example.read_with(cx, |view, _| view.snapshot()),
        (false, "Weekly")
    );
    cx.update(|window, _| assert!(trigger_focus.is_focused(window)));
}
