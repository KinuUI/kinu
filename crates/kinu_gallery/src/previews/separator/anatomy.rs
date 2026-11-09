use gpui::{IntoElement, Orientation};
use kinu_ui::{Separator, SeparatorKind};

pub fn anatomy() -> impl IntoElement {
    Separator::new("boundary", Orientation::Horizontal, SeparatorKind::Semantic)
}
