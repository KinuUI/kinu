pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::ui::components::*;
        pub mod select {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/select.rs"
            ));
            mod tests {
                include!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../registry/tests/select.rs"
                ));
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn native_metal_input_family_cap_centers() -> anyhow::Result<()> {
    use gpui::{
        AppContext, HeadlessAppContext, IntoElement, ParentElement, PlatformHeadlessRenderer,
        Styled,
    };
    use kinu_gallery_components::ui::utils::presentation::{ThemeScheme, ControlSize, ComponentTheme};
    #[derive(Clone, Copy, Debug)]
    enum InputKind {
        Select,
        Text,
        Number,
        Group,
    }
    struct Frame {
        kind: InputKind,
        compact: bool,
        selected: bool,
        measured: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    }
    impl gpui::Render for Frame {
        fn render(
            &mut self,
            window: &mut gpui::Window,
            cx: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            let mut tokens = ComponentTheme::current(cx);
            tokens.size = if self.compact {
                ControlSize::Compact
            } else {
                ControlSize::Default
            };
            let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark
            {
                ThemeScheme::Dark
            } else {
                ThemeScheme::Light
            };
            let value = if self.selected { Some(1u8) } else { None };
            let control = match self.kind {
                InputKind::Select => ui::components::select::select(
                    "alignment",
                    kinu_ui::Selection::Single(value),
                    false,
                    ui::components::select::SelectStyle::new(tokens.clone()),
                    window,
                    cx,
                )
                .placeholder("HHH")
                .accessibility_label("Alignment")
                .trigger_style(gpui::StyleRefinement::default().w(gpui::px(240.)))
                .item(kinu_ui::SelectItem::new("one", 1u8, "HHH"))
                .into_any_element(),
                InputKind::Text => ui::components::input::Input::new(
                    "text-alignment",
                    if self.selected { "HHH" } else { "" },
                )
                .tokens(tokens.clone())
                .placeholder("HHH")
                .w(gpui::px(240.))
                .into_any_element(),
                InputKind::Number => ui::components::input::NumberInput::new(
                    "number-alignment",
                    if self.selected { Some(888.) } else { None },
                )
                .tokens(tokens.clone())
                .placeholder("HHH")
                .w(gpui::px(240.))
                .into_any_element(),
                InputKind::Group => ui::components::input_group::InputGroup::new("group-alignment")
                    .tokens(tokens.clone())
                    .field(
                        ui::components::input_group::InputField::new(
                            "group-field",
                            "Alignment",
                            if self.selected { "HHH" } else { "" },
                        )
                        .label_hidden(true)
                        .placeholder("HHH"),
                    )
                    .w(gpui::px(240.))
                    .into_any_element(),
            };
            let measured = self.measured.clone();
            gpui::div()
                .size_full()
                .p(gpui::px(40.))
                .bg(gpui::Hsla::from((tokens.extras(scheme)).background))
                .on_children_prepainted(move |children, window, _| {
                    assert_eq!(children.len(), 1);
                    measured.set(Some(window.element_to_window(children[0])));
                })
                .child(control)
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
    for kind in [
        InputKind::Select,
        InputKind::Text,
        InputKind::Number,
        InputKind::Group,
    ] {
        for compact in [false, true] {
            for selected in [false, true] {
                for (scheme, suffix) in [
                    (kinu_ui::ColorScheme::Light, "light"),
                    (kinu_ui::ColorScheme::Dark, "dark"),
                ] {
                    cx.update(|cx| kinu_ui::ColorScheme::set_override(Some(scheme), cx));
                    let measured = std::rc::Rc::new(std::cell::Cell::new(None));
                    let capture_bounds = measured.clone();
                    let window =
                        cx.open_window(gpui::size(gpui::px(320.), gpui::px(120.)), |_, cx| {
                            cx.new(|_| Frame {
                                kind,
                                compact,
                                selected,
                                measured: capture_bounds,
                            })
                        })?;
                    cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
                    cx.run_until_parked();
                    let image = cx.capture_screenshot(window.into())?;
                    image.save(format!(
                        "/tmp/kinu-input-center-{kind:?}-{compact}-{selected}-{suffix}.png"
                    ))?;
                    let scale =
                        cx.update_window(window.into(), |_, window, _| window.scale_factor())?;
                    let bounds = measured
                        .get()
                        .expect("The actual control must be prepainted");
                    let height = if compact { 28. } else { 36. };
                    assert_eq!(
                        bounds.size.height,
                        gpui::px(height),
                        "Actual control height must match its reference: kind={kind:?} compact={compact}"
                    );
                    assert_eq!(bounds.size.width, gpui::px(240.));
                    let padding = if compact { 10. } else { 12. };
                    let blank_x = f32::from(bounds.center().x);
                    let blank_y = f32::from(bounds.center().y);
                    let background = image
                        .get_pixel((blank_x * scale) as u32, (blank_y * scale) as u32)
                        .0;
                    let columns = (((f32::from(bounds.left()) + padding + 1.) * scale) as u32)
                        ..(((f32::from(bounds.left()) + padding + 6.) * scale) as u32);
                    let scan_rows = (((f32::from(bounds.top()) + 4.) * scale) as u32)
                        ..(((f32::from(bounds.bottom()) - 4.) * scale) as u32);
                    let center = painted_letter_center(
                        |x, y| image.get_pixel(x, y).0,
                        columns,
                        scan_rows,
                        background,
                        scale,
                    ).unwrap_or_else(|error| panic!("{error}: kind={kind:?} compact={compact} selected={selected} scheme={suffix}"));
                    assert!(
                        (center - f32::from(bounds.center().y)).abs() <= 1.,
                        "Input capital center must match measured control center: kind={kind:?} compact={compact} selected={selected} scheme={suffix} center={center} bounds={bounds:?}"
                    );
                }
            }
        }
    }
    Ok(())
}

fn painted_letter_center(
    pixel: impl Fn(u32, u32) -> [u8; 4],
    columns: std::ops::Range<u32>,
    scan_rows: std::ops::Range<u32>,
    background: [u8; 4],
    scale: f32,
) -> Result<f32, &'static str> {
    let first_scan_row = scan_rows.start;
    let last_scan_row = scan_rows.end - 1;
    let rows: Vec<_> = scan_rows
        .filter(|&y| {
            columns.clone().any(|x| {
                pixel(x, y)[..3]
                    .iter()
                    .zip(&background[..3])
                    .any(|(a, b)| a.abs_diff(*b) > 40)
            })
        })
        .collect();
    let first = *rows
        .first()
        .ok_or("Expected letter pixels were not painted")?;
    let last = *rows.last().expect("The first letter row exists");
    if first == first_scan_row || last == last_scan_row {
        return Err(
            "Letter pixels must leave blank scan gutters; background sampling may be contaminated",
        );
    }
    Ok((first + last + 1) as f32 / (2. * scale))
}

#[test]
fn letter_center_detects_displacement_and_rejects_contaminated_background() {
    let background = [10, 10, 10, 255];
    let ink = [160, 160, 160, 255];
    let centered = painted_letter_center(
        |x, y| {
            if (2..8).contains(&x) && (15..25).contains(&y) {
                ink
            } else {
                background
            }
        },
        2..8,
        0..40,
        background,
        1.,
    )
    .unwrap();
    assert_eq!(centered, 20.);
    let displaced = painted_letter_center(
        |x, y| {
            if (2..8).contains(&x) && (19..29).contains(&y) {
                ink
            } else {
                background
            }
        },
        2..8,
        0..40,
        background,
        1.,
    )
    .unwrap();
    assert!(
        (displaced - 20.).abs() > 1.,
        "A 4px displacement must fail the centering criterion"
    );
    let contaminated = painted_letter_center(
        |x, y| {
            if (2..8).contains(&x) && (19..29).contains(&y) {
                ink
            } else {
                background
            }
        },
        2..8,
        0..40,
        ink,
        1.,
    );
    assert!(
        contaminated.is_err(),
        "The sampled glyph color must not turn the whole scan into a falsely centered letter"
    );
}

struct ActualSelectWidthFrame {
    preview: gpui::AnyView,
}
impl gpui::Render for ActualSelectWidthFrame {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::{ParentElement, Styled};
        gpui::div().size_full().flex().items_center().justify_center().child(self.preview.clone())
    }
}

