use crate::ui::radio_group::{RadioGroup, RadioItem};
use gpui::{Context, IntoElement, Render, Window};

pub struct FlowRadioGroupAnatomy {
    selected: u8,
}

pub fn anatomy(_: &mut Context<FlowRadioGroupAnatomy>) -> FlowRadioGroupAnatomy {
    FlowRadioGroupAnatomy { selected: 0 }
}

impl Render for FlowRadioGroupAnatomy {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        RadioGroup::new("notification-frequency", Some(self.selected))
            .accessibility_label("Notification frequency")
            .item(RadioItem::new("option-a", 0, "Option A"))
            .item(RadioItem::new("option-b", 1, "Option B"))
            .item(RadioItem::new("option-c", 2, "Option C"))
            .on_change(cx.listener(|this, value: &u8, _, cx| {
                this.selected = *value;
                cx.notify();
            }))
    }
}
