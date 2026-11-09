use gpui::{IntoElement, prelude::*};
use kinu_ui::Button;

pub fn anatomy() -> impl IntoElement {
    Button::new("save")
        .accessibility_label("Save")
        .child("Save")
}
