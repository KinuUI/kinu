use crate::theme::Theme;
use crate::ui::utils::shimmer::Shimmer;
use gpui::{Context, Render, Window, px, prelude::*};

pub struct DurationShimmerPreview;
impl DurationShimmerPreview {
    pub fn new() -> Self { Self }
}
impl Render for DurationShimmerPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        Shimmer::new("shimmer-duration", "Generating response…")
            .font_family(theme.font_sans).text_size(px(14.)).line_height(px(20.))
            .text_color(theme.muted_foreground).duration(std::time::Duration::from_secs(1))
    }
}
