use gpui::{IntoElement, ParentElement, div};
use kinu_ui::{AlertDialog, Button};
pub fn anatomy() -> impl IntoElement {
    AlertDialog::new("alert-dialog", false)
        .trigger(Button::new("trigger").child("Open"))
        .title("Confirm action")
        .content(div().child("Confirmation content"))
}
