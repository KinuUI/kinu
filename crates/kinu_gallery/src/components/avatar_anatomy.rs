use crate::ui::avatar::Avatar;
use gpui::IntoElement;

pub fn anatomy() -> impl IntoElement {
    Avatar::new("avatar")
        .accessibility_label("okao")
        .fallback("O")
}
