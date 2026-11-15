use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_button_consumer::ui;
#[path = "support/view.rs"]
pub mod view;
use kinu_gallery::previews::accordion::{BASIC_SOURCE, MULTIPLE_SOURCE, basic::BasicAccordion};
use kinu_ui::ColorScheme;
use view::{border, draw, host};

trait ExampleState: Render {
    fn selection(&self) -> &kinu_ui::AccordionSelection<u8>;
}
mod basic_example {
    include!("../src/previews/accordion/basic.rs");
    impl super::ExampleState for BasicAccordion {
        fn selection(&self) -> &AccordionSelection<u8> {
            &self.selection
        }
    }
}
mod multiple_example {
    include!("../src/previews/accordion/multiple.rs");
    impl super::ExampleState for MultipleAccordion {
        fn selection(&self) -> &AccordionSelection<u8> {
            &self.selection
        }
    }
}
fn expanded<V: ExampleState>(view: &gpui::Entity<V>, cx: &mut VisualTestContext) -> [bool; 3] {
    view.read_with(cx, |view, _| {
        std::array::from_fn(|index| view.selection().is_open(&(index as u8)))
    })
}
#[test]
fn sources_are_complete_independent_files_and_compile_in_the_consumer() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/accordion/basic.rs")
    );
    assert_eq!(
        MULTIPLE_SOURCE,
        include_str!("../src/previews/accordion/multiple.rs")
    );
    let _: fn() -> kinu_button_consumer::accordion_basic::BasicAccordion =
        kinu_button_consumer::accordion_basic::BasicAccordion::new;
    let _: fn() -> kinu_button_consumer::accordion_multiple::MultipleAccordion =
        kinu_button_consumer::accordion_multiple::MultipleAccordion::new;
    let _ = kinu_button_consumer::accordion_anatomy::anatomy();
    for source in [BASIC_SOURCE, MULTIPLE_SOURCE] {
        assert!(source.contains("impl Render for"));
        assert!(source.contains("pub fn new() -> Self"));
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
fn geometry_colors_hover_and_keyboard_outline_match_the_documented_values(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicAccordion::new);
    for (scheme, lightness, hover_lightness) in [
        (ColorScheme::Light, 0.145, 0.97),
        (ColorScheme::Dark, 1., 0.269),
    ] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        cx.simulate_mouse_move(point(px(600.), px(400.)), None, gpui::Modifiers::default());
        draw(cx);
        let root = border(cx, px(320.));
        let scale = cx.update(|w, _| w.scale_factor());
        assert_eq!(root.bounds.size.height.0 / scale, 112.);
        let foreground: gpui::Hsla = gpui::Oklcha::new(lightness, 0., 0., 1.).into();
        assert_eq!(root.border_color, foreground);
        cx.simulate_mouse_move(point(px(20.), px(20.)), None, gpui::Modifiers::default());
        draw(cx);
        let hover: gpui::Hsla = gpui::Oklcha::new(hover_lightness, 0., 0., 1.).into();
        assert!(cx.update(|w, _| {
            w.painted_quads()
                .iter()
                .any(|q| q.background.as_solid() == Some(hover))
        }));
        cx.simulate_key_press("tab");
        cx.update(|w, cx| w.focus_next(cx));
        draw(cx);
        assert!(cx.update(|w, _| {
            w.painted_quads()
                .iter()
                .any(|q| q.border_widths.top.0 == 2. * scale && q.border_color == foreground)
        }));
    }
}
fn selection_policy<V: ExampleState>(
    cx: &mut TestAppContext,
    create: fn() -> V,
    after_second: [bool; 3],
) {
    let (view, cx) = host(cx, create);
    assert_eq!(expanded(&view, cx), [false; 3]);
    cx.update(|w, cx| w.focus_next(cx));
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(expanded(&view, cx), [true, false, false]);
    cx.update(|w, cx| w.focus_next(cx));
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(expanded(&view, cx), after_second);
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(
        expanded(&view, cx),
        after_second,
        "Theme updates must retain independent view state"
    );
}
#[gpui::test]
fn basic_example_keeps_only_one_panel_open_and_preserves_state(cx: &mut TestAppContext) {
    selection_policy(cx, basic_example::BasicAccordion::new, [false, true, false]);
}
#[gpui::test]
fn multiple_example_keeps_both_panels_open_and_preserves_state(cx: &mut TestAppContext) {
    selection_policy(
        cx,
        multiple_example::MultipleAccordion::new,
        [true, true, false],
    );
}
