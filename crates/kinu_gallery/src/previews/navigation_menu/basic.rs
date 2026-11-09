use gpui::{
    Context, ElementId, FontWeight, Hsla, IntoElement, Render, Window, div, prelude::*, px, rgb,
    rgba, svg,
};
use kinu_ui::{Button, ColorScheme, NavigationLink, NavigationMenu, NavigationPanel};
const CARET: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M12 6H4l4 4.5z"/></svg>"#;
pub struct BasicNavigationMenu {
    open: Option<ElementId>,
}
impl BasicNavigationMenu {
    pub fn new() -> Self {
        Self { open: None }
    }
}
impl Render for BasicNavigationMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = rgb(if dark { 0xffffff } else { 0x0a0a0a }).into();
        let paper: Hsla = rgb(if dark { 0x0a0a0a } else { 0xffffff }).into();
        let muted = rgb(if dark { 0xa3a3a3 } else { 0x737373 });
        let hover = rgb(if dark { 0x262626 } else { 0xf5f5f5 });
        let view = cx.entity().downgrade();
        let mut navigation =
            NavigationMenu::<&'static str>::new("documentation-navigation", self.open.clone())
                .accessibility_label("Documentation")
                .flex()
                .items_center()
                .gap(px(1.))
                .side_offset(px(10.))
                .on_open_change(move |open, _, _, cx| {
                    let _ = view.update(cx, |view, cx| {
                        view.open = open.clone();
                        cx.notify();
                    });
                })
                .on_navigate(|url, _, cx| cx.open_url(url));
        for (id, title, links) in [
            (
                "overview",
                "Overview",
                &[
                    (
                        "book",
                        "Book",
                        "Learn the language step by step.",
                        "https://doc.rust-lang.org/book/",
                    ),
                    (
                        "cargo",
                        "Cargo",
                        "Build and manage Rust packages.",
                        "https://doc.rust-lang.org/cargo/",
                    ),
                    (
                        "reference",
                        "Reference",
                        "Explore the language reference.",
                        "https://doc.rust-lang.org/reference/",
                    ),
                    (
                        "standard",
                        "Standard Library",
                        "Browse the standard library.",
                        "https://doc.rust-lang.org/std/",
                    ),
                ][..],
            ),
            (
                "handbook",
                "Handbook",
                &[
                    (
                        "edition",
                        "Edition Guide",
                        "Learn about Rust editions.",
                        "https://doc.rust-lang.org/edition-guide/",
                    ),
                    (
                        "rustdoc",
                        "Rustdoc",
                        "Write and publish documentation.",
                        "https://doc.rust-lang.org/rustdoc/",
                    ),
                    (
                        "nomicon",
                        "Rustonomicon",
                        "Explore advanced unsafe Rust.",
                        "https://doc.rust-lang.org/nomicon/",
                    ),
                ][..],
            ),
        ] {
            let trigger = Button::new((ElementId::from("navigation-trigger"), id))
                .accessibility_label(title)
                .h(px(32.))
                .px(px(12.))
                .gap(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(FontWeight::NORMAL)
                .text_color(ink)
                .when(self.open.as_ref() == Some(&ElementId::from(id)), |style| {
                    style.bg(hover)
                })
                .hover(move |style| style.bg(hover))
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(-1.))
                        .outline_color(ink)
                })
                .child(title)
                .child(svg().data(CARET.as_bytes()).size(px(16.)));
            let content = div()
                .w(px(402.))
                .p(px(8.))
                .flex()
                .when(id == "overview", |style| style.flex_wrap())
                .when(id == "handbook", |style| style.flex_col())
                .border_1()
                .border_color(ink)
                .bg(paper)
                .text_color(ink)
                .when(!dark, |style| {
                    style.shadow(vec![gpui::BoxShadow::new(
                        px(4.),
                        px(4.),
                        rgba(0x0000001f).into(),
                    )])
                });
            let mut panel = NavigationPanel::new(id, trigger, content);
            for (link_id, label, description, url) in links.iter().copied() {
                let content = div()
                    .w(px(if id == "overview" { 192. } else { 384. }))
                    .p(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .hover(move |style| style.bg(hover))
                    .child(div().text_size(px(14.)).line_height(px(16.)).child(label))
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .text_color(muted)
                            .child(description),
                    );
                panel = panel.link(
                    NavigationLink::new(link_id, url, label)
                        .content(content)
                        .focus_visible(move |style| {
                            style
                                .outline_width(px(2.))
                                .outline_offset(px(-1.))
                                .outline_color(ink)
                        }),
                );
            }
            navigation = navigation.panel(panel);
        }
        navigation.link(
            NavigationLink::new("github", "https://github.com/rust-lang/rust", "GitHub")
                .content(
                    div()
                        .h(px(32.))
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .text_color(ink)
                        .hover(move |style| style.bg(hover))
                        .child("GitHub"),
                )
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(-1.))
                        .outline_color(ink)
                }),
        )
    }
}
