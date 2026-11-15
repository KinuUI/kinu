use crate::ui::toggle::Toggle;
use gpui::{IntoElement, ParentElement};
pub fn anatomy() -> impl IntoElement {
    Toggle::new("toggle", false).child("Bold")
}
