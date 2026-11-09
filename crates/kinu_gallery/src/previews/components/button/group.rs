use crate::ui::button::{Button, ButtonVariant};
use crate::ui::button_group::ButtonGroup;
use gpui::{Context, Window, prelude::*};

#[derive(Default)]
pub struct ButtonGroupExample;
impl ButtonGroupExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ButtonGroupExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ButtonGroup::new("actions")
            .child(
                Button::new("first")
                    .variant(ButtonVariant::Outline)
                    .child(gpui::text!("Button")),
            )
            .child(
                Button::new("second")
                    .variant(ButtonVariant::Outline)
                    .child(gpui::text!("Another Button")),
            )
    }
}
