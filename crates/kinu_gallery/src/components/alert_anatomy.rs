use crate::ui::alert::Alert;
use gpui::IntoElement;

pub fn anatomy() -> impl IntoElement {
    Alert::new("alert")
        .title("Heads up!")
        .description("You can add components to your app using the CLI.")
}
