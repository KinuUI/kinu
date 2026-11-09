use gpui::{
    BoxShadow, Context, Div, ElementId, Hsla, IntoElement, Render, StyleRefinement, Window, div,
    prelude::*, px, rgb, svg,
};
use kinu_ui::{Button, ColorScheme, Menu, MenuItem, MenuItemState, MenuSubmenu, MenuSubmenuState};

const DOWN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M12 6H4l4 4.5z"/></svg>"#;
const RIGHT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M6 12V4l4.5 4z"/></svg>"#;

#[derive(Clone)]
enum Command {
    AddToLibrary,
    GetUp,
    InsideOut,
    NightBeats,
}

pub struct SubmenuExample {
    open: bool,
    open_path: Vec<ElementId>,
}
impl SubmenuExample {
    pub fn new() -> Self {
        Self {
            open: false,
            open_path: Vec::new(),
        }
    }
}

fn surface(ink: Hsla, paper: Hsla, dark: bool) -> Div {
    let popup = div()
        .flex()
        .flex_col()
        .py(px(4.))
        .border_1()
        .border_color(ink)
        .bg(paper)
        .text_color(ink);
    if dark {
        popup
    } else {
        popup.shadow(vec![BoxShadow::new(
            px(4.),
            px(4.),
            gpui::hsla(0., 0., 0., 0.12),
        )])
    }
}
fn command_style(state: MenuItemState, ink: Hsla, paper: Hsla) -> StyleRefinement {
    div()
        .mx(px(4.))
        .pl(px(12.))
        .pr(px(20.))
        .py(px(8.))
        .flex()
        .text_size(px(14.))
        .line_height(px(16.))
        .bg(if state.highlighted { ink } else { paper })
        .text_color(if state.highlighted { paper } else { ink })
        .style()
        .clone()
}
fn branch_style(
    state: MenuSubmenuState,
    ink: Hsla,
    paper: Hsla,
    expanded: Hsla,
) -> StyleRefinement {
    let background = if state.highlighted {
        ink
    } else if state.open {
        expanded
    } else {
        paper
    };
    div()
        .mx(px(4.))
        .pl(px(12.))
        .pr(px(4.))
        .py(px(8.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .text_size(px(14.))
        .line_height(px(16.))
        .bg(background)
        .text_color(if state.highlighted { paper } else { ink })
        .style()
        .clone()
}
fn branch_content(label: &'static str) -> Div {
    div()
        .child(label)
        .child(svg().data(RIGHT.as_bytes()).size(px(16.)).flex_none())
}
impl Render for SubmenuExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = rgb(if dark { 0xffffff } else { 0x171717 }).into();
        let paper: Hsla = rgb(if dark { 0x171717 } else { 0xffffff }).into();
        let hover: Hsla = rgb(if dark { 0x262626 } else { 0xf5f5f5 }).into();
        let active: Hsla = rgb(if dark { 0x525252 } else { 0xe5e5e5 }).into();
        let trigger = Button::new("playlist-actions")
            .accessibility_label("Song")
            .h(px(32.))
            .pl(px(12.))
            .pr(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .border_1()
            .border_color(ink)
            .bg(paper)
            .when(self.open, |style| style.bg(hover))
            .text_color(ink)
            .text_size(px(14.))
            .line_height(gpui::relative(1.))
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active))
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_color(ink)
                    .outline_offset(px(-1.))
            })
            .child("Song")
            .child(svg().data(DOWN.as_bytes()).size(px(16.)));
        let playlists = MenuSubmenu::new("playlists", "Playlists", surface(ink, paper, dark))
            .trigger_content(branch_content("Playlists"))
            .side_offset(px(-4.))
            .align_offset(px(-4.))
            .state_style(move |state| branch_style(state, ink, paper, hover))
            .item(
                MenuItem::new("inside-out", Command::InsideOut, "Inside Out")
                    .state_style(move |state| command_style(state, ink, paper)),
            )
            .item(
                MenuItem::new("night-beats", Command::NightBeats, "Night Beats")
                    .state_style(move |state| command_style(state, ink, paper)),
            );
        let add_to_playlist = MenuSubmenu::new(
            "add-to-playlist",
            "Add to Playlist",
            surface(ink, paper, dark),
        )
        .trigger_content(branch_content("Add to Playlist"))
        .side_offset(px(-4.))
        .align_offset(px(-4.))
        .state_style(move |state| branch_style(state, ink, paper, hover))
        .item(
            MenuItem::new("get-up", Command::GetUp, "Get Up!")
                .state_style(move |state| command_style(state, ink, paper)),
        )
        .submenu(playlists);
        let open = cx.entity().downgrade();
        let path = cx.entity().downgrade();
        Menu::new("playlist-menu", self.open)
            .open_path(self.open_path.clone())
            .trigger(trigger)
            .content(surface(ink, paper, dark))
            .side_offset(px(8.))
            .item(
                MenuItem::new("add-to-library", Command::AddToLibrary, "Add to Library")
                    .state_style(move |state| command_style(state, ink, paper)),
            )
            .submenu(add_to_playlist)
            .on_open_change(move |requested, _, _, cx| {
                let _ = open.update(cx, |view, cx| {
                    view.open = requested;
                    cx.notify();
                });
            })
            .on_open_path_change(move |requested, _, _, cx| {
                let _ = path.update(cx, |view, cx| {
                    view.open_path = requested.to_vec();
                    cx.notify();
                });
            })
    }
}
