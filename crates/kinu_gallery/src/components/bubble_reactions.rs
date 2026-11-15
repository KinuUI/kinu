use crate::ui::bubble::{
    Bubble, BubbleAlign, BubbleGroup, BubbleReactionSide, BubbleReactions, BubbleVariant,
};
use gpui::{Context, IntoElement, Render, Window, prelude::*, px};

pub struct ReactionsBubbleExample;
impl ReactionsBubbleExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for ReactionsBubbleExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        BubbleGroup::new("reaction-placement")
            .w_full()
            .max_w(px(384.))
            .gap(px(56.))
            .py(px(40.))
            .bubble(
                Bubble::new("bottom", "Reactions below the message.")
                    .variant(BubbleVariant::Outline)
                    .reactions(
                        BubbleReactions::new("bottom-reactions")
                            .accessibility_label("Reaction: thumbs up")
                            .child("👍"),
                    ),
            )
            .bubble(
                Bubble::new("top", "Reactions above the message.")
                    .align(BubbleAlign::End)
                    .reactions(
                        BubbleReactions::new("top-reactions")
                            .side(BubbleReactionSide::Top)
                            .align(BubbleAlign::Start)
                            .accessibility_label("Reactions: heart and fire")
                            .child("❤️")
                            .child("🔥"),
                    ),
            )
    }
}
