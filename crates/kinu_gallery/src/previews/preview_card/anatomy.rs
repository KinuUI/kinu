use gpui::{IntoElement, ParentElement, div};
use kinu_ui::{Button, PreviewCard};

pub fn anatomy() -> impl IntoElement {
    PreviewCard::new("preview", false)
        .trigger(
            Button::new("trigger")
                .accessibility_label("Typography")
                .child("Typography"),
        )
        .content(div().child("A supplementary destination preview."))
}
