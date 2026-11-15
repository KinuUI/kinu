use crate::ui::input::Input;
use gpui::{Context, IntoElement, Render, SharedString, Styled, Window, px};

pub struct InputDisabledPreview {
    value: SharedString,
}
impl InputDisabledPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for InputDisabledPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Input::new("email", self.value.clone())
            .placeholder("Read-only workspace")
            .accessibility_label("Email")
            .disabled(true)
            .max_w(px(320.))
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.value = value.clone();
                cx.notify();
            }))
    }
}
