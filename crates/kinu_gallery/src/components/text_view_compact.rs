use crate::ui::{text_view::TextView, utils::presentation::ControlSize};
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window};
use kinu_ui::TextViewState;

pub struct CompactPreview { state: Entity<TextViewState> }
impl CompactPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| TextViewState::markdown("## A compact note\n\nThe same **hierarchy**, with a denser type scale and `inline code`.\n\n- Keep the essentials\n  - Share the same theme\n- [x] Ready to read", cx)) }
    }
}
impl Render for CompactPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { TextView::new(&self.state).size(ControlSize::Compact).w_full() }
}
