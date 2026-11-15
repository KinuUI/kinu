use gpui::{
    AppContext, Bounds, Context, Entity, Hsla, IntoElement, Modifiers, MouseButton, Quad, Render,
    ScaledPixels, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use kinu_gallery::previews::button::{
    BASIC_SOURCE, LOADING_SOURCE, basic::BasicButton, loading::LoadingButton,
};
use kinu_ui::ColorScheme;
use std::time::Duration;

struct PreviewHost<T: Render> {
    child: Entity<T>,
}
impl<T: Render> Render for PreviewHost<T> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(self.child.clone())
    }
}

#[path = "support/view.rs"]
pub mod view;
use view::text_context;

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}
fn border(cx: &mut VisualTestContext) -> Quad {
    cx.update(|window, _| {
        window
            .painted_quads()
            .into_iter()
            .find(|quad| quad.border_widths.top.0 == window.scale_factor())
            .unwrap_or_else(|| {
                panic!(
                    "button border was not found at scale {}: {:?}",
                    window.scale_factor(),
                    window.painted_quads()
                )
            })
    })
}
fn surface(cx: &mut VisualTestContext) -> Hsla {
    let frame = border(cx);
    cx.update(|window, _| {
        window
            .painted_quads()
            .into_iter()
            .find(|quad| quad.bounds == frame.bounds)
            .and_then(|quad| quad.background.as_solid())
            .expect("button surface")
    })
}
fn button_center(cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    let center = border(cx).bounds.center();
    let scale = cx.update(|window, _| window.scale_factor());
    point(px(center.x.0 / scale), px(center.y.0 / scale))
}
fn text_sprites(cx: &mut VisualTestContext) -> Vec<(Bounds<ScaledPixels>, Hsla)> {
    cx.update(|window, _| {
        window
            .painted_monochrome_sprites()
            .into_iter()
            .map(|s| (s.bounds, s.color))
            .chain(
                window
                    .painted_subpixel_sprites()
                    .into_iter()
                    .map(|s| (s.bounds, s.color)),
            )
            .collect()
    })
}
fn text_color(cx: &mut VisualTestContext) -> Hsla {
    let sprites = text_sprites(cx);
    assert!(!sprites.is_empty(), "expected painted button text");
    let color = sprites[0].1;
    assert!(
        sprites.iter().all(|(_, painted)| *painted == color),
        "painted text uses more than one color: {sprites:?}"
    );
    color
}
fn frame_size(cx: &mut VisualTestContext) -> (f32, f32) {
    let frame = border(cx);
    let scale = cx.update(|window, _| window.scale_factor());
    (
        frame.bounds.size.width.0 / scale,
        frame.bounds.size.height.0 / scale,
    )
}
fn assert_label_inside(cx: &mut VisualTestContext) {
    let frame = border(cx);
    let sprites = text_sprites(cx);
    assert!(!sprites.is_empty(), "expected painted button text");
    assert!(
        sprites
            .iter()
            .all(|(bounds, _)| frame.bounds.contains(&bounds.center())),
        "text escaped button bounds"
    );
}
#[gpui::test]
fn basic_button_changes_surface_across_pointer_states_in_both_appearances(cx: &mut TestAppContext) {
    let mut rendering_cx = text_context(cx);
    let cx = &mut rendering_cx;
    cx.update(|cx| ColorScheme::set_override(Some(ColorScheme::Light), cx));
    let (_, cx) = cx.add_window_view(|_, cx| PreviewHost {
        child: cx.new(|_| BasicButton::new()),
    });
    let mut rest_surfaces = Vec::new();
    let mut rest_text = Vec::new();
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        cx.simulate_mouse_move(point(px(1.), px(100.)), None, Modifiers::default());
        draw(cx);
        assert_label_inside(cx);
        let rest = surface(cx);
        let text = text_color(cx);
        let (rest_width, rest_height) = frame_size(cx);
        let center = button_center(cx);
        cx.simulate_mouse_move(center, None, Modifiers::default());
        draw(cx);
        let hover = surface(cx);
        assert_ne!(hover, rest);
        cx.simulate_mouse_down(center, MouseButton::Left, Modifiers::default());
        draw(cx);
        let active = surface(cx);
        assert_ne!(active, hover);
        assert_ne!(active, rest);
        cx.simulate_mouse_up(center, MouseButton::Left, Modifiers::default());
        draw(cx);
        assert_eq!(surface(cx), hover);
        cx.simulate_mouse_move(point(px(1.), px(100.)), None, Modifiers::default());
        draw(cx);
        assert_eq!(surface(cx), rest);
        assert_eq!(text_color(cx), text);
        let (width, height) = frame_size(cx);
        assert_eq!(width, rest_width);
        assert_eq!(height, rest_height);
        rest_surfaces.push(rest);
        rest_text.push(text);
    }
    assert_ne!(rest_surfaces[0], rest_surfaces[1]);
    assert_ne!(rest_text[0], rest_text[1]);
}
#[gpui::test]
fn loading_retains_focus_ignores_reactivation_and_completes_at_four_seconds(
    cx: &mut TestAppContext,
) {
    let mut rendering_cx = text_context(cx);
    let cx = &mut rendering_cx;
    cx.update(|cx| ColorScheme::set_override(Some(ColorScheme::Light), cx));
    let (_, cx) = cx.add_window_view(|_, cx| PreviewHost {
        child: cx.new(|_| LoadingButton::new()),
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let enabled_border = border(cx).border_color;
    let enabled_text = text_color(cx);
    let enabled_surface = surface(cx);
    let (submit_width, submit_height) = frame_size(cx);
    let center = button_center(cx);
    cx.simulate_click(center, Modifiers::default());
    draw(cx);
    let (submitting_width, submitting_height) = frame_size(cx);
    assert!(submitting_width > submit_width);
    assert_eq!(submitting_height, submit_height);
    assert_ne!(border(cx).border_color, enabled_border);
    assert_ne!(text_color(cx), enabled_text);
    assert_eq!(surface(cx), enabled_surface);
    let focused = cx.update(|window, cx| window.focused(cx));
    assert!(focused.is_some());
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
    let disabled_border = border(cx).border_color;
    let disabled_text = text_color(cx);
    assert_ne!(disabled_text, enabled_text);
    let (dark_submitting_width, dark_submitting_height) = frame_size(cx);
    assert!(dark_submitting_width > submit_width);
    assert_eq!(dark_submitting_height, submit_height);
    let center = button_center(cx);
    cx.simulate_click(center, Modifiers::default());
    cx.simulate_key_press("enter");
    cx.simulate_key_press("space");
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(3999));
    draw(cx);
    assert_eq!(frame_size(cx).0, dark_submitting_width);
    cx.executor().advance_clock(Duration::from_millis(1));
    draw(cx);
    let (done_width, done_height) = frame_size(cx);
    assert!(done_width < dark_submitting_width);
    assert_eq!(done_height, dark_submitting_height);
    assert_ne!(border(cx).border_color, disabled_border);
    assert_ne!(text_color(cx), disabled_text);
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
}
#[gpui::test]
fn closing_a_loading_example_cancels_its_task(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| PreviewHost {
        child: cx.new(|_| LoadingButton::new()),
    });
    draw(cx);
    let center = button_center(cx);
    cx.simulate_click(center, Modifiers::default());
    draw(cx);
    drop(view);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
}
#[test]
fn displayed_sources_are_the_complete_compiled_preview_files() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/button/basic.rs")
    );
    assert_eq!(
        LOADING_SOURCE,
        include_str!("../src/previews/button/loading.rs")
    );
    for source in [BASIC_SOURCE, LOADING_SOURCE] {
        for forbidden in [
            "RenderingDemo",
            "Gallery",
            "PreviewTheme",
            "PageTheme",
            "demo_button",
            "crate::",
            "super::",
            "set_appearance",
            "debug_selector",
            "-example",
            "track_focus",
        ] {
            assert!(
                !view::source_without_public_icon_import(source).contains(forbidden),
                "Hidden gallery dependency: {forbidden}"
            );
        }
    }
}

