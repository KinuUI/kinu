use crate::ui::input::Input;
use crate::ui::label::{LabelUsage, label};
use gpui::{Context, IntoElement, Render, Window, prelude::*, px};
use kinu_ui::Field;

pub struct InputLabelExample {
    value: String,
}
impl InputLabelExample {
    pub fn new() -> Self {
        Self {
            value: String::new(),
        }
    }
}
impl Render for InputLabelExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Field::new(
            "username-field",
            Input::new("username", self.value.clone())
                .placeholder("Username")
                .on_change(cx.listener(|this, value: &gpui::SharedString, _, cx| {
                    this.value = value.to_string();
                    cx.notify();
                })),
        )
        .label(label("Username", LabelUsage::Default, false, window, cx))
        .flex()
        .flex_col()
        .w_full()
        .gap(px(8.))
    }
}
