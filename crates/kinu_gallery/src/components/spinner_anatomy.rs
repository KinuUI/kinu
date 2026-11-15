use crate::ui::spinner::Spinner;
use gpui::IntoElement;

pub fn anatomy() -> impl IntoElement {
    Spinner::new("loading")
}
