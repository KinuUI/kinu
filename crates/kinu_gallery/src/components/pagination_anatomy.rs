use crate::ui::pagination::{PageState, Pagination, pagination_link};
use gpui::{App, IntoElement, Window};

pub fn anatomy(window: &Window, cx: &App) -> impl IntoElement {
    Pagination::new("pagination").item(pagination_link(
        "page",
        "https://example.com/items?page=1",
        "1",
        PageState::Current,
        window,
        cx,
    ))
}
