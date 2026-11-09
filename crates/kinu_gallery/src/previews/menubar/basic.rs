use gpui::{
    Context, Div, ElementId, Hsla, IntoElement, Render, StyleRefinement, Window, div, prelude::*,
    px, rgb, rgba, svg,
};
use kinu_ui::{
    Button, ColorScheme, MenuItem, MenuItemState, MenuSubmenu, MenuSubmenuState, Menubar,
    MenubarMenu,
};

const CARET: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M6 12V4l4.5 4z"/></svg>"#;

pub struct BasicMenubar {
    open: Option<ElementId>,
    file_path: Vec<ElementId>,
}
impl BasicMenubar {
    pub fn new() -> Self {
        Self {
            open: None,
            file_path: Vec::new(),
        }
    }
}
fn row_base(ink: Hsla, paper: Hsla) -> Div {
    div()
        .mx(px(4.))
        .pl(px(12.))
        .pr(px(12.))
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
impl Render for BasicMenubar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = ColorScheme::current(window, cx);
        let dark = scheme == ColorScheme::Dark;
        let ink: Hsla = rgb(if dark { 0xffffff } else { 0x0a0a0a }).into();
        let paper: Hsla = rgb(if dark { 0x0a0a0a } else { 0xffffff }).into();
        let hover: Hsla = rgb(if dark { 0x262626 } else { 0xf5f5f5 }).into();
        let active = rgb(if dark { 0x404040 } else { 0xe5e5e5 });
        let view = cx.entity().downgrade();
        let mut bar = Menubar::new("application-menubar", self.open.clone())
            .accessibility_label("Application")
            .flex()
            .items_center()
            .on_open_change(move |open, _, _, cx| {
                let _ = view.update(cx, |view, cx| {
                    if view.open != *open {
                        view.file_path.clear();
                    }
                    view.open = open.clone();
                    cx.notify();
                });
            });
        for (id, title, labels) in [
            ("file", "File", &["New", "Open", "Save", "Print"][..]),
            ("edit", "Edit", &["Cut", "Copy", "Paste"][..]),
            ("view", "View", &["Zoom In", "Zoom Out"][..]),
        ] {
            let trigger = Button::new((ElementId::from("menubar-trigger"), id))
                .accessibility_label(title)
                .h(px(32.))
                .px(px(12.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(ink)
                .when(self.open.as_ref() == Some(&ElementId::from(id)), |style| {
                    style.bg(hover)
                })
                .hover(move |style| style.bg(hover))
                .active(move |style| style.bg(active))
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_color(ink)
                        .outline_offset(px(-1.))
                })
                .child(title);
            let mut menu =
                MenubarMenu::new(id, trigger, popup(ink, paper, scheme)).side_offset(px(4.));
            if id == "file" {
                let view = cx.entity().downgrade();
                menu = menu.open_path(self.file_path.clone()).on_open_path_change(
                    move |path, _, _, cx| {
                        let _ = view.update(cx, |view, cx| {
                            view.file_path = path.to_vec();
                            cx.notify();
                        });
                    },
                );
            }
            for (index, label) in labels.iter().copied().enumerate() {
                if id == "file" && label == "Print" {
                    let mut export =
                        MenuSubmenu::new("export", "Export", popup(ink, paper, scheme))
                            .trigger_content(
                                div()
                                    .child("Export")
                                    .child(svg().data(CARET.as_bytes()).size(px(16.))),
                            )
                            .side_offset(px(-4.))
                            .align_offset(px(-4.))
                            .state_style(move |state| submenu_row(state, ink, paper, hover));
                    for (index, label) in ["PDF", "PNG", "SVG"].into_iter().enumerate() {
                        export = export.item(
                            MenuItem::new(("export-item", index), label, label)
                                .content(div().child(label))
                                .state_style(move |state| row(state, ink, paper)),
                        );
                    }
                    menu = menu
                        .submenu(export)
                        .separator(div().m(px(4.)).h(px(1.)).bg(ink));
                }
                menu = menu.item(
                    MenuItem::new(index, label, label)
                        .content(div().child(label))
                        .state_style(move |state| row(state, ink, paper)),
                );
            }
            bar = bar.menu(menu);
        }
        bar
    }
}
