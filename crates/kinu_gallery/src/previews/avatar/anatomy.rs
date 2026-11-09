use gpui::{IntoElement, prelude::*};
use kinu_ui::{Avatar, AvatarFallback, AvatarImage};

pub fn anatomy() -> impl IntoElement {
    Avatar::new("profile")
        .accessibility_label("Lee Taylor")
        .image(
            AvatarImage::new(
                "https://images.unsplash.com/photo-1543610892-0b1f7e6d8ac1?w=128&h=128&dpr=2&q=80",
            )
            .size_full(),
        )
        .fallback(AvatarFallback::new().child("LT"))
}
