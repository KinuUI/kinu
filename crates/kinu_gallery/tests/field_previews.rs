use gpui::{Render, SharedString, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::field::{BASIC_SOURCE, ON_BLUR_SOURCE};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

trait NameValue: Render {
    fn value(&self) -> &SharedString;
}
mod basic_example {
    include!("../src/previews/field/basic.rs");
    impl super::NameValue for BasicField {
        fn value(&self) -> &SharedString {
            &self.value
        }
    }
}
mod blur_example {
    include!("../src/previews/field/on_blur.rs");
    impl super::NameValue for BlurValidatedField {
        fn value(&self) -> &SharedString {
            &self.value
        }
    }
}
fn frame(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        draw(cx);
    }
}
fn name<V: NameValue>(entity: &gpui::Entity<V>, cx: &mut VisualTestContext) -> SharedString {
    entity.read_with(cx, |example, _| example.value().clone())
}
fn color(lightness: f64) -> gpui::Hsla {
    gpui::Oklcha::new(lightness, 0., 0., 1.).into()
}
fn has_text_color(cx: &mut VisualTestContext, color: gpui::Hsla) -> bool {
    cx.update(|window, _| {
        window
            .painted_monochrome_sprites()
            .iter()
            .any(|glyph| glyph.color == color)
            || window
                .painted_subpixel_sprites()
                .iter()
                .any(|glyph| glyph.color == color)
    })
}
fn missing_value_color() -> gpui::Hsla {
    gpui::Oklcha::new(0.505, 0.213, 27.518, 1.).into()
}
#[test]
fn displayed_sources_and_anatomy_compile_as_complete_independent_files() {
    assert_eq!(BASIC_SOURCE, include_str!("../src/previews/field/basic.rs"));
    assert_eq!(
        ON_BLUR_SOURCE,
        include_str!("../src/previews/field/on_blur.rs")
    );
    let _: fn() -> kinu_button_consumer::field_basic::BasicField =
        kinu_button_consumer::field_basic::BasicField::new;
    let _: fn() -> kinu_button_consumer::field_on_blur::BlurValidatedField =
        kinu_button_consumer::field_on_blur::BlurValidatedField::new;
    let _ = kinu_button_consumer::field_anatomy::anatomy();
    for source in [BASIC_SOURCE, ON_BLUR_SOURCE] {
        assert!(source.contains("pub fn new() -> Self"));
        assert!(source.contains("impl Render for"));
        for forbidden in [
            "crate::",
            "super::",
            "Gallery",
            "PageTheme",
            "PreviewTheme",
            "debug_selector",
            "track_focus",
            "demo_",
            "preview_",
        ] {
            assert!(
                !view::source_without_public_icon_import(source).contains(forbidden),
                "Unexpected host dependency: {forbidden}"
            );
        }
    }
}
#[gpui::test]
fn input_geometry_label_placeholder_and_description_colors_follow_the_color_scheme(
    cx: &mut TestAppContext,
) {
    let mut text_cx = view::text_context(cx);
    let cx = &mut text_cx;
    let (_, cx) = host(cx, basic_example::BasicField::new);
    frame(cx);
    for (scheme, ink, paper, placeholder, description) in [
        (ColorScheme::Light, 0.145, 1., 0.556, 0.439),
        (ColorScheme::Dark, 1., 0.145, 0.708, 0.708),
    ] {
        cx.update(|window, cx| {
            window.blur(cx);
            ColorScheme::set_override(Some(scheme), cx);
        });
        frame(cx);
        let control = view::border(cx, px(256.));
        let scale = cx.update(|window, _| window.scale_factor());
        assert_eq!(control.bounds.size.height.0, 32. * scale);
        assert_eq!(control.bounds.origin.y.0, 24. * scale);
        assert_eq!(control.border_color, color(ink));
        assert!(cx.update(|window, _| {
            window.painted_quads().iter().any(|quad| {
                quad.bounds == control.bounds && quad.background.as_solid() == Some(color(paper))
            })
        }));
        assert!(has_text_color(cx, color(ink)));
        assert!(has_text_color(cx, color(placeholder)));
        assert!(has_text_color(cx, color(description)));
        if scheme == ColorScheme::Light {
            assert!(!has_text_color(cx, missing_value_color()));
        }
    }
}
#[gpui::test]
fn label_focus_enter_validation_typing_and_theme_preserve_the_owned_value(cx: &mut TestAppContext) {
    let mut text_cx = view::text_context(cx);
    let cx = &mut text_cx;
    let (entity, cx) = host(cx, basic_example::BasicField::new);
    frame(cx);
    assert_eq!(name(&entity, cx).as_ref(), "");
    cx.simulate_click(point(px(10.), px(10.)), gpui::Modifiers::default());
    frame(cx);
    let focus = cx.update(|window, cx| window.focused(cx));
    assert!(focus.is_some());
    let control = view::border(cx, px(256.));
    let scale = cx.update(|window, _| window.scale_factor());
    cx.update(|window, _| {
        let outline = window
            .painted_quads()
            .into_iter()
            .find(|quad| quad.border_widths.top.0 == 2. * scale)
            .expect("Input focus outline");
        assert_eq!(outline.bounds.center(), control.bounds.center());
        assert_eq!(outline.bounds.size.width.0, 258. * scale);
        assert_eq!(outline.bounds.size.height.0, 34. * scale);
    });
    cx.simulate_key_press("enter");
    frame(cx);
    assert!(has_text_color(cx, missing_value_color()));
    cx.simulate_input("Ada");
    frame(cx);
    assert_eq!(name(&entity, cx).as_ref(), "Ada");
    assert!(!has_text_color(cx, missing_value_color()));
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    frame(cx);
    assert_eq!(name(&entity, cx).as_ref(), "Ada");
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
}
#[gpui::test]
fn on_blur_validates_an_edited_empty_value_and_clears_the_error_after_a_valid_blur(
    cx: &mut TestAppContext,
) {
    let mut text_cx = view::text_context(cx);
    let cx = &mut text_cx;
    let (entity, cx) = host(cx, blur_example::BlurValidatedField::new);
    frame(cx);
    cx.simulate_click(point(px(10.), px(10.)), gpui::Modifiers::default());
    frame(cx);
    cx.simulate_input("Ada");
    frame(cx);
    cx.simulate_key_press(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    cx.simulate_key_press("backspace");
    frame(cx);
    assert_eq!(name(&entity, cx).as_ref(), "");
    cx.update(|window, cx| window.blur(cx));
    frame(cx);
    assert!(has_text_color(cx, missing_value_color()));
    cx.simulate_click(point(px(10.), px(10.)), gpui::Modifiers::default());
    frame(cx);
    cx.simulate_input("Ada");
    frame(cx);
    cx.update(|window, cx| window.blur(cx));
    frame(cx);
    assert_eq!(name(&entity, cx).as_ref(), "Ada");
    assert!(!has_text_color(cx, missing_value_color()));
}
