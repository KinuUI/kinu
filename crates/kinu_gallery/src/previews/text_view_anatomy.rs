use gpui::{Entity, IntoElement};
use kinu_ui::{TextView, TextViewState};

pub fn anatomy(state: &Entity<TextViewState>) -> impl IntoElement {
    TextView::new(state)
}
