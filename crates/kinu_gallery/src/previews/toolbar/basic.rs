use gpui::{
    Context, Hsla, IntoElement, Oklcha, Orientation, Render, StyleRefinement, Window, div,
    prelude::*, px,
};
use kinu_ui::{Button, ColorScheme, Separator, SeparatorKind, Toggle, Toolbar};

pub struct BasicToolbar {
    bold: bool,
    italic: bool,
}
impl BasicToolbar {
    pub fn new() -> Self {
        Self {
            bold: false,
            italic: false,
        }
    }
}
impl Render for BasicToolbar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let background: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let hover: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let active: Hsla = Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into();
        let toggle = |id: &'static str, pressed: bool, label: &'static str| {
            let mut control = Toggle::new(id, pressed).accessibility_label(label);
            control.style().refine(&control_style(foreground));
            control
                .px(px(12.))
                .when(pressed, |control| {
                    control.bg(foreground).text_color(background)
                })
                .when(!pressed, |control| {
                    control
                        .hover(move |style| style.bg(hover))
                        .active(move |style| style.bg(active))
                })
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(1.))
                        .outline_color(foreground)
                })
                .child(label)
        };
        let mut clear = Button::new("clear-formatting").accessibility_label("Clear formatting");
        clear.style().refine(&control_style(foreground));
        let clear = clear
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active))
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(1.))
                    .outline_color(foreground)
            })
            .child("Clear")
            .on_click(cx.listener(|this, _, _, cx| {
                this.bold = false;
                this.italic = false;
                cx.notify();
            }));
        Toolbar::new("formatting")
            .accessibility_label("Text formatting")
            .w(px(600.))
            .flex()
            .items_center()
            .gap(px(1.))
            .p(px(1.))
            .border_1()
            .border_color(foreground)
            .bg(background)
            .item(toggle("bold", self.bold, "Bold").on_change(cx.listener(
                |this, value: &bool, _, cx| {
                    this.bold = *value;
                    cx.notify();
                },
            )))
            .item(
                toggle("italic", self.italic, "Italic").on_change(cx.listener(
                    |this, value: &bool, _, cx| {
                        this.italic = *value;
                        cx.notify();
                    },
                )),
            )
            .item(
                Separator::new(
                    "formatting-separator",
                    Orientation::Vertical,
                    SeparatorKind::Semantic,
                )
                .w(px(1.))
                .h(px(16.))
                .m(px(4.))
                .bg(foreground),
            )
            .item(clear)
    }
}
fn control_style(foreground: Hsla) -> StyleRefinement {
    let mut control = div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .min_w(px(32.))
        .h(px(32.))
        .rounded_none()
        .text_color(foreground)
        .text_size(px(14.))
        .font_weight(gpui::FontWeight::NORMAL)
        .line_height(gpui::relative(1.))
        .whitespace_nowrap();
    control.style().clone()
}
