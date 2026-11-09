use gpui::{IntoElement, prelude::*};
use kinu_ui::Toggle;

pub fn anatomy() -> impl IntoElement {
    Toggle::new("favorite", false)
        .accessibility_label("Favorite")
        .child("Favorite")
}
