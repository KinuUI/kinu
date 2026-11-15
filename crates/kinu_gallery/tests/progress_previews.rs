use gpui::{Render, TestAppContext, VisualTestContext};
use kinu_gallery::previews::progress::BASIC_SOURCE;
use kinu_ui::ColorScheme;
use std::time::Duration;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host};

trait ProgressValue: Render {
    fn progress(&self) -> (f64, bool);
}
mod basic_example {
    include!("../src/previews/progress/basic.rs");
    impl super::ProgressValue for BasicProgress {
        fn progress(&self) -> (f64, bool) {
            (self.value, self.task.is_some())
        }
    }
}
fn value<V: ProgressValue>(entity: &gpui::Entity<V>, cx: &mut VisualTestContext) -> (f64, bool) {
    entity.read_with(cx, |example, _| example.progress())
}
fn bar(cx: &mut VisualTestContext, lightness: f64) -> gpui::Quad {
    let color: gpui::Hsla = gpui::Oklcha::new(lightness, 0., 0., 1.).into();
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .find(|quad| {
                quad.bounds.size.height.0 == 4. * scale && quad.background.as_solid() == Some(color)
            })
            .expect("Progress bar fill")
    })
}
#[test]
fn displayed_source_and_anatomy_compile_as_independent_files() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/progress/basic.rs")
    );
    let _: fn() -> kinu_button_consumer::progress_basic::BasicProgress =
        kinu_button_consumer::progress_basic::BasicProgress::new;
    let _ = kinu_button_consumer::progress_anatomy::anatomy();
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
            !view::source_without_public_icon_import(BASIC_SOURCE).contains(forbidden),
            "Unexpected host dependency: {forbidden}"
        );
    }
    assert!(BASIC_SOURCE.contains("impl Render for"));
    assert!(BASIC_SOURCE.contains("pub fn new() -> Self"));
}
#[gpui::test]
fn initial_range_width_and_colors_follow_the_color_scheme(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, basic_example::BasicProgress::new);
    for (scheme, foreground, track) in [
        (ColorScheme::Light, 0.145, 0.922),
        (ColorScheme::Dark, 1., 0.269),
    ] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        assert_eq!(value(&entity, cx), (20., true));
        let scale = cx.update(|window, _| window.scale_factor());
        let track = bar(cx, track);
        let indicator = bar(cx, foreground);
        assert_eq!(track.bounds.size.width.0, 240. * scale);
        assert_eq!(indicator.bounds.size.width.0, 48. * scale);
        assert_eq!(track.bounds.origin, indicator.bounds.origin);
        assert_eq!(track.bounds.origin.y.0, 28. * scale);
        cx.update(|window, cx| {
            window.focus_next(cx);
            assert!(window.focused(cx).is_none());
        });
    }
}
#[gpui::test]
fn timer_advances_the_value_animates_width_and_stops_at_completion(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, basic_example::BasicProgress::new);
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(999));
    draw(cx);
    assert_eq!(value(&entity, cx), (20., true));
    cx.executor().advance_clock(Duration::from_millis(1));
    draw(cx);
    assert_eq!(value(&entity, cx), (45., true));
    let scale = cx.update(|window, _| window.scale_factor());
    assert_eq!(bar(cx, 0.145).bounds.size.width.0, 48. * scale);
    cx.executor().advance_clock(Duration::from_millis(250));
    draw(cx);
    let middle = bar(cx, 0.145).bounds.size.width.0;
    assert!(middle > 48. * scale && middle < 108. * scale);
    cx.executor().advance_clock(Duration::from_millis(250));
    draw(cx);
    assert_eq!(bar(cx, 0.145).bounds.size.width.0, 108. * scale);
    cx.update(|_, cx| ColorScheme::set_override(Some(ColorScheme::Dark), cx));
    draw(cx);
    assert_eq!(value(&entity, cx), (45., true));
    for (elapsed, expected) in [(500, 70.), (1000, 95.), (1000, 100.)] {
        cx.executor().advance_clock(Duration::from_millis(elapsed));
        draw(cx);
        assert_eq!(value(&entity, cx).0, expected);
    }
    assert_eq!(value(&entity, cx), (100., false));
    cx.executor().advance_clock(Duration::from_secs(5));
    draw(cx);
    assert_eq!(value(&entity, cx), (100., false));
    assert_eq!(bar(cx, 1.).bounds.size.width.0, 240. * scale);
}
#[gpui::test]
fn removing_the_example_cancels_its_pending_task(cx: &mut TestAppContext) {
    let (entity, cx) = host(cx, basic_example::BasicProgress::new);
    draw(cx);
    assert_eq!(value(&entity, cx), (20., true));
    let weak = entity.downgrade();
    drop(entity);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert!(weak.upgrade().is_none());
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
}
