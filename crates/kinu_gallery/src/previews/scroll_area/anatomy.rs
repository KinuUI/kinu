use gpui::{Axis, IntoElement, div, prelude::*, px};
use kinu_ui::{
    ScrollArea, ScrollAreaContent, ScrollAreaCorner, ScrollAreaScrollbar, ScrollAreaThumb,
    ScrollAreaViewport,
};

pub fn anatomy() -> impl IntoElement {
    ScrollArea::new(
        "article",
        ScrollAreaViewport::new()
            .accessibility_label("Article")
            .child(ScrollAreaContent::new().child(div().child("Article content"))),
    )
    .w(px(384.))
    .h(px(136.))
    .scrollbar(ScrollAreaScrollbar::new(Axis::Vertical, ScrollAreaThumb::new()).w(px(16.)))
    .scrollbar(ScrollAreaScrollbar::new(Axis::Horizontal, ScrollAreaThumb::new()).h(px(16.)))
    .corner(ScrollAreaCorner::new())
}
