use gpui::AppContext;
pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::ui::components::*;
        pub mod combobox {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/combobox.rs"
            ));
            mod tests {
                include!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../registry/tests/combobox.rs"
                ));
            }
        }
    }
}
#[path = "../src/components/combobox_anatomy.rs"]
mod anatomy;
#[path = "../src/components/combobox.rs"]
mod basic;
fn compiled<V: gpui::Render + 'static>(_: fn(&mut gpui::Context<V>) -> V) {}
#[test]
fn independent_preview_and_anatomy_compile() {
    compiled(basic::ComboboxPreview::new);
    compiled(anatomy::FlowComboboxAnatomy::new);
}

#[path = "../src/components/combobox_icons.rs"]
mod icons;

#[path = "../src/components/combobox_multiple.rs"]
mod multiple;

#[path = "../src/components/combobox_create.rs"]
mod create;

#[path = "../src/components/combobox_hide_selected.rs"]
mod hide_selected;

#[path = "../src/components/combobox_borderless.rs"]
mod borderless;

#[path = "../src/components/combobox_compact.rs"]
mod compact;

#[path = "../src/components/combobox_clear.rs"]
mod clear;

#[path = "../src/components/combobox_disabled.rs"]
mod disabled;

#[path = "../src/components/combobox_invalid.rs"]
mod invalid;

#[path = "../src/components/combobox_long_list.rs"]
mod long;

#[test]
fn named_examples_compile_as_independent_views() {
    compiled(icons::ComboboxIconsPreview::new);
    compiled(multiple::ComboboxMultiplePreview::new);
    compiled(create::ComboboxCreatePreview::new);
    compiled(hide_selected::ComboboxHideSelectedPreview::new);
    compiled(borderless::ComboboxBorderlessPreview::new);
    compiled(compact::ComboboxCompactPreview::new);
    compiled(clear::ComboboxClearPreview::new);
    compiled(disabled::ComboboxDisabledPreview::new);
    compiled(invalid::ComboboxInvalidPreview::new);
    compiled(long::ComboboxLongListPreview::new);
}

struct BasicFrame {
    preview: gpui::Entity<kinu_gallery_components::combobox::ComboboxPreview>,
}
impl gpui::Render for BasicFrame {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{ParentElement, Styled};
        gpui::div().w(gpui::px(320.)).child(self.preview.clone())
    }
}

fn activate_input(window: &mut gpui::VisualTestContext) {
    window.update(|window, _| window.activate_window());
    window.run_until_parked();
    window.update(|window, cx| {
        window.simulate_a11y_activation().unwrap();
        window.draw(cx).clear(cx);
        window.focus_next(cx);
    });
}

#[gpui::test]
fn actual_basic_preview_filters_and_keeps_the_popup_aligned_to_the_field(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
        kinu_ui::ColorScheme::set_override(Some(kinu_ui::ColorScheme::Light), cx);
    });
    let (_, window) = cx.add_window_view(|_, cx| BasicFrame {
        preview: cx.new(kinu_gallery_components::combobox::ComboboxPreview::new),
    });
    activate_input(window);
    window.simulate_input("astro");
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.update(|window, _| {
        let scale = window.scale_factor();
        let quads = window.painted_quads();
        let popup = quads
            .iter()
            .find(|quad| (quad.corner_radii.top_left.0 - 12. * scale).abs() < 0.01)
            .expect("Typing opens the actual compiled preview popup");
        assert!(
            (popup.bounds.size.width.0 / scale - 320.).abs() < 0.1,
            "Popup follows the whole field: {:?}",
            popup.bounds
        );
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let options: Vec<_> = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .filter(|node| node["aria"]["role"] == "ListBoxOption")
            .collect();
        assert_eq!(options.len(), 1, "Native query filtering: {tree}");
        assert_eq!(options[0]["aria"]["label"], "Astro");
    });
}

struct MultipleFrame {
    preview: gpui::Entity<kinu_gallery_components::combobox_multiple::ComboboxMultiplePreview>,
}
impl gpui::Render for MultipleFrame {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{InteractiveElement, ParentElement, Styled};
        gpui::div().child(
            gpui::div()
                .id("multiple-frame")
                .w(gpui::px(360.))
                .debug_selector(|| "multiple-frame".into())
                .child(self.preview.clone()),
        )
    }
}

#[gpui::test]
fn actual_multiple_preview_keeps_the_reference_single_row_height(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|_, cx| MultipleFrame {
        preview: cx.new(kinu_gallery_components::combobox_multiple::ComboboxMultiplePreview::new),
    });
    window.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = window.debug_bounds("multiple-frame").unwrap();
    assert_eq!(
        bounds.size.height,
        gpui::px(36.),
        "One 24px chip row and 12px vertical padding: {bounds:?}"
    );
    window.update(|window, cx| {
        window.simulate_a11y_activation().unwrap();
        window.draw(cx).clear(cx);
        let tree = window.debug_a11y_tree_json().unwrap();
        assert!(
            !tree.contains("Add frameworks"),
            "Selected chips suppress the field placeholder: {tree}"
        );
    });
}

