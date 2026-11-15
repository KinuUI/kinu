use crate::ui::input::Input;
use crate::ui::label::{LabelUsage, label};
use gpui::{Context, IntoElement, Render, Window, prelude::*, px};
use kinu_ui::Field;

pub struct DisabledLabelExample;
impl DisabledLabelExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for DisabledLabelExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Field::new(
            "disabled-field",
            Input::new("disabled-input", "")
                .placeholder("Disabled")
                .disabled(true),
        )
        .label(label("Disabled", LabelUsage::Default, true, window, cx))
        .disabled(true)
        .flex()
        .flex_col()
        .w_full()
        .gap(px(8.))
    }
}
