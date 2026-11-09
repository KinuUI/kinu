use gpui::IntoElement;
use kinu_ui::Input;

pub fn anatomy() -> impl IntoElement {
    Input::new("name", "").accessibility_label("Name")
}
