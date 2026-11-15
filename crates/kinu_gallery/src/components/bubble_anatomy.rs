use crate::ui::bubble::{Bubble, BubbleReactions};
use gpui::{IntoElement, ParentElement};

pub fn anatomy() -> impl IntoElement {
    Bubble::new("bubble", "A message.").reactions(
        BubbleReactions::new("feedback")
            .accessibility_label("Reaction: thumbs up")
            .child("👍"),
    )
}
