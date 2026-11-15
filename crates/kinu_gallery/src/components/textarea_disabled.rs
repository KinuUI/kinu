use crate::ui::textarea::Textarea;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};

pub struct TextareaDisabledPreview {
    value: SharedString,
}
impl TextareaDisabledPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for TextareaDisabledPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Textarea::new("message", self.value.clone())
            .placeholder("Comments are closed.")
            .accessibility_label("Comment")
            .disabled(true)
            .max_w(px(384.))
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }))
    }
}
