use gpui::{IntoElement, div, prelude::*};
use kinu_ui::{Button, MenuItem, Menubar, MenubarMenu};
pub fn anatomy() -> impl IntoElement {
    Menubar::new("menubar", None).menu(
        MenubarMenu::new("file", Button::new("file-trigger").child("File"), div())
            .item(MenuItem::new("new", "new", "New").content(div().child("New"))),
    )
}
