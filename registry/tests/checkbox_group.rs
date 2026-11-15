use crate::ui::utils::selection::{SelectionBlocks, SelectionRow};
use gpui::{Bounds, point, px, size};
use std::time::{Duration, Instant};

fn rows(selected: &[usize]) -> Vec<SelectionRow> {
    (0..4)
        .map(|index| SelectionRow {
            bounds: Some(Bounds::new(
                point(px(0.), px(index as f32 * 36.)),
                size(px(288.), px(36.)),
            )),
            selected: selected.contains(&index),
        })
        .collect()
}

#[test]
fn merged_selection_converges_as_two_halves_then_commits_without_overlap() {
    let now = Instant::now();
    let tokens = crate::verification::tokens();
    let mut model = SelectionBlocks::new();
    let (initial, pending) = model.update(&rows(&[0, 2]), px(8.), now, &tokens);
    assert_eq!(initial.len(), 2);
    assert!(!pending);
    let upper_id = initial[0].id;
    let lower_id = initial[1].id;
    let (merging, pending) = model.update(&rows(&[0, 1, 2]), px(8.), now, &tokens);
    assert!(pending);
    assert_eq!(merging.len(), 2);
    assert_eq!(merging[0].id, upper_id);
    assert_eq!(merging[1].id, lower_id);
    assert_eq!(merging[0].bounds.bottom(), px(54.));
    assert_eq!(merging[1].bounds.top(), px(54.));
    assert_eq!(merging[0].radii.bottom_left, px(0.));
    assert_eq!(merging[1].radii.top_left, px(0.));
    assert!(merging[0].corner_delay >= Duration::from_millis(70));
    let (committed, _) = model.update(&rows(&[0, 1, 2]), px(8.), now + Duration::from_millis(310), &tokens);
    assert!(committed[0].instant);
    assert_eq!(committed[0].bounds.size.height, px(108.));
    assert_eq!(committed[1].opacity, 0.);
    assert!(committed[1].exit_instant);
    let (settled, pending) =
        model.update(&rows(&[0, 1, 2]), px(8.), now + Duration::from_millis(311), &tokens);
    assert_eq!(settled.len(), 1);
    assert!(!pending);
}

#[test]
fn split_holds_one_abutting_frame_and_rapid_reversal_drops_stale_boundaries() {
    let now = Instant::now();
    let tokens = crate::verification::tokens();
    let mut model = SelectionBlocks::new();
    let (initial, _) = model.update(&rows(&[0, 1, 2]), px(8.), now, &tokens);
    let (split, _) = model.update(&rows(&[0, 2]), px(8.), now, &tokens);
    assert_eq!(split[0].id, initial[0].id);
    assert!(split[0].instant && split[1].instant);
    assert_eq!(split[0].bounds.bottom(), split[1].bounds.top());
    assert_eq!(split[1].enter_from.as_ref().unwrap().0.top(), px(54.));
    let (diverging, _) = model.update(&rows(&[0, 2]), px(8.), now + Duration::from_millis(1), &tokens);
    assert_eq!(diverging[0].bounds.bottom(), px(36.));
    assert_eq!(diverging[1].bounds.top(), px(72.));
    let (reversed, pending) =
        model.update(&rows(&[0, 1, 2]), px(8.), now + Duration::from_millis(2), &tokens);
    assert!(pending);
    assert_eq!(reversed.len(), 2);
    let (settled, pending) = model.update(&rows(&[]), px(8.), now + Duration::from_millis(3), &tokens);
    assert!(settled.is_empty());
    assert!(!pending);
}

