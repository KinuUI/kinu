use crate::theme::Theme;
use crate::ui::kbd::{Kbd, KbdGroup};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct KbdGroupExample;
impl KbdGroupExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for KbdGroupExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(theme.muted_foreground)
            .child("Use")
            .child(
                KbdGroup::new()
                    .child(Kbd::new().child("Ctrl + B"))
                    .child(Kbd::new().child("Ctrl + K")),
            )
            .child("to open the command palette")
    }
}
