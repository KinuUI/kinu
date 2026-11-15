use crate::ui::card::{Card, CardButton, CardButtonVariant, CardGroup, CardOrientation};
use gpui::{Context, IntoElement, Render, Styled, Window, px};
pub struct CardLinksPreview;
impl CardLinksPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for CardLinksPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        CardGroup::new("destinations")
            .orientation(CardOrientation::Inline)
            .w_full()
            .max_w(px(560.))
            .card(
                Card::new("documentation", "Documentation")
                    .description("Explore the component library")
                    .href("https://github.com/KinuUI/kinu")
                    .footer(
                        CardButton::new("open-docs", "Read docs")
                            .variant(CardButtonVariant::Link)
                            .href("https://github.com/KinuUI/kinu")
                            .external(true),
                    ),
            )
            .card(
                Card::new("unavailable", "Unavailable destination")
                    .description("This card is disabled")
                    .href("https://example.com")
                    .disabled(true),
            )
    }
}