mod widget {
    use super::super::*;
    use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext};

    struct Example {
        selected: Vec<u8>,
        changes: usize,
        read_only: bool,
        tokens: ComponentTheme,
    }
    impl Render for Example {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let tokens = self.tokens.clone();
            div().p(px(20.)).child(
                checkbox_group_with_tokens("fruits", self.selected.clone(), tokens.clone())
                    .read_only(self.read_only)
                    .accessibility_label("Fruit")
                    .item(checkbox_item_with_tokens("apples", 0, "Apples", tokens.clone()))
                    .item(checkbox_item_with_tokens("bananas", 1, "Bananas", tokens.clone()))
                    .item(checkbox_item_with_tokens("cherries", 2, "Cherries", tokens.clone()))
                    .item(checkbox_item_with_tokens("dates", 3, "Dates", tokens))
                    .on_change(cx.listener(|this, selected: &Vec<u8>, _, cx| {
                        this.selected = selected.clone();
                        this.changes += 1;
                        cx.notify();
                    })),
            )
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }
    fn named_bounds(cx: &mut VisualTestContext, label: &str) -> Bounds<Pixels> {
        cx.update(|window, _| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let node = tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .find(|node| node["aria"]["label"] == label)
                .unwrap();
            let id = node["accesskit_id"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap();
            let bounds = window
                .debug_a11y_node(gpui::accesskit::NodeId(id))
                .unwrap()
                .bounds()
                .unwrap();
            let scale = f64::from(window.scale_factor());
            Bounds::new(
                point(
                    px((bounds.x0 / scale) as f32),
                    px((bounds.y0 / scale) as f32),
                ),
                gpui::size(
                    px((bounds.width() / scale) as f32),
                    px((bounds.height() / scale) as f32),
                ),
            )
        })
    }
    #[gpui::test]
    fn source_rows_toggle_once_retain_independent_names_and_obey_native_read_only(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = cx.add_window_view(|_, _| Example {
            selected: vec![0],
            changes: 0,
            read_only: false,
            tokens: crate::verification::tokens(),
        });
        cx.update(|window, _| {
            window.simulate_a11y_activation().unwrap();
        });
        draw(cx);
        let apples = named_bounds(cx, "Apples");
        let bananas = named_bounds(cx, "Bananas");
        assert_eq!(apples.size.width, px(288.));
        assert!(apples.size.height >= px(36.));
        assert_eq!(apples.bottom(), bananas.top());
        cx.simulate_click(bananas.center(), Modifiers::default());
        draw(cx);
        view.read_with(cx, |view, _| {
            assert_eq!(view.selected, vec![0, 1]);
            assert_eq!(view.changes, 1);
        });
        view.update(cx, |view, cx| {
            view.read_only = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_click(bananas.center(), Modifiers::default());
        draw(cx);
        view.read_with(cx, |view, _| {
            assert_eq!(view.selected, vec![0, 1]);
            assert_eq!(view.changes, 1);
        });
    }

    #[gpui::test]
    fn both_sizes_and_all_shapes_paint_reference_squares_in_both_schemes(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        use crate::ui::utils::presentation::{Shape, ControlSize};

        cx.update(|cx| cx.set_reduce_motion(true));
        let (view, cx) = cx.add_window_view(|_, _| Example {
            selected: vec![0],
            changes: 0,
            read_only: false,
            tokens: crate::verification::tokens(),
        });
        cx.update(|window, _| {
            window.simulate_a11y_activation().unwrap();
        });
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
            for size in [ControlSize::Default, ControlSize::Compact] {
                for shape in [Shape::Rounded, Shape::Pill, Shape::Sharp] {
                    view.update(cx, |view, cx| {
                        view.tokens.size = size;
                        view.tokens.shape = shape;
                        cx.notify();
                    });
                    draw(cx);
                    let apples = named_bounds(cx, "Apples");
                    let bananas = named_bounds(cx, "Bananas");
                    let cherries = named_bounds(cx, "Cherries");
                    let dates = named_bounds(cx, "Dates");
                    assert_eq!(apples.size.width, px(288.));
                    assert_eq!(apples.bottom(), bananas.top());
                    let (square, radius, floor, padding) = match size {
                        ControlSize::Default => (16., 5., 36., 12.),
                        ControlSize::Compact => (14., 4., 28., 10.),
                    };
                    assert!(apples.size.height >= px(floor));
                    cx.update(|window, _| {
                        let scale = window.scale_factor();
                        let radius = if shape == Shape::Sharp { 0. } else { radius };
                        let mut borders = Vec::new();
                        let tokens = crate::verification::tokens();
                        let colors = tokens.extras(match scheme {
                            ColorScheme::Light => crate::ui::utils::presentation::ThemeScheme::Light,
                            ColorScheme::Dark => crate::ui::utils::presentation::ThemeScheme::Dark,
                        });
                        for quad in window.painted_quads().into_iter().filter(|quad| {
                            quad.bounds.size.width.0 == square * scale
                                && quad.bounds.size.height.0 == square * scale
                                && quad.border_widths.top.0 == 1.5 * scale
                                && quad.corner_radii.top_left.0 == radius * scale
                                && quad.border_color == gpui::Hsla::from(colors.border)
                        }) {
                            if !borders.contains(&quad.bounds) {
                                borders.push(quad.bounds);
                            }
                        }
                        assert_eq!(borders.len(), 3, "only unchecked rows paint a visible square border: {scheme:?}, square={square}, shape={shape:?}");
                        for row in [&bananas, &cherries, &dates] {
                            assert!(borders.iter().any(|border| {
                                border.center().y == row.center().y.scale(scale)
                                    && border.left() == (row.left() + px(padding)).scale(scale)
                            }), "each unchecked row owns exactly one square border");
                        }
                        assert!(!borders.iter().any(|border| {
                            border.center().y == apples.center().y.scale(scale)
                        }), "selected Apples hides its square border");
                        let tree: gpui::private::serde_json::Value =
                            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
                        for (label, expected) in [("Apples", "True"), ("Bananas", "False"), ("Cherries", "False"), ("Dates", "False")] {
                            let node = tree["nodes"].as_object().unwrap().values()
                                .find(|node| node["aria"]["label"] == label).unwrap();
                            assert_eq!(node["aria"]["toggled"], expected);
                        }
                    });
                }
            }
        }
    }

    #[gpui::test]
    fn keyboard_focus_ring_extends_outside_group_without_clipping_and_settles_idle(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        cx.update(|cx| cx.set_reduce_motion(true));
        let (_, cx) = cx.add_window_view(|_, _| Example {
            selected: vec![0],
            changes: 0,
            read_only: false,
            tokens: crate::verification::tokens(),
        });
        cx.update(|window, _| {
            window.simulate_a11y_activation().unwrap();
        });
        draw(cx);
        cx.simulate_key_press("tab");
        cx.update(|window, cx| {
            window.blur(cx);
            window.focus_next(cx);
        });
        draw(cx);
        let apples = named_bounds(cx, "Apples");
        cx.update(|window, _| {
            let scale = window.scale_factor();
            let expected = apples.dilate(px(2.)).scale(scale);
            let accent = gpui::Hsla::from(crate::verification::tokens().light_theme.brand);
            let strips = window
                .painted_quads()
                .into_iter()
                .filter(|quad| {
                    quad.border_color == accent
                        && quad.bounds == expected
                        && quad.border_widths.top.0 == scale
                })
                .collect::<Vec<_>>();
            assert!(
                !strips.is_empty(),
                "keyboard ring must begin two pixels outside the first native row"
            );
            for sample in [
                point(apples.center().x, apples.top() - px(1.5)),
                point(apples.center().x, apples.bottom() + px(1.5)),
                point(apples.left() - px(1.5), apples.center().y),
                point(apples.right() + px(1.5), apples.center().y),
            ] {
                assert!(
                    strips
                        .iter()
                        .any(|strip| strip.content_mask.bounds.contains(&sample.scale(scale))),
                    "ring edge outside the native row must survive ancestor clipping: {sample:?}"
                );
            }
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        draw(cx);
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        draw(cx);
        assert_eq!(
            cx.update(|window, cx| window.simulate_next_frame(cx)),
            0,
            "settled backgrounds and focus must not keep requesting frames"
        );
    }
}
