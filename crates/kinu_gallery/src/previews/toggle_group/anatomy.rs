use gpui::{IntoElement, prelude::*};
use kinu_ui::{Selection, ToggleGroup, ToggleGroupItem};

pub fn anatomy() -> impl IntoElement {
    ToggleGroup::new("format", Selection::Multiple(vec!["bold"]))
        .accessibility_label("Text formatting")
        .item(
            ToggleGroupItem::new("bold", "bold")
                .accessibility_label("Bold")
                .child("Bold"),
        )
        .item(
            ToggleGroupItem::new("italic", "italic")
                .accessibility_label("Italic")
                .child("Italic"),
        )
}
