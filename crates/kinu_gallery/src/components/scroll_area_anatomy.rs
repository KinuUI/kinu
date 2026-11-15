use crate::ui::scroll_area::scroll_area;
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};

pub struct FlowScrollAreaAnatomy;
impl FlowScrollAreaAnatomy {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for FlowScrollAreaAnatomy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = ScrollAreaViewport::new()
            .accessibility_label("Content")
            .child(ScrollAreaContent::new().child(div().h(px(600.)).child("Scrollable content")));
        scroll_area(
            "content",
            viewport,
            ScrollAreaAxes::Vertical,
            window,
            cx,
        )
        .w(px(256.))
        .h(px(224.))
    }
}
