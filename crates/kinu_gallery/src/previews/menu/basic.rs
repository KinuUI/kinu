use crate::ui::icon::{Icon, IconName};
use gpui::{Context, Hsla, IntoElement, Render, StyleRefinement, Window, div, prelude::*, px, rgb};
use kinu_ui::{Button, ColorScheme, Menu, MenuItem, MenuItemState, PopupAlign};
pub struct BasicMenu {
    open: bool,
}
impl BasicMenu {
    pub fn new() -> Self {
        Self { open: false }
    }
}
fn row(state: MenuItemState, ink: Hsla, paper: Hsla) -> StyleRefinement {
    let mut style = div()
        .mx(px(4.))
        .pl(px(12.))
        .pr(px(28.))
        .py(px(8.))
        .flex()
        .text_size(px(14.))
        .line_height(px(16.))
        .bg(if state.highlighted { ink } else { paper })
        .text_color(if state.highlighted { paper } else { ink });
    style.style().clone()
}
impl Render for BasicMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = rgb(if dark { 0xffffff } else { 0x171717 }).into();
        let paper: Hsla = rgb(if dark { 0x171717 } else { 0xffffff }).into();
        let trigger = Button::new("song-menu")
            .accessibility_label("Song")
            .h(px(32.))
            .px(px(12.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .border_1()
            .border_color(ink)
            .bg(paper)
            .text_color(ink)
            .text_size(px(14.))
            .line_height(gpui::relative(1.))
            .child("Song")
            .child(Icon::new(IconName::TriangleDown).size(16.));
        let view = cx.entity().downgrade();
        let mut menu = Menu::new("song", self.open)
            .trigger(trigger)
            .align(PopupAlign::Start)
            .side_offset(px(8.))
            .content(
                div()
                    .flex()
                    .flex_col()
                    .py(px(4.))
                    .border_1()
                    .border_color(ink)
                    .bg(paper)
                    .text_color(ink),
            )
            .on_open_change(move |open, _, _, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.open = open;
                    cx.notify();
                });
            });
        for (index, label) in [
            "Add to Library",
            "Add to Playlist",
            "Play Next",
            "Play Last",
            "Favorite",
            "Share",
        ]
        .into_iter()
        .enumerate()
        {
            if index == 2 || index == 4 {
                menu = menu.separator(div().m(px(4.)).h(px(1.)).bg(ink));
            }
            menu = menu.item(
                MenuItem::new(index, index, label)
                    .content(div().child(label))
                    .state_style(move |state| row(state, ink, paper)),
            );
        }
        menu
    }
}