#[gpui::test]
fn empty_results_preserve_the_real_preview_popup_height(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|_, cx| BasicFrame {
        preview: cx.new(kinu_gallery_components::combobox::ComboboxPreview::new),
    });
    activate_input(window);
    window.simulate_key_press("down");
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    let popup_height = |window: &mut gpui::VisualTestContext| {
        window.update(|window, _| {
            let scale = window.scale_factor();
            window
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    (quad.corner_radii.top_left.0 / scale - 12.).abs() < 0.01
                        && quad.bounds.size.height.0 / scale > 60.
                })
                .expect("The actual preview popup is visible")
                .bounds
                .size
                .height
                .0
                / scale
        })
    };
    let before = popup_height(window);
    window.simulate_input("zzzz");
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        popup_height(window),
        before,
        "Empty results retain the last matched list height"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn native_metal_combobox_reference_frames() -> anyhow::Result<()> {
    use gpui::{HeadlessAppContext, PlatformHeadlessRenderer};
    struct Frame(gpui::AnyView);
    impl gpui::Render for Frame {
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
                .bg(gpui::Hsla::from((ComponentTheme::current(cx).extras(scheme)).background))
                .p(gpui::px(40.))
                .child(gpui::div().w(gpui::px(320.)).child(self.0.clone()))
        }
    }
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
        theme::install(cx).unwrap();
        kinu_gallery_components::ui::utils::presentation::install_fonts(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    for (name, create) in [
        (
            "basic",
            (|cx: &mut gpui::App| {
                cx.new(kinu_gallery_components::combobox::ComboboxPreview::new)
                    .into()
            }) as fn(&mut gpui::App) -> gpui::AnyView,
        ),
        (
            "multiple",
            (|cx: &mut gpui::App| {
                cx.new(kinu_gallery_components::combobox_multiple::ComboboxMultiplePreview::new)
                    .into()
            }) as fn(&mut gpui::App) -> gpui::AnyView,
        ),
        (
            "long",
            (|cx: &mut gpui::App| {
                cx.new(kinu_gallery_components::combobox_long_list::ComboboxLongListPreview::new)
                    .into()
            }) as fn(&mut gpui::App) -> gpui::AnyView,
        ),
    ] {
        let window = cx.open_window(gpui::size(gpui::px(500.), gpui::px(520.)), |_, cx| {
            let child = create(cx);
            cx.new(|_| Frame(child))
        })?;
        cx.update_window(window.into(), |_, window, cx| {
            window.activate_window();
            window.simulate_a11y_activation().unwrap();
            window.draw(cx).clear(cx);
        })?;
        cx.run_until_parked();
        for (scheme, suffix) in [
            (kinu_ui::ColorScheme::Light, "light"),
            (kinu_ui::ColorScheme::Dark, "dark"),
        ] {
            cx.update(|cx| kinu_ui::ColorScheme::set_override(Some(scheme), cx));
            cx.update_window(window.into(), |view, window, cx| {
                cx.notify(view.entity_id());
                window.draw(cx).clear(cx);
            })?;
            cx.run_until_parked();
            let closed = cx.capture_screenshot(window.into())?;
            closed.save(format!("/tmp/kinu-combobox-{name}-{suffix}-closed.png"))?;
            if name == "basic" {
                let scale =
                    cx.update_window(window.into(), |_, window, _| window.scale_factor())?;
                let background = closed
                    .get_pixel((60. * scale) as u32, (44. * scale) as u32)
                    .0;
                let rows: Vec<_> = ((44. * scale) as u32..(72. * scale) as u32)
                    .filter(|&y| {
                        ((50. * scale) as u32..(57. * scale) as u32).any(|x| {
                            let pixel = closed.get_pixel(x, y).0;
                            pixel[..3]
                                .iter()
                                .zip(&background[..3])
                                .any(|(a, b)| a.abs_diff(*b) > 40)
                        })
                    })
                    .collect();
                let center = (*rows.first().expect("Placeholder capital is visible")
                    + rows.last().unwrap()
                    + 1) as f32
                    / (2. * scale);
                assert!(
                    (center - 58.).abs() <= 1.,
                    "Placeholder letterforms center in the 36px control: center={center}"
                );
            }
            cx.update_window(window.into(), |_, window, cx| {
                let tree: serde_json::Value =
                    serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
                let node = tree["nodes"]
                    .as_object()
                    .unwrap()
                    .values()
                    .find(|node| node["aria"]["label"] == "Toggle suggestions")
                    .expect("Native combobox trigger");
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
            })?;
            cx.run_until_parked();
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
            cx.advance_clock(std::time::Duration::from_millis(200));
            cx.run_until_parked();
            cx.update_window(window.into(), |view, window, cx| {
                cx.notify(view.entity_id());
                window.draw(cx).clear(cx);
            })?;
            let image = cx.capture_screenshot(window.into())?;
            image.save(format!("/tmp/kinu-combobox-{name}-{suffix}-open.png"))?;
            if name == "long" && scheme == kinu_ui::ColorScheme::Dark {
                let (x, top, bottom) = cx.update_window(window.into(), |_, window, _| {
                    let scale = window.scale_factor();
                    let popup = window
                        .painted_quads()
                        .into_iter()
                        .find(|quad| {
                            (quad.corner_radii.top_left.0 / scale - 12.).abs() < 0.01
                                && quad.bounds.size.height.0 / scale > 100.
                        })
                        .expect("The real long-list popup is painted");
                    (
                        (popup.bounds.right().0 - 2. * scale) as u32,
                        (popup.bounds.top().0 + 24. * scale) as u32,
                        (popup.bounds.bottom().0 - 16. * scale) as u32,
                    )
                })?;
                let upper = image.get_pixel(x, top).0;
                let lower = image.get_pixel(x, bottom).0;
                assert!(
                    upper[..3]
                        .iter()
                        .zip(&lower[..3])
                        .all(|(a, b)| a.abs_diff(*b) <= 2),
                    "Only rows fade; popup chrome remains opaque: upper={upper:?}, lower={lower:?}"
                );
            }
            cx.update_window(window.into(), |_, window, cx| {
                window.dispatch_keystroke(gpui::Keystroke::parse("escape").unwrap(), cx);
            })?;
            cx.run_until_parked();
        }
    }
    Ok(())
}

