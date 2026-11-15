use crate::ui::spinner::Spinner;
use gpui::{Context, Render, Window, div, prelude::*, px};

pub struct SpinnerSizesExample;
impl SpinnerSizesExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for SpinnerSizesExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(24.))
            .child(Spinner::new("small").size(px(12.)))
            .child(Spinner::new("medium"))
            .child(Spinner::new("large").size(px(24.)))
            .child(Spinner::new("extra-large").size(px(32.)))
    }
}
