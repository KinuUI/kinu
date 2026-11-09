use gpui::{IntoElement, div, prelude::*};
use kinu_ui::{Button, NavigationLink, NavigationMenu, NavigationPanel};
pub fn anatomy() -> impl IntoElement {
    NavigationMenu::<&'static str>::new("navigation", None)
        .panel(
            NavigationPanel::new(
                "overview",
                Button::new("overview-trigger").child("Overview"),
                div(),
            )
            .link(
                NavigationLink::new("book", "https://doc.rust-lang.org/book/", "Book")
                    .content(div().child("Book")),
            ),
        )
        .on_navigate(|url, _, cx| cx.open_url(url))
}
