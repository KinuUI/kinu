use gpui::{Modifiers, MouseButton, Render, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::toolbar::{BASIC_SOURCE, basic::BasicToolbar};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{border, draw, host};

trait ExampleState: Render {
    fn formats(&self) -> (bool, bool);
}
mod basic_example {
    include!("../src/previews/toolbar/basic.rs");
    impl super::ExampleState for BasicToolbar {
        fn formats(&self) -> (bool, bool) {
            (self.bold, self.italic)
        }
    }
}
fn formats<V: ExampleState>(example: &gpui::Entity<V>, cx: &mut VisualTestContext) -> (bool, bool) {
    example.read_with(cx, |example, _| example.formats())
}
fn first_control(cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    let toolbar = border(cx, px(600.)).bounds;
    let scale = cx.update(|w, _| w.scale_factor());
    point(
        px(toolbar.origin.x.0 / scale + 12.),
        px(toolbar.origin.y.0 / scale + 12.),
    )
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/toolbar/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::toolbar_basic::BasicToolbar =
        kinu_button_consumer::toolbar_basic::BasicToolbar::new;
    let _ = kinu_button_consumer::toolbar_anatomy::anatomy();
    for forbidden in [
        "crate::",
        "super::",
        "Gallery",
        "PageTheme",
        "PreviewTheme",
        "debug_selector",
        "track_focus",
    ] {
        assert!(
            !view::source_without_public_icon_import(BASIC_SOURCE).contains(forbidden),
            "Unexpected host dependency: {forbidden}"
        );
    }
}
#[gpui::test]
fn toolbar_geometry_colors_separator_and_outline_match_both_schemes(cx: &mut TestAppContext) {
    for (scheme, lightness, hover, active) in [
        (ColorScheme::Light, 0.145, 0.97, 0.922),
        (ColorScheme::Dark, 1., 0.269, 0.371),
    ] {
        let (_, cx) = host(cx, BasicToolbar::new);
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        let toolbar = border(cx, px(600.));
        let scale = cx.update(|w, _| w.scale_factor());
        let foreground: gpui::Hsla = gpui::Oklcha::new(lightness, 0., 0., 1.).into();
        let background: gpui::Hsla = gpui::Oklcha::new(
            if scheme == ColorScheme::Dark {
                0.145
            } else {
                1.
            },
            0.,
            0.,
            1.,
        )
        .into();
        assert_eq!(toolbar.border_color, foreground);
        assert_eq!(toolbar.bounds.size.height.0, 36. * scale);
        cx.update(|w, _| {
            let quads = w.painted_quads();
            assert!(quads.iter().any(|quad| quad.bounds == toolbar.bounds
                && quad.background.as_solid() == Some(background)));
            let separator = quads
                .iter()
                .find(|quad| {
                    quad.bounds.size.width.0 == scale
                        && quad.bounds.size.height.0 == 16. * scale
                        && quad.background.as_solid() == Some(foreground)
                })
                .expect("Formatting separator");
            assert_eq!(separator.bounds.center().y, toolbar.bounds.center().y);
        });
        let position = first_control(cx);
        for (pressed, lightness) in [(false, hover), (true, active)] {
            if pressed {
                cx.simulate_mouse_down(position, MouseButton::Left, Modifiers::default());
            } else {
                cx.simulate_mouse_move(position, None, Modifiers::default());
            }
            draw(cx);
            let color: gpui::Hsla = gpui::Oklcha::new(lightness, 0., 0., 1.).into();
            cx.update(|w, _| {
                let control = w
                    .painted_quads()
                    .into_iter()
                    .find(|quad| quad.background.as_solid() == Some(color))
                    .expect("Toolbar control state");
                assert_eq!(control.bounds.size.height.0, 32. * scale);
                assert!(control.bounds.size.width.0 >= 32. * scale);
            });
        }
        cx.simulate_mouse_up(position, MouseButton::Left, Modifiers::default());
        cx.simulate_key_press("right");
        draw(cx);
        cx.update(|w, _| {
            let outline = w
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.border_widths.top.0 == 2. * scale
                        && quad.bounds.size.height.0 == 38. * scale
                        && quad.border_color == foreground
                })
                .expect("Keyboard outline");
            assert!(outline.bounds.size.width.0 >= 38. * scale);
            assert_eq!(outline.bounds.center().y, toolbar.bounds.center().y);
        });
    }
}
#[gpui::test]
fn navigation_activates_real_formatting_and_clear_actions_and_preserves_state_on_theme_changes(
    cx: &mut TestAppContext,
) {
    let (example, cx) = host(cx, basic_example::BasicToolbar::new);
    assert_eq!(formats(&example, cx), (false, false));
    cx.update(|w, cx| w.focus_next(cx));
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(formats(&example, cx), (true, false));
    cx.simulate_key_press("right");
    draw(cx);
    assert_eq!(formats(&example, cx), (true, false));
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(formats(&example, cx), (true, true));
    cx.simulate_key_press("right");
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(formats(&example, cx), (false, false));
    cx.simulate_key_press("home");
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(formats(&example, cx), (true, false));
    cx.simulate_key_press("end");
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(formats(&example, cx), (false, false));
    cx.simulate_key_press("left");
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(formats(&example, cx), (false, true));
    let focus = cx.update(|w, cx| w.focused(cx));
    assert!(focus.is_some());
    for scheme in [ColorScheme::Dark, ColorScheme::Light] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        assert_eq!(formats(&example, cx), (false, true));
        assert_eq!(cx.update(|w, cx| w.focused(cx)), focus);
    }
    let position = first_control(cx);
    cx.simulate_click(position, Modifiers::default());
    draw(cx);
    assert_eq!(formats(&example, cx), (true, true));
    cx.simulate_key_press("end");
    draw(cx);
    let clear = cx.update(|w, _| {
        let scale = w.scale_factor();
        let outline = w
            .painted_quads()
            .into_iter()
            .find(|quad| {
                quad.border_widths.top.0 == 2. * scale && quad.bounds.size.height.0 == 38. * scale
            })
            .expect("Clear keyboard outline");
        point(
            px(outline.bounds.center().x.0 / scale),
            px(outline.bounds.center().y.0 / scale),
        )
    });
    cx.simulate_click(clear, Modifiers::default());
    draw(cx);
    assert_eq!(formats(&example, cx), (false, false));
}
