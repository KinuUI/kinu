use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::radio_group::{BASIC_SOURCE, basic::BasicRadioGroup};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{border, draw, host};

trait ExampleState: Render {
    fn selected(&self) -> Option<u8>;
}
mod basic_example {
    include!("../src/previews/radio_group/basic.rs");
    impl super::ExampleState for BasicRadioGroup {
        fn selected(&self) -> Option<u8> {
            self.selected
        }
    }
}
fn selected<V: ExampleState>(entity: &gpui::Entity<V>, cx: &mut VisualTestContext) -> Option<u8> {
    entity.read_with(cx, |view, _| view.selected())
}
fn controls(cx: &mut VisualTestContext) -> Vec<gpui::Quad> {
    cx.update(|w, _| {
        let scale = w.scale_factor();
        let mut controls = w
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                quad.border_widths.top.0 == scale && quad.bounds.size.width.0 == 16. * scale
            })
            .collect::<Vec<_>>();
        controls.sort_by(|a, b| a.bounds.origin.y.0.total_cmp(&b.bounds.origin.y.0));
        controls.dedup_by(|a, b| a.bounds == b.bounds);
        controls
    })
}
fn click_option(cx: &mut VisualTestContext, index: usize, offset: f32) {
    let bounds = controls(cx)[index].bounds;
    let scale = cx.update(|w, _| w.scale_factor());
    cx.simulate_click(
        point(
            px(bounds.center().x.0 / scale + offset),
            px(bounds.center().y.0 / scale),
        ),
        gpui::Modifiers::default(),
    );
    draw(cx);
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/radio_group/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::radio_group_basic::BasicRadioGroup =
        kinu_button_consumer::radio_group_basic::BasicRadioGroup::new;
    let _ = kinu_button_consumer::radio_group_anatomy::anatomy();
    for forbidden in [
        "crate::",
        "super::",
        "Gallery",
        "PreviewTheme",
        "PageTheme",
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
fn circles_indicator_colors_and_control_only_outline_match_both_schemes(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicRadioGroup::new);
    for (scheme, lightness) in [(ColorScheme::Light, 0.145), (ColorScheme::Dark, 1.)] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        cx.update(|w, cx| w.blur(cx));
        draw(cx);
        let items = controls(cx);
        assert_eq!(items.len(), 3);
        let painted_border = border(cx, px(16.)).bounds;
        assert!(items.iter().any(|control| control.bounds == painted_border));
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
        for control in &items {
            assert_eq!(control.bounds.size.height.0, 16. * scale);
            assert_eq!(control.border_color, foreground);
            assert_eq!(control.corner_radii.top_left.0, 8. * scale);
        }
        for pair in items.windows(2) {
            assert_eq!(
                pair[1].bounds.origin.y.0 - pair[0].bounds.origin.y.0,
                24. * scale
            );
        }
        cx.update(|w, _| {
            let quads = w.painted_quads();
            for (index, control) in items.iter().enumerate() {
                assert!(quads.iter().any(|quad| quad.bounds == control.bounds
                    && quad.background.as_solid()
                        == Some(if index == 0 { foreground } else { background })));
            }
            let dots = quads
                .iter()
                .filter(|quad| {
                    quad.bounds.size.width.0 == 8. * scale
                        && quad.bounds.size.height.0 == 8. * scale
                        && quad.background.as_solid() == Some(background)
                })
                .collect::<Vec<_>>();
            assert_eq!(dots.len(), 1);
            assert_eq!(dots[0].bounds.center(), items[0].bounds.center());
        });
        cx.simulate_key_press("tab");
        cx.update(|w, cx| w.focus_next(cx));
        draw(cx);
        cx.update(|w, _| {
            let outline = w
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.border_widths.top.0 == 2. * scale
                        && quad.bounds.size.width.0 == 24. * scale
                        && quad.border_color == foreground
                })
                .expect("Keyboard outline");
            assert_eq!(outline.bounds.size.height.0, 24. * scale);
            assert!(
                items
                    .iter()
                    .any(|control| control.bounds.center() == outline.bounds.center())
            );
        });
    }
}
#[gpui::test]
fn label_pointer_arrow_space_enter_and_theme_preserve_selection(cx: &mut TestAppContext) {
    let (example, cx) = host(cx, basic_example::BasicRadioGroup::new);
    assert_eq!(selected(&example, cx), Some(0));
    click_option(cx, 1, 24.);
    assert_eq!(selected(&example, cx), Some(1));
    for (key, value) in [("right", 2), ("down", 0), ("left", 2), ("up", 1)] {
        cx.simulate_key_press(key);
        draw(cx);
        assert_eq!(selected(&example, cx), Some(value));
    }
    for key in ["space", "enter"] {
        cx.simulate_key_press(key);
        draw(cx);
        assert_eq!(selected(&example, cx), Some(1));
    }
    click_option(cx, 2, 0.);
    assert_eq!(selected(&example, cx), Some(2));
    let focus = cx.update(|w, cx| w.focused(cx));
    assert!(focus.is_some());
    for scheme in [ColorScheme::Dark, ColorScheme::Light] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        assert_eq!(selected(&example, cx), Some(2));
        assert_eq!(cx.update(|w, cx| w.focused(cx)), focus);
    }
}
