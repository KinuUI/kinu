use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_button_consumer::ui;
use kinu_gallery::previews::select::{
    BASIC_SOURCE, GROUPED_SOURCE, MULTIPLE_SOURCE, OBJECT_VALUES_SOURCE,
};
use kinu_ui::{ColorScheme, Selection};
#[path = "support/view.rs"]
pub mod view;
use view::host_with_width;

trait ExampleState: Render {
    fn value(&self) -> Selection<&'static str>;
    fn open(&self) -> bool;
}
mod basic_example {
    include!("../src/previews/select/basic.rs");
    impl super::ExampleState for BasicSelect {
        fn value(&self) -> Selection<&'static str> {
            self.value.clone()
        }
        fn open(&self) -> bool {
            self.open
        }
    }
}
mod multiple_example {
    include!("../src/previews/select/multiple.rs");
    impl super::ExampleState for MultipleSelect {
        fn value(&self) -> kinu_ui::Selection<&'static str> {
            self.value.clone()
        }
        fn open(&self) -> bool {
            self.open
        }
    }
    #[test]
    fn popup_ease_out_ends_at_one_hundred_ms_and_can_reverse_without_a_jump() {
        let start = std::time::Instant::now();
        let mut example = MultipleSelect::new();
        example.opacity_from = 0.;
        example.opacity_to = 1.;
        example.animation_start = Some(start);
        let middle = example.opacity(start + std::time::Duration::from_millis(50));
        assert!(middle > 0. && middle < 1.);
        assert_eq!(
            example.opacity(start + std::time::Duration::from_millis(100)),
            1.
        );
        example.opacity_from = middle;
        example.opacity_to = 0.;
        example.animation_start = Some(start + std::time::Duration::from_millis(50));
        assert!(
            (example.opacity(start + std::time::Duration::from_millis(50)) - middle).abs()
                < 0.000001
        );
        assert_eq!(
            example.opacity(start + std::time::Duration::from_millis(150)),
            0.
        );
    }
}
mod grouped_example {
    include!("../src/previews/select/grouped.rs");
    impl super::ExampleState for GroupedSelect {
        fn value(&self) -> kinu_ui::Selection<&'static str> {
            self.value.clone()
        }
        fn open(&self) -> bool {
            self.open
        }
    }
}
mod object_example {
    include!("../src/previews/select/object_values.rs");

    impl ObjectValueSelect {
        pub(super) fn snapshot(&self) -> (Option<[&'static str; 4]>, bool) {
            let Selection::Single(method) = &self.value else {
                panic!("The shipping method example uses single selection");
            };
            (
                method
                    .as_ref()
                    .map(|method| [method.id, method.name, method.duration, method.price]),
                self.open,
            )
        }
    }
}
fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.simulate_next_frame(cx);
        });
        cx.run_until_parked();
    }
}
fn visible_control_border(
    cx: &mut VisualTestContext,
    matches: impl Fn(&gpui::Quad, f32) -> bool,
) -> gpui::Quad {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .find(|quad| {
                quad.border_widths.top.0 == scale
                    && !quad.border_color.is_transparent()
                    && matches(quad, scale)
            })
            .expect("Visible control border")
    })
}
fn visible_border(cx: &mut VisualTestContext, width: gpui::Pixels) -> gpui::Quad {
    visible_control_border(cx, |quad, scale| {
        quad.bounds.size.width.0 == width.as_f32() * scale
    })
}
fn object_trigger(cx: &mut VisualTestContext) -> gpui::Quad {
    visible_control_border(cx, |quad, scale| quad.bounds.size.height.0 == 52. * scale)
}
fn glyph_colors_in(
    cx: &mut VisualTestContext,
    bounds: gpui::Bounds<gpui::ScaledPixels>,
) -> Vec<gpui::Hsla> {
    cx.update(|window, _| {
        window
            .painted_monochrome_sprites()
            .into_iter()
            .filter(|sprite| bounds.contains(&sprite.bounds.center()))
            .map(|sprite| sprite.color)
            .chain(
                window
                    .painted_subpixel_sprites()
                    .into_iter()
                    .filter(|sprite| bounds.contains(&sprite.bounds.center()))
                    .map(|sprite| sprite.color),
            )
            .collect()
    })
}

