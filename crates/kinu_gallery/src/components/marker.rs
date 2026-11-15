use crate::ui::marker::{Marker, MarkerVariant};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct BasicMarkerExample;
impl BasicMarkerExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicMarkerExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .w_full()
            .max_w(px(384.))
            .flex_col()
            .gap(px(32.))
            .py(px(48.))
            .child(Marker::new("default", "A default marker for inline notes."))
            .child(Marker::new("separator", "A separator marker").variant(MarkerVariant::Separator))
            .child(
                Marker::new("border", "A border marker for row boundaries.")
                    .variant(MarkerVariant::Border),
            )
    }
}
