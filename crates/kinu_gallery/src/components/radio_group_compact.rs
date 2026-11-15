use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use crate::ui::radio_group::{RadioGroup, RadioItem};
use gpui::{Context, IntoElement, Render, Window};

pub struct CompactRadioGroupPreview {
    selected: u8,
}
impl CompactRadioGroupPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { selected: 0 }
    }
}
impl Render for CompactRadioGroupPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Compact;
        RadioGroup::new("compact-frequency", Some(self.selected))
            .tokens(tokens.clone())
            .accessibility_label("Notification frequency")
            .item(RadioItem::new("compact-option-a", 0, "Option A"))
            .item(RadioItem::new("compact-option-b", 1, "Option B"))
            .item(RadioItem::new("compact-option-c", 2, "Option C"))
            .on_change(cx.listener(|this, value: &u8, _, cx| {
                this.selected = *value;
                cx.notify();
            }))
    }
}
