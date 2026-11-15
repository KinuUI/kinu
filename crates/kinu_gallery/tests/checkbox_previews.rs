use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_button_consumer::ui;
use kinu_gallery::previews::checkbox::{BASIC_SOURCE, MIXED_SOURCE, basic::BasicCheckbox};
use kinu_ui::{CheckState, ColorScheme};
#[path = "support/view.rs"]
pub mod view;
use view::{border, draw, host};

trait ExampleState: Render {
    fn state(&self) -> CheckState;
}
mod basic_example {
    include!("../src/previews/checkbox/basic.rs");
    impl super::ExampleState for BasicCheckbox {
        fn state(&self) -> CheckState {
            self.state
        }
    }
}
mod mixed_example {
    include!("../src/previews/checkbox/mixed.rs");
    impl super::ExampleState for MixedCheckbox {
        fn state(&self) -> CheckState {
            self.state
        }
    }
}
fn value<V: ExampleState>(view: &gpui::Entity<V>, cx: &mut VisualTestContext) -> CheckState {
    view.read_with(cx, |v, _| v.state())
}
fn center(cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    let bounds = border(cx, px(16.)).bounds;
    let scale = cx.update(|w, _| w.scale_factor());
    point(
        px(bounds.center().x.0 / scale),
        px(bounds.center().y.0 / scale),
    )
}
#[test]
fn displayed_sources_and_anatomy_compile_without_gallery_dependencies() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/checkbox/basic.rs")
    );
    assert_eq!(
        MIXED_SOURCE,
        include_str!("../src/previews/checkbox/mixed.rs")
    );
    let _: fn() -> kinu_button_consumer::checkbox_basic::BasicCheckbox =
        kinu_button_consumer::checkbox_basic::BasicCheckbox::new;
    let _: fn() -> kinu_button_consumer::checkbox_mixed::MixedCheckbox =
        kinu_button_consumer::checkbox_mixed::MixedCheckbox::new;
    let _ = kinu_button_consumer::checkbox_anatomy::anatomy();
    for source in [BASIC_SOURCE, MIXED_SOURCE] {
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
fn checked_box_geometry_colors_and_focus_outline_stay_on_the_control(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicCheckbox::new);
    for (scheme, edge_lightness) in [(ColorScheme::Light, 0.145), (ColorScheme::Dark, 1.)] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        cx.simulate_mouse_move(point(px(600.), px(400.)), None, gpui::Modifiers::default());
        draw(cx);
        let frame = border(cx, px(16.));
        let scale = cx.update(|w, _| w.scale_factor());
        assert_eq!(frame.bounds.size.height.0, 16. * scale);
        let edge: gpui::Hsla = gpui::Oklcha::new(edge_lightness, 0., 0., 1.).into();
        assert_eq!(frame.border_color, edge);
        assert!(cx.update(|w, _| {
            w.painted_quads()
                .iter()
                .any(|quad| quad.bounds == frame.bounds && quad.background.as_solid() == Some(edge))
        }));
        cx.simulate_key_press("tab");
        cx.update(|w, cx| w.focus_next(cx));
        draw(cx);
        cx.update(|w, _| {
            let outline = w
                .painted_quads()
                .into_iter()
                .find(|q| q.border_widths.top.0 == 2. * scale && q.border_color == edge)
                .expect("Keyboard outline");
            assert_eq!(outline.bounds.center(), frame.bounds.center());
            assert_eq!(outline.bounds.size.width.0, 24. * scale);
            assert_eq!(outline.bounds.size.height.0, 24. * scale);
        });
    }
}
#[gpui::test]
fn label_and_control_clicks_space_enter_and_theme_updates_keep_the_owned_state(
    cx: &mut TestAppContext,
) {
    let (view, cx) = host(cx, basic_example::BasicCheckbox::new);
    assert_eq!(value(&view, cx), CheckState::Checked);
    let position = center(cx);
    cx.simulate_click(
        point(position.x + px(20.), position.y),
        gpui::Modifiers::default(),
    );
    draw(cx);
    assert_eq!(
        value(&view, cx),
        CheckState::Unchecked,
        "The adjacent label must activate its checkbox"
    );
    let focus = cx.update(|w, cx| w.focused(cx));
    assert!(focus.is_some());
    let position = center(cx);
    cx.simulate_click(position, gpui::Modifiers::default());
    draw(cx);
    assert_eq!(value(&view, cx), CheckState::Checked);
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(value(&view, cx), CheckState::Checked);
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(value(&view, cx), CheckState::Unchecked);
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(value(&view, cx), CheckState::Unchecked);
    assert_eq!(cx.update(|w, cx| w.focused(cx)), focus);
}
#[gpui::test]
fn mixed_example_selects_then_clears_with_space(cx: &mut TestAppContext) {
    let (view, cx) = host(cx, mixed_example::MixedCheckbox::new);
    assert_eq!(value(&view, cx), CheckState::Mixed);
    cx.update(|w, cx| w.focus_next(cx));
    for expected in [CheckState::Checked, CheckState::Unchecked] {
        cx.simulate_key_press("space");
        draw(cx);
        assert_eq!(value(&view, cx), expected);
    }
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(value(&view, cx), CheckState::Unchecked);
}
