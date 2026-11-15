use gpui::{TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::separator::{BASIC_SOURCE, basic::BasicSeparator};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

fn separator(cx: &mut VisualTestContext) -> gpui::Quad {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .find(|quad| {
                quad.bounds.size.width.0 == scale
                    && quad.bounds.size.height.0 == 20. * scale
                    && !quad.background.is_transparent()
            })
            .expect("Vertical separator")
    })
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/separator/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::separator_basic::BasicSeparator =
        kinu_button_consumer::separator_basic::BasicSeparator::new;
    let _ = kinu_button_consumer::separator_anatomy::anatomy();
    for source in [
        BASIC_SOURCE,
        include_str!("../src/previews/separator/anatomy.rs"),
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
fn vertical_separator_geometry_and_both_palettes(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicSeparator::new);
    for (scheme, lightness) in [(ColorScheme::Light, 0.87), (ColorScheme::Dark, 0.371)] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        let line = separator(cx);
        let expected: gpui::Hsla = gpui::Oklcha::new(lightness, 0., 0., 1.).into();
        assert_eq!(line.background.as_solid(), Some(expected));
        assert!(line.border_color.is_transparent());
    }
}
#[gpui::test]
fn links_have_hover_decoration_keyboard_outline_and_no_external_navigation(
    cx: &mut TestAppContext,
) {
    let (_, cx) = host(cx, BasicSeparator::new);
    let decoration: gpui::Hsla = gpui::Oklcha::new(0.87, 0., 0., 1.).into();
    let foreground: gpui::Hsla = gpui::Oklcha::new(0.145, 0., 0., 1.).into();
    cx.simulate_mouse_move(point(px(8.), px(10.)), None, gpui::Modifiers::default());
    draw(cx);
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let underline = window
            .painted_underlines()
            .into_iter()
            .find(|underline| underline.color == decoration)
            .expect("Hovered link underline");
        assert_eq!(underline.thickness.0, scale);
    });
    cx.simulate_click(point(px(8.), px(10.)), gpui::Modifiers::default());
    draw(cx);
    assert_eq!(cx.opened_url(), None);
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(cx.opened_url(), None);
    cx.simulate_mouse_move(point(px(600.), px(400.)), None, gpui::Modifiers::default());
    cx.simulate_key_press("tab");
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let outline = window
            .painted_quads()
            .into_iter()
            .find(|quad| quad.border_widths.top.0 == 2. * scale && quad.border_color == foreground)
            .expect("Keyboard outline");
        assert_eq!(outline.bounds.size.height.0, 28. * scale);
    });
}
