use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::button_group::{ButtonGroup, ButtonGroupSeparator};
use gpui::{Context, IntoElement, ParentElement, Render, Window};

pub struct SeparatorButtonGroupExample;
impl SeparatorButtonGroupExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for SeparatorButtonGroupExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ButtonGroup::new("clipboard")
            .accessibility_label("Clipboard actions")
            .child(
                Button::new("copy")
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Sm)
                    .label("Copy"),
            )
            .child(ButtonGroupSeparator::new("separator"))
            .child(
                Button::new("paste")
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Sm)
                    .label("Paste"),
            )
    }
}