fn check_actual_select_intrinsic_popup_width<V: gpui::Render + 'static>(
    cx: &mut gpui::TestAppContext,
    create: fn(&mut gpui::Context<V>) -> V,
    example: &'static str,
) -> Vec<(f32, f32)> {
    use gpui::{AppContext, px, size};
    use kinu_gallery_components::ui::utils::presentation::{ThemeScheme, SurfaceLevel, ComponentTheme};
    cx.update(|cx| {
        theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
        kinu_ui::ColorScheme::set_override(Some(kinu_ui::ColorScheme::Light), cx);
    });
    let mut measurements = Vec::new();
    for viewport_width in [640., 1_000.] {
        let (_, visual) = cx.add_window_view(|_, cx| ActualSelectWidthFrame {
            preview: cx.new(create).into(),
        });
        visual.simulate_resize(size(px(viewport_width), px(700.)));
        visual.update(|window, cx| {
            window.activate_window();
            window.simulate_a11y_activation().unwrap();
            window.draw(cx).clear(cx);
        });
        let trigger = visual.update(|window, _| {
            let scale = window.scale_factor();
            let quad = window.painted_quads().into_iter().find(|quad| {
                (quad.border_widths.top.0 / scale - 1.).abs() < 0.01
                    && quad.bounds.size.width.0 / scale >= 128.
                    && (quad.bounds.size.height.0 / scale - 36.).abs() < 0.01
            }).unwrap_or_else(|| panic!("Actual {example} trigger must paint its 1px border"));
            gpui::Bounds::new(
                gpui::point(px(quad.bounds.origin.x.0 / scale), px(quad.bounds.origin.y.0 / scale)),
                size(px(quad.bounds.size.width.0 / scale), px(quad.bounds.size.height.0 / scale)),
            )
        });
        visual.simulate_click(trigger.center(), gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| window.draw(cx).clear(cx));
        let popup_width = visual.update(|window, cx| {
            let tokens = ComponentTheme::current(cx);
            let radius = tokens.shape.popup().radii(&tokens).container;
            let background = SurfaceLevel::Three.color(ThemeScheme::Light, &tokens);
            let scale = window.scale_factor();
            let quad = window.painted_quads().into_iter().find(|quad| {
                (quad.corner_radii.top_left.0 / scale - radius).abs() < 0.01
                    && quad.background.as_solid() == Some(background)
            }).unwrap_or_else(|| panic!("Actual {example} preview must open its styled Select surface"));
            let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
                &window.debug_a11y_tree_json().unwrap()).unwrap();
            let mut rows = tree["nodes"].as_object().unwrap().values().filter(|node| node["aria"]["role"] == "ListBoxOption")
                .filter_map(|node| {
                    let id = node["accesskit_id"].as_str()?.parse::<u64>().ok()?;
                    let bounds = window.debug_a11y_node(gpui::accesskit::NodeId(id))?.bounds()?;
                    Some((node["aria"]["label"].as_str().unwrap().to_owned(),
                        (bounds.x0 / scale as f64 - quad.bounds.origin.x.0 as f64 / scale as f64,
                         bounds.y0 / scale as f64 - quad.bounds.origin.y.0 as f64 / scale as f64,
                         (bounds.x1-bounds.x0)/scale as f64, (bounds.y1-bounds.y0)/scale as f64)))
                }).collect::<Vec<_>>();
            rows.sort_by(|a,b| a.1.1.total_cmp(&b.1.1));
            let popup_width = quad.bounds.size.width.0 / scale;
            let popup_height = quad.bounds.size.height.0 / scale;
            let expected_height = match example { "Basic" => 152., "Scrollable" => 300., _ => unreachable!() };
            assert!((popup_height - expected_height).abs() < 0.1,
                "{example}: preserve the pre-virtualization popup height: {popup_height}");
            assert!(rows.len() >= 3, "{example}: first three actual option rows must mount");
            for (index, (label, (x, y, width, height))) in rows.iter().take(3).enumerate() {
                let expected = (4., 4. + index as f64 * 36., popup_width as f64 - 8., 36.);
                assert!((x - expected.0).abs() < 0.1 && (y - expected.1).abs() < 0.1
                    && (width - expected.2).abs() < 0.1 && (height - expected.3).abs() < 0.1,
                    "{example}: preserve actual row geometry for {label}: actual={:?}, expected={expected:?}", (x, y, width, height));
            }
            quad.bounds.size.width.0 / scale
        });
        assert!(popup_width + 0.1 >= f32::from(trigger.size.width),
            "{example}: popup must honor its trigger minimum: trigger={trigger:?}, popup={popup_width}, viewport={viewport_width}");
        assert!(popup_width < viewport_width / 2.,
            "{example}: intrinsic popup must not expand to the available window width: trigger={trigger:?}, popup={popup_width}, viewport={viewport_width}");
        measurements.push((f32::from(trigger.size.width), popup_width));
    }
    assert!((measurements[0].1 - measurements[1].1).abs() <= 0.1,
        "{example}: unchanged actual content must keep the same intrinsic width across window sizes: {measurements:?}");
    measurements
}

