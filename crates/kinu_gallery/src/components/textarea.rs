use crate::ui::textarea::Textarea;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};

pub struct TextareaPreview {
    value: SharedString,
}
impl TextareaPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for TextareaPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Textarea::new("message", self.value.clone())
            .placeholder("Type your message here.")
            .accessibility_label("Message")
            .max_w(px(384.))
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }))
    }
}
