use crate::ui::button::{Button, ButtonVariant};
use crate::ui::button_group::ButtonGroup;
use gpui::{Context, IntoElement, ParentElement, Render, Window};

pub struct BasicButtonGroupExample;
impl BasicButtonGroupExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicButtonGroupExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ButtonGroup::new("actions")
            .accessibility_label("Actions")
            .child(
                Button::new("button")
                    .variant(ButtonVariant::Outline)
                    .label("Button"),
            )
            .child(
                Button::new("another")
                    .variant(ButtonVariant::Outline)
                    .label("Another Button"),
            )
    }
}