#[gpui::test]
fn actual_basic_select_popup_keeps_intrinsic_width_in_a_wide_gallery_viewport(cx: &mut gpui::TestAppContext) {
    let measurements = check_actual_select_intrinsic_popup_width(cx, kinu_gallery_components::select::SelectPreview::new, "Basic");
    assert!((measurements[1].1 - measurements[1].0).abs() <= 0.1,
        "Basic options fit the trigger, so the popup must keep its width: {measurements:?}");
}

#[gpui::test]
fn actual_scrollable_select_popup_keeps_intrinsic_width_in_a_wide_gallery_viewport(cx: &mut gpui::TestAppContext) {
    let _ = check_actual_select_intrinsic_popup_width(cx, kinu_gallery_components::select_scrollable::SelectScrollablePreview::new, "Scrollable");
}

fn click_actual_select_by_accessibility(visual: &mut gpui::VisualTestContext, label: &str) {
    visual.update(|window, cx| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
            &window.debug_a11y_tree_json().expect("Active actual Select accessibility tree"),
        ).unwrap();
        let node = tree["nodes"].as_object().unwrap().values()
            .find(|node| node["aria"]["role"] == "ComboBox" && node["aria"]["label"] == label)
            .unwrap_or_else(|| panic!("Actual Select trigger {label:?}: {tree}"));
        let id = node["accesskit_id"].as_str().unwrap().parse::<u64>().unwrap();
        window.simulate_a11y_action(gpui::accesskit::ActionRequest {
            action: gpui::accesskit::Action::Click,
            target_node: gpui::accesskit::NodeId(id),
            target_tree: gpui::accesskit::TreeId::ROOT,
            data: None,
        }, cx);
    });
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn actual_scrollable_select_reopen_reveals_the_selected_auckland_row(cx: &mut gpui::TestAppContext) {
    use gpui::{AppContext, px, size};
    use kinu_gallery_components::ui::utils::presentation::{ThemeScheme, SurfaceLevel, ComponentTheme};
    cx.update(|cx| {
        theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
        kinu_ui::ColorScheme::set_override(Some(kinu_ui::ColorScheme::Light), cx);
    });
    let (_, visual) = cx.add_window_view(|_, cx| ActualSelectWidthFrame {
        preview: cx.new(kinu_gallery_components::select_scrollable::SelectScrollablePreview::new).into(),
    });
    visual.simulate_resize(size(px(1000.), px(700.)));
    visual.update(|window, cx| {
        window.activate_window();
        window.simulate_a11y_activation().unwrap();
        window.draw(cx).clear(cx);
        window.focus_next(cx);
    });
    visual.simulate_key_press("space");
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.simulate_key_press("end");
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.simulate_key_press("enter");
    visual.executor().advance_clock(std::time::Duration::from_millis(500));
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
            &window.debug_a11y_tree_json().unwrap()).unwrap();
        let trigger = tree["nodes"].as_object().unwrap().values()
            .find(|node| node["aria"]["role"] == "ComboBox" && node["aria"]["label"] == "Timezone").unwrap();
        assert_eq!(trigger["aria"]["value"], "(UTC+12) Auckland", "End/Enter must update the actual caller before reopening: {tree}");
        assert_eq!(trigger["aria"]["expanded"], false, "Acknowledged selection must close before the AX reopen: {tree}");
    });
    click_actual_select_by_accessibility(visual, "Timezone");
    visual.update(|window, cx| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
            &window.debug_a11y_tree_json().unwrap()).unwrap();
        let selected = tree["nodes"].as_object().unwrap().values()
            .find(|node| node["aria"]["role"] == "ListBoxOption"
                && node["aria"]["label"] == "(UTC+12) Auckland"
                && node["aria"]["selected"] == true)
            .unwrap_or_else(|| panic!("Actual selected Auckland option must mount: {tree}"));
        let id = selected["accesskit_id"].as_str().unwrap().parse::<u64>().unwrap();
        let selected = window.debug_a11y_node(gpui::accesskit::NodeId(id)).unwrap().bounds().unwrap();
        let tokens = ComponentTheme::current(cx);
        let radius = tokens.shape.popup().radii(&tokens).container;
        let background = SurfaceLevel::Three.color(ThemeScheme::Light, &tokens);
        let scale = window.scale_factor();
        let popup = window.painted_quads().into_iter().find(|quad| {
            (quad.corner_radii.top_left.0 / scale - radius).abs() < 0.01
                && quad.background.as_solid() == Some(background)
        }).expect("Actual Flow Select popup surface");
        let top = popup.bounds.origin.y.0 as f64;
        let bottom = (popup.bounds.origin.y.0 + popup.bounds.size.height.0) as f64;
        assert!(selected.y0 >= top - 0.5 && selected.y1 <= bottom + 0.5,
            "AX reopen must reveal the selected row inside the painted popup, not merely register it offscreen: selected={selected:?}, popup={:?}", popup.bounds);
    });
}

