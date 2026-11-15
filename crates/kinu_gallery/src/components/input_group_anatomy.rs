use crate::ui::input_group::{InputField, InputGroup};
use gpui::{Context, IntoElement, Render, SharedString, Window};

pub struct FlowInputGroupAnatomy {
    value: SharedString,
}
impl FlowInputGroupAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { value: "".into() }
    }
}
impl Render for FlowInputGroupAnatomy {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        InputGroup::new("profile").field(
            InputField::new("name", "Name", self.value.clone()).on_change(cx.listener(
                |this, value: &SharedString, _, cx| {
                    this.value = value.clone();
                    cx.notify();
                },
            )),
        )
    }
}
