use crate::ui::icon::{Icon, IconName};
use gpui::{BoxShadow, Context, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px};
use kinu_ui::{Button, ColorScheme, Tooltip};

pub struct BasicTooltip {
    open: [bool; 3],
}
impl BasicTooltip {
    pub fn new() -> Self {
        Self { open: [false; 3] }
    }
}
impl Render for BasicTooltip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let paper: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let hover: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let active: Hsla = Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into();
        let mut panel = div().flex().border_1().border_color(ink).bg(paper);
        for (index, (id, label, icon)) in [
            ("bold-tooltip", "Bold", IconName::BoldFilled),
            ("italic-tooltip", "Italic", IconName::ItalicFilled),
            ("underline-tooltip", "Underline", IconName::UnderlineFilled),
        ]
        .into_iter()
        .enumerate()
        {
            let trigger = Button::new(label)
                .accessibility_label(label)
                .size(px(32.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .line_height(gpui::relative(1.))
                .text_color(ink)
                .bg(if self.open[index] {
                    hover
                } else {
                    gpui::transparent_black()
                })
                .hover(move |style| style.bg(hover))
                .active(move |style| style.bg(active))
                .focus_visible(move |style| {
                    style
                        .bg(gpui::transparent_black())
                        .outline_width(px(2.))
                        .outline_color(ink)
                })
                .child(Icon::new(icon).size(16.));
            let content = div()
                .flex()
                .flex_col()
                .py(px(4.))
                .px(px(8.))
                .border_1()
                .border_color(ink)
                .bg(paper)
                .text_color(ink)
                .text_size(px(14.))
                .line_height(px(20.))
                .shadow(if dark {
                    Vec::new()
                } else {
                    vec![BoxShadow::new(px(4.), px(4.), gpui::hsla(0., 0., 0., 0.12))]
                })
                .child(label);
            let view = cx.entity().downgrade();
            panel = panel.child(
                Tooltip::new(id, self.open[index])
                    .trigger(trigger)
                    .content(content)
                    .description(label)
                    .side_offset(px(11.))
                    .on_open_change(move |open, _, _, cx| {
                        let _ = view.update(cx, |view, cx| {
                            view.open[index] = open;
                            cx.notify();
                        });
                    }),
            );
        }
        panel
    }
}
