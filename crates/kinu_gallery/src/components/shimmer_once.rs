use crate::theme::Theme;
use crate::ui::utils::shimmer::Shimmer;
use gpui::{Context, Render, Window, px, prelude::*};

pub struct OnceShimmerPreview;
impl OnceShimmerPreview {
    pub fn new() -> Self { Self }
}
impl Render for OnceShimmerPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        Shimmer::new("shimmer-once", "Generating response…")
            .font_family(theme.font_sans).text_size(px(14.)).line_height(px(20.))
            .text_color(theme.muted_foreground).once(true).duration(std::time::Duration::from_millis(1100))
    }
}
