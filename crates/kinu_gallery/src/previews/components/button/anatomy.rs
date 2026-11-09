use crate::ui::button::{Button, ButtonVariant};
use gpui::{IntoElement, prelude::*};

pub fn anatomy() -> impl IntoElement {
    Button::new("save")
        .variant(ButtonVariant::Outline)
        .child("Save")
}
