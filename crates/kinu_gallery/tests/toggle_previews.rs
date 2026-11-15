use gpui::{Modifiers, MouseButton, Render, TestAppContext, VisualTestContext, point, px};
use kinu_button_consumer::ui;
use kinu_gallery::previews::toggle::{BASIC_SOURCE, basic::BasicToggle};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

trait ExampleState: Render {
    fn pressed(&self) -> bool;
}
mod basic_example {
    include!("../src/previews/toggle/basic.rs");
    impl super::ExampleState for BasicToggle {
        fn pressed(&self) -> bool {
            self.pressed
        }
    }
}
fn pressed<V: ExampleState>(view: &gpui::Entity<V>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, _| view.pressed())
}
fn icon(cx: &mut VisualTestContext) -> gpui::MonochromeSprite {
    cx.update(|w, _| {
        let scale = w.scale_factor();
        w.painted_monochrome_sprites()
            .into_iter()
            .find(|sprite| {
                sprite.bounds.size.width.0 == 16. * scale
                    && sprite.bounds.size.height.0 == 16. * scale
            })
            .expect("Heart icon")
    })
}
fn center(cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    let bounds = icon(cx).bounds;
    let scale = cx.update(|w, _| w.scale_factor());
    point(
        px(bounds.center().x.0 / scale),
        px(bounds.center().y.0 / scale),
    )
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/toggle/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::toggle_basic::BasicToggle =
        kinu_button_consumer::toggle_basic::BasicToggle::new;
    let _ = kinu_button_consumer::toggle_anatomy::anatomy();
    assert!(BASIC_SOURCE.contains("impl Render for"));
    assert!(BASIC_SOURCE.contains("pub fn new() -> Self"));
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
fn icon_hover_active_and_inset_focus_outline_match_in_both_schemes(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicToggle::new);
    for (scheme, ink, hover, active) in [
        (ColorScheme::Light, 0.145, 0.97, 0.922),
        (ColorScheme::Dark, 1., 0.269, 0.371),
    ] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::default());
        draw(cx);
        let sprite = icon(cx);
        let scale = cx.update(|w, _| w.scale_factor());
        let foreground: gpui::Hsla = gpui::Oklcha::new(ink, 0., 0., 1.).into();
        assert_eq!(sprite.color, foreground);
        assert_eq!(sprite.bounds.origin.x.0, 8. * scale);
        assert_eq!(sprite.bounds.origin.y.0, 8. * scale);
        let position = center(cx);
        for (is_active, lightness) in [(false, hover), (true, active)] {
            if is_active {
                cx.simulate_mouse_down(position, MouseButton::Left, Modifiers::default());
            } else {
                cx.simulate_mouse_move(position, None, Modifiers::default());
            }
            draw(cx);
            let color: gpui::Hsla = gpui::Oklcha::new(lightness, 0., 0., 1.).into();
            cx.update(|w, _| {
                let background = w
                    .painted_quads()
                    .into_iter()
                    .find(|q| q.background.as_solid() == Some(color))
                    .expect("Interaction background");
                assert_eq!(background.bounds.size.width.0, 32. * scale);
                assert_eq!(background.bounds.size.height.0, 32. * scale);
                assert_eq!(background.bounds.center(), sprite.bounds.center());
            });
        }
        cx.simulate_mouse_up(position, MouseButton::Left, Modifiers::default());
        cx.simulate_key_press("tab");
        cx.update(|w, cx| w.focus_next(cx));
        draw(cx);
        let outline = cx.update(|w, _| {
            w.painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.border_widths.top.0 == 2. * scale
                        && quad.bounds.size.width.0 == 34. * scale
                        && quad.border_color == foreground
                })
                .expect("Keyboard outline")
        });
        assert_eq!(outline.border_widths.top.0, 2. * scale);
        assert_eq!(outline.border_color, foreground);
        assert_eq!(outline.bounds.center(), sprite.bounds.center());
        assert_eq!(outline.bounds.size.width.0, 34. * scale);
        assert_eq!(outline.bounds.size.height.0, 34. * scale);
    }
}
#[gpui::test]
fn pointer_space_enter_and_theme_changes_keep_the_owned_pressed_state(cx: &mut TestAppContext) {
    let (example, cx) = host(cx, basic_example::BasicToggle::new);
    assert!(!pressed(&example, cx));
    let outline = icon(cx).tile;
    let position = center(cx);
    cx.simulate_click(position, Modifiers::default());
    draw(cx);
    assert!(pressed(&example, cx));
    assert_ne!(
        icon(cx).tile,
        outline,
        "Pressed state uses the filled heart"
    );
    cx.simulate_key_press("space");
    draw(cx);
    assert!(!pressed(&example, cx));
    assert_eq!(icon(cx).tile, outline);
    cx.simulate_key_press("enter");
    draw(cx);
    assert!(pressed(&example, cx));
    let focus = cx.update(|w, cx| w.focused(cx));
    assert!(focus.is_some());
    for scheme in [ColorScheme::Dark, ColorScheme::Light] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        assert!(pressed(&example, cx));
        assert_eq!(cx.update(|w, cx| w.focused(cx)), focus);
        assert_ne!(icon(cx).tile, outline);
    }
}
