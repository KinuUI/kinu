use crate::ui::icon::{Icon, IconName};
use crate::ui::marker::{Marker, MarkerVariant};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct IconMarkerExample;
impl IconMarkerExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for IconMarkerExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .w_full()
            .max_w(px(384.))
            .flex_col()
            .gap(px(48.))
            .py(px(48.))
            .child(
                Marker::new("branch", "Switched to a new branch")
                    .icon(Icon::new(IconName::GitBranch)),
            )
            .child(
                Marker::new("explored", "Explored 4 files")
                    .variant(MarkerVariant::Separator)
                    .icon(Icon::new(IconName::Search)),
            )
            .child(
                Marker::new("synced", "Syncing completed")
                    .flex_col()
                    .icon(Icon::new(IconName::BookOpenCheck)),
            )
    }
}
