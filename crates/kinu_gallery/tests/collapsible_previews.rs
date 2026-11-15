use gpui::{Render, TestAppContext, VisualTestContext, point, px};
use kinu_button_consumer::ui;
use kinu_gallery::previews::collapsible::{BASIC_SOURCE, basic::BasicCollapsible};
use kinu_ui::ColorScheme;
#[path = "support/view.rs"]
pub mod view;
use view::{border, draw, host};

trait ExampleState: Render {
    fn open(&self) -> bool;
    fn target_angle(&self) -> f32;
}
mod basic_example {
    include!("../src/previews/collapsible/basic.rs");
    impl super::ExampleState for BasicCollapsible {
        fn open(&self) -> bool {
            self.open
        }
        fn target_angle(&self) -> f32 {
            self.rotation.to
        }
    }
    #[test]
    fn icon_rotation_reverses_without_jumping_and_finishes_at_its_target() {
        let start = Instant::now();
        let closed = Rotation {
            from: 0.,
            to: 0.,
            started: None,
        };
        let opening = closed.retarget(std::f32::consts::FRAC_PI_2, start);
        let interrupted_at = start + Duration::from_millis(40);
        let intermediate = opening.value(interrupted_at);
        assert!(intermediate > 0. && intermediate < std::f32::consts::FRAC_PI_2);
        let closing = opening.retarget(0., interrupted_at);
        assert!((closing.value(interrupted_at) - intermediate).abs() < 0.0001);
        assert_eq!(closing.value(interrupted_at + ICON_DURATION), 0.);
        assert_eq!(
            opening.value(start + ICON_DURATION),
            std::f32::consts::FRAC_PI_2
        );
        assert!(!closing.active(interrupted_at + ICON_DURATION));
    }
}
fn state<V: ExampleState>(entity: &gpui::Entity<V>, cx: &mut VisualTestContext) -> (bool, f32) {
    entity.read_with(cx, |example, _| (example.open(), example.target_angle()))
}
#[test]
fn displayed_source_and_anatomy_are_complete_and_compile_independently() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/collapsible/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::collapsible_basic::BasicCollapsible =
        kinu_button_consumer::collapsible_basic::BasicCollapsible::new;
    let _ = kinu_button_consumer::collapsible_anatomy::anatomy();
    for source in [
        BASIC_SOURCE,
        include_str!("../src/previews/collapsible/anatomy.rs"),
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
    assert!(BASIC_SOURCE.contains("pub fn new() -> Self"));
    assert!(BASIC_SOURCE.contains("impl Render for BasicCollapsible"));
}
#[gpui::test]
fn trigger_geometry_palette_hover_and_keyboard_outline(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, BasicCollapsible::new);
    for (scheme, lightness, background_lightness, hover_lightness) in [
        (ColorScheme::Light, 0.145, 1., 0.97),
        (ColorScheme::Dark, 1., 0.145, 0.269),
    ] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        cx.simulate_mouse_move(point(px(600.), px(400.)), None, gpui::Modifiers::default());
        draw(cx);
        let trigger = border(cx, px(192.));
        let scale = cx.update(|window, _| window.scale_factor());
        assert_eq!(trigger.bounds.size.height.0, 32. * scale);
        let foreground: gpui::Hsla = gpui::Oklcha::new(lightness, 0., 0., 1.).into();
        let background: gpui::Hsla = gpui::Oklcha::new(background_lightness, 0., 0., 1.).into();
        assert_eq!(trigger.border_color, foreground);
        assert!(
            cx.update(|window, _| window.painted_quads().iter().any(|quad| {
                quad.bounds == trigger.bounds && quad.background.as_solid() == Some(background)
            }))
        );
        let center = trigger.bounds.center();
        cx.simulate_mouse_move(
            point(px(center.x.0 / scale), px(center.y.0 / scale)),
            None,
            gpui::Modifiers::default(),
        );
        draw(cx);
        let hover: gpui::Hsla = gpui::Oklcha::new(hover_lightness, 0., 0., 1.).into();
        assert!(
            cx.update(|window, _| window.painted_quads().iter().any(|quad| {
                quad.bounds == trigger.bounds && quad.background.as_solid() == Some(hover)
            }))
        );
        cx.simulate_key_press("tab");
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        cx.update(|window, _| {
            let outline = window
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.border_widths.top.0 == 2. * scale && quad.border_color == foreground
                })
                .expect("Keyboard outline");
            assert_eq!(outline.bounds.center(), trigger.bounds.center());
            assert_eq!(outline.bounds.size.width.0, 194. * scale);
            assert_eq!(outline.bounds.size.height.0, 34. * scale);
        });
    }
}
#[gpui::test]
fn pointer_enter_space_and_theme_changes_preserve_owned_open_state(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, basic_example::BasicCollapsible::new);
    assert_eq!(state(&entity, cx), (false, 0.));
    let trigger = border(cx, px(192.));
    let scale = cx.update(|window, _| window.scale_factor());
    let center = trigger.bounds.center();
    cx.simulate_click(
        point(px(center.x.0 / scale), px(center.y.0 / scale)),
        gpui::Modifiers::default(),
    );
    draw(cx);
    assert_eq!(state(&entity, cx), (true, std::f32::consts::FRAC_PI_2));
    let focus = cx.update(|window, cx| window.focused(cx));
    assert!(focus.is_some());
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(state(&entity, cx), (false, 0.));
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(state(&entity, cx), (true, std::f32::consts::FRAC_PI_2));
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(state(&entity, cx), (true, std::f32::consts::FRAC_PI_2));
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
}
