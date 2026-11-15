use crate::ui::bubble::{Bubble, BubbleAlign, BubbleGroup, BubbleVariant};
use gpui::{Context, IntoElement, Render, Window, prelude::*, px};

pub struct AlignmentBubbleExample;
impl AlignmentBubbleExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for AlignmentBubbleExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        BubbleGroup::new("conversation")
            .w_full()
            .max_w(px(384.))
            .gap(px(16.))
            .bubble(Bubble::new("incoming", "Incoming message").variant(BubbleVariant::Muted))
            .bubble(Bubble::new("outgoing", "Outgoing message").align(BubbleAlign::End))
    }
}
