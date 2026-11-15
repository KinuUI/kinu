use gpui::{Render, TestAppContext, VisualTestContext};
use kinu_gallery::previews::meter::{BASIC_SOURCE, basic::BasicMeter};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

trait Measurement: Render {
    fn value(&self) -> f64;
    fn set_value(&mut self, value: f64);
}
mod basic_example {
    include!("../src/previews/meter/basic.rs");
    impl super::Measurement for BasicMeter {
        fn value(&self) -> f64 {
            self.value
        }
        fn set_value(&mut self, value: f64) {
            self.value = value;
        }
    }
}
fn track(cx: &mut VisualTestContext) -> gpui::Quad {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .find(|quad| {
                quad.bounds.size.width.0 == 240. * scale
                    && quad.bounds.size.height.0 == 12. * scale
                    && !quad.background.is_transparent()
            })
            .expect("Meter track")
    })
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(BASIC_SOURCE, include_str!("../src/previews/meter/basic.rs"));
    let _: fn() -> kinu_button_consumer::meter_basic::BasicMeter =
        kinu_button_consumer::meter_basic::BasicMeter::new;
    let _ = kinu_button_consumer::meter_anatomy::anatomy();
    for source in [
        BASIC_SOURCE,
        include_str!("../src/previews/meter/anatomy.rs"),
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
fn track_geometry_initial_fraction_and_both_color_schemes(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicMeter::new);
    for (scheme, foreground_lightness, track_lightness) in [
        (ColorScheme::Light, 0.145, 0.922),
        (ColorScheme::Dark, 1., 0.269),
    ] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        let bounds = track(cx).bounds;
        let track_color: gpui::Hsla = gpui::Oklcha::new(track_lightness, 0., 0., 1.).into();
        assert_eq!(track(cx).background.as_solid(), Some(track_color));
        let foreground: gpui::Hsla = gpui::Oklcha::new(foreground_lightness, 0., 0., 1.).into();
        cx.update(|window, _| {
            let scale = window.scale_factor();
            let indicator = window
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.bounds.origin == bounds.origin
                        && quad.background.as_solid() == Some(foreground)
                })
                .expect("Meter indicator");
            assert_eq!(indicator.bounds.size.height.0, 12. * scale);
            assert_eq!(
                indicator.bounds.size.width.0,
                (240_f32 * 0.24 * scale).round()
            );
        });
    }
}
#[gpui::test]
fn value_changes_drive_indicator_and_theme_changes_retain_the_owned_measurement(
    cx: &mut TestAppContext,
) {
    let (entity, cx) = host(cx, basic_example::BasicMeter::new);
    assert_eq!(entity.read_with(cx, |example, _| example.value()), 24.);
    entity.update(cx, |example, cx| {
        example.set_value(50.);
        cx.notify();
    });
    draw(cx);
    let bounds = track(cx).bounds;
    for (scheme, foreground_lightness) in [(ColorScheme::Light, 0.145), (ColorScheme::Dark, 1.)] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        assert_eq!(entity.read_with(cx, |example, _| example.value()), 50.);
        let foreground: gpui::Hsla = gpui::Oklcha::new(foreground_lightness, 0., 0., 1.).into();
        cx.update(|window, cx| {
            let scale = window.scale_factor();
            assert!(window.painted_quads().iter().any(|quad| {
                quad.bounds.origin == bounds.origin
                    && quad.bounds.size.width.0 == 120. * scale
                    && quad.background.as_solid() == Some(foreground)
            }));
            window.focus_next(cx);
            assert!(window.focused(cx).is_none());
        });
    }
}
