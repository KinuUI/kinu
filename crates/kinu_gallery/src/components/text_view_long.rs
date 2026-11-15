use crate::ui::text_view::TextView;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Styled, Window, px};
use kinu_ui::TextViewState;

pub struct LongDocumentPreview { state: Entity<TextViewState> }
impl LongDocumentPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let source = (1..=10_000).map(|number| format!("### Section {number}\n\nA paragraph of a long document. Only visible blocks are rendered.\n\n")).collect::<String>();
        Self { state: cx.new(|cx| TextViewState::markdown(source, cx)) }
    }
}
impl Render for LongDocumentPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { TextView::new(&self.state).viewport_height(px(280.)).w_full() }
}
