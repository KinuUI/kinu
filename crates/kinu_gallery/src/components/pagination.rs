use crate::ui::pagination::{
    PageState, Pagination, pagination_ellipsis, pagination_link, pagination_next,
    pagination_previous,
};
use gpui::{Context, IntoElement, Render, Window};

pub struct BasicPaginationExample;
impl BasicPaginationExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicPaginationExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Pagination::new("pagination")
            .item(pagination_previous(
                "previous",
                "https://example.com/items?page=1",
                "Previous",
                window,
                cx,
            ))
            .item(pagination_link(
                "one",
                "https://example.com/items?page=1",
                "1",
                PageState::Other,
                window,
                cx,
            ))
            .item(pagination_link(
                "two",
                "https://example.com/items?page=2",
                "2",
                PageState::Current,
                window,
                cx,
            ))
            .item(pagination_link(
                "three",
                "https://example.com/items?page=3",
                "3",
                PageState::Other,
                window,
                cx,
            ))
            .item(pagination_ellipsis(window, cx))
            .item(pagination_next(
                "next",
                "https://example.com/items?page=3",
                "Next",
                window,
                cx,
            ))
    }
}
