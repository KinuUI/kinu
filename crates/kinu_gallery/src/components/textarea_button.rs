use crate::ui::button::Button;
use crate::ui::textarea::Textarea;
use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
pub struct TextareaButtonPreview {
    value: SharedString,
}
impl TextareaButtonPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for TextareaButtonPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w_full()
            .max_w(px(384.))
            .child(
                Textarea::new("message", self.value.clone())
                    .placeholder("Type your message here.")
                    .accessibility_label("Message")
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.value = value.clone();
                        cx.notify();
                    })),
            )
            .child(Button::new("send-message").label("Send message").w_full())
    }
}
