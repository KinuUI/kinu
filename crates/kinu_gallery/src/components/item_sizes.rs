use crate::ui::icon::{Icon, IconName};
use crate::ui::item::{Item, ItemMediaVariant, ItemSize, ItemVariant};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct SizeItemExample;
impl SizeItemExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for SizeItemExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(448.))
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .child(
                        Item::new("default-size", "Default Size")
                            .variant(ItemVariant::Outline)
                            .media(ItemMediaVariant::Icon, Icon::new(IconName::Inbox))
                            .description("The standard size for most use cases."),
                    )
                    .child(
                        Item::new("small-size", "Small Size")
                            .variant(ItemVariant::Outline)
                            .size(ItemSize::Sm)
                            .media(ItemMediaVariant::Icon, Icon::new(IconName::Inbox))
                            .description("A compact size for dense layouts."),
                    )
                    .child(
                        Item::new("extra-small-size", "Extra Small Size")
                            .variant(ItemVariant::Outline)
                            .size(ItemSize::Xs)
                            .media(ItemMediaVariant::Icon, Icon::new(IconName::Inbox))
                            .description("The most compact size available."),
                    ),
            )
    }
}
