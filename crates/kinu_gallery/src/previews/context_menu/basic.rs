use gpui::{
    Context, Hsla, IntoElement, Render, StyleRefinement, Window, div, prelude::*, px, rgb, rgba,
};
use kinu_ui::{ColorScheme, ContextMenu, MenuItem, MenuItemState, PopupAlign};
pub struct BasicContextMenu {
    open: bool,
}
impl BasicContextMenu {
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
impl Render for BasicContextMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = rgb(if dark { 0xffffff } else { 0x0a0a0a }).into();
        let paper: Hsla = rgb(if dark { 0x0a0a0a } else { 0xffffff }).into();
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
        let popup = div()
            .flex()
            .flex_col()
            .py(px(4.))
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
        let mut menu = ContextMenu::new("context-menu", self.open)
            .region(region)
            .align(PopupAlign::Start)
            .content(popup)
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
