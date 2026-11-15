use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::tabs::{AUTOMATIC_SOURCE, BASIC_SOURCE, VERTICAL_SOURCE};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

trait Selection: Render {
    fn selected(&self) -> u8;
}
mod basic_example {
    include!("../src/previews/tabs/basic.rs");
    impl super::Selection for BasicTabs {
        fn selected(&self) -> u8 {
            self.selected
        }
    }
}
mod automatic_example {
    include!("../src/previews/tabs/automatic.rs");
    impl super::Selection for AutomaticTabs {
        fn selected(&self) -> u8 {
            self.selected
        }
    }
}
mod vertical_example {
    include!("../src/previews/tabs/vertical.rs");
    impl super::Selection for VerticalTabs {
        fn selected(&self) -> u8 {
            self.selected
        }
    }
}
fn selected<V: Selection>(entity: &gpui::Entity<V>, cx: &mut VisualTestContext) -> u8 {
    entity.read_with(cx, |view, _| view.selected())
}
fn active_frame(cx: &mut VisualTestContext) -> gpui::Quad {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .find(|quad| {
                quad.bounds.size.height.0 == 33. * scale && quad.border_widths.top.0 == scale
            })
            .expect("Selected tab border")
    })
}
#[test]
fn displayed_sources_and_anatomy_are_complete_compiled_files() {
    assert_eq!(BASIC_SOURCE, include_str!("../src/previews/tabs/basic.rs"));
    assert_eq!(
        AUTOMATIC_SOURCE,
        include_str!("../src/previews/tabs/automatic.rs")
    );
    assert_eq!(
        VERTICAL_SOURCE,
        include_str!("../src/previews/tabs/vertical.rs")
    );
    let _: fn() -> kinu_button_consumer::tabs_basic::BasicTabs =
        kinu_button_consumer::tabs_basic::BasicTabs::new;
    let _: fn() -> kinu_button_consumer::tabs_automatic::AutomaticTabs =
        kinu_button_consumer::tabs_automatic::AutomaticTabs::new;
    let _: fn() -> kinu_button_consumer::tabs_vertical::VerticalTabs =
        kinu_button_consumer::tabs_vertical::VerticalTabs::new;
    let _ = kinu_button_consumer::tabs_anatomy::anatomy();
    for source in [BASIC_SOURCE, AUTOMATIC_SOURCE, VERTICAL_SOURCE] {
        assert!(source.contains("pub fn new() -> Self"));
        assert!(source.contains("impl Render for"));
        for forbidden in [
            "crate::",
            "super::",
            "Gallery",
            "PreviewTheme",
            "PageTheme",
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
#[gpui::test]
fn geometry_colors_and_focus_outline_match_the_documented_values(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, basic_example::BasicTabs::new);
    for (scheme, ink, paper) in [
        (ColorScheme::Light, 0.145, 1.),
        (ColorScheme::Dark, 1., 0.145),
    ] {
        cx.update(|window, cx| {
            window.blur(cx);
            ColorScheme::set_override(Some(scheme), cx);
        });
        draw(cx);
        let panel = view::border(cx, px(320.));
        let tab = active_frame(cx);
        let scale = cx.update(|window, _| window.scale_factor());
        let foreground: gpui::Hsla = gpui::Oklcha::new(ink, 0., 0., 1.).into();
        let background: gpui::Hsla = gpui::Oklcha::new(paper, 0., 0., 1.).into();
        assert_eq!(panel.bounds.size.height.0, 128. * scale);
        assert_eq!(panel.bounds.origin.y.0 - tab.bounds.origin.y.0, 32. * scale);
        assert_eq!(tab.border_color, foreground);
        assert_eq!(panel.border_color, foreground);
        assert!(
            cx.update(|window, _| window.painted_quads().iter().any(|quad| {
                quad.bounds == panel.bounds && quad.background.as_solid() == Some(background)
            }))
        );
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
            assert_eq!(outline.bounds.center(), tab.bounds.center());
            assert_eq!(
                outline.bounds.size.width.0,
                tab.bounds.size.width.0 + 2. * scale
            );
            assert_eq!(outline.bounds.size.height.0, 35. * scale);
        });
    }
}
#[gpui::test]
fn basic_pointer_selection_and_manual_arrows_wait_for_space_or_enter(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, basic_example::BasicTabs::new);
    assert_eq!(selected(&entity, cx), 0);
    let frame = active_frame(cx).bounds;
    let scale = cx.update(|window, _| window.scale_factor());
    cx.simulate_click(
        point(
            px(frame.right().0 / scale + 5.),
            px(frame.center().y.0 / scale),
        ),
        gpui::Modifiers::default(),
    );
    draw(cx);
    assert_eq!(
        selected(&entity, cx),
        1,
        "Clicking the next trigger selects it"
    );
    cx.simulate_key_press("right");
    draw(cx);
    assert_eq!(selected(&entity, cx), 1);
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(selected(&entity, cx), 2);
    cx.simulate_key_press("left");
    draw(cx);
    assert_eq!(selected(&entity, cx), 2);
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(selected(&entity, cx), 1);
    let focus = cx.update(|window, cx| window.focused(cx));
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(selected(&entity, cx), 1);
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
}
#[gpui::test]
fn automatic_arrows_home_and_end_select_without_confirmation(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, automatic_example::AutomaticTabs::new);
    cx.update(|window, cx| window.focus_next(cx));
    for (key, expected) in [("right", 1), ("right", 2), ("home", 0), ("end", 2)] {
        cx.simulate_key_press(key);
        draw(cx);
        assert_eq!(selected(&entity, cx), expected);
    }
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(selected(&entity, cx), 2);
}
#[gpui::test]
fn vertical_uses_up_down_and_manual_activation(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, vertical_example::VerticalTabs::new);
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_key_press("right");
    draw(cx);
    assert_eq!(selected(&entity, cx), 0);
    cx.simulate_key_press("down");
    draw(cx);
    assert_eq!(selected(&entity, cx), 0);
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(selected(&entity, cx), 1);
    cx.simulate_key_press("down");
    draw(cx);
    assert_eq!(selected(&entity, cx), 1);
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(selected(&entity, cx), 2);
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(selected(&entity, cx), 2);
}
