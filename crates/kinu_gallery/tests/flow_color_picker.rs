pub use kinu_gallery_theme as theme;
use gpui::{Context, IntoElement, Render, TestAppContext, VisualTestContext, Window};
use kinu_gallery_components::ui::color_picker::{
    ColorFormat, ColorPickerChange, ColorPickerStyle, ColorPickerSwatch, ColorPickerValue,
    color_picker,
};
use kinu_gallery_components::ui::utils::presentation::{SurfaceLevel, TextRole, ComponentTheme};

#[path = "support/view.rs"]
pub mod view;
pub mod ui {
    pub use kinu_gallery_components::ui::*;
}
#[path = "../src/components/color_picker_anatomy.rs"]
mod anatomy;
#[path = "../src/components/color_picker.rs"]
mod basic;
#[path = "../src/components/color_picker_controlled.rs"]
mod controlled;
#[path = "../src/components/color_picker_oklch.rs"]
mod oklch;
#[path = "../src/components/color_picker_popover.rs"]
mod popover;
#[path = "../src/components/color_picker_removable.rs"]
mod removable;
#[path = "../src/components/color_picker_swatches.rs"]
mod swatches;

#[test]
fn six_independent_sources_and_anatomy_compile() {
    fn compiled<V: Render + 'static>(_: fn(&mut Context<V>) -> V) {}
    compiled(basic::ColorPickerPreview::new);
    compiled(anatomy::FlowColorPickerAnatomy::new);
    compiled(popover::ColorPickerPopoverPreview::new);
    compiled(swatches::ColorPickerSwatchesPreview::new);
    compiled(oklch::ColorPickerOklchPreview::new);
    compiled(controlled::ColorPickerControlledPreview::new);
    compiled(removable::ColorPickerRemovablePreview::new);
}

struct PickerFixture {
    value: ColorPickerValue,
    format: ColorFormat,
    format_open: bool,
    swatches: Vec<ColorPickerSwatch>,
}
impl PickerFixture {
    fn new() -> Self {
        Self {
            value: ColorPickerValue::parse("#6B97FF").expect("Valid regression color"),
            format: ColorFormat::Hex,
            format_open: false,
            swatches: Vec::new(),
        }
    }
}
impl Render for PickerFixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        color_picker(
            "regression-picker",
            self.value,
            self.format,
            self.format_open,
            ColorPickerStyle::new(ComponentTheme::current(cx), SurfaceLevel::One),
            window,
            cx,
        )
        .swatches(self.swatches.clone())
        .on_change(cx.listener(|this, change: &ColorPickerChange, _, cx| {
            this.value = change.value;
            this.format = change.format;
            cx.notify();
        }))
        .on_format_open_change(cx.listener(|this, open: &bool, _, cx| {
            this.format_open = *open;
            cx.notify();
        }))
    }
}

type Json = gpui::private::serde_json::Value;
fn tree(cx: &mut VisualTestContext) -> Json {
    cx.update(|window, _| {
        gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().expect("Active AX tree"))
            .expect("Valid AX debug JSON")
    })
}
fn named_node(cx: &mut VisualTestContext, label: &str) -> Json {
    let tree = tree(cx);
    tree["nodes"]
        .as_object()
        .expect("AX nodes")
        .values()
        .find(|node| {
            node["aria"]["label"] == label
                && matches!(
                    node["aria"]["role"].as_str(),
                    Some("Button" | "TextInput" | "MenuItemRadio")
                )
        })
        .unwrap_or_else(|| panic!("Missing named native control {label}: {tree}"))
        .clone()
}
fn node_id(node: &Json) -> gpui::accesskit::NodeId {
    gpui::accesskit::NodeId(
        node["accesskit_id"]
            .as_str()
            .expect("AX ID")
            .parse()
            .expect("Numeric AX ID"),
    )
}
fn actual_node(cx: &mut VisualTestContext, node: &Json) -> gpui::accesskit::Node {
    cx.update(|window, _| {
        window
            .debug_a11y_node(node_id(node))
            .expect("Rendered native AX node")
    })
}
fn named_bounds(cx: &mut VisualTestContext, label: &str) -> gpui::accesskit::Rect {
    let node = named_node(cx, label);
    actual_node(cx, &node)
        .bounds()
        .expect("Native control AX bounds")
}
fn act(cx: &mut VisualTestContext, label: &str, action: gpui::accesskit::Action) {
    let node = named_node(cx, label);
    cx.update(|window, cx| {
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node: node_id(&node),
                data: None,
            },
            cx,
        )
    });
    view::draw(cx);
}
fn mount(cx: &mut TestAppContext) -> (gpui::Entity<PickerFixture>, &mut VisualTestContext) {
    cx.update(|cx| {
        view::install_theme(cx);
        cx.set_reduce_motion(true);
    });
    let (picker, cx) = view::host(cx, PickerFixture::new);
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("Activate native AX");
    });
    view::draw(cx);
    (picker, cx)
}

