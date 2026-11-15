use super::*;
use crate::test_support::{draw, key};
use gpui::{Context, Render, TestAppContext, VisualTestContext};

struct Fixture {
    value: ColorPickerValue,
    format: ColorFormat,
    open: bool,
    accept: bool,
    changes: Vec<ColorPickerChange>,
    grouped_swatches: bool,
}
impl Fixture {
    fn new() -> Self {
        Self {
            value: ColorPickerValue::parse("#6b97ff").unwrap(),
            format: ColorFormat::Hex,
            open: false,
            accept: true,
            changes: Vec::new(),
            grouped_swatches: false,
        }
    }
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut presentation = ColorPickerPresentation::new()
            .hue(|slider, _, _, _| {
                slider
                    .h(px(20.))
                    .w(px(256.))
                    .thumb_style(div().size(px(16.)).style().clone())
                    .into_any_element()
            })
            .alpha(|slider, _, _, _| {
                slider
                    .h(px(20.))
                    .w(px(256.))
                    .thumb_style(div().size(px(16.)).style().clone())
                    .into_any_element()
            })
            .format_trigger(|button, _, _, _| button.w(px(64.)).h(px(28.)))
            .hex(|input, _, _| input.w(px(180.)).h(px(32.)).into_any_element())
            .channel(|field, _, _, _| field.w(px(64.)).h(px(32.)).into_any_element())
            .swatch(|button, _, _, _, _| button.w(px(64.)).h(px(28.)).into_any_element());
        let mut swatches = vec![ColorPickerSwatch {
            value: ColorPickerValue::parse("#ff0000").unwrap(),
            label: "Red swatch".into(),
        }];
        if self.grouped_swatches {
            swatches.push(ColorPickerSwatch {
                value: swatches[0].value,
                label: "Duplicate red".into(),
            });
            presentation = presentation.swatch_group(|mut strip, items, _, _| {
                for item in items {
                    strip = strip.child(item.button.w(px(80.)).h(px(28.)).child(item.swatch.label));
                }
                strip.into_any_element()
            });
        }
        ColorPicker::new("picker", self.value, self.format, self.open)
            .presentation(presentation)
            .swatches(swatches)
            .on_change(cx.listener(|this, change: &ColorPickerChange, _, cx| {
                this.changes.push(*change);
                if this.accept {
                    this.value = change.value;
                    this.format = change.format;
                }
                cx.notify();
            }))
            .on_format_open_change(cx.listener(|this, open, _, cx| {
                this.open = *open;
                cx.notify();
            }))
    }
}
fn mount(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, _| Fixture::new());
    cx.update(|window, _| {
        window.simulate_a11y_activation().unwrap();
    });
    draw(cx);
    (view, cx)
}
fn named_node(cx: &mut VisualTestContext, label: &str) -> gpui::private::serde_json::Value {
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["label"] == label)
            .unwrap_or_else(|| panic!("Missing {label}: {tree}"))
            .clone()
    })
}
fn ax(cx: &mut VisualTestContext, label: &str, action: gpui::accesskit::Action) {
    let node = named_node(cx, label);
    let target_node =
        gpui::accesskit::NodeId(node["accesskit_id"].as_str().unwrap().parse().unwrap());
    cx.update(|window, cx| {
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node,
                data: None,
            },
            cx,
        )
    });
    draw(cx);
}

