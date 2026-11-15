use gpui::{TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::avatar::{BASIC_SOURCE, basic::BasicAvatar};
use kinu_ui::ColorScheme;
use std::time::Duration;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

fn faces(cx: &mut VisualTestContext) -> Vec<gpui::Quad> {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let mut quads = window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                quad.bounds.size.width.0 == 32. * scale
                    && quad.bounds.size.height.0 == 32. * scale
                    && !quad.background.is_transparent()
            })
            .collect::<Vec<_>>();
        quads.sort_by(|a, b| a.bounds.origin.x.0.total_cmp(&b.bounds.origin.x.0));
        quads
    })
}
fn glyphs(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, _| {
        window.painted_monochrome_sprites().len() + window.painted_subpixel_sprites().len()
    })
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/avatar/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::avatar_basic::BasicAvatar =
        kinu_button_consumer::avatar_basic::BasicAvatar::new;
    let _ = kinu_button_consumer::avatar_anatomy::anatomy();
    for source in [
        BASIC_SOURCE,
        include_str!("../src/previews/avatar/anatomy.rs"),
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
            "include_bytes!",
        ] {
            assert!(
                !view::source_without_public_icon_import(source).contains(forbidden),
                "Unexpected host dependency: {forbidden}"
            );
        }
    }
    assert!(BASIC_SOURCE.contains(
        "https://images.unsplash.com/photo-1543610892-0b1f7e6d8ac1?w=128&h=128&dpr=2&q=80"
    ));
}
#[gpui::test]
fn avatar_geometry_palette_and_gap_match_in_both_schemes(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicAvatar::new);
    for (scheme, lightness) in [(ColorScheme::Light, 0.922), (ColorScheme::Dark, 0.269)] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        let quads = faces(cx);
        assert_eq!(quads.len(), 2);
        let color: gpui::Hsla = gpui::Oklcha::new(lightness, 0., 0., 1.).into();
        let scale = cx.update(|window, _| window.scale_factor());
        for quad in &quads {
            assert_eq!(quad.background.as_solid(), Some(color));
            assert_eq!(quad.corner_radii.top_left.0, 16. * scale);
        }
        assert_eq!(
            quads[1].bounds.origin.x.0 - quads[0].bounds.origin.x.0,
            48. * scale
        );
    }
}
#[gpui::test]
fn unavailable_network_image_observes_the_600ms_fallback_delay(cx: &mut TestAppContext) {
    let mut text_cx = view::text_context(cx);
    let (_, cx) = host(&mut text_cx, BasicAvatar::new);
    draw(cx);
    let initials_only = glyphs(cx);
    assert_eq!(
        initials_only, 2,
        "Only the directly supplied LT is visible initially"
    );
    cx.executor().advance_clock(Duration::from_millis(599));
    draw(cx);
    assert_eq!(glyphs(cx), initials_only);
    cx.executor().advance_clock(Duration::from_millis(2));
    draw(cx);
    assert_eq!(
        glyphs(cx),
        initials_only * 2,
        "The delayed LT appears after 600ms"
    );
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(glyphs(cx), initials_only * 2);
}
#[gpui::test]
fn informational_avatars_do_not_register_pointer_or_keyboard_focus(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicAvatar::new);
    cx.simulate_click(point(px(16.), px(16.)), gpui::Modifiers::default());
    for key in ["enter", "space", "tab"] {
        cx.simulate_key_press(key);
    }
    draw(cx);
    cx.update(|window, cx| {
        window.focus_next(cx);
        assert!(window.focused(cx).is_none());
    });
}
