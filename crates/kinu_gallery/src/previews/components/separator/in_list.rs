use crate::theme::Theme;
use crate::ui::separator::Separator;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct InListSeparatorExample;
impl InListSeparatorExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for InListSeparatorExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let row = |label: &'static str, value: &'static str| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(label)
                .child(div().text_color(theme.muted_foreground).child(value))
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .font_family(theme.font_sans)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(theme.foreground)
            .child(row("Item 1", "Value 1"))
            .child(Separator::new("first-second-separator"))
            .child(row("Item 2", "Value 2"))
            .child(Separator::new("second-third-separator"))
            .child(row("Item 3", "Value 3"))
    }
}