#[gpui::test]
fn actual_scrollable_select_accepts_platform_mouse_move_over_a_visible_option(cx: &mut gpui::TestAppContext) {
    use gpui::{AppContext, px, size};
    cx.update(|cx| {
        theme::install(cx).unwrap();
        cx.set_reduce_motion(true);
        kinu_ui::ColorScheme::set_override(Some(kinu_ui::ColorScheme::Light), cx);
    });
    let (_, visual) = cx.add_window_view(|_, cx| ActualSelectWidthFrame {
        preview: cx.new(kinu_gallery_components::select_scrollable::SelectScrollablePreview::new).into(),
    });
    visual.simulate_resize(size(px(1000.), px(700.)));
    visual.update(|window, cx| {
        window.activate_window();
        window.simulate_a11y_activation().unwrap();
        window.draw(cx).clear(cx);
    });
    click_actual_select_by_accessibility(visual, "Timezone");
    let position = visual.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
            &window.debug_a11y_tree_json().unwrap()).unwrap();
        let row = tree["nodes"].as_object().unwrap().values()
            .find(|node| node["aria"]["role"] == "ListBoxOption"
                && node["aria"]["label"] == "(UTC-8) Pacific Time")
            .expect("Actual visible Pacific option");
        let id = row["accesskit_id"].as_str().unwrap().parse::<u64>().unwrap();
        let bounds = window.debug_a11y_node(gpui::accesskit::NodeId(id)).unwrap().bounds().unwrap();
        let scale = window.scale_factor() as f64;
        gpui::point(px(((bounds.x0 + bounds.x1) / (2. * scale)) as f32),
            px(((bounds.y0 + bounds.y1) / (2. * scale)) as f32))
    });
    visual.simulate_event(gpui::MouseMoveEvent {
        position,
        pressed_button: None,
        modifiers: gpui::Modifiers::default(),
    });
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
            &window.debug_a11y_tree_json().unwrap()).unwrap();
        assert!(tree["nodes"].as_object().unwrap().values().any(|node|
            node["aria"]["role"] == "ComboBox" && node["aria"]["label"] == "Timezone"
                && node["aria"]["expanded"] == true),
            "Platform pointer movement must preserve the open actual Select: {tree}");
    });
}