fn compiled_combobox_tree(window: &mut gpui::VisualTestContext) -> gpui::private::serde_json::Value {
    window.run_until_parked();
    window.update(|window, cx| {
        window.draw(cx).clear(cx);
        gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
    })
}
fn compiled_combobox_option_labels(tree: &gpui::private::serde_json::Value) -> Vec<String> {
    tree["nodes"].as_object().unwrap().values()
        .filter(|node| node["aria"]["role"] == "ListBoxOption")
        .map(|node| node["aria"]["label"].as_str().unwrap().to_string())
        .collect()
}
fn set_compiled_combobox_query(window: &mut gpui::VisualTestContext, value: &str) -> gpui::private::serde_json::Value {
    let tree = compiled_combobox_tree(window);
    let input = tree["nodes"].as_object().unwrap().values()
        .find(|node| node["aria"]["role"] == "ComboBox").expect("Actual combobox input");
    let id = input["accesskit_id"].as_str().unwrap().parse().unwrap();
    window.update(|window, cx| window.simulate_a11y_action(gpui::accesskit::ActionRequest {
        action: gpui::accesskit::Action::SetValue,
        target_tree: gpui::accesskit::TreeId::ROOT,
        target_node: gpui::accesskit::NodeId(id),
        data: Some(gpui::accesskit::ActionData::Value(value.into())),
    }, cx));
    compiled_combobox_tree(window)
}
fn remove_compiled_combobox_chip(window: &mut gpui::VisualTestContext, label: &str) -> gpui::private::serde_json::Value {
    let tree = compiled_combobox_tree(window);
    let id = tree["nodes"].as_object().unwrap().values()
        .find(|node| node["aria"]["label"] == label).expect("Actual chip removal action")
        ["accesskit_id"].as_str().unwrap().parse().unwrap();
    window.update(|window, cx| window.simulate_a11y_action(gpui::accesskit::ActionRequest {
        action: gpui::accesskit::Action::Click,
        target_tree: gpui::accesskit::TreeId::ROOT,
        target_node: gpui::accesskit::NodeId(id),
        data: None,
    }, cx));
    compiled_combobox_tree(window)
}
fn assert_compiled_option_collection_size(tree: &gpui::private::serde_json::Value, size: u64) {
    let options = tree["nodes"].as_object().unwrap().values()
        .filter(|node| node["aria"]["role"] == "ListBoxOption").collect::<Vec<_>>();
    assert!(!options.is_empty(), "The open list must mount its visible options");
    for option in options {
        assert_eq!(option["aria"]["size_of_set"], size, "AX exposes collection size independently of mounted row count");
        let position = option["aria"]["position_in_set"].as_u64().expect("Native option position");
        assert!((1..=size).contains(&position), "Position belongs to the complete projected collection");
    }
}
#[gpui::test]
fn actual_create_preview_registers_the_candidate_and_reports_slug_collision(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| { theme::install(cx).unwrap(); cx.set_reduce_motion(true); });
    let (_, window) = cx.add_window_view(|_, cx| create::ComboboxCreatePreview::new(cx));
    activate_input(window);
    window.simulate_input("Calendar");
    let tree = compiled_combobox_tree(window);
    assert_eq!(compiled_combobox_option_labels(&tree), vec!["Create “Calendar”"]);
    window.simulate_key_press("enter");
    let tree = compiled_combobox_tree(window);
    assert!(tree["nodes"].as_object().unwrap().values().any(|node| node["aria"]["label"] == "Remove Calendar"));
    window.simulate_key_press("down");
    let tree = compiled_combobox_tree(window);
    assert_compiled_option_collection_size(&tree, 18);
    for label in ["Accordion", "Badge", "Button", "Card", "CheckboxGroup", "ColorPicker", "Combobox", "Dialog", "Dropdown", "InputGroup", "RadioGroup", "Select", "Sidebar", "Slider", "Switch", "Table", "Tabs", "Calendar"] {
        let tree = set_compiled_combobox_query(window, label);
        assert_eq!(compiled_combobox_option_labels(&tree), vec![label],
            "Every original candidate and the created candidate remains searchable: {label}");
    }
    let tree = set_compiled_combobox_query(window, "Tabs");
    assert_eq!(compiled_combobox_option_labels(&tree), vec!["Tabs"]);
    window.simulate_key_press("enter");
    let tree = compiled_combobox_tree(window);
    assert!(tree["nodes"].as_object().unwrap().values().any(|node| node["aria"]["label"] == "Remove Tabs"),
        "A previously offscreen original candidate remains selectable after creating a new one");
    set_compiled_combobox_query(window, "Input Group");
    compiled_combobox_tree(window);
    window.simulate_key_press("enter");
    let tree = compiled_combobox_tree(window);
    let input = tree["nodes"].as_object().unwrap().values()
        .find(|node| node["aria"]["role"] == "ComboBox").unwrap();
    assert_eq!(input["aria"]["description"], "A component with this key already exists.");
    assert_eq!(input["aria"]["expanded"], true);
    window.simulate_input("x");
    let tree = compiled_combobox_tree(window);
    let input = tree["nodes"].as_object().unwrap().values()
        .find(|node| node["aria"]["role"] == "ComboBox").unwrap();
    assert!(input["aria"].get("description").is_none(), "Editing clears the actual input error");
}
#[gpui::test]
fn actual_hide_selected_preview_restores_a_row_when_its_chip_is_removed(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| { theme::install(cx).unwrap(); cx.set_reduce_motion(true); });
    let (_, window) = cx.add_window_view(|_, cx| hide_selected::ComboboxHideSelectedPreview::new(cx));
    activate_input(window);
    window.simulate_key_press("down");
    let tree = compiled_combobox_tree(window);
    assert_compiled_option_collection_size(&tree, 15);
    for label in ["Accordion", "Badge", "Card", "CheckboxGroup", "ColorPicker", "Dialog", "Dropdown", "InputGroup", "RadioGroup", "Select", "Sidebar", "Slider", "Switch", "Table", "Tabs"] {
        let tree = set_compiled_combobox_query(window, label);
        assert_eq!(compiled_combobox_option_labels(&tree), vec![label],
            "An unselected candidate remains searchable even if initially offscreen: {label}");
    }
    for label in ["Button", "Combobox"] {
        let tree = set_compiled_combobox_query(window, label);
        assert!(compiled_combobox_option_labels(&tree).is_empty(), "Selected rows stay hidden during search: {label}");
    }
    set_compiled_combobox_query(window, "Tabs");
    window.simulate_key_press("enter");
    let tree = compiled_combobox_tree(window);
    assert!(tree["nodes"].as_object().unwrap().values().any(|node| node["aria"]["label"] == "Remove Tabs"));
    let tree = set_compiled_combobox_query(window, "Tabs");
    assert!(compiled_combobox_option_labels(&tree).is_empty(), "Newly selected rows join the hidden projection");
    let tree = remove_compiled_combobox_chip(window, "Remove Tabs");
    assert_eq!(compiled_combobox_option_labels(&tree), vec!["Tabs"], "Removing the new chip restores its filtered candidate");
    set_compiled_combobox_query(window, "");
    window.simulate_key_press("down");
    let tree = compiled_combobox_tree(window);
    assert_compiled_option_collection_size(&tree, 15);
    let tree = remove_compiled_combobox_chip(window, "Remove Button");
    assert_compiled_option_collection_size(&tree, 16);
    let tree = set_compiled_combobox_query(window, "Button");
    assert_eq!(compiled_combobox_option_labels(&tree), vec!["Button"], "The removed initial chip is restored as a selectable option");
    let tree = set_compiled_combobox_query(window, "Combobox");
    assert!(compiled_combobox_option_labels(&tree).is_empty(), "The other selected value stays hidden");
}
