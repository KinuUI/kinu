use crate::theme::Theme;
use crate::ui::aspect_ratio::aspect_ratio;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct AspectRatioPreview;
impl AspectRatioPreview {
    pub fn new() -> Self {
        Self
    }
}
impl Render for AspectRatioPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let radius = theme.radius_lg();
        div()
            .w_full()
            .grid()
            .grid_cols(3)
            .items_start()
            .gap_4()
            .font_family(theme.font_sans)
            .text_color(theme.muted_foreground)
            .children([(16. / 9., "16:9"), (1., "1:1"), (4. / 5., "4:5")].into_iter().map(|(ratio, label)| {
                aspect_ratio(ratio)
                    .w_full()
                    .min_w_0()
                    .rounded(px(radius))
                    .bg(theme.muted)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(label)
            }))
    }
}
