use crate::ui::radio_group::{RadioGroup, RadioItem};
use gpui::{Context, IntoElement, Render, Window};

pub struct DisabledRadioGroupPreview;
impl DisabledRadioGroupPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for DisabledRadioGroupPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        RadioGroup::new("disabled-frequency", Some(0_u8))
            .disabled(true)
            .accessibility_label("Notification frequency")
            .item(RadioItem::new("disabled-option-a", 0, "Option A"))
            .item(RadioItem::new("disabled-option-b", 1, "Option B"))
            .item(RadioItem::new("disabled-option-c", 2, "Option C"))
    }
}
