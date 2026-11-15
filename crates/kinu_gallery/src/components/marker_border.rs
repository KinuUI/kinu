use crate::ui::icon::{Icon, IconName};
use crate::ui::marker::{Marker, MarkerVariant};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct BorderMarkerExample;
impl BorderMarkerExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BorderMarkerExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .w_full()
            .max_w(px(384.))
            .flex_col()
            .gap(px(12.))
            .py(px(48.))
            .child(
                Marker::new("branch", "Switched to release-candidate")
                    .variant(MarkerVariant::Border)
                    .icon(Icon::new(IconName::GitBranch)),
            )
            .child(
                Marker::new("reviewed", "Reviewed 8 related files")
                    .variant(MarkerVariant::Border)
                    .icon(Icon::new(IconName::Search)),
            )
            .child(
                Marker::new("notes", "Opened implementation notes")
                    .variant(MarkerVariant::Border)
                    .icon(Icon::new(IconName::FileText)),
            )
    }
}
