use gpui::{Render, SharedString, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::input::{BASIC_SOURCE, basic::BasicInput};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{border, draw, host};

trait ExampleValue: Render {
    fn value(&self) -> SharedString;
}
mod basic_example {
    include!("../src/previews/input/basic.rs");
    impl super::ExampleValue for BasicInput {
        fn value(&self) -> SharedString {
            self.value.clone()
        }
    }
}
fn value<V: ExampleValue>(entity: &gpui::Entity<V>, cx: &mut VisualTestContext) -> SharedString {
    entity.read_with(cx, |example, _| example.value())
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(BASIC_SOURCE, include_str!("../src/previews/input/basic.rs"));
    let _: fn() -> kinu_button_consumer::input_basic::BasicInput =
        kinu_button_consumer::input_basic::BasicInput::new;
    let _ = kinu_button_consumer::input_anatomy::anatomy();
    for source in [
        BASIC_SOURCE,
        include_str!("../src/previews/input/anatomy.rs"),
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
fn geometry_palettes_placeholder_and_pointer_focus_outline(cx: &mut TestAppContext) {
    let mut text_cx = view::text_context(cx);
    let (_, cx) = host(&mut text_cx, BasicInput::new);
    for (scheme, foreground_lightness, background_lightness, placeholder_lightness) in [
        (ColorScheme::Light, 0.145, 1., 0.556),
        (ColorScheme::Dark, 1., 0.145, 0.708),
    ] {
        cx.update(|window, cx| {
            window.blur(cx);
            ColorScheme::set_override(Some(scheme), cx);
        });
        draw(cx);
        let frame = border(cx, px(160.));
        let scale = cx.update(|window, _| window.scale_factor());
        assert_eq!(frame.bounds.size.height.0, 32. * scale);
        assert_eq!(frame.bounds.origin.y.0, 24. * scale);
        let foreground: gpui::Hsla = gpui::Oklcha::new(foreground_lightness, 0., 0., 1.).into();
        let background: gpui::Hsla = gpui::Oklcha::new(background_lightness, 0., 0., 1.).into();
        let placeholder: gpui::Hsla = gpui::Oklcha::new(placeholder_lightness, 0., 0., 1.).into();
        assert_eq!(frame.border_color, foreground);
        cx.update(|window, _| {
            assert!(
                window
                    .painted_quads()
                    .iter()
                    .any(|quad| quad.bounds == frame.bounds
                        && quad.background.as_solid() == Some(background))
            );
            let colors = window
                .painted_monochrome_sprites()
                .into_iter()
                .map(|sprite| sprite.color)
                .chain(
                    window
                        .painted_subpixel_sprites()
                        .into_iter()
                        .map(|sprite| sprite.color),
                );
            assert!(colors.into_iter().any(|color| color == placeholder));
        });
        let center = frame.bounds.center();
        cx.simulate_click(
            point(px(center.x.0 / scale), px(center.y.0 / scale)),
            gpui::Modifiers::default(),
        );
        draw(cx);
        cx.update(|window, _| {
            let outline = window
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.border_widths.top.0 == 2. * scale && quad.border_color == foreground
                })
                .expect("Pointer focus outline");
            assert_eq!(outline.bounds.center(), frame.bounds.center());
            assert_eq!(outline.bounds.size.width.0, 162. * scale);
            assert_eq!(outline.bounds.size.height.0, 34. * scale);
        });
    }
}
#[gpui::test]
fn label_focus_native_typing_and_theme_updates_keep_the_owned_value(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, basic_example::BasicInput::new);
    assert!(value(&entity, cx).is_empty());
    cx.simulate_click(point(px(10.), px(10.)), gpui::Modifiers::default());
    draw(cx);
    let focus = cx.update(|window, cx| window.focused(cx));
    assert!(focus.is_some(), "The Name label must focus its input");
    cx.simulate_input("Colm Tuite");
    draw(cx);
    assert_eq!(value(&entity, cx), "Colm Tuite");
    cx.simulate_key_press("home");
    cx.simulate_input("A ");
    draw(cx);
    assert_eq!(value(&entity, cx), "A Colm Tuite");
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(value(&entity, cx), "A Colm Tuite");
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(value(&entity, cx), "A Colm Tuite");
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
}