#[gpui::test]
fn format_popup_uses_trigger_minimum_and_selection_closes(cx: &mut TestAppContext) {
    let (picker, cx) = mount(cx);
    let trigger = named_bounds(cx, "Color format");
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    assert!(
        trigger.width() > 80. * scale && trigger.width() < 140. * scale,
        "Format trigger must occupy its half of the toolbar: {trigger:?}"
    );
    act(cx, "Color format", gpui::accesskit::Action::Click);
    let tree = tree(cx);
    let menu = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|node| node["aria"]["role"] == "Menu")
        .unwrap_or_else(|| panic!("Format menu opens: {tree}"));
    let bounds = actual_node(cx, menu).bounds().expect("Format popup bounds");
    assert!(
        bounds.width() + 0.5 >= trigger.width(),
        "Popup must be at least trigger width: {bounds:?}, trigger={trigger:?}"
    );
    assert!(
        bounds.width() <= 280. * scale,
        "Format popup must not inherit generic Dropdown's 288px width: {bounds:?}"
    );
    let original = picker.read_with(cx, |picker, _| picker.value);
    act(cx, "RGB", gpui::accesskit::Action::Click);
    picker.read_with(cx, |picker, _| {
        assert_eq!(picker.format, ColorFormat::Rgb);
        assert_eq!(picker.value, original);
        assert!(
            !picker.format_open,
            "Accepted format choice closes the controlled menu"
        );
    });
    let tree = self::tree(cx);
    assert!(
        !tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .any(|node| node["aria"]["role"] == "MenuItemRadio"),
        "Closed format items must leave the AX tree: {tree}"
    );
    for channel in ["Red", "Green", "Blue", "Alpha"] {
        named_node(cx, channel);
    }
}

#[gpui::test]
fn prepared_hex_keeps_invalid_state_and_prefix_group_focus(cx: &mut TestAppContext) {
    let (picker, cx) = mount(cx);
    act(cx, "Hex value", gpui::accesskit::Action::Focus);
    let hex = named_bounds(cx, "Hex value");
    let tree = tree(cx);
    let group = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .filter(|node| node["aria"]["role"] == "Group")
        .filter_map(|node| actual_node(cx, node).bounds())
        .filter(|bounds| {
            bounds.x0 < hex.x0 && bounds.x1 >= hex.x1 && bounds.y0 <= hex.y0 && bounds.y1 >= hex.y1
        })
        .min_by(|a, b| a.width().total_cmp(&b.width()))
        .expect("HEX prefix and prepared input share a native group");
    cx.update(|window, _| {
        let accent = gpui::Hsla::from((view::tokens()
            .extras(kinu_gallery::ui::utils::presentation::ThemeScheme::Light)).brand);
        assert!(
            window.painted_quads().into_iter().any(|quad| {
                let x = f64::from(quad.bounds.center().x.0);
                let y = f64::from(quad.bounds.center().y.0);
                quad.border_color == accent
                    && (x - (group.x0 + group.x1) / 2.).abs() < 0.6
                    && (y - (group.y0 + group.y1) / 2.).abs() < 0.6
                    && f64::from(quad.bounds.size.width.0) >= group.width()
            }),
            "Focus outline must enclose prefix and text, not only the narrower text input"
        );
    });
    let current_tree = self::tree(cx);
    let (hex_key, _) = current_tree["nodes"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, node)| node["aria"]["label"] == "Hex value")
        .expect("Focused HEX node");
    assert_eq!(
        current_tree["gpui_focus"].as_str(),
        Some(hex_key.as_str()),
        "InputGroup must preserve prepared composite focus"
    );
    let original = picker.read_with(cx, |picker, _| picker.value);
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("not-hex");
    cx.simulate_keystrokes("enter");
    view::draw(cx);
    let hex_node = named_node(cx, "Hex value");
    assert_eq!(
        actual_node(cx, &hex_node).invalid(),
        Some(gpui::accesskit::Invalid::True),
        "InputGroup must retain prepared Input.invalid after a parse error"
    );
    assert_eq!(picker.read_with(cx, |picker, _| picker.value), original);
    let tree = self::tree(cx);
    assert!(
        tree["nodes"].as_object().unwrap().values().any(|node| {
            node["aria"]["role"] == "Alert"
                && node["aria"]["label"]
                    .as_str()
                    .is_some_and(|label| label.contains("not-hex"))
        }),
        "Invalid HEX retains the native error announcement: {tree}"
    );
}

