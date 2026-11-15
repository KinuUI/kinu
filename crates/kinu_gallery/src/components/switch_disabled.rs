use crate::ui::switch::Switch;
use gpui::{Context, IntoElement, Render, Window};

pub struct SwitchDisabledPreview {
    checked: bool,
}
impl SwitchDisabledPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { checked: false }
    }
}
impl Render for SwitchDisabledPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Switch::new("notifications", self.checked)
            .label("Disabled option")
            .disabled(true)
            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                this.checked = *checked;
                cx.notify();
            }))
    }
}