#[gpui::test]
fn keyboard_focus_draws_one_outline_in_both_schemes(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, cx| PreviewHost {
        child: cx.new(|_| BasicButton::new()),
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    assert!(cx.update(|w, _| w.painted_shadows().is_empty()));
    cx.simulate_keystrokes("tab");
    cx.update(|window, cx| window.focus_next(cx));
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        let frame = border(cx);
        cx.update(|window, _| {
            let shadows = window.painted_shadows();
            assert_eq!(shadows.len(), 1);
            let shadow = shadows[0];
            assert_eq!(shadow.blur_radius.0, 0.);
            assert_eq!(shadow.color, frame.border_color);
            assert!(shadow.bounds.origin.x.0 < frame.bounds.origin.x.0);
            assert!(shadow.bounds.origin.y.0 < frame.bounds.origin.y.0);
            assert!(shadow.bounds.size.width.0 > frame.bounds.size.width.0);
            assert!(shadow.bounds.size.height.0 > frame.bounds.size.height.0);
        });
    }
    let center = button_center(cx);
    cx.simulate_click(center, Modifiers::default());
    draw(cx);
    assert!(
        cx.update(|w, _| w.painted_shadows().is_empty()),
        "pointer focus incorrectly shows the keyboard outline"
    );
}

#[test]
fn preview_constructors_need_no_gallery_or_focus_plumbing() {
    let _: fn() -> BasicButton = BasicButton::new;
    let _: fn() -> LoadingButton = LoadingButton::new;
    // The independent consumer is a dev dependency: normal gallery tests compile it.
    let _: fn() = kinu_button_consumer::run;
}

#[test]
fn public_icon_import_exception_keeps_other_host_dependencies_visible() {
    let source = "use crate::ui::icon::{Icon, IconName};\nuse crate::theme::Theme;\nuse super::Gallery;\ncrate::hidden();";
    let checked = view::source_without_public_icon_import(source);
    assert!(!checked.contains("use crate::ui::icon::{Icon, IconName};"));
    assert!(checked.contains("use crate::theme::Theme;"));
    assert!(checked.contains("super::Gallery"));
    assert!(checked.contains("crate::hidden"));
    for unapproved in [
        "use crate::ui::icon::*;",
        "use crate::ui::icon::{Icon, IconName, Hidden};",
        "use crate::ui::icon::Icon;",
    ] {
        assert!(view::source_without_public_icon_import(unapproved).contains("crate::"));
    }
}
