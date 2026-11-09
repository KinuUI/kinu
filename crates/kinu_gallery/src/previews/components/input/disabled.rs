use crate::ui::input::Input;
use gpui::{Context, Render, SharedString, Window, div, prelude::*, px};

pub struct DisabledInputExample {
    value: SharedString,
}
impl DisabledInputExample {
    pub fn new() -> Self {
        Self {
            value: "ada@example.com".into(),
        }
    }
}
impl Render for DisabledInputExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(320.)).child(
            Input::new("email-disabled", self.value.clone())
                .placeholder("Email")
                .disabled(true)
                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                    this.value = value.clone();
                    cx.notify();
                })),
        )
    }
}
