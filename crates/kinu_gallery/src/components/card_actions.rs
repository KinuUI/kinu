use crate::ui::card::{Card, CardButton, CardButtonVariant, CardIconPosition, CardIconStyle};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
pub struct CardActionsPreview;
impl CardActionsPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self
    }
}
fn arrow(style: CardIconStyle) -> gpui::AnyElement {
    Icon::new(IconName::ArrowRight)
        .size(f32::from(style.size))
        .stroke_width(style.stroke_width)
        .into_any_element()
}
impl Render for CardActionsPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Card::new("actions", "Actions")
            .description("Choose the action that fits the card")
            .footer(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .child(
                        CardButton::new("primary", "Get started")
                            .variant(CardButtonVariant::Primary)
                            .icon(arrow)
                            .icon_position(CardIconPosition::End),
                    )
                    .child(
                        CardButton::new("secondary", "Learn more")
                            .variant(CardButtonVariant::Secondary),
                    )
                    .child(CardButton::new("ghost", "Preview").icon(arrow))
                    .child(CardButton::new("disabled", "Disabled").disabled(true))
                    .child(
                        CardButton::new("external", "Documentation")
                            .variant(CardButtonVariant::Link)
                            .href("https://github.com/KinuUI/kinu")
                            .external(true),
                    ),
            )
            .max_w(px(520.))
    }
}
