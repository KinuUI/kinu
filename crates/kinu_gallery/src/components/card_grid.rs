use crate::ui::card::{Card, CardBorder, CardButton, CardButtonVariant, CardGroup, CardImage};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
pub struct CardGridPreview;
impl CardGridPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
fn banner() -> std::sync::Arc<gpui::Image> {
    static IMAGE: std::sync::OnceLock<std::sync::Arc<gpui::Image>> = std::sync::OnceLock::new();
    IMAGE
        .get_or_init(|| {
            std::sync::Arc::new(gpui::Image::from_bytes(
                gpui::ImageFormat::Svg,
                include_bytes!("assets/card/banner.svg").to_vec(),
            ))
        })
        .clone()
}

impl Render for CardGridPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut group = CardGroup::new("cards")
            .columns(2)
            .border(CardBorder::Outlined)
            .separated(true)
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
                    .image(CardImage::new(banner(), "Blue gradient mesh"))
                    .footer(
                        div()
                            .flex()
                            .gap(px(4.))
                            .child(
                                CardButton::new(("start", index), "Get started")
                                    .variant(CardButtonVariant::Primary),
                            )
                            .child(
                                CardButton::new(("more", index), "Learn more")
                                    .variant(CardButtonVariant::Secondary),
                            ),
                    )
                    .on_click(|_, _| {}),
            );
        }
        div().w_full().max_w(px(560.)).child(group)
    }
}
