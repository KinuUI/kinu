use crate::ui::context_menu::context_menu;
use gpui::{App, IntoElement, Window, div, prelude::*};
use kinu_ui::{MenuGroup, MenuItem};

pub fn anatomy(window: &mut Window, cx: &mut App) -> impl IntoElement {
    context_menu(
        "browser",
        false,
        div().child("Right click here"),
        window,
        cx,
    )
    .group(MenuGroup::new("navigation").item(MenuItem::new("back", "back", "Back")))
}
