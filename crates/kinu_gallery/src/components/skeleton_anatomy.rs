use crate::ui::skeleton::Skeleton;
use gpui::{IntoElement, prelude::*, px};

pub fn anatomy() -> impl IntoElement {
    Skeleton::new("skeleton").w(px(100.)).h(px(20.))
}
