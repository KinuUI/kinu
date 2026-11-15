use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, StyledText,
    TestAppContext, VisualTestContext, Window, div, px,
};
use kinu_gallery_components::ui::utils::shimmer::Shimmer;
use std::time::Duration;

#[path = "support/view.rs"]
mod view;

const TEXT: &str = "Generating a detailed response with native wrapping.";

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

struct LayoutProbe { shimmer: bool }
impl Render for LayoutProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let child = if self.shimmer {
            Shimmer::new("wrapped", TEXT).into_any_element()
        } else {
            div().child(StyledText::new(TEXT)).into_any_element()
        };
        div().debug_selector(|| "wrapped-text-layout".into()).w(px(124.)).text_size(px(18.)).line_height(px(27.))
            .text_color(gpui::hsla(0.6, 0.5, 0.4, 0.45))
            .child(child)
    }
}

fn text_ax_values(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, _| {
        let tree: serde_json::Value = serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        tree["nodes"].as_object().unwrap().values()
            .filter(|node| node["aria"]["value"] == TEXT).count()
    })
}

#[gpui::test]
fn shimmer_preserves_native_wrapping_line_height_and_accessible_text(cx: &mut TestAppContext) {
    // The default TestPlatform uses NoopTextSystem and emits no raster glyphs.
    // Reuse the existing button/input preview raster test adapter for sprite assertions.
    let mut rendering_cx = view::text_context(cx);
    let cx = &mut rendering_cx;
    cx.update(|cx| kinu_gallery::theme::install(cx).unwrap());
    let (view, cx) = cx.add_window_view(|_, _| LayoutProbe { shimmer: false });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    let normal = cx.debug_bounds("wrapped-text-layout").expect("native wrapping container");
    let normal_ax_values = text_ax_values(cx);
    assert!(normal.size.height >= px(54.), "the reference text must actually wrap");
    view.update(cx, |view, cx| { view.shimmer = true; cx.notify(); });
    draw(cx);
    assert_eq!(cx.debug_bounds("wrapped-text-layout").unwrap(), normal, "shimmer must preserve native text layout, not reshape a fixed-height line");
    // StyledText has no element ID or AX role, so ordinary styled text contributes no AX node.
    // Shimmer must preserve this native behavior rather than inventing an accessible label.
    assert_eq!(text_ax_values(cx), normal_ax_values);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    assert_eq!(cx.debug_bounds("wrapped-text-layout").unwrap(), normal);
    assert_eq!(text_ax_values(cx), normal_ax_values);
    cx.update(|window, _| {
        let colors = window.painted_monochrome_sprites().into_iter().map(|glyph| glyph.color)
            .chain(window.painted_subpixel_sprites().into_iter().map(|glyph| glyph.color)).collect::<Vec<_>>();
        assert!(!colors.is_empty(), "reduced-motion text must remain visible");
        assert!(colors.iter().all(|color| (color.a - 0.45).abs() < 0.00001),
            "ordinary text must retain currentColor alpha exactly once");
    });
}

struct FrameProbe { enabled: bool, offscreen: bool, once: bool }
impl Render for FrameProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(220.)).h(px(70.)).overflow_hidden().child(
            div().mt(px(if self.offscreen { 1000. } else { 0. })).child(
                Shimmer::new("frame-demand", "Generating response…")
                    .duration(Duration::from_millis(10)).enabled(self.enabled).once(self.once)
                    .text_size(px(16.)).line_height(px(24.))
            )
        )
    }
}

fn settle_frame_requests(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.update(|window, cx| { window.simulate_next_frame(cx); });
        draw(cx);
    }
}
fn assert_idle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0,
            "a static or clipped shimmer must not keep scheduling animation frames");
        draw(cx);
    }
}

#[gpui::test]
fn shimmer_requests_frames_only_while_visible_enabled_and_in_motion(cx: &mut TestAppContext) {
    cx.update(|cx| kinu_gallery::theme::install(cx).unwrap());
    let (view, cx) = cx.add_window_view(|_, _| FrameProbe { enabled: true, offscreen: false, once: false });
    draw(cx);
    assert!(cx.update(|window, cx| window.simulate_next_frame(cx)) > 0);
    draw(cx);
    view.update(cx, |view, cx| { view.offscreen = true; cx.notify(); });
    draw(cx); settle_frame_requests(cx); assert_idle(cx);
    view.update(cx, |view, cx| { view.offscreen = false; view.enabled = false; cx.notify(); });
    draw(cx); settle_frame_requests(cx); assert_idle(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |view, cx| { view.enabled = true; cx.notify(); });
    draw(cx); settle_frame_requests(cx); assert_idle(cx);
}

#[gpui::test]
fn shimmer_once_releases_its_frame_request_after_the_single_sweep(cx: &mut TestAppContext) {
    cx.update(|cx| kinu_gallery::theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| FrameProbe { enabled: true, offscreen: false, once: true });
    draw(cx);
    assert!(cx.update(|window, cx| window.simulate_next_frame(cx)) > 0);
    // Unsynchronized GPUI AnimationElement uses std::time::Instant, not the test executor clock.
    std::thread::sleep(Duration::from_millis(20));
    draw(cx); settle_frame_requests(cx); assert_idle(cx);
}
