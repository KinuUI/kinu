use crate::ui::checkbox::Checkbox;
use crate::ui::label::{LabelUsage, label};
use gpui::{App, IntoElement, Window, prelude::*, px};
use kinu_ui::{CheckState, Field};

pub fn anatomy(window: &mut Window, cx: &mut App) -> impl IntoElement {
    Field::new("terms-field", Checkbox::new("terms", CheckState::Unchecked))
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
        .gap(px(8.))
}
