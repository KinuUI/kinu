use super::*;

#[test]
fn dialog_widths_follow_the_two_size_steps() {
    for (size, default, compact) in [
        (DialogSize::Small, 400., 360.),
        (DialogSize::Large, 540., 480.),
        (DialogSize::ExtraLarge, 880., 800.),
    ] {
        assert_eq!(maximum_width(size, ControlSize::Default), default);
        assert_eq!(maximum_width(size, ControlSize::Compact), compact);
    }
    let motion = motion(crate::verification::tokens());
    assert_eq!(motion.initial_scale, 0.97);
    assert_eq!(motion.initial_opacity, 0.);
}

mod widget {
    use super::*;
    use gpui::{Context, IntoElement, Render, TestAppContext};

    struct Example {
        open: bool,
    }
    impl Render for Example {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let owner = cx.entity().downgrade();
            let trigger = Button::new("open-settings")
                .label("Open dialog")
                .into_primitive(window, cx);
            dialog(
                "settings",
                self.open,
                div()
                    .child(Button::new("cancel").label("Cancel"))
                    .child(Button::new("create").label("Create")),
                DialogStyle::new(crate::verification::tokens()),
                window,
                cx,
            )
            .trigger(trigger)
            .title("Settings")
            .on_open_change(move |open, _, _, cx| {
                if let Some(owner) = owner.upgrade() {
                    owner.update(cx, |this, cx| {
                        this.open = open;
                        cx.notify();
                    });
                }
            })
        }
    }
    #[gpui::test]
    fn escape_closes_the_controlled_native_dialog(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = cx.add_window_view(|_, _| Example { open: true });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!view.read_with(cx, |view, _| view.open));
    }
    #[derive(gpui::private::serde::Deserialize)]
    #[serde(crate = "gpui::private::serde")]
    struct AccessibilityTree {
        nodes: std::collections::BTreeMap<String, AccessibilityNode>,
    }
    #[derive(gpui::private::serde::Deserialize)]
    #[serde(crate = "gpui::private::serde")]
    struct AccessibilityNode {
        aria: Semantics,
    }
    #[derive(gpui::private::serde::Deserialize)]
    #[serde(crate = "gpui::private::serde")]
    struct Semantics {
        role: String,
        label: Option<String>,
    }
    fn labels(cx: &mut gpui::VisualTestContext) -> Vec<String> {
        let json =
            cx.update(|window, _| window.debug_a11y_tree_json().expect("active accessibility"));
        let tree: AccessibilityTree =
            gpui::private::serde_json::from_str(&json).expect("valid AX tree");
        tree.nodes
            .into_values()
            .filter(|node| node.aria.role == "Button")
            .filter_map(|node| node.aria.label)
            .collect()
    }
    #[gpui::test]
    fn dialog_trigger_and_action_buttons_expose_their_visible_labels(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = cx.add_window_view(|_, _| Example { open: false });
        cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(labels(cx).iter().any(|label| label == "Open dialog"));
        view.update(cx, |view, cx| {
            view.open = true;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
        let labels = labels(cx);
        for expected in ["Cancel", "Create", "Close"] {
            assert!(
                labels.iter().any(|label| label == expected),
                "missing {expected}: {labels:?}"
            );
        }
    }
}