fn state<V: ExampleState>(
    view: &gpui::Entity<V>,
    cx: &VisualTestContext,
) -> (Selection<&'static str>, bool) {
    view.read_with(cx, |view, _| (view.value(), view.open()))
}
fn click_trigger(cx: &mut VisualTestContext, width: gpui::Pixels) {
    let border = visible_border(cx, width);
    click_border(cx, border);
}
fn click_border(cx: &mut VisualTestContext, border: gpui::Quad) {
    let bounds = border.bounds;
    let scale = cx.update(|window, _| window.scale_factor());
    cx.simulate_click(
        point(
            px(bounds.center().x.0 / scale),
            px(bounds.center().y.0 / scale),
        ),
        gpui::Modifiers::default(),
    );
    frames(cx);
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/select/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::select_basic::BasicSelect =
        kinu_button_consumer::select_basic::BasicSelect::new;
    let _ = kinu_button_consumer::select_anatomy::anatomy();
    let _: fn() -> kinu_button_consumer::select_multiple::MultipleSelect =
        kinu_button_consumer::select_multiple::MultipleSelect::new;
    let _: fn() -> kinu_button_consumer::select_grouped::GroupedSelect =
        kinu_button_consumer::select_grouped::GroupedSelect::new;
    assert_eq!(
        MULTIPLE_SOURCE,
        include_str!("../src/previews/select/multiple.rs")
    );
    assert_eq!(
        GROUPED_SOURCE,
        include_str!("../src/previews/select/grouped.rs")
    );
    let _: fn() -> kinu_button_consumer::select_object_values::ObjectValueSelect =
        kinu_button_consumer::select_object_values::ObjectValueSelect::new;
    assert_eq!(
        OBJECT_VALUES_SOURCE,
        include_str!("../src/previews/select/object_values.rs")
    );
    assert!(OBJECT_VALUES_SOURCE.contains(".render_value::<ShippingMethod, _>"));
    assert!(!OBJECT_VALUES_SOURCE.contains("if let Selection::Single(Some(method)) = &self.value"));
    for source in [
        BASIC_SOURCE,
        MULTIPLE_SOURCE,
        GROUPED_SOURCE,
        OBJECT_VALUES_SOURCE,
        include_str!("../src/previews/select/anatomy.rs"),
    ] {
        for forbidden in [
            "crate::",
            "super::",
            "Gallery",
            "PreviewTheme",
            "PageTheme",
            "debug_selector",
            "demo_",
            "preview_",
            "track_focus",
        ] {
            assert!(
                !view::source_without_public_icon_import(source).contains(forbidden),
                "Unexpected host dependency: {forbidden}"
            );
        }
    }
}
#[gpui::test]
fn trigger_popup_geometry_both_palettes_and_keyboard_outline(cx: &mut TestAppContext) {
    let (_, cx) = host_with_width(cx, basic_example::BasicSelect::new, px(160.));
    frames(cx);
    for (scheme, lightness, paper) in [
        (ColorScheme::Light, 0.145, 1.),
        (ColorScheme::Dark, 1., 0.145),
    ] {
        cx.simulate_mouse_move(point(px(400.), px(400.)), None, gpui::Modifiers::default());
        cx.update(|window, cx| {
            window.blur(cx);
            ColorScheme::set_override(Some(scheme), cx);
        });
        frames(cx);
        let border = visible_border(cx, px(160.));
        let scale = cx.update(|window, _| window.scale_factor());
        let foreground: gpui::Hsla = gpui::Oklcha::new(lightness, 0., 0., 1.).into();
        let background: gpui::Hsla = gpui::Oklcha::new(paper, 0., 0., 1.).into();
        assert_eq!(border.bounds.size.height.0, 32. * scale);
        assert_eq!(border.bounds.origin.y.0, 24. * scale);
        assert_eq!(border.border_color, foreground);
        assert!(cx.update(|window, _| {
            window.painted_quads().iter().any(|quad| {
                quad.bounds == border.bounds && quad.background.as_solid() == Some(background)
            })
        }));
        click_trigger(cx, px(160.));
        let popup = visible_border(cx, px(188.));
        assert_eq!(popup.bounds.size.height.0, 170. * scale);
        assert_eq!(popup.border_color, foreground);
        assert!(popup.bounds.bottom() > border.bounds.bottom());
        cx.simulate_key_press("escape");
        frames(cx);
        cx.update(|window, _| {
            let outline = window
                .painted_quads()
                .into_iter()
                .find(|quad| quad.border_widths.top.0 == 2. * scale)
                .expect("Trigger keyboard outline");
            assert_eq!(outline.bounds.size.width.0, 162. * scale);
            assert_eq!(outline.bounds.size.height.0, 34. * scale);
            assert_eq!(outline.border_color, foreground);
        });
    }
}
#[gpui::test]
fn keyboard_selection_escape_reopen_and_theme_preserve_owned_value(cx: &mut TestAppContext) {
    let (example, cx) = host_with_width(cx, basic_example::BasicSelect::new, px(160.));
    frames(cx);
    assert_eq!(state(&example, cx), (Selection::Single(None), false));
    click_trigger(cx, px(160.));
    assert_eq!(state(&example, cx), (Selection::Single(None), true));
    cx.simulate_key_press("down");
    frames(cx);
    assert_eq!(
        state(&example, cx).0,
        Selection::Single(None),
        "Highlighting does not commit a value"
    );
    cx.simulate_key_press("enter");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Single(Some("fuji")), false)
    );
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    frames(cx);
    click_trigger(cx, px(160.));
    assert_eq!(state(&example, cx), (Selection::Single(Some("fuji")), true));
    cx.simulate_key_press("end");
    frames(cx);
    cx.simulate_key_press("escape");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Single(Some("fuji")), false)
    );
    click_trigger(cx, px(160.));
    cx.simulate_key_press("enter");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Single(Some("fuji")), false),
        "Reopening highlights the accepted value"
    );
}
#[gpui::test]
fn visible_label_focuses_without_opening_and_pointer_commits_an_option(cx: &mut TestAppContext) {
    let (example, cx) = host_with_width(cx, basic_example::BasicSelect::new, px(160.));
    frames(cx);
    cx.simulate_click(point(px(12.), px(10.)), gpui::Modifiers::default());
    frames(cx);
    assert_eq!(state(&example, cx), (Selection::Single(None), false));
    cx.simulate_key_press("enter");
    frames(cx);
    assert_eq!(state(&example, cx), (Selection::Single(None), true));
    let bounds = visible_border(cx, px(188.)).bounds;
    let scale = cx.update(|window, _| window.scale_factor());
    cx.simulate_click(
        point(
            px(bounds.left().0 / scale + 50.),
            px(bounds.top().0 / scale + 5. + 32. * 2. + 16.),
        ),
        gpui::Modifiers::default(),
    );
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Single(Some("honeycrisp")), false)
    );
}

