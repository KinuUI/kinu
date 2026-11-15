use crate::ui::card::{
    Card,
    CardBorder,
    CardButton,
    CardButtonVariant,
    CardGroup,
    CardMedia,
    CardOrientation,
};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
pub struct CardOutlinedPreview;
impl CardOutlinedPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
fn logo() -> std::sync::Arc<gpui::Image> {
    static IMAGE: std::sync::OnceLock<std::sync::Arc<gpui::Image>> = std::sync::OnceLock::new();
    IMAGE
        .get_or_init(|| {
            std::sync::Arc::new(gpui::Image::from_bytes(
                gpui::ImageFormat::Svg,
                include_bytes!("assets/card/thumb.svg").to_vec(),
            ))
        })
        .clone()
}

impl Render for CardOutlinedPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut group = CardGroup::new("cards")
            .orientation(CardOrientation::Inline)
            .border(CardBorder::Outlined)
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
                    .media(CardMedia::logo(logo()))
                    .footer(
                        CardButton::new(("start", index), "Get started")
                            .variant(CardButtonVariant::Primary),
                    )
                    .on_click(|_, _| {}),
            );
        }
        div().w_full().max_w(px(520.)).child(group)
    }
}
