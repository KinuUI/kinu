use crate::ui::skeleton::Skeleton;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct BasicSkeletonExample;
impl BasicSkeletonExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicSkeletonExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .child(Skeleton::new("avatar").size(px(48.)).rounded_full())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(Skeleton::new("name").w(px(250.)).h(px(16.)))
                    .child(Skeleton::new("description").w(px(200.)).h(px(16.))),
            )
    }
}
