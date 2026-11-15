use crate::ui::marker::{Marker, MarkerVariant};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct SeparatorMarkerExample;
impl SeparatorMarkerExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for SeparatorMarkerExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .w_full()
            .max_w(px(384.))
            .flex_col()
            .gap(px(32.))
            .py(px(48.))
            .child(Marker::new("today", "Today").variant(MarkerVariant::Separator))
            .child(Marker::new("worked", "Worked for 42s").variant(MarkerVariant::Separator))
            .child(
                Marker::new("compacted", "Conversation compacted")
                    .variant(MarkerVariant::Separator),
            )
    }
}
