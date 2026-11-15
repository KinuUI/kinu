use crate::ui::progress::Progress;
use gpui::IntoElement;
use kinu_ui::ProgressState;

pub fn anatomy() -> impl IntoElement {
    Progress::new("upload", ProgressState::new(Some(56.), 0., 100.))
        .label("Upload progress")
        .value_label("56%")
}
