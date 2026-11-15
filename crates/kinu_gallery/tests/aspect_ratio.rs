use gpui::{Context, Entity, IntoElement, Render, TestAppContext, Window, div, prelude::*, px};
use kinu_gallery_components::aspect_ratio::AspectRatioPreview;

struct SizedPreview {
    width: f32,
    content: Entity<AspectRatioPreview>,
}
impl Render for SizedPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(self.width)).child(self.content.clone())
    }
}

#[gpui::test]
fn real_example_keeps_each_ratio_after_container_width_changes(cx: &mut TestAppContext) {
    cx.update(|cx| kinu_gallery::theme::install(cx).unwrap());
    let (view, cx) = cx.add_window_view(|_, cx| SizedPreview {
        width: 416.,
        content: cx.new(|_| AspectRatioPreview::new()),
    });
    for width in [416., 320.] {
        view.update(cx, |view, cx| {
            view.width = width;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let (quads, scale) = cx.update(|window, _| (window.painted_quads().to_vec(), window.scale_factor()));
        assert_eq!(quads.len(), 3);
        let column_width = (width - 32.) / 3.;
        for (quad, ratio) in quads.iter().zip([16. / 9., 1., 4. / 5.]) {
            assert!((quad.bounds.size.width.0 - column_width * scale).abs() <= 1.);
            assert!(
                (quad.bounds.size.height.0 - column_width / ratio * scale).abs() <= 1.,
                "width={width}, ratio={ratio}, bounds={:?}", quad.bounds,
            );
        }
    }
}
