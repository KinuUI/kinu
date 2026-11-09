use gpui::{IntoElement, ParentElement, div};
use kinu_ui::Toast;

pub fn anatomy() -> impl IntoElement {
    Toast::new("toast", false)
        .title("Notification")
        .description("Your changes were saved.")
        .content(div().child("Your changes were saved."))
}
