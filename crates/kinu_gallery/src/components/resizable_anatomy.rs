use crate::ui::resizable::{ResizablePanel, resizable};
use gpui::{App, IntoElement, Styled, Window, div, px};
pub fn anatomy(window: &Window, cx: &App) -> impl IntoElement {
    resizable("panels", vec![50., 50.], window, cx)
        .h(px(200.))
        .panel(ResizablePanel::new(div()))
        .panel(ResizablePanel::new(div()))
}
