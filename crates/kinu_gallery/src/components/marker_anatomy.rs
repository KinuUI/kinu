use crate::ui::icon::{Icon, IconName};
use crate::ui::marker::Marker;
use gpui::IntoElement;

pub fn anatomy() -> impl IntoElement {
    Marker::new("explored", "Explored 4 files").icon(Icon::new(IconName::CheckStroke))
}
