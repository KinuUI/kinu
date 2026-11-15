use crate::ui::icon::{Icon, IconName};
use crate::ui::item::{Item, ItemMediaVariant, ItemVariant};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct VariantItemExample;
impl VariantItemExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for VariantItemExample {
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
                        Item::new("default", "Default Variant")
                            .media(ItemMediaVariant::Icon, Icon::new(IconName::Inbox))
                            .description("Transparent background with no border."),
                    )
                    .child(
                        Item::new("outline", "Outline Variant")
                            .variant(ItemVariant::Outline)
                            .media(ItemMediaVariant::Icon, Icon::new(IconName::Inbox))
                            .description("Outlined style with a visible border."),
                    )
                    .child(
                        Item::new("muted", "Muted Variant")
                            .variant(ItemVariant::Muted)
                            .media(ItemMediaVariant::Icon, Icon::new(IconName::Inbox))
                            .description("Muted background for secondary content."),
                    ),
            )
    }
}
