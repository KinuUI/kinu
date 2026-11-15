use crate::ui::bubble::{Bubble, BubbleAlign, BubbleGroup, BubbleReactions, BubbleVariant};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct BasicBubbleExample;
impl BasicBubbleExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicBubbleExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().items_start().w_full().max_w(px(384.)).gap(px(32.)).py(px(48.))
            .child(Bubble::new("greeting","Hey there! what's up?").align(BubbleAlign::End))
            .child(BubbleGroup::new("incoming")
                .bubble(Bubble::new("offer","Hey! Want to see chat bubbles?").variant(BubbleVariant::Muted))
                .bubble(Bubble::new("grouped","I can group messages, switch sides, and keep the whole thread easy to scan.")
                    .variant(BubbleVariant::Muted)
                    .reactions(BubbleReactions::new("thumbs-up").accessibility_label("Reaction: thumbs up").child("👍"))))
            .child(Bubble::new("reply","Sure. Hit me with your best demo.").align(BubbleAlign::End))
            .child(Bubble::new("meta","Yes. You are reading a demo that is demoing itself. Very meta. Very on-brand.")
                .variant(BubbleVariant::Muted)
                .reactions(BubbleReactions::new("reactions").accessibility_label("Reactions: thumbs up, fire, eyes, and 2 more")
                    .child("👍").child("🔥").child("👀").child("+2")))
    }
}
