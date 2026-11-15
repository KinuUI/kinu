use crate::theme::Theme;
use crate::ui::utils::scroll_fade::scroll_fade;
use gpui::{Axis, Context, Render, Window, div, px, prelude::*};
use kinu_ui::{ScrollArea, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};

pub struct ShortScrollFadePreview;
impl ShortScrollFadePreview {
    pub fn new() -> Self { Self }
}
impl Render for ShortScrollFadePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let content = ScrollAreaContent::new().flex().flex_col().gap_2().p(px(6.))
            .children((1..=3).map(|index| {
                div().flex_none().flex().items_center().w_full().h(px(40.)).px_3()
                    .rounded_lg().bg(theme.muted)
                    .child(format!("Item {index}"))
            }));
        let viewport = ScrollAreaViewport::new()
            .axes(ScrollAreaAxes::Vertical)
            .accessibility_label("Items")
            .scroll_fade(scroll_fade(Axis::Vertical))
            .child(content);
        ScrollArea::new("utility-scroll-fade-short", viewport)
            .w_full().h(px(248.))
            .border_1().border_color(theme.border).rounded_xl()
            .font_family(theme.font_sans).text_size(px(14.)).line_height(px(20.))
            .text_color(theme.foreground)
    }
}
