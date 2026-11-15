use gpui::{Render, SharedString, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::fieldset::{BASIC_SOURCE, basic::BasicFieldset};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{border, draw, host};

trait ExampleState: Render {
    fn values(&self) -> [SharedString; 2];
}
mod basic_example {
    include!("../src/previews/fieldset/basic.rs");
    impl super::ExampleState for BasicFieldset {
        fn values(&self) -> [SharedString; 2] {
            [self.company.clone(), self.tax_id.clone()]
        }
    }
}
fn values<V: ExampleState>(
    example: &gpui::Entity<V>,
    cx: &mut VisualTestContext,
) -> [SharedString; 2] {
    example.read_with(cx, |example, _| example.values())
}
fn inputs(cx: &mut VisualTestContext) -> Vec<gpui::Quad> {
    cx.update(|w, _| {
        let scale = w.scale_factor();
        let mut inputs = w
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                quad.border_widths.top.0 == scale
                    && quad.bounds.size.width.0 == 256. * scale
                    && quad.bounds.size.height.0 == 32. * scale
            })
            .collect::<Vec<_>>();
        inputs.sort_by(|a, b| a.bounds.origin.y.0.total_cmp(&b.bounds.origin.y.0));
        inputs.dedup_by(|a, b| a.bounds == b.bounds);
        inputs
    })
}
#[test]
fn displayed_source_and_anatomy_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/fieldset/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::fieldset_basic::BasicFieldset =
        kinu_button_consumer::fieldset_basic::BasicFieldset::new;
    let _ = kinu_button_consumer::fieldset_anatomy::anatomy();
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
fn fields_legend_and_focus_outline_match_both_schemes(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicFieldset::new);
    for (scheme, lightness) in [(ColorScheme::Light, 0.145), (ColorScheme::Dark, 1.)] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        let controls = inputs(cx);
        assert_eq!(controls.len(), 2);
        assert_eq!(controls[0].bounds, border(cx, px(256.)).bounds);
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
        for control in &controls {
            assert_eq!(control.border_color, foreground);
        }
        assert_eq!(
            controls[1].bounds.origin.y.0 - controls[0].bounds.origin.y.0,
            72. * scale
        );
        cx.update(|w, _| {
            let quads = w.painted_quads();
            for control in &controls {
                assert!(quads.iter().any(|quad| quad.bounds == control.bounds
                    && quad.background.as_solid() == Some(background)));
            }
            let legend = quads
                .iter()
                .find(|quad| {
                    quad.border_widths.top.0 == 0.
                        && quad.border_widths.bottom.0 == scale
                        && quad.bounds.size.width.0 == 256. * scale
                })
                .expect("Legend underline");
            assert_eq!(legend.border_color, foreground);
            assert_eq!(
                controls[0].bounds.origin.y.0 - legend.bounds.bottom().0,
                40. * scale
            );
        });
        let first = controls[0].bounds.center();
        cx.simulate_click(
            point(px(first.x.0 / scale), px(first.y.0 / scale)),
            gpui::Modifiers::default(),
        );
        draw(cx);
        cx.update(|w, _| {
            let outline = w
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.border_widths.top.0 == 2. * scale
                        && quad.bounds.size.width.0 == 258. * scale
                        && quad.border_color == foreground
                })
                .expect("Input focus outline");
            assert_eq!(outline.bounds.size.height.0, 34. * scale);
            assert_eq!(outline.bounds.center(), controls[0].bounds.center());
        });
    }
}
#[gpui::test]
fn labels_focus_their_inputs_and_theme_changes_preserve_both_values(cx: &mut TestAppContext) {
    let (example, cx) = host(cx, basic_example::BasicFieldset::new);
    assert_eq!(
        values(&example, cx),
        [SharedString::from(""), SharedString::from("")]
    );
    let controls = inputs(cx);
    let scale = cx.update(|w, _| w.scale_factor());
    let company = controls[0].bounds;
    cx.simulate_click(
        point(
            px(company.origin.x.0 / scale + 8.),
            px(company.origin.y.0 / scale - 14.),
        ),
        gpui::Modifiers::default(),
    );
    draw(cx);
    cx.simulate_input("Kinu");
    draw(cx);
    assert_eq!(
        values(&example, cx),
        [SharedString::from("Kinu"), SharedString::from("")]
    );
    let focus = cx.update(|w, cx| w.focused(cx));
    assert!(focus.is_some());
    cx.simulate_click(point(px(8.), px(12.)), gpui::Modifiers::default());
    draw(cx);
    assert_eq!(
        cx.update(|w, cx| w.focused(cx)),
        focus,
        "Legend clicks leave individual control focus unchanged"
    );
    let tax = controls[1].bounds;
    cx.simulate_click(
        point(
            px(tax.origin.x.0 / scale + 8.),
            px(tax.origin.y.0 / scale - 14.),
        ),
        gpui::Modifiers::default(),
    );
    draw(cx);
    cx.simulate_input("12345");
    draw(cx);
    let focus = cx.update(|w, cx| w.focused(cx));
    assert!(focus.is_some());
    for scheme in [ColorScheme::Dark, ColorScheme::Light] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        assert_eq!(
            values(&example, cx),
            [SharedString::from("Kinu"), SharedString::from("12345")]
        );
        assert_eq!(cx.update(|w, cx| w.focused(cx)), focus);
    }
}
