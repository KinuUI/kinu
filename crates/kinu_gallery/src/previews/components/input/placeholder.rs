use crate::ui::input::Input;
use gpui::{Context, Render, SharedString, Window, div, prelude::*, px};

pub struct PlaceholderInputExample {
    value: SharedString,
}
impl PlaceholderInputExample {
    pub fn new() -> Self {
        Self { value: "".into() }
    }
}
impl Render for PlaceholderInputExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(320.)).child(
            Input::new("email", self.value.clone())
                .placeholder("Email")
                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                    this.value = value.clone();
                    cx.notify();
                })),
        )
    }
}