#[gpui::test]
fn multiple_toggles_without_closing_and_keeps_accepted_order_across_theme_changes(
    cx: &mut TestAppContext,
) {
    let (example, cx) = host_with_width(cx, multiple_example::MultipleSelect::new, px(224.));
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Multiple(vec!["javascript", "typescript"]), false)
    );
    click_trigger(cx, px(224.));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(100));
    frames(cx);
    cx.simulate_key_press("space");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Multiple(vec!["typescript"]), true)
    );
    cx.simulate_key_press("end");
    frames(cx);
    cx.simulate_key_press("enter");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Multiple(vec!["typescript", "swift"]), true)
    );
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Multiple(vec!["typescript", "swift"]), true)
    );
    cx.simulate_key_press("escape");
    frames(cx);
    assert_eq!(state(&example, cx).1, false);
    click_trigger(cx, px(224.));
    cx.simulate_key_press("space");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Multiple(vec!["swift"]), true)
    );
}
#[gpui::test]
fn grouped_options_cross_sections_and_group_labels_never_become_typeahead_targets(
    cx: &mut TestAppContext,
) {
    let (example, cx) = host_with_width(cx, grouped_example::GroupedSelect::new, px(176.));
    frames(cx);
    click_trigger(cx, px(176.));
    cx.simulate_key_press("end");
    frames(cx);
    cx.simulate_key_press("enter");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Single(Some("zucchini")), false)
    );
    click_trigger(cx, px(176.));
    cx.simulate_key_press("home");
    frames(cx);
    cx.simulate_key_press("v");
    frames(cx);
    cx.simulate_key_press("enter");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Single(Some("apple")), false)
    );
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    frames(cx);
    click_trigger(cx, px(176.));
    for _ in 0..8 {
        cx.simulate_key_press("down");
        frames(cx);
    }
    cx.simulate_key_press("enter");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Single(Some("broccoli")), false)
    );
}

#[gpui::test]
fn grouped_sixteen_option_list_is_bounded_by_the_window_and_reveals_keyboard_targets(
    cx: &mut TestAppContext,
) {
    let (example, cx) = host_with_width(cx, grouped_example::GroupedSelect::new, px(176.));
    cx.simulate_resize(gpui::size(px(320.), px(240.)));
    frames(cx);
    click_trigger(cx, px(176.));
    let popup = visible_border(cx, px(204.));
    let scale = cx.update(|window, _| window.scale_factor());
    assert!(popup.bounds.top().0 >= 5. * scale);
    assert!(popup.bounds.bottom().0 <= 235. * scale);
    assert!(
        popup.bounds.size.height.0 < 597. * scale,
        "The sixteen option list must scroll instead of escaping the viewport"
    );
    cx.simulate_key_press("end");
    frames(cx);
    cx.simulate_key_press("enter");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Single(Some("zucchini")), false)
    );
    click_trigger(cx, px(176.));
    cx.simulate_key_press("home");
    frames(cx);
    cx.simulate_key_press("enter");
    frames(cx);
    assert_eq!(
        state(&example, cx),
        (Selection::Single(Some("apple")), false)
    );
}

