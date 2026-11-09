use gpui::{Context, Hsla, IntoElement, Oklcha, Render, SharedString, Window, prelude::*, px};
use kinu_ui::{ColorScheme, Field, FieldLabel, Input};

pub struct BasicInput {
    value: SharedString,
}
impl BasicInput {
    pub fn new() -> Self {
        Self { value: "".into() }
    }
}
impl Render for BasicInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let background: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let placeholder: Hsla = Oklcha::new(if dark { 0.708 } else { 0.556 }, 0., 0., 1.).into();
        Field::new(
            "name-field",
            Input::new("name", self.value.clone())
                .placeholder("e.g. Colm Tuite")
                .placeholder_color(placeholder)
                .caret_color(foreground)
                .w(px(160.))
                .h(px(32.))
                .px(px(8.))
                .border_1()
                .border_color(foreground)
                .rounded_none()
                .bg(background)
                .text_color(foreground)
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::NORMAL)
                .focus(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(-1.))
                        .outline_color(foreground)
                })
                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                    this.value = value.clone();
                    cx.notify();
                })),
        )
        .label(FieldLabel::new("Name"))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(4.))
        .text_size(px(14.))
        .line_height(px(20.))
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(foreground)
    }
}