#[gpui::test]
fn swatch_proposals_do_not_accept_themselves_when_the_caller_rejects(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    let original = view.read_with(cx, |view, _| view.value);
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    ax(cx, "Red swatch", gpui::accesskit::Action::Click);
    view.read_with(cx, |view, _| {
        assert_eq!(view.value, original);
        assert_eq!(view.changes.len(), 1);
        assert_eq!(view.changes[0].reason, ColorPickerChangeReason::Swatch);
        assert_eq!(view.changes[0].value.format(ColorFormat::Hex), "#ff0000");
    });
    assert_eq!(named_node(cx, "Red swatch")["aria"]["toggled"], "False");
}
#[gpui::test]
fn format_choices_keep_menu_radio_semantics_and_reemit_the_same_color(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    let original = view.read_with(cx, |view, _| view.value);
    view.update(cx, |view, cx| {
        view.open = true;
        cx.notify();
    });
    draw(cx);
    assert_eq!(named_node(cx, "RGB")["aria"]["role"], "MenuItemRadio");
    ax(cx, "RGB", gpui::accesskit::Action::Click);
    view.read_with(cx, |view, _| {
        assert_eq!(view.value, original);
        assert_eq!(view.format, ColorFormat::Rgb);
        assert!(!view.open, "Choosing a format closes its controlled menu");
        assert_eq!(view.changes.len(), 1);
        assert_eq!(view.changes[0].reason, ColorPickerChangeReason::Format);
    });
}
#[gpui::test]
fn hex_drafts_commit_once_on_submit_and_escape_restores_without_a_proposal(
    cx: &mut TestAppContext,
) {
    let (view, cx) = mount(cx);
    ax(cx, "Hex value", gpui::accesskit::Action::Focus);
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("ff0000");
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.changes.is_empty()));
    key(cx, "escape");
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.changes.is_empty()));
    ax(cx, "Hex value", gpui::accesskit::Action::Focus);
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("ff0000");
    key(cx, "enter");
    draw(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.value.format(ColorFormat::Hex), "#ff0000");
        assert_eq!(view.changes.len(), 1);
        assert_eq!(view.changes[0].reason, ColorPickerChangeReason::Hex);
    });
}
#[gpui::test]
fn numeric_drafts_defer_color_changes_until_edit_finished_and_cancel_discards(
    cx: &mut TestAppContext,
) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| {
        view.format = ColorFormat::Rgb;
        cx.notify();
    });
    draw(cx);
    ax(cx, "Red", gpui::accesskit::Action::Focus);
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("200");
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.changes.is_empty()));
    key(cx, "escape");
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.changes.is_empty()));
    ax(cx, "Red", gpui::accesskit::Action::Focus);
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("200");
    key(cx, "enter");
    draw(cx);
    view.read_with(cx, |view, _| {
        assert!((view.value.rgba().r * 255. - 200.).abs() < 0.001);
        assert_eq!(view.changes.len(), 1);
        assert_eq!(view.changes[0].reason, ColorPickerChangeReason::Channel);
    });
}
#[gpui::test]
fn invalid_hex_exposes_an_alert_without_changing_the_color(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    let original = view.read_with(cx, |view, _| view.value);
    ax(cx, "Hex value", gpui::accesskit::Action::Focus);
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("not-hex");
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.value), original);
    assert!(view.read_with(cx, |view, _| view.changes.is_empty()));
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        assert!(tree["nodes"].as_object().unwrap().values().any(|node| {
            node["aria"]["role"] == "Alert"
                && node["aria"]["label"]
                    .as_str()
                    .is_some_and(|label| label.contains("not-hex"))
        }));
    });
}

#[gpui::test]
fn external_color_reset_clears_an_obsolete_invalid_hex_alert(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    ax(cx, "Hex value", gpui::accesskit::Action::Focus);
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("invalid");
    key(cx, "enter");
    draw(cx);
    view.update(cx, |view, cx| {
        view.value = ColorPickerValue::parse("#ff0000").unwrap();
        cx.notify();
    });
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        assert!(
            !tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .any(|node| node["aria"]["role"] == "Alert"),
            "An error for replaced input must not survive an external reset"
        );
    });
}

#[gpui::test]
fn grouped_swatches_keep_native_activation_and_select_only_the_first_duplicate(
    cx: &mut TestAppContext,
) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| {
        view.grouped_swatches = true;
        cx.notify();
    });
    draw(cx);
    ax(cx, "Duplicate red", gpui::accesskit::Action::Click);
    view.read_with(cx, |view, _| {
        assert_eq!(view.changes.len(), 1);
        assert_eq!(view.changes[0].reason, ColorPickerChangeReason::Swatch);
    });
    assert_eq!(named_node(cx, "Red swatch")["aria"]["toggled"], "True");
    assert_eq!(named_node(cx, "Duplicate red")["aria"]["toggled"], "False");
}

#[test]
fn numeric_channels_rebuild_untouched_components_from_rounded_srgb() {
    let value = ColorPickerValue::try_new(17.3, 0.1234, 0.2345, 0.43).unwrap();
    for (channel, next, expected) in [
        (ColorPickerChannel::HslHue, 137., "#343c366e"),
        (ColorPickerChannel::Saturation, 55., "#5730196e"),
        (ColorPickerChannel::Lightness, 65., "#aca49f6e"),
    ] {
        assert_eq!(
            channel.edit(value, next).unwrap().format(ColorFormat::Hex),
            expected
        );
    }
    let value = ColorPickerValue::try_new(37.4, 0.6123, 0.7234, 0.43).unwrap();
    for (channel, next, expected) in [
        (ColorPickerChannel::OklchLightness, 60., "#a178316e"),
        (ColorPickerChannel::OklchHue, 200., "#32a9af6e"),
    ] {
        assert_eq!(
            channel.edit(value, next).unwrap().format(ColorFormat::Hex),
            expected
        );
    }
}

#[test]
fn rounded_channel_basis_preserves_stated_oklch_hue_until_hsl_hue_edit() {
    let value = ColorPickerValue::parse("#6b97ff")
        .unwrap()
        .with_oklch(0.65, 0.1, 275.)
        .unwrap();
    for channel in [
        ColorPickerChannel::Saturation,
        ColorPickerChannel::Lightness,
    ] {
        let edited = channel.edit(value, 55.).unwrap();
        assert_eq!(
            edited.oklch_hue(),
            275.,
            "S/L edits preserve the stated OKLCH hue"
        );
    }
    let edited = ColorPickerChannel::HslHue.edit(value, 123.).unwrap();
    assert!(
        (edited.oklch_hue() - edited.oklcha().components()[2]).abs() < 0.00001,
        "Explicit HSL hue editing clears the sticky OKLCH editing hue"
    );
}
