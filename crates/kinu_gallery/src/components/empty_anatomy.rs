use crate::ui::button::Button;
use crate::ui::empty::{Empty, EmptyMediaVariant};
use crate::ui::icon::{Icon, IconName};
use gpui::IntoElement;

pub fn anatomy() -> impl IntoElement {
    Empty::new()
        .media(EmptyMediaVariant::Icon, Icon::new(IconName::FolderCode))
        .title("No data")
        .description("No data found")
        .content(Button::new("add-data").label("Add data"))
}
