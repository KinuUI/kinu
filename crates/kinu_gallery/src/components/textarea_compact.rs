use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use crate::ui::textarea::Textarea;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};

pub struct TextareaCompactPreview {
    value: SharedString,
}
impl TextareaCompactPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for TextareaCompactPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Compact;
        Textarea::new("message", self.value.clone())
            .tokens(tokens.clone())
            .placeholder("Type your message here.")
            .accessibility_label("Message")
            .max_w(px(384.))
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }))
    }
}
