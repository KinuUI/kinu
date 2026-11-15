use crate::ui::toggle_group::{ToggleGroup, ToggleGroupItem};
use gpui::{IntoElement, prelude::*};
use kinu_ui::Selection;

pub fn anatomy() -> impl IntoElement {
    ToggleGroup::new("format", Selection::Multiple(Vec::new()))
        .accessibility_label("Text formatting")
        .item(
            ToggleGroupItem::new("bold", "bold")
                .accessibility_label("Toggle bold")
                .child("Bold"),
        )
        .item(
            ToggleGroupItem::new("italic", "italic")
                .accessibility_label("Toggle italic")
                .child("Italic"),
        )
}
