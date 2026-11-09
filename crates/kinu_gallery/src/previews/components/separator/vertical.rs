use crate::theme::Theme;
use crate::ui::separator::Separator;
use gpui::{Context, IntoElement, Orientation, Render, Window, div, prelude::*, px};

pub struct VerticalSeparatorExample;
impl VerticalSeparatorExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for VerticalSeparatorExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        div()
            .flex()
            .h(px(20.))
            .items_center()
            .gap(px(16.))
            .font_family(theme.font_sans)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(theme.foreground)
            .child("Blog")
            .child(Separator::new("blog-docs-separator").orientation(Orientation::Vertical))
            .child("Docs")
            .child(Separator::new("docs-source-separator").orientation(Orientation::Vertical))
            .child("Source")
    }
}
