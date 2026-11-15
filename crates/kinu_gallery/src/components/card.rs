use crate::ui::card::{Card, CardButton, CardGroup, CardMedia, CardOrientation};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
pub struct CardPreview;
impl CardPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
fn media_icon(index: usize) -> gpui::AnyElement {
    let name = match index {
        0 => IconName::Circle,
        1 => IconName::Shield,
        2 => IconName::Palette,
        _ => IconName::Moon,
    };
    Icon::new(name)
        .size(18.)
        .stroke_width(1.5)
        .into_any_element()
}

impl Render for CardPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut group = CardGroup::new("cards")
            .orientation(CardOrientation::Inline)
            .w_full();
        for (index, title, description) in [
            (
                0usize,
                "Kinu motion",
                "Spring-tuned transitions calibrated across three tiers",
            ),
            (
                1,
                "Accessible by default",
                "Focus-visible rings and ARIA roles in every part",
            ),
            (
                2,
                "Yours to theme",
                "Swap radius, icons, and primitive at runtime",
            ),
            (
                3,
                "Dark mode ready",
                "Tokens adapt to light and dark automatically",
            ),
        ] {
            group = group.card(
                Card::new(("feature", index), title)
                    .description(description)
                    .media(CardMedia::new(media_icon(index)))
                    .footer(CardButton::new(("connect", index), "Connect"))
                    .on_click(|_, _| {}),
            );
        }
        div().w_full().max_w(px(520.)).child(group)
    }
}
