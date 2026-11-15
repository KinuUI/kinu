use crate::ui::input::Input;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};

pub struct InputReadOnlyPreview {
    value: SharedString,
}
impl InputReadOnlyPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            value: "Read-only workspace".into(),
        }
    }
}
impl Render for InputReadOnlyPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Input::new("email", self.value.clone())
            .placeholder("")
            .accessibility_label("Email")
            .read_only(true)
            .max_w(px(320.))
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }))
    }
}
