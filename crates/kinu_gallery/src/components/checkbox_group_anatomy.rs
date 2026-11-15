use crate::ui::checkbox_group::{checkbox_group, checkbox_item};
use gpui::{Context, IntoElement, Render, Window};

pub struct FlowCheckboxGroupAnatomy {
    selected: Vec<u8>,
}

pub fn anatomy(_: &mut Context<FlowCheckboxGroupAnatomy>) -> FlowCheckboxGroupAnatomy {
    FlowCheckboxGroupAnatomy { selected: vec![0] }
}

impl Render for FlowCheckboxGroupAnatomy {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        checkbox_group("options", self.selected.clone(), cx)
            .accessibility_label("Options")
            .item(checkbox_item("first", 0, "First option", cx))
            .item(checkbox_item("second", 1, "Second option", cx))
            .on_change(cx.listener(|this, values: &Vec<u8>, _, cx| {
                this.selected = values.clone();
                cx.notify();
            }))
    }
}
