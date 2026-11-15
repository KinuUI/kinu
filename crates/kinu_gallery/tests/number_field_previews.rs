use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_button_consumer::ui;
use kinu_gallery::previews::number_field::{BASIC_SOURCE, basic::BasicNumberField};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

trait ExampleValue: Render {
    fn value(&self) -> Option<f64>;
}
mod basic_example {
    include!("../src/previews/number_field/basic.rs");
    impl super::ExampleValue for BasicNumberField {
        fn value(&self) -> Option<f64> {
            self.value
        }
    }
}
fn value<V: ExampleValue>(entity: &gpui::Entity<V>, cx: &mut VisualTestContext) -> Option<f64> {
    entity.read_with(cx, |example, _| example.value())
}
fn input(cx: &mut VisualTestContext) -> gpui::Quad {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .find(|quad| {
                quad.border_widths.top.0 == scale
                    && !quad.border_color.is_transparent()
                    && quad.bounds.size.height.0 == 32. * scale
                    && quad.border_widths.left.0 == scale
                    && quad.border_widths.right.0 == scale
            })
            .expect("Numeric input border")
    })
}
fn center(cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    let bounds = input(cx).bounds;
    let scale = cx.update(|window, _| window.scale_factor());
    point(
        px(bounds.center().x.0 / scale),
        px(bounds.center().y.0 / scale),
    )
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/number_field/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::number_field_basic::BasicNumberField =
        kinu_button_consumer::number_field_basic::BasicNumberField::new;
    let _ = kinu_button_consumer::number_field_anatomy::anatomy();
    for source in [
        BASIC_SOURCE,
        include_str!("../src/previews/number_field/anatomy.rs"),
    ] {
        for forbidden in [
            "crate::",
            "super::",
            "Gallery",
            "PageTheme",
            "PreviewTheme",
            "demo_",
            "preview_",
            "debug_selector",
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
fn input_uses_seven_character_widths_and_documented_group_geometry_in_both_schemes(
    cx: &mut TestAppContext,
) {
    let (_, cx) = host(cx, BasicNumberField::new);
    for (scheme, foreground_lightness, background_lightness) in [
        (ColorScheme::Light, 0.145, 1.),
        (ColorScheme::Dark, 1., 0.145),
    ] {
        cx.update(|window, cx| {
            window.blur(cx);
            ColorScheme::set_override(Some(scheme), cx);
        });
        draw(cx);
        let frame = input(cx);
        let scale = cx.update(|window, _| window.scale_factor());
        assert_eq!(frame.bounds.origin.x.0, 32. * scale);
        assert_eq!(frame.bounds.origin.y.0, 24. * scale);
        cx.update(|window, _| {
            let mut font = window.text_style().font();
            font.weight = gpui::FontWeight::NORMAL;
            font.features = gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
            let font_id = window.text_system().resolve_font(&font);
            let ch = window
                .text_system()
                .ch_advance(font_id, px(14.))
                .expect("Zero glyph advance")
                .as_f32();
            assert_eq!(frame.bounds.size.width.0, (7. * ch * scale).round());
        });
        let foreground: gpui::Hsla = gpui::Oklcha::new(foreground_lightness, 0., 0., 1.).into();
        let background: gpui::Hsla = gpui::Oklcha::new(background_lightness, 0., 0., 1.).into();
        assert_eq!(frame.border_color, foreground);
        cx.update(|window, _| {
            assert!(
                window
                    .painted_quads()
                    .iter()
                    .any(|quad| quad.bounds == frame.bounds
                        && quad.background.as_solid() == Some(background))
            );
            let controls = window
                .painted_quads()
                .into_iter()
                .filter(|quad| {
                    quad.bounds.size.width.0 == 32. * scale
                        && quad.bounds.size.height.0 == 32. * scale
                        && quad.border_color == foreground
                })
                .collect::<Vec<_>>();
            assert!(controls.iter().any(|quad| quad.border_widths.right.0 == 0.));
            assert!(controls.iter().any(|quad| quad.border_widths.left.0 == 0.));
        });
        let position = center(cx);
        cx.simulate_click(position, gpui::Modifiers::default());
        draw(cx);
        cx.update(|window, _| {
            let outline = window
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.border_widths.top.0 == 2. * scale && quad.border_color == foreground
                })
                .expect("Focused numeric input outline");
            assert_eq!(outline.bounds.center(), frame.bounds.center());
            assert_eq!(outline.bounds.size.height.0, 34. * scale);
            assert_eq!(
                outline.bounds.size.width.0,
                frame.bounds.size.width.0 + 2. * scale
            );
        });
    }
}
#[gpui::test]
fn increment_decrement_and_keyboard_modifiers_update_the_owned_value(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, basic_example::BasicNumberField::new);
    assert_eq!(value(&entity, cx), Some(100.));
    let bounds = input(cx).bounds;
    let scale = cx.update(|window, _| window.scale_factor());
    let y = px(bounds.center().y.0 / scale);
    cx.simulate_click(
        point(px(bounds.right().0 / scale + 16.), y),
        gpui::Modifiers::default(),
    );
    draw(cx);
    assert_eq!(value(&entity, cx), Some(101.));
    cx.simulate_click(point(px(16.), y), gpui::Modifiers::default());
    draw(cx);
    assert_eq!(value(&entity, cx), Some(100.));
    for (stroke, expected) in [("up", 101.), ("alt-up", 101.1), ("shift-down", 91.1)] {
        cx.simulate_key_press(stroke);
        draw(cx);
        assert_eq!(value(&entity, cx), Some(expected));
    }
}
#[gpui::test]
fn scrub_drag_and_native_text_input_preserve_the_value_across_theme_changes(
    cx: &mut TestAppContext,
) {
    let (entity, cx) = host(cx, basic_example::BasicNumberField::new);
    let start = point(px(10.), px(10.));
    let end = point(px(30.), px(10.));
    cx.simulate_mouse_move(start, None, gpui::Modifiers::default());
    cx.simulate_mouse_down(start, gpui::MouseButton::Left, gpui::Modifiers::default());
    draw(cx);
    assert!(cx.update(|window, _| window.captured_hitbox().is_some()));
    cx.simulate_mouse_move(
        end,
        Some(gpui::MouseButton::Left),
        gpui::Modifiers::default(),
    );
    draw(cx);
    cx.simulate_mouse_up(end, gpui::MouseButton::Left, gpui::Modifiers::default());
    draw(cx);
    assert_eq!(value(&entity, cx), Some(110.));
    assert!(cx.update(|window, _| window.captured_hitbox().is_none()));
    let focus = cx.update(|window, cx| window.focused(cx));
    assert!(focus.is_some());
    cx.simulate_key_press(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    cx.simulate_input("42");
    draw(cx);
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(value(&entity, cx), Some(42.));
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(value(&entity, cx), Some(42.));
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
}
