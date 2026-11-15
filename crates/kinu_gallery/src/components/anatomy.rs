use crate::ui::switch::Switch;
use gpui::{Context, IntoElement, Render, Window};

pub struct FlowSwitchAnatomy {
    checked: bool,
}
impl FlowSwitchAnatomy {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { checked: false }
    }
}
impl Render for FlowSwitchAnatomy {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Switch::new("notifications", self.checked)
            .label("Notifications")
            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                this.checked = *checked;
                cx.notify();
            }))
    }
}
