use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_button_consumer::ui;
use kinu_gallery::previews::toggle_group::{BASIC_SOURCE, MULTIPLE_SOURCE};
use kinu_ui::{ColorScheme, Selection};
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

trait SelectedValues: Render {
    fn selected(&self) -> Selection<u8>;
}
mod basic_example {
    include!("../src/previews/toggle_group/basic.rs");
    impl super::SelectedValues for BasicToggleGroup {
        fn selected(&self) -> Selection<u8> {
            self.selection.clone()
        }
    }
}
mod multiple_example {
    include!("../src/previews/toggle_group/multiple.rs");
    impl super::SelectedValues for MultipleToggleGroup {
        fn selected(&self) -> Selection<u8> {
            self.selection.clone()
        }
    }
}
fn selected<V: SelectedValues>(
    entity: &gpui::Entity<V>,
    cx: &mut VisualTestContext,
) -> Selection<u8> {
    entity.read_with(cx, |example, _| example.selected())
}
fn item_center(cx: &mut VisualTestContext, index: usize) -> gpui::Point<gpui::Pixels> {
    let root = view::border(cx, px(102.)).bounds;
    let scale = cx.update(|window, _| window.scale_factor());
    point(
        px(root.origin.x.0 / scale + 18. + 33. * index as f32),
        px(root.origin.y.0 / scale + 18.),
    )
}
#[test]
fn displayed_sources_and_anatomy_are_complete_compiled_files() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/toggle_group/basic.rs")
    );
    assert_eq!(
        MULTIPLE_SOURCE,
        include_str!("../src/previews/toggle_group/multiple.rs")
    );
    let _: fn() -> kinu_button_consumer::toggle_group_basic::BasicToggleGroup =
        kinu_button_consumer::toggle_group_basic::BasicToggleGroup::new;
    let _: fn() -> kinu_button_consumer::toggle_group_multiple::MultipleToggleGroup =
        kinu_button_consumer::toggle_group_multiple::MultipleToggleGroup::new;
    let _ = kinu_button_consumer::toggle_group_anatomy::anatomy();
    for source in [BASIC_SOURCE, MULTIPLE_SOURCE] {
        assert!(source.contains("impl Render for"));
        assert!(source.contains("pub fn new() -> Self"));
        for forbidden in [
            "crate::",
            "super::",
            "Gallery",
            "PageTheme",
            "PreviewTheme",
            "debug_selector",
            "track_focus",
            "demo_",
            "preview_",
        ] {
            assert!(
                !view::source_without_public_icon_import(source).contains(forbidden),
                "Unexpected host dependency: {forbidden}"
            );
        }
    }
}
fn geometry<V: Render>(cx: &mut TestAppContext, create: fn() -> V, pressed: usize) {
    let (_, cx) = host(cx, create);
    for (scheme, ink, paper, hover_lightness) in [
        (ColorScheme::Light, 0.145, 1., 0.97),
        (ColorScheme::Dark, 1., 0.145, 0.269),
    ] {
        cx.update(|window, cx| {
            window.blur(cx);
            ColorScheme::set_override(Some(scheme), cx);
        });
        cx.simulate_mouse_move(point(px(500.), px(400.)), None, gpui::Modifiers::default());
        draw(cx);
        let root = view::border(cx, px(102.));
        let scale = cx.update(|window, _| window.scale_factor());
        let foreground: gpui::Hsla = gpui::Oklcha::new(ink, 0., 0., 1.).into();
        let selected_glyph: gpui::Hsla = gpui::Oklcha::new(paper, 0., 0., 1.).into();
        assert_eq!(root.bounds.size.height.0, 36. * scale);
        assert_eq!(root.border_color, foreground);
        cx.update(|window, _| {
            let fills = window
                .painted_quads()
                .into_iter()
                .filter(|quad| {
                    quad.bounds.size.width.0 == 32. * scale
                        && quad.bounds.size.height.0 == 32. * scale
                        && quad.background.as_solid() == Some(foreground)
                })
                .collect::<Vec<_>>();
            assert_eq!(fills.len(), pressed);
            let glyphs = window.painted_monochrome_sprites();
            assert_eq!(glyphs.len(), 3);
            assert!(
                glyphs
                    .iter()
                    .all(|glyph| glyph.bounds.size.width.0 == 16. * scale
                        && glyph.bounds.size.height.0 == 16. * scale)
            );
            assert_eq!(
                glyphs
                    .iter()
                    .filter(|glyph| glyph.color == selected_glyph)
                    .count(),
                pressed
            );
        });
        let unpressed_position = item_center(cx, 2);
        cx.simulate_mouse_move(unpressed_position, None, gpui::Modifiers::default());
        draw(cx);
        let hover: gpui::Hsla = gpui::Oklcha::new(hover_lightness, 0., 0., 1.).into();
        assert!(cx.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.background.as_solid() == Some(hover))
        }));
        cx.simulate_mouse_move(point(px(500.), px(400.)), None, gpui::Modifiers::default());
        cx.simulate_key_press("tab");
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        cx.update(|window, _| {
            let outline = window
                .painted_quads()
                .into_iter()
                .find(|quad| quad.border_widths.top.0 == 2. * scale)
                .expect("Keyboard outline");
            assert_eq!(outline.border_color, foreground);
            assert_eq!(outline.bounds.size.width.0, 38. * scale);
            assert_eq!(outline.bounds.size.height.0, 38. * scale);
        });
    }
}
#[gpui::test]
fn geometry_colors_hover_and_outline_follow_both_color_schemes(cx: &mut TestAppContext) {
    geometry(cx, basic_example::BasicToggleGroup::new, 1);
    geometry(cx, multiple_example::MultipleToggleGroup::new, 2);
}
#[gpui::test]
fn single_pointer_arrows_enter_space_and_theme_preserve_selection(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, basic_example::BasicToggleGroup::new);
    assert_eq!(selected(&entity, cx), Selection::Single(Some(0)));
    let position = item_center(cx, 1);
    cx.simulate_click(position, gpui::Modifiers::default());
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Single(Some(1)));
    cx.simulate_key_press("right");
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Single(Some(1)));
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Single(Some(2)));
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Single(None));
    cx.simulate_key_press("home");
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Single(Some(0)));
    let focus = cx.update(|window, cx| window.focused(cx));
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Single(Some(0)));
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
}
#[gpui::test]
fn multiple_pointer_and_keyboard_keep_independent_pressed_values(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, multiple_example::MultipleToggleGroup::new);
    assert_eq!(selected(&entity, cx), Selection::Multiple(vec![0, 1]));
    let position = item_center(cx, 2);
    cx.simulate_click(position, gpui::Modifiers::default());
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Multiple(vec![0, 1, 2]));
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Multiple(vec![0, 1]));
    cx.simulate_key_press("home");
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Multiple(vec![1]));
    cx.simulate_key_press("end");
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Multiple(vec![1, 2]));
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(selected(&entity, cx), Selection::Multiple(vec![1, 2]));
}
