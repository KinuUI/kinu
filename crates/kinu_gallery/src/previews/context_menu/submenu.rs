use gpui::{
    Context, Div, ElementId, Hsla, IntoElement, Render, StyleRefinement, Window, div, prelude::*,
    px, rgb, rgba, svg,
};
use kinu_ui::{
    ColorScheme, ContextMenu, MenuItem, MenuItemState, MenuSubmenu, MenuSubmenuState, PopupAlign,
};

const CARET: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M6 12V4l4.5 4z"/></svg>"#;

pub struct SubmenuContextMenu {
    open: bool,
    path: Vec<ElementId>,
}
impl SubmenuContextMenu {
    pub fn new() -> Self {
        Self {
            open: false,
            path: Vec::new(),
        }
    }
}
fn row_base(ink: Hsla, paper: Hsla) -> Div {
    div()
        .mx(px(4.))
        .pl(px(12.))
        .pr(px(20.))
        .py(px(8.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .text_size(px(14.))
        .line_height(px(16.))
        .bg(paper)
        .text_color(ink)
}
fn row(state: MenuItemState, ink: Hsla, paper: Hsla) -> StyleRefinement {
    let mut style = row_base(ink, paper);
    if state.highlighted {
        style = style.bg(ink).text_color(paper);
    }
    style.style().clone()
}
fn submenu_row(state: MenuSubmenuState, ink: Hsla, paper: Hsla, hover: Hsla) -> StyleRefinement {
    let mut style = row_base(ink, paper).pr(px(4.));
    if state.highlighted {
        style = style.bg(ink).text_color(paper);
    } else if state.open {
        style = style.bg(hover);
    }
    style.style().clone()
}
fn popup(ink: Hsla, paper: Hsla, scheme: ColorScheme) -> Div {
    div()
        .flex()
        .flex_col()
        .py(px(4.))
        .border_1()
        .border_color(ink)
        .bg(paper)
        .text_color(ink)
        .when(scheme == ColorScheme::Light, |style| {
            style.shadow(vec![gpui::BoxShadow::new(
                px(4.),
                px(4.),
                rgba(0x0000001f).into(),
            )])
        })
}
impl Render for SubmenuContextMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = ColorScheme::current(window, cx);
        let dark = scheme == ColorScheme::Dark;
        let ink: Hsla = rgb(if dark { 0xffffff } else { 0x0a0a0a }).into();
        let paper: Hsla = rgb(if dark { 0x0a0a0a } else { 0xffffff }).into();
        let hover: Hsla = rgb(if dark { 0x262626 } else { 0xf5f5f5 }).into();
        let region = div()
            .w(px(256.))
            .h(px(153.6))
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(ink)
            .bg(paper)
            .text_color(ink)
            .text_size(px(14.))
            .line_height(px(20.))
            .child("Right click here");
        let view = cx.entity().downgrade();
        let path_view = view.clone();
        let mut playlist =
            MenuSubmenu::new("playlist", "Add to Playlist", popup(ink, paper, scheme))
                .trigger_content(
                    div()
                        .child("Add to Playlist")
                        .child(svg().data(CARET.as_bytes()).size(px(16.))),
                )
                .side_offset(px(-4.))
                .align_offset(px(-4.))
                .state_style(move |state| submenu_row(state, ink, paper, hover));
        for (index, label) in ["Get Up!", "Inside Out", "Night Beats", "New playlist…"]
            .into_iter()
            .enumerate()
        {
            if index == 3 {
                playlist = playlist.separator(div().m(px(4.)).h(px(1.)).bg(ink));
            }
            playlist = playlist.item(
                MenuItem::new(("playlist-item", index), label, label)
                    .content(div().child(label))
                    .state_style(move |state| row(state, ink, paper)),
            );
        }
        let mut menu = ContextMenu::new("context-submenu", self.open)
            .region(region)
            .align(PopupAlign::Start)
            .content(popup(ink, paper, scheme))
            .open_path(self.path.clone())
            .on_open_path_change(move |path, _, _, cx| {
                let _ = path_view.update(cx, |view, cx| {
                    view.path = path.to_vec();
                    cx.notify();
                });
            })
            .on_open_change(move |open, _, _, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.open = open;
                    if !open {
                        view.path.clear();
                    }
                    cx.notify();
                });
            })
            .item(
                MenuItem::new("library", "Add to Library", "Add to Library")
                    .content(div().child("Add to Library"))
                    .state_style(move |state| row(state, ink, paper)),
            )
            .submenu(playlist)
            .separator(div().m(px(4.)).h(px(1.)).bg(ink));
        for (index, label) in ["Play Next", "Play Last", "Favorite", "Share"]
            .into_iter()
            .enumerate()
        {
            if index == 2 {
                menu = menu.separator(div().m(px(4.)).h(px(1.)).bg(ink));
            }
            menu = menu.item(
                MenuItem::new(("command", index), label, label)
                    .content(div().child(label))
                    .state_style(move |state| row(state, ink, paper)),
            );
        }
        menu
    }
}