#[gpui::test]
fn object_values_two_line_geometry_and_highlighted_secondary_colors_match_both_schemes(
    cx: &mut TestAppContext,
) {
    let mut text_cx = view::text_context(cx);
    let (example, cx) = host_with_width(
        &mut text_cx,
        object_example::ObjectValueSelect::new,
        px(256.),
    );
    let standard = Some([
        "standard",
        "Standard",
        "Delivers in 4-6 business days",
        "$4.99",
    ]);
    frames(cx);
    assert_eq!(
        example.read_with(cx, |example, _| example.snapshot()),
        (standard, false)
    );
    for (scheme, ink, paper, secondary, highlighted_secondary) in [
        (ColorScheme::Light, 0.145, 1., 0.439, 0.708),
        (ColorScheme::Dark, 1., 0.145, 0.708, 0.439),
    ] {
        cx.simulate_mouse_move(point(px(800.), px(600.)), None, gpui::Modifiers::default());
        cx.update(|window, cx| {
            window.blur(cx);
            ColorScheme::set_override(Some(scheme), cx);
        });
        frames(cx);
        let scale = cx.update(|window, _| window.scale_factor());
        let color = |lightness| gpui::Hsla::from(gpui::Oklcha::new(lightness, 0., 0., 1.));
        let trigger = object_trigger(cx);
        assert!(trigger.bounds.size.width.0 >= 256. * scale);
        assert_eq!(trigger.bounds.origin.y.0, 24. * scale);
        assert_eq!(trigger.border_color, color(ink));
        assert!(glyph_colors_in(cx, trigger.bounds).contains(&color(secondary)));
        click_border(cx, trigger);
        let popup =
            visible_control_border(cx, |quad, scale| quad.bounds.size.height.0 == 160. * scale);
        assert!(
            popup.bounds.size.width.0 >= trigger.bounds.size.width.0 + 28. * scale,
            "Aligned popup minimum width follows the measured trigger, not its declared minimum"
        );
        assert_eq!(popup.border_color, color(ink));
        assert!(
            cx.update(|window, _| {
                !window.painted_quads().iter().any(|quad| {
                    quad.bounds.size.height.0 == 16. * scale
                        && quad.bounds.size.width.0 >= popup.bounds.size.width.0 - 2. * scale
                        && quad.background.as_solid() == Some(color(paper))
                        && popup.bounds.contains(&quad.bounds.center())
                })
            }),
            "A naturally fitting first-open list must not paint either scroll arrow"
        );
        for key in ["home", "down"] {
            cx.simulate_key_press(key);
            frames(cx);
            let highlighted = cx.update(|window, _| {
                window
                    .painted_quads()
                    .into_iter()
                    .find(|quad| {
                        quad.bounds.size.height.0 == 50. * scale
                            && quad.background.as_solid() == Some(color(ink))
                    })
                    .expect("Highlighted shipping row")
            });
            let colors = glyph_colors_in(cx, highlighted.bounds);
            assert!(colors.contains(&color(highlighted_secondary)));
            assert!(colors.contains(&color(paper)));
            assert_eq!(
                example.read_with(cx, |example, _| example.snapshot()),
                (standard, true)
            );
        }
        cx.simulate_key_press("escape");
        frames(cx);
    }
}

#[gpui::test]
fn object_values_pointer_keyboard_and_theme_keep_the_complete_typed_method(
    cx: &mut TestAppContext,
) {
    let (example, cx) = host_with_width(cx, object_example::ObjectValueSelect::new, px(256.));
    frames(cx);
    let trigger = object_trigger(cx);
    click_border(cx, trigger);
    let popup = visible_control_border(cx, |quad, scale| quad.bounds.size.height.0 == 160. * scale);
    let scale = cx.update(|window, _| window.scale_factor());
    cx.simulate_click(
        point(
            px(popup.bounds.left().0 / scale + 60.),
            px(popup.bounds.top().0 / scale + 5. + 50. + 25.),
        ),
        gpui::Modifiers::default(),
    );
    frames(cx);
    let express = Some([
        "express",
        "Express",
        "Delivers in 2-3 business days",
        "$9.99",
    ]);
    assert_eq!(
        example.read_with(cx, |example, _| example.snapshot()),
        (express, false)
    );
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    frames(cx);
    assert_eq!(
        example.read_with(cx, |example, _| example.snapshot()),
        (express, false)
    );
    let trigger = object_trigger(cx);
    click_border(cx, trigger);
    cx.simulate_key_press("end");
    frames(cx);
    assert_eq!(
        example.read_with(cx, |example, _| example.snapshot()),
        (express, true)
    );
    cx.simulate_key_press("enter");
    frames(cx);
    assert_eq!(
        example.read_with(cx, |example, _| example.snapshot()),
        (
            Some([
                "overnight",
                "Overnight",
                "Delivers next business day",
                "$19.99"
            ]),
            false
        )
    );
}
