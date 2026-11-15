pub use kinu_gallery_theme as theme;
pub use kinu_gallery_components::ui::spinner;
use crate::spinner::Spinner;
use gpui::{Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px};

struct Probe {
    custom: bool,
}
impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let spinner = Spinner::new("spinner");
        if self.custom {
            div().child(spinner.size(px(32.)).text_color(gpui::red()))
        } else {
            div().child(spinner)
        }
    }
}
#[gpui::test]
fn spinner_uses_the_default_size_and_allows_source_owned_size_and_color(cx: &mut TestAppContext) {
    cx.update(|cx| crate::theme::install(cx).unwrap());
    for custom in [false, true] {
        let (_, cx) = cx.add_window_view(|_, _| Probe { custom });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let sprites = window.painted_monochrome_sprites();
            let icon = sprites.first().expect("spinner SVG");
            let expected = if custom { 32. } else { 16. };
            assert_eq!(icon.bounds.size.width.0 / window.scale_factor(), expected);
            assert_eq!(icon.bounds.size.height.0 / window.scale_factor(), expected);
            if custom {
                assert_eq!(icon.color, gpui::red());
            }
        });
    }
}
#[gpui::test]
fn spinner_rotates_on_its_real_one_second_clock_and_respects_reduced_motion(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| crate::theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Probe { custom: false });
    let first_before = std::time::Instant::now();
    let first = cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
        window
            .painted_monochrome_sprites()
            .first()
            .expect("spinner SVG")
            .transformation
            .rotation_scale
    });
    let first_after = std::time::Instant::now();
    // Unsynchronized GPUI animations read Instant, independently of the test executor clock.
    std::thread::sleep(std::time::Duration::from_millis(20));
    let second_before = std::time::Instant::now();
    let second = cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
        window
            .painted_monochrome_sprites()
            .first()
            .expect("spinner SVG")
            .transformation
            .rotation_scale
    });
    let second_after = std::time::Instant::now();
    let cosine = second[0][0] * first[0][0] + second[0][1] * first[0][1];
    let sine = second[0][1] * first[0][0] - second[0][0] * first[0][1];
    let angle = sine.atan2(cosine).abs();
    let minimum = second_before.duration_since(first_after).as_secs_f32() * std::f32::consts::TAU;
    let maximum = second_after.duration_since(first_before).as_secs_f32() * std::f32::consts::TAU;
    assert!(
        angle >= minimum - 0.00001 && angle <= maximum + 0.00001,
        "one-second linear rotation: first={first:?}, second={second:?}, angle={angle}, expected={minimum}..={maximum}"
    );
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
        assert_eq!(
            window.simulate_next_frame(cx),
            0,
            "reduced motion must not schedule continuous frames"
        );
    });
}
#[gpui::test]
fn spinner_exposes_status_and_an_accessible_loading_name(cx: &mut TestAppContext) {
    cx.update(|cx| crate::theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Probe { custom: false });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let tree: serde_json::Value =
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        assert!(
            tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .any(|node| node["aria"]["role"] == "Status" && node["aria"]["label"] == "Loading")
        );
    });
}
