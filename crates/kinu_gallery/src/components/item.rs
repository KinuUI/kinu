use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use crate::ui::item::{Item, ItemMediaVariant, ItemSize, ItemVariant};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct BasicItemExample;
impl BasicItemExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicItemExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .w_full()
            .max_w(px(448.))
            .flex_col()
            .gap(px(24.))
            .child(
                Item::new("basic-item", "Basic Item")
                    .variant(ItemVariant::Outline)
                    .description("A simple item with title and description.")
                    .actions(
                        Button::new("item-action")
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Sm)
                            .label("Action"),
                    ),
            )
            .child(
                Item::new("verified-profile", "Your profile has been verified.")
                    .variant(ItemVariant::Outline)
                    .size(ItemSize::Sm)
                    .link("#")
                    .media(
                        ItemMediaVariant::Default,
                        Icon::new(IconName::BadgeCheck).size(20.),
                    )
                    .actions(Icon::new(IconName::ChevronRight).size(16.)),
            )
    }
}
