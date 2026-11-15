use crate::ui::progress::Progress;
use gpui::{Context, Render, Window, prelude::*, px};
use kinu_ui::ProgressState;

pub struct LabeledProgressExample;

impl LabeledProgressExample {
    pub fn new() -> Self {
        Self
    }
}

impl Render for LabeledProgressExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Progress::new("upload", ProgressState::new(Some(56.), 0., 100.))
            .label("Upload progress")
            .value_label("56%")
            .w_full()
            .max_w(px(384.))
    }
}
