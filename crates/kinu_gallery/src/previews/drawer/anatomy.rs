use gpui::{IntoElement, ParentElement, Styled, div, px};
use kinu_ui::{Button, Drawer, DrawerEdge};
pub fn anatomy() -> impl IntoElement {
    Drawer::new("drawer", false)
        .edge(DrawerEdge::Right)
        .trigger(Button::new("trigger").child("Open"))
        .drag_handle(div().h(px(48.)))
        .title("Drawer")
        .content(div().child("Drawer content"))
}
