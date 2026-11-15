use crate::ui::button::{Button, ButtonVariant};
use crate::ui::button_group::ButtonGroup;
use gpui::{IntoElement, ParentElement};

pub fn anatomy() -> impl IntoElement {
    ButtonGroup::new("group")
        .accessibility_label("Actions")
        .child(
            Button::new("first")
                .variant(ButtonVariant::Outline)
                .label("First"),
        )
        .child(
            Button::new("second")
                .variant(ButtonVariant::Outline)
                .label("Second"),
        )
}
