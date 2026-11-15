use crate::ui::checkbox::Checkbox;
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::CheckState;

pub struct FlowCheckboxAnatomy {
    value: CheckState,
}
impl FlowCheckboxAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            value: CheckState::Unchecked,
        }
    }
}
impl Render for FlowCheckboxAnatomy {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Checkbox::new("notifications", self.value)
            .accessibility_label("Notifications")
            .on_change(cx.listener(|this, value: &CheckState, _, cx| {
                this.value = *value;
                cx.notify();
            }))
    }
}