#[gpui::test]
fn rgb_values_and_alpha_are_centered_in_their_native_bounds(cx: &mut TestAppContext) {
    let mut text_cx = view::text_context(cx);
    let (picker, cx) = mount(&mut text_cx);
    picker.update(cx, |picker, cx| {
        picker.format = ColorFormat::Rgb;
        cx.notify();
    });
    view::draw(cx);
    let mut cells = Vec::new();
    for (label, text) in [
        ("Red", "107"),
        ("Green", "151"),
        ("Blue", "255"),
        ("Alpha", "100%"),
    ] {
        let node = named_node(cx, label);
        let actual = actual_node(cx, &node);
        assert_eq!(actual.value(), Some(text), "Native channel text {label}");
        let bounds = actual.bounds().expect("Native text control bounds");
        cells.push(bounds);
        cx.update(|window, _| {
            let tokens = view::tokens();
            let metrics = TextRole::Body.metrics(tokens.size, &tokens);
            let mut run = gpui::TextStyle::default().to_run(text.len());
            run.font = gpui::font(tokens.typography.family.clone());
            run.font.weight = tokens.typography.normal.weight;
            run.font.variations = tokens.typography.normal.variations();
            let layout = window.text_system().layout_line(text, gpui::px(metrics.size), &[run], None);
            let scale = f64::from(window.scale_factor());
            let glyphs = window.painted_monochrome_sprites().into_iter().map(|sprite| sprite.bounds)
                .chain(window.painted_subpixel_sprites().into_iter().map(|sprite| sprite.bounds))
                .filter(|glyph| {
                    let x = f64::from(glyph.origin.x.0);
                    let y = f64::from(glyph.origin.y.0);
                    x >= bounds.x0 && x < bounds.x1 && y >= bounds.y0 && y < bounds.y1
                }).collect::<Vec<_>>();
            assert_eq!(glyphs.len(), text.chars().count(), "All {label} text glyphs must paint inside the input: {glyphs:?}");
            let first_x = glyphs.iter().map(|glyph| f64::from(glyph.origin.x.0)).min_by(f64::total_cmp).unwrap();
            let logical_center = first_x + f64::from(f32::from(layout.width)) * scale / 2.;
            assert!((logical_center - (bounds.x0 + bounds.x1) / 2.).abs() <= 1.1 * scale,
                "{label} must center its logical text run in its own native box: text-center={logical_center}, bounds={bounds:?}");
            assert!(bounds.height() >= 28. * scale, "Channel must keep an input-sized height");
        });
    }
    for pair in cells.windows(2) {
        assert!(
            pair[0].x1 < pair[1].x0,
            "Native channel cells must not overlap"
        );
        assert!(
            (pair[0].width() - pair[1].width()).abs() <= 1.,
            "RGB and alpha cells share available row width"
        );
    }
}

