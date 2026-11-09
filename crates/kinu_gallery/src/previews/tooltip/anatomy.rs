use gpui::{IntoElement, ParentElement, div};
use kinu_ui::{Button, Tooltip};

pub fn anatomy() -> impl IntoElement {
    Tooltip::new("tooltip", false)
        .trigger(
            Button::new("trigger")
                .accessibility_label("Bold")
                .child("B"),
        )
        .content(div().child("Bold"))
        .description("Bold")
}
