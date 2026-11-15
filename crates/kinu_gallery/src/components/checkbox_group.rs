use crate::ui::checkbox_group::{checkbox_group, checkbox_item};
use gpui::{Context, IntoElement, Render, Window};

pub struct CheckboxGroupPreview {
    selected: Vec<u8>,
}

impl CheckboxGroupPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { selected: vec![0] }
    }
}

impl Render for CheckboxGroupPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        checkbox_group("fruit", self.selected.clone(), cx)
            .accessibility_label("Fruit")
            .item(checkbox_item("apples", 0, "Apples", cx))
            .item(checkbox_item("bananas", 1, "Bananas", cx))
            .item(checkbox_item("cherries", 2, "Cherries", cx))
            .item(checkbox_item("dates", 3, "Dates", cx))
            .on_change(cx.listener(|this, values: &Vec<u8>, _, cx| {
                this.selected = values.clone();
                cx.notify();
            }))
    }
}
