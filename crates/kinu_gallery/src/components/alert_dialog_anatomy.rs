use crate::ui::alert_dialog::AlertDialog;
use crate::ui::button::Button;
use gpui::IntoElement;

pub fn anatomy() -> impl IntoElement {
    AlertDialog::new("alert-dialog", false, "Confirm action")
        .trigger(Button::new("trigger").label("Open"))
        .description("Review the action before continuing.")
}
