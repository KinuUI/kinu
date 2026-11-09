use gpui::{
    BoxShadow, Context, Hsla, IntoElement, Oklcha, Render, StyleRefinement, Window, div, hsla,
    prelude::*, px, svg,
};
use kinu_ui::{Button, ColorScheme, Menu, MenuItem, MenuItemState, PopupAlign};

const CARET: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M12 6H4l4 4.5z"/></svg>"#;

pub struct LongListMenu {
    open: bool,
}
impl LongListMenu {
    pub fn new() -> Self {
        Self { open: false }
    }
}
fn neutral(lightness: f64) -> Hsla {
    Oklcha::new(lightness, 0., 0., 1.).into()
}
fn row(state: MenuItemState, foreground: Hsla, background: Hsla, muted: Hsla) -> StyleRefinement {
    let mut style = div()
        .mx(px(4.))
        .pl(px(12.))
        .pr(px(28.))
        .py(px(8.))
        .flex()
        .text_size(px(14.))
        .line_height(px(16.))
        .bg(if state.highlighted {
            foreground
        } else {
            background
        })
        .text_color(if state.disabled {
            muted
        } else if state.highlighted {
            background
        } else {
            foreground
        });
    style.style().clone()
}
impl Render for LongListMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground = neutral(if dark { 1. } else { 0.145 });
        let background = neutral(if dark { 0.145 } else { 1. });
        let hover = neutral(if dark { 0.269 } else { 0.97 });
        let active = neutral(if dark { 0.371 } else { 0.922 });
        let muted = neutral(if dark { 0.708 } else { 0.556 });
        let trigger = Button::new("recent-documents-trigger")
            .accessibility_label("Recent documents")
            .h(px(32.))
            .pl(px(12.))
            .pr(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .border_1()
            .border_color(foreground)
            .bg(if self.open { hover } else { background })
            .text_color(foreground)
            .text_size(px(14.))
            .line_height(gpui::relative(1.))
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active))
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(-1.))
                    .outline_color(foreground)
            })
            .child("Recent documents")
            .child(svg().data(CARET.as_bytes()).size(px(16.)));
        let panel = div()
            .min_w(px(224.))
            .max_h(px(352.))
            .py(px(4.))
            .border_1()
            .border_color(foreground)
            .bg(background)
            .text_color(foreground)
            .when(!dark, |panel| {
                panel.shadow(vec![BoxShadow::new(px(4.), px(4.), hsla(0., 0., 0., 0.12))])
            });
        let view = cx.entity().downgrade();
        let mut menu = Menu::new("recent-documents-menu", self.open)
            .trigger(trigger)
            .content(panel)
            .align(PopupAlign::Start)
            .side_offset(px(8.))
            .on_open_change(move |open, _, _, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.open = open;
                    cx.notify();
                });
            });
        for (index, document) in [
            "Annual report",
            "Brand guidelines",
            "Client briefing",
            "Design proposal",
            "Engineering roadmap",
            "Finance overview",
            "Getting started",
            "Hiring plan",
            "Invoice template",
            "Journey map",
            "Knowledge base",
            "Launch checklist",
            "Meeting notes",
            "Newsletter draft",
            "Operations guide",
            "Product strategy",
            "Quarterly review",
            "Release notes",
            "Security checklist",
            "Team handbook",
            "Usage report",
            "Vision statement",
            "Workshop agenda",
            "Year-end summary",
        ]
        .into_iter()
        .enumerate()
        {
            menu = menu.item(
                MenuItem::new(index, document, document)
                    .state_style(move |state| row(state, foreground, background, muted)),
            );
        }
        menu
    }
}
