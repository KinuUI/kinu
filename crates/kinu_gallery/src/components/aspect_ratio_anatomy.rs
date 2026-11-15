use crate::ui::aspect_ratio::aspect_ratio;
use gpui::{IntoElement, ParentElement, Styled, div, px};

pub fn anatomy() -> impl IntoElement {
    aspect_ratio(16. / 9.)
        .w(px(320.))
        .child(div().absolute().inset_0())
}
