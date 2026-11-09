use gpui::{IntoElement, Orientation, prelude::*};
use kinu_ui::{Button, Separator, SeparatorKind, Toggle, Toolbar};

pub fn anatomy() -> impl IntoElement {
    Toolbar::new("formatting")
        .accessibility_label("Text formatting")
        .item(
            Toggle::new("bold", false)
                .accessibility_label("Bold")
                .child("Bold"),
        )
        .item(Separator::new(
            "separator",
            Orientation::Vertical,
            SeparatorKind::Semantic,
        ))
        .item(
            Button::new("clear")
                .accessibility_label("Clear formatting")
                .child("Clear"),
        )
}
