use crate::ui::button::Button;
use crate::ui::popover::Popover;
use gpui::{IntoElement, prelude::*};

pub fn anatomy() -> impl IntoElement {
    Popover::new(
        "dimensions",
        false,
        Button::new("open-popover").child("Open Popover"),
    )
    .title("Dimensions")
    .description("Set the dimensions for the layer.")
}
