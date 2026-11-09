use gpui::{IntoElement, ParentElement, div};
use kinu_ui::{Button, Dialog};
pub fn anatomy() -> impl IntoElement {
    Dialog::new("dialog", false)
        .trigger(Button::new("trigger").child("Open"))
        .title("Dialog title")
        .content(div().child("Dialog content"))
}
