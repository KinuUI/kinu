use crate::ui::switch::Switch;
use gpui::{Context, IntoElement, Render, Window};

pub struct SwitchReadOnlyPreview {
    checked: bool,
}
impl SwitchReadOnlyPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { checked: true }
    }
}
impl Render for SwitchReadOnlyPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Switch::new("notifications", self.checked)
            .label("Read-only option")
            .read_only(true)
            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                this.checked = *checked;
                cx.notify();
            }))
    }
}
