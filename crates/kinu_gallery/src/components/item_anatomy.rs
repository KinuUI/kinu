use crate::ui::button::Button;
use crate::ui::icon::{Icon, IconName};
use crate::ui::item::{Item, ItemMediaVariant};
use gpui::IntoElement;

pub fn anatomy() -> impl IntoElement {
    Item::new("item", "Title")
        .media(ItemMediaVariant::Icon, Icon::new(IconName::BadgeCheck))
        .description("Description")
        .actions(Button::new("action").label("Action"))
}
