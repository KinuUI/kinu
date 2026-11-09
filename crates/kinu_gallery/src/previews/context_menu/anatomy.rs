use gpui::{IntoElement, ParentElement, div};
use kinu_ui::{ContextMenu, MenuItem};
pub fn anatomy() -> impl IntoElement {
    ContextMenu::new("context-menu", false)
        .region(div().child("Right-click here"))
        .content(div())
        .item(MenuItem::new("item", 1usize, "Action").content(div().child("Action")))
}
