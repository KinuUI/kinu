use crate::ui::checkbox::Checkbox;
use crate::ui::label::{LabelUsage, label};
use gpui::{Context, IntoElement, Render, Window, prelude::*, px};
use kinu_ui::{CheckState, Field};

pub struct BasicLabelExample {
    checked: CheckState,
}
impl BasicLabelExample {
    pub fn new() -> Self {
        Self {
            checked: CheckState::Unchecked,
        }
    }
}
impl Render for BasicLabelExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Field::new(
            "terms-field",
            Checkbox::new("terms", self.checked).on_change(cx.listener(
                |this, value: &CheckState, _, cx| {
                    this.checked = *value;
                    cx.notify();
                },
            )),
        )
        .label(label(
            "Accept terms and conditions",
            LabelUsage::Choice,
            false,
            window,
            cx,
        ))
        .flex()
        .flex_row_reverse()
        .justify_start()
        .items_center()
        .w_auto()
        .flex_none()
        .gap(px(8.))
    }
}
