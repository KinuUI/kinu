use gpui::{IntoElement, div, prelude::*};
use kinu_ui::Switch;

pub fn anatomy() -> impl IntoElement {
    Switch::new("notifications", true)
        .accessibility_label("Notifications")
        .child(div())
}
