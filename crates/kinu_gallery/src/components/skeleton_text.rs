use crate::ui::skeleton::Skeleton;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px, relative};

pub struct TextSkeletonExample;
impl TextSkeletonExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for TextSkeletonExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(320.))
            .gap(px(8.))
            .child(Skeleton::new("first-line").w_full().h(px(16.)))
            .child(Skeleton::new("second-line").w_full().h(px(16.)))
            .child(Skeleton::new("third-line").w(relative(0.75)).h(px(16.)))
    }
}
