use crate::ui::{button::Button, text_view::TextView};
use gpui::{prelude::*, AppContext, Context, Entity, IntoElement, Render, Window, div, px};
use kinu_ui::TextViewState;

pub struct StreamingPreview { state: Entity<TextViewState>, next: usize }
impl StreamingPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { state: cx.new(|cx| TextViewState::markdown("## A growing document\n\nText arrives", cx)), next: 0 }
    }
}
impl Render for StreamingPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const CHUNKS: [&str; 4] = [" **one piece", " at a time**.", "\n\n- Stable paragraphs keep their layout", "\n- New content joins the document\n\n`Ready to copy.`"];
        div().w_full().flex().flex_col().gap(px(16.))
            .child(TextView::new(&self.state).w_full())
            .child(Button::new("append-text").accessibility_label("Append text").disabled(self.next == CHUNKS.len()).child("Append text")
                .on_click(cx.listener(|view, _, _, cx| {
                    if let Some(chunk) = CHUNKS.get(view.next) { view.state.update(cx, |state, cx| state.push_str(chunk, cx)); view.next += 1; cx.notify(); }
                })))
    }
}
