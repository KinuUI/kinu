use crate::ui::bubble::{Bubble, BubbleGroup, BubbleVariant};
use gpui::{Context, IntoElement, Render, Window, prelude::*, px};

pub struct VariantsBubbleExample;
impl VariantsBubbleExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for VariantsBubbleExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut group = BubbleGroup::new("variants")
            .w_full()
            .max_w(px(480.))
            .gap(px(16.));
        for (id, variant, text) in [
            ("default", BubbleVariant::Default, "A primary bubble."),
            ("secondary", BubbleVariant::Secondary, "A secondary bubble."),
            ("muted", BubbleVariant::Muted, "A muted bubble."),
            ("tinted", BubbleVariant::Tinted, "A softly tinted bubble."),
            ("outline", BubbleVariant::Outline, "A bordered bubble."),
            ("ghost", BubbleVariant::Ghost, "Unframed content."),
            (
                "destructive",
                BubbleVariant::Destructive,
                "The request could not be completed.",
            ),
        ] {
            group = group.bubble(Bubble::new(id, text).variant(variant));
        }
        group
    }
}