#[gpui::test]
fn duplicate_swatches_keep_first_selection_and_native_ax_through_source_group(
    cx: &mut TestAppContext,
) {
    let (picker, cx) = mount(cx);
    picker.update(cx, |picker, cx| {
        picker.swatches = ["First blue", "Duplicate blue"]
            .into_iter()
            .map(|label| ColorPickerSwatch {
                value: picker.value,
                label: label.into(),
            })
            .collect();
        cx.notify();
    });
    view::draw(cx);
    for (label, toggled) in [
        ("First blue", gpui::accesskit::Toggled::True),
        ("Duplicate blue", gpui::accesskit::Toggled::False),
    ] {
        let node = named_node(cx, label);
        assert_eq!(node["aria"]["role"], "Button");
        assert_eq!(actual_node(cx, &node).toggled(), Some(toggled));
        assert!(
            actual_node(cx, &node)
                .bounds()
                .expect("Swatch AX bounds")
                .width()
                > 0.
        );
    }
    act(cx, "Duplicate blue", gpui::accesskit::Action::Click);
    let first = named_node(cx, "First blue");
    let duplicate = named_node(cx, "Duplicate blue");
    assert_ne!(
        node_id(&first),
        node_id(&duplicate),
        "Duplicate colors retain distinct native button identities"
    );
    assert_eq!(
        actual_node(cx, &first).toggled(),
        Some(gpui::accesskit::Toggled::True)
    );
    assert_eq!(
        actual_node(cx, &duplicate).toggled(),
        Some(gpui::accesskit::Toggled::False)
    );
}

struct PreviewHost {
    child: gpui::AnyView,
}
impl Render for PreviewHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui::{ParentElement, Styled};
        gpui::div().p(gpui::px(24.)).child(self.child.clone())
    }
}
fn mount_example<V: Render + 'static>(
    cx: &mut TestAppContext,
    create: fn(&mut Context<V>) -> V,
) -> &mut VisualTestContext {
    use gpui::AppContext;
    cx.update(|cx| {
        view::install_theme(cx);
        cx.set_reduce_motion(true);
    });
    let child = cx.new(create);
    let (_, cx) = cx.add_window_view(|_, _| PreviewHost { child: child.into() });
    cx.update(|window, _| {
        window.activate_window();
        window.simulate_a11y_activation().expect("Activate preview AX");
    });
    view::draw(cx);
    cx
}
fn popup_is_open(cx: &mut VisualTestContext) -> bool {
    tree(cx)["nodes"].as_object().unwrap().values().any(|node| node["aria"]["role"] == "Dialog")
}

#[gpui::test]
fn popup_hex_commit_keeps_the_owner_open_and_reconciles_the_value(cx: &mut TestAppContext) {
    let cx = mount_example(cx, popover::ColorPickerPopoverPreview::new);
    act(cx, "Fill", gpui::accesskit::Action::Click);
    assert!(popup_is_open(cx));
    act(cx, "Hex value", gpui::accesskit::Action::Focus);
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("FF0000");
    cx.simulate_keystrokes("enter");
    view::draw(cx);
    assert!(popup_is_open(cx), "Committing the HEX draft must not dismiss its popup");
    let hex = named_node(cx, "Hex value");
    assert_eq!(actual_node(cx, &hex).value(), Some("FF0000"));
    cx.simulate_keystrokes("escape");
    view::draw(cx);
    assert!(!popup_is_open(cx), "Escape after editing finishes dismisses the popup");
}

#[gpui::test]
fn popup_numeric_commit_finishes_editing_without_dismissing_the_owner(cx: &mut TestAppContext) {
    let cx = mount_example(cx, popover::ColorPickerPopoverPreview::new);
    act(cx, "Fill", gpui::accesskit::Action::Click);
    act(cx, "Alpha", gpui::accesskit::Action::Focus);
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("50");
    cx.simulate_keystrokes("enter");
    view::draw(cx);
    assert!(popup_is_open(cx), "Committing a channel must not dismiss its popup");
    let alpha = named_node(cx, "Alpha");
    assert_eq!(actual_node(cx, &alpha).value(), Some("50%"));
}

#[gpui::test]
fn popover_trigger_is_an_outlined_transparent_field_at_rest(cx: &mut TestAppContext) {
    let cx = mount_example(cx, popover::ColorPickerPopoverPreview::new);
    let trigger = named_bounds(cx, "Fill");
    cx.update(|window, _| {
        assert!(!window.painted_quads().into_iter().any(|quad| {
            let bounds = quad.bounds;
            f64::from(bounds.size.width.0) >= trigger.width() * 0.8
                && f64::from(bounds.size.height.0) >= trigger.height() * 0.8
                && quad.background.as_solid().is_some_and(|color| color.a > 0.)
        }), "The resting color field must not have a secondary-button fill");
    });
}
