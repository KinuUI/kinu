use crate::theme::Theme;
use crate::ui::utils::scroll_fade::scroll_fade;
use gpui::{Axis, Context, Render, Window, div, px, prelude::*};
use kinu_ui::{ScrollArea, ScrollAreaAxes, ScrollAreaViewport};

pub struct HorizontalScrollFadePreview;
impl HorizontalScrollFadePreview {
    pub fn new() -> Self { Self }
}
impl Render for HorizontalScrollFadePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let rows = (1..=12).map(|index| {
                div().flex_none().flex().items_center().w(px(112.)).h(px(64.)).px_3()
                    .rounded_lg().bg(theme.muted)
                    .child(format!("Item {index}"))
            });
        let viewport = ScrollAreaViewport::new().flex().gap_2().p(px(6.))
            .axes(ScrollAreaAxes::Horizontal)
            .accessibility_label("Items")
            .scroll_fade(scroll_fade(Axis::Horizontal))
            .children(rows);
        ScrollArea::new("utility-scroll-fade-horizontal", viewport)
            .w_full().h(px(100.))
            .border_1().border_color(theme.border).rounded_xl()
            .font_family(theme.font_sans).text_size(px(14.)).line_height(px(20.))
            .text_color(theme.foreground)
    }
}
