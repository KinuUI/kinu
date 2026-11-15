use crate::theme::Theme;
use crate::ui::utils::presentation::{ComponentTheme, TextRole};
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::hover_card::HoverCard;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use std::time::Duration;

pub struct BasicHoverCardExample {
    open: bool,
}
impl BasicHoverCardExample {
    pub fn new() -> Self {
        Self { open: false }
    }
}
impl Render for BasicHoverCardExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let tokens = ComponentTheme::current(cx);
        let subtitle = TextRole::Subtitle.metrics(tokens.size, &tokens);
        let caption = TextRole::Caption.metrics(tokens.size, &tokens);
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        HoverCard::new(
            "nextjs",
            self.open,
            Button::new("hover-here")
                .variant(ButtonVariant::Link)
                .label("Hover Here"),
        )
        .open_delay(Duration::from_millis(10))
        .close_delay(Duration::from_millis(100))
        .flex()
        .w(px(256.))
        .flex_col()
        .gap(px(2.))
        .child(div().text_size(px(subtitle.size)).line_height(px(subtitle.line_height)).font_variations(tokens.typography.semibold.variations()).child("@nextjs"))
        .child(div().child("The React Framework – created and maintained by @vercel."))
        .child(
            div()
                .mt(px(4.))
                .text_size(px(caption.size))
                .line_height(px(caption.line_height))
                .text_color(theme.muted_foreground)
                .child("Joined December 2021"),
        )
        .on_open_change(move |open, _, window, cx| change(&open, window, cx))
    }
}
