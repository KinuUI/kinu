use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::switch::{BASIC_SOURCE, basic::BasicSwitch};
use kinu_ui::ColorScheme;
use std::time::Duration;
#[path = "support/view.rs"]
pub mod view;
use view::{border, draw, host};

trait ExampleState: Render {
    fn checked(&self) -> bool;
}
mod basic_example {
    include!("../src/previews/switch/basic.rs");
    impl super::ExampleState for BasicSwitch {
        fn checked(&self) -> bool {
            self.checked
        }
    }
    pub fn midpoint() -> f32 {
        let start = Instant::now();
        Motion {
            from: 0.,
            to: 1.,
            started: Some(start),
        }
        .value(start + DURATION / 2)
    }
}
fn checked<V: ExampleState>(view: &gpui::Entity<V>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, _| view.checked())
}
fn center(cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    let bounds = border(cx, px(36.)).bounds;
    let scale = cx.update(|w, _| w.scale_factor());
    point(
        px(bounds.center().x.0 / scale),
        px(bounds.center().y.0 / scale),
    )
}
fn settle(cx: &mut VisualTestContext) {
    cx.background_executor
        .advance_clock(Duration::from_millis(150));
    draw(cx);
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/switch/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::switch_basic::BasicSwitch =
        kinu_button_consumer::switch_basic::BasicSwitch::new;
    let _ = kinu_button_consumer::switch_anatomy::anatomy();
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
fn track_thumb_colors_and_control_only_outline_match_in_both_schemes(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicSwitch::new);
    for (scheme, edge_lightness, thumb_lightness) in [
        (ColorScheme::Light, 0.145, 1.),
        (ColorScheme::Dark, 1., 0.145),
    ] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        let track = border(cx, px(36.));
        let scale = cx.update(|w, _| w.scale_factor());
        let edge: gpui::Hsla = gpui::Oklcha::new(edge_lightness, 0., 0., 1.).into();
        let thumb_color: gpui::Hsla = gpui::Oklcha::new(thumb_lightness, 0., 0., 1.).into();
        assert_eq!(track.bounds.size.height.0, 20. * scale);
        assert_eq!(track.border_color, edge);
        cx.update(|w, _| {
            let quads = w.painted_quads();
            assert!(
                quads
                    .iter()
                    .any(|q| q.bounds == track.bounds && q.background.as_solid() == Some(edge))
            );
            let thumb = quads
                .iter()
                .find(|q| {
                    q.bounds.size.width.0 == 14. * scale
                        && q.bounds.size.height.0 == 14. * scale
                        && q.background.as_solid() == Some(thumb_color)
                })
                .expect("Checked thumb");
            assert_eq!(
                thumb.bounds.origin.x.0 - track.bounds.origin.x.0,
                19. * scale
            );
            assert_eq!(
                thumb.bounds.origin.y.0 - track.bounds.origin.y.0,
                3. * scale
            );
        });
        cx.simulate_key_press("tab");
        cx.update(|w, cx| w.focus_next(cx));
        draw(cx);
        cx.update(|w, _| {
            let outline = w
                .painted_quads()
                .into_iter()
                .find(|q| q.border_widths.top.0 == 2. * scale && q.border_color == edge)
                .expect("Keyboard outline");
            assert_eq!(outline.bounds.center(), track.bounds.center());
            assert_eq!(outline.bounds.size.width.0, 44. * scale);
            assert_eq!(outline.bounds.size.height.0, 28. * scale);
        });
    }
}
#[gpui::test]
fn label_pointer_space_enter_and_theme_keep_the_owned_state(cx: &mut TestAppContext) {
    let (example, cx) = host(cx, basic_example::BasicSwitch::new);
    assert!(checked(&example, cx));
    let position = center(cx);
    cx.simulate_click(
        point(position.x + px(32.), position.y),
        gpui::Modifiers::default(),
    );
    settle(cx);
    assert!(
        !checked(&example, cx),
        "The adjacent label activates the switch"
    );
    let focus = cx.update(|w, cx| w.focused(cx));
    assert!(focus.is_some());
    for expected in [true, false] {
        cx.simulate_key_press(if expected { "space" } else { "enter" });
        settle(cx);
        assert_eq!(checked(&example, cx), expected);
    }
    let position = center(cx);
    cx.simulate_click(position, gpui::Modifiers::default());
    settle(cx);
    assert!(checked(&example, cx));
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert!(checked(&example, cx));
    assert_eq!(cx.update(|w, cx| w.focused(cx)), focus);
}
#[gpui::test]
fn thumb_moves_sixteen_pixels_over_the_declared_ease_duration(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicSwitch::new);
    let track = border(cx, px(36.));
    let scale = cx.update(|w, _| w.scale_factor());
    let position = center(cx);
    cx.simulate_click(position, gpui::Modifiers::default());
    settle(cx);
    cx.update(|w, _| {
        let ink: gpui::Hsla = gpui::Oklcha::new(0.145, 0., 0., 1.).into();
        let white: gpui::Hsla = gpui::Oklcha::new(1., 0., 0., 1.).into();
        let quads = w.painted_quads();
        assert!(
            quads
                .iter()
                .any(|q| q.bounds == track.bounds && q.background.as_solid() == Some(white))
        );
        let thumb = quads
            .iter()
            .find(|q| {
                q.bounds.size.width.0 == 14. * scale
                    && q.bounds.size.height.0 == 14. * scale
                    && q.background.as_solid() == Some(ink)
            })
            .expect("Unchecked thumb");
        assert_eq!(
            thumb.bounds.origin.x.0 - track.bounds.origin.x.0,
            3. * scale
        );
    });
    assert!((basic_example::midpoint() - 0.8024034).abs() < 0.00001);
}
