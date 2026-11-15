use crate::ui::button::Button;
use gpui::{Context, IntoElement, Render, Window};

pub struct FlowButtonAnatomy;

impl FlowButtonAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for FlowButtonAnatomy {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Button::new("save")
            .label("Save changes")
            .on_click(|_, _, _| {})
    }
}
