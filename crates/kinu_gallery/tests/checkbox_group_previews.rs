use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_button_consumer::ui;
use kinu_gallery::previews::checkbox_group::{BASIC_SOURCE, PARENT_SOURCE};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

trait Selection: Render {
    fn selected(&self) -> Vec<u8>;
}
mod basic_example {
    include!("../src/previews/checkbox_group/basic.rs");
    impl super::Selection for BasicCheckboxGroup {
        fn selected(&self) -> Vec<u8> {
            self.selected.clone()
        }
    }
}
mod parent_example {
    include!("../src/previews/checkbox_group/parent.rs");
    impl super::Selection for ParentCheckboxGroup {
        fn selected(&self) -> Vec<u8> {
            self.selected.clone()
        }
    }
}
fn selection<V: Selection>(entity: &gpui::Entity<V>, cx: &mut VisualTestContext) -> Vec<u8> {
    entity.read_with(cx, |view, _| view.selected())
}
fn boxes(cx: &mut VisualTestContext) -> Vec<gpui::Quad> {
    cx.update(|w, _| {
        let scale = w.scale_factor();
        let mut boxes = w
            .painted_quads()
            .into_iter()
            .filter(|q| q.border_widths.top.0 == scale && q.bounds.size.width.0 == 16. * scale)
            .collect::<Vec<_>>();
        boxes.sort_by(|a, b| a.bounds.origin.y.0.total_cmp(&b.bounds.origin.y.0));
        boxes.dedup_by(|a, b| a.bounds == b.bounds);
        boxes
    })
}
fn click_box(cx: &mut VisualTestContext, index: usize, offset: f32) {
    let bounds = boxes(cx)[index].bounds;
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
fn displayed_sources_and_anatomy_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/checkbox_group/basic.rs")
    );
    assert_eq!(
        PARENT_SOURCE,
        include_str!("../src/previews/checkbox_group/parent.rs")
    );
    let _ = kinu_button_consumer::checkbox_group_basic::BasicCheckboxGroup::new();
    let _ = kinu_button_consumer::checkbox_group_parent::ParentCheckboxGroup::new();
    let _ = kinu_button_consumer::checkbox_group_anatomy::anatomy();
    for source in [BASIC_SOURCE, PARENT_SOURCE] {
        assert!(source.contains("impl Render for"));
        assert!(source.contains("pub fn new() -> Self"));
        for forbidden in [
            "crate::",
            "super::",
            "Gallery",
            "PreviewTheme",
            "PageTheme",
            "debug_selector",
        ] {
            assert!(
                !view::source_without_public_icon_import(source).contains(forbidden),
                "Unexpected dependency: {forbidden}"
            );
        }
    }
}
fn geometry<V: Render>(cx: &mut TestAppContext, create: fn() -> V, count: usize) {
    let (_, cx) = host(cx, create);
    for (scheme, lightness) in [(ColorScheme::Light, 0.145), (ColorScheme::Dark, 1.)] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        cx.update(|w, cx| w.blur(cx));
        draw(cx);
        let controls = boxes(cx);
        assert!(
            controls
                .iter()
                .any(|control| control.bounds == view::border(cx, px(16.)).bounds)
        );
        assert_eq!(controls.len(), count, "{controls:#?}");
        let scale = cx.update(|w, _| w.scale_factor());
        let edge: gpui::Hsla = gpui::Oklcha::new(lightness, 0., 0., 1.).into();
        for control in &controls {
            assert_eq!(control.bounds.size.height.0, 16. * scale);
            assert_eq!(control.border_color, edge);
        }
        for pair in controls.windows(2) {
            assert_eq!(
                pair[1].bounds.origin.y.0 - pair[0].bounds.origin.y.0,
                24. * scale
            );
        }
        if count == 4 {
            assert_eq!(
                controls[1].bounds.origin.x.0 - controls[0].bounds.origin.x.0,
                16. * scale
            );
        }
        cx.update(|w, _| {
            let ink: gpui::Hsla = gpui::Oklcha::new(0.145, 0., 0., 1.).into();
            let white: gpui::Hsla = gpui::Oklcha::new(1., 0., 0., 1.).into();
            for (index, control) in controls.iter().enumerate() {
                let checked = count == 3 && index == 0;
                let fill = if checked {
                    edge
                } else if scheme == ColorScheme::Dark {
                    ink
                } else {
                    white
                };
                assert!(
                    w.painted_quads().iter().any(
                        |q| q.bounds == control.bounds && q.background.as_solid() == Some(fill)
                    ),
                    "Control {index} background"
                );
            }
            assert!(
                !w.painted_quads()
                    .iter()
                    .any(|quad| quad.border_widths.top.0 == 2. * scale
                        && quad.bounds.size.width.0 == 24. * scale)
            );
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
                        && quad.border_color == edge
                })
                .expect("Keyboard outline");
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
fn geometry_both_color_schemes_and_control_only_outline(cx: &mut TestAppContext) {
    geometry(cx, basic_example::BasicCheckboxGroup::new, 3);
    geometry(cx, parent_example::ParentCheckboxGroup::new, 4);
}
#[gpui::test]
fn basic_label_pointer_space_enter_and_theme_preserve_selection(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, basic_example::BasicCheckboxGroup::new);
    assert_eq!(selection(&entity, cx), vec![0]);
    click_box(cx, 1, 24.);
    assert_eq!(selection(&entity, cx), vec![0, 1]);
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(selection(&entity, cx), vec![0, 1]);
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(selection(&entity, cx), vec![0]);
    click_box(cx, 2, 0.);
    assert_eq!(selection(&entity, cx), vec![0, 2]);
    let focus = cx.update(|w, cx| w.focused(cx));
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(selection(&entity, cx), vec![0, 2]);
    assert_eq!(cx.update(|w, cx| w.focused(cx)), focus);
}
#[gpui::test]
fn parent_selects_all_clears_and_restores_partial_selection(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, parent_example::ParentCheckboxGroup::new);
    assert!(selection(&entity, cx).is_empty());
    click_box(cx, 0, 24.);
    assert_eq!(selection(&entity, cx), vec![0, 1, 2]);
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(selection(&entity, cx), vec![0, 1, 2]);
    cx.simulate_key_press("space");
    draw(cx);
    assert!(selection(&entity, cx).is_empty());
    click_box(cx, 1, 0.);
    assert_eq!(selection(&entity, cx), vec![0]);
    for expected in [vec![0, 1, 2], vec![], vec![0]] {
        click_box(cx, 0, 0.);
        assert_eq!(selection(&entity, cx), expected);
    }
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(selection(&entity, cx), vec![0]);
}
