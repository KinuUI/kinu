use crate::ui::pagination::{PageState, Pagination, pagination_link};
use gpui::{Context, IntoElement, Render, Window};

pub struct SimplePaginationExample;
impl SimplePaginationExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for SimplePaginationExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Pagination::new("pagination")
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
            .item(pagination_link(
                "four",
                "https://example.com/items?page=4",
                "4",
                PageState::Other,
                window,
                cx,
            ))
            .item(pagination_link(
                "five",
                "https://example.com/items?page=5",
                "5",
                PageState::Other,
                window,
                cx,
            ))
    }
}
