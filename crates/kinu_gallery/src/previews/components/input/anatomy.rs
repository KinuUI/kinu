use crate::ui::input::Input;
use gpui::IntoElement;

pub fn anatomy() -> impl IntoElement {
    Input::new("anatomy-email", "")
}
