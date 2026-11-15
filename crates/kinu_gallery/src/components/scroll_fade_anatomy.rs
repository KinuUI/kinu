use crate::ui::utils::scroll_fade::scroll_fade;
use gpui::{Axis, ParentElement};
use kinu_ui::{ScrollArea, ScrollAreaViewport};

pub fn anatomy() -> ScrollArea {
    ScrollArea::new(
        "items",
        ScrollAreaViewport::new()
            .scroll_fade(scroll_fade(Axis::Vertical))
            .child("Scrollable content"),
    )
}
