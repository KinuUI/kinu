use crate::ui::text_view::TextView;
use gpui::{Entity, IntoElement};
use kinu_ui::TextViewState;

pub fn anatomy(state: &Entity<TextViewState>) -> impl IntoElement {
    TextView::new(state)
}
