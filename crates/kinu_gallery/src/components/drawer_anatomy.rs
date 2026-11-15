use crate::ui::button::Button;
use crate::ui::drawer::{DrawerEdge, drawer, drawer_header};
use gpui::{App, IntoElement, ParentElement, Window, div};
pub fn anatomy(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let trigger = Button::new("drawer-trigger")
        .label("Open Drawer")
        .into_primitive(window, cx);
    let content = div().child(drawer_header(
        "heading",
        "Drawer",
        "Drawer description.",
        DrawerEdge::Bottom,
        window,
        cx,
    ));
    drawer(
        "drawer",
        false,
        DrawerEdge::Bottom,
        trigger,
        content,
        window,
        cx,
    )
    .title("Drawer")
}
