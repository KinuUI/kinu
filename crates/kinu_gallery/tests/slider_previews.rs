use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::slider::{BASIC_SOURCE, RANGE_SOURCE, STEPS_SOURCE, VERTICAL_SOURCE};
use kinu_ui::{ColorScheme, SliderValue};
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

trait ExampleValue: Render {
    fn value(&self) -> SliderValue;
}
macro_rules! example {
    ($name:ident, $source:literal, $view:ident) => {
        mod $name {
            include!($source);
            impl super::ExampleValue for $view {
                fn value(&self) -> SliderValue {
                    self.value.clone()
                }
            }
        }
    };
}
example!(
    basic_example,
    "../src/previews/slider/basic.rs",
    BasicSlider
);
example!(
    range_example,
    "../src/previews/slider/range.rs",
    RangeSlider
);
example!(
    steps_example,
    "../src/previews/slider/steps.rs",
    StepsSlider
);
example!(
    vertical_example,
    "../src/previews/slider/vertical.rs",
    VerticalSlider
);

fn value<V: ExampleValue>(entity: &gpui::Entity<V>, cx: &mut VisualTestContext) -> SliderValue {
    entity.read_with(cx, |example, _| example.value())
}
fn thumbs(cx: &mut VisualTestContext) -> Vec<gpui::Quad> {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let mut quads = window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                quad.border_widths.top.0 == scale
                    && quad.bounds.size.width.0 == 16. * scale
                    && quad.bounds.size.height.0 == 16. * scale
            })
            .collect::<Vec<_>>();
        quads.sort_by(|a, b| a.bounds.origin.x.0.total_cmp(&b.bounds.origin.x.0));
        quads.dedup_by(|a, b| a.bounds == b.bounds);
        quads
    })
}
fn keyboard_focus(cx: &mut VisualTestContext) {
    cx.simulate_key_press("tab");
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
}
fn key(cx: &mut VisualTestContext, key: &str) {
    cx.simulate_key_press(key);
    draw(cx);
}
#[test]
fn displayed_sources_and_anatomy_compile_independently() {
    for (shown, source) in [
        (
            BASIC_SOURCE,
            include_str!("../src/previews/slider/basic.rs"),
        ),
        (
            RANGE_SOURCE,
            include_str!("../src/previews/slider/range.rs"),
        ),
        (
            STEPS_SOURCE,
            include_str!("../src/previews/slider/steps.rs"),
        ),
        (
            VERTICAL_SOURCE,
            include_str!("../src/previews/slider/vertical.rs"),
        ),
    ] {
        assert_eq!(shown, source);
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
    let _: fn() -> kinu_button_consumer::slider_basic::BasicSlider =
        kinu_button_consumer::slider_basic::BasicSlider::new;
    let _: fn() -> kinu_button_consumer::slider_range::RangeSlider =
        kinu_button_consumer::slider_range::RangeSlider::new;
    let _: fn() -> kinu_button_consumer::slider_steps::StepsSlider =
        kinu_button_consumer::slider_steps::StepsSlider::new;
    let _: fn() -> kinu_button_consumer::slider_vertical::VerticalSlider =
        kinu_button_consumer::slider_vertical::VerticalSlider::new;
    let _ = kinu_button_consumer::slider_anatomy::anatomy();
}
struct Geometry {
    track_width: f32,
    track_height: f32,
    centers: Vec<(f32, f32)>,
}
fn geometry<V: Render>(cx: &mut TestAppContext, create: fn() -> V, expected: Geometry) {
    let (_, cx) = host(cx, create);
    for (scheme, foreground_lightness, background_lightness, track_lightness) in [
        (ColorScheme::Light, 0.145, 1., 0.922),
        (ColorScheme::Dark, 1., 0.145, 0.269),
    ] {
        cx.update(|window, cx| {
            window.blur(cx);
            ColorScheme::set_override(Some(scheme), cx);
        });
        draw(cx);
        let controls = thumbs(cx);
        assert_eq!(controls.len(), expected.centers.len());
        let foreground: gpui::Hsla = gpui::Oklcha::new(foreground_lightness, 0., 0., 1.).into();
        let background: gpui::Hsla = gpui::Oklcha::new(background_lightness, 0., 0., 1.).into();
        let track: gpui::Hsla = gpui::Oklcha::new(track_lightness, 0., 0., 1.).into();
        let scale = cx.update(|window, _| window.scale_factor());
        for (control, (x, y)) in controls.iter().zip(&expected.centers) {
            assert_eq!(control.border_color, foreground);
            assert_eq!(control.corner_radii.top_left.0, 0.);
            assert!((control.bounds.center().x.0 / scale - x).abs() <= 0.5);
            assert!((control.bounds.center().y.0 / scale - y).abs() <= 0.5);
            cx.update(|window, _| {
                assert!(
                    window
                        .painted_quads()
                        .iter()
                        .any(|quad| quad.bounds == control.bounds
                            && quad.background.as_solid() == Some(background))
                );
            });
        }
        cx.update(|window, _| {
            assert!(window.painted_quads().iter().any(|quad| {
                quad.bounds.size.width.0 == expected.track_width * scale
                    && quad.bounds.size.height.0 == expected.track_height * scale
                    && quad.background.as_solid() == Some(track)
            }));
        });
        keyboard_focus(cx);
        cx.update(|window, _| {
            let outline = window
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.border_widths.top.0 == 2. * scale && quad.border_color == foreground
                })
                .expect("Keyboard thumb outline");
            assert_eq!(outline.bounds.size.width.0, 24. * scale);
            assert_eq!(outline.bounds.size.height.0, 24. * scale);
            assert!(
                controls
                    .iter()
                    .any(|control| control.bounds.center() == outline.bounds.center())
            );
        });
    }
}
#[gpui::test]
fn geometry_palettes_and_focus_outlines(cx: &mut TestAppContext) {
    geometry(
        cx,
        basic_example::BasicSlider::new,
        Geometry {
            track_width: 224.,
            track_height: 4.,
            centers: vec![(56., 14.)],
        },
    );
    geometry(
        cx,
        range_example::RangeSlider::new,
        Geometry {
            track_width: 224.,
            track_height: 4.,
            centers: vec![(56., 14.), (100.8, 14.)],
        },
    );
    geometry(
        cx,
        steps_example::StepsSlider::new,
        Geometry {
            track_width: 224.,
            track_height: 4.,
            centers: vec![(84., 34.)],
        },
    );
    geometry(
        cx,
        vertical_example::VerticalSlider::new,
        Geometry {
            track_width: 4.,
            track_height: 128.,
            centers: vec![(14., 83.2)],
        },
    );
}
#[gpui::test]
fn basic_steps_bounds_and_theme_changes_preserve_owned_value(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, basic_example::BasicSlider::new);
    assert_eq!(value(&entity, cx), SliderValue::Single(25.));
    keyboard_focus(cx);
    for (stroke, expected) in [
        ("right", 26.),
        ("pageup", 36.),
        ("shift-left", 26.),
        ("home", 0.),
        ("end", 100.),
    ] {
        key(cx, stroke);
        assert_eq!(value(&entity, cx), SliderValue::Single(expected));
    }
    let focus = cx.update(|window, cx| window.focused(cx));
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(value(&entity, cx), SliderValue::Single(100.));
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
}
#[gpui::test]
fn range_thumbs_keep_individual_tab_positions_and_values(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, range_example::RangeSlider::new);
    assert_eq!(value(&entity, cx), SliderValue::Range(vec![25., 45.]));
    keyboard_focus(cx);
    key(cx, "right");
    assert_eq!(value(&entity, cx), SliderValue::Range(vec![26., 45.]));
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    key(cx, "left");
    assert_eq!(value(&entity, cx), SliderValue::Range(vec![26., 44.]));
}
#[gpui::test]
fn steps_label_focus_and_large_increments_use_the_documented_scale(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, steps_example::StepsSlider::new);
    assert_eq!(value(&entity, cx), SliderValue::Single(400.));
    cx.simulate_click(point(px(10.), px(10.)), gpui::Modifiers::default());
    draw(cx);
    assert!(cx.update(|window, cx| window.focused(cx)).is_some());
    for (stroke, expected) in [
        ("right", 500.),
        ("shift-right", 700.),
        ("pagedown", 500.),
        ("home", 100.),
        ("end", 900.),
    ] {
        key(cx, stroke);
        assert_eq!(value(&entity, cx), SliderValue::Single(expected));
    }
}
#[gpui::test]
fn vertical_pointer_and_up_down_keys_use_the_vertical_track(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, vertical_example::VerticalSlider::new);
    assert_eq!(value(&entity, cx), SliderValue::Single(35.));
    cx.simulate_click(point(px(14.), px(32.)), gpui::Modifiers::default());
    draw(cx);
    assert_eq!(value(&entity, cx), SliderValue::Single(75.));
    key(cx, "up");
    assert_eq!(value(&entity, cx), SliderValue::Single(76.));
    key(cx, "down");
    assert_eq!(value(&entity, cx), SliderValue::Single(75.));
}
