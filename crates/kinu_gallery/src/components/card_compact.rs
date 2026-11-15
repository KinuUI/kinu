use crate::ui::card::{Card, CardButton, CardGroup, CardMedia, CardOrientation};
use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, Render, Styled, Window, px};
pub struct CardCompactPreview;
impl CardCompactPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for CardCompactPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Compact;
        CardGroup::new("compact-cards")
            .orientation(CardOrientation::Inline)
            .tokens(tokens.clone())
            .w_full()
            .max_w(px(520.))
            .card(
                Card::new("compact-card", "Kinu motion")
                    .description("Spring-tuned transitions across three tiers")
                    .media(CardMedia::new(
                        Icon::new(IconName::Circle).size(16.).stroke_width(1.5),
                    ))
                    .footer(CardButton::new("connect", "Connect")),
            )
    }
}
