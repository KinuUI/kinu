use gpui::{IntoElement, ParentElement, div};
use kinu_ui::{Button, Menu, MenuItem};
pub fn anatomy() -> impl IntoElement {
    Menu::new("menu", false)
        .trigger(Button::new("trigger").child("Open"))
        .content(div())
        .item(MenuItem::new("item", 1usize, "Action").content(div().child("Action")))
}
