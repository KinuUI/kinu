use crate::ui::button::{Button, ButtonVariant};
use crate::ui::hover_card::HoverCard;
use gpui::{IntoElement, prelude::*};

pub fn anatomy() -> impl IntoElement {
    HoverCard::new(
        "profile",
        false,
        Button::new("profile-trigger")
            .variant(ButtonVariant::Link)
            .label("Hover Here"),
    )
    .child("The React Framework – created and maintained by @vercel.")
}
