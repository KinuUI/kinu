use crate::ui::input::Input;
use gpui::{Context, Render, SharedString, Window, div, prelude::*, px};

pub struct InvalidInputExample {
    value: SharedString,
}
impl InvalidInputExample {
    pub fn new() -> Self {
        Self {
            value: "not-an-email".into(),
        }
    }
}
impl Render for InvalidInputExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(320.)).child(
            Input::new("email-invalid", self.value.clone())
                .placeholder("Email")
                .invalid(true)
                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                    this.value = value.clone();
                    cx.notify();
                })),
        )
    }
}
