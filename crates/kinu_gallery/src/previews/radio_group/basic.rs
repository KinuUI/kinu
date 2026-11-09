use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px};
use kinu_ui::{ColorScheme, Field, FieldLabel, RadioGroup, RadioItem};

pub struct BasicRadioGroup {
    selected: Option<u8>,
}
impl BasicRadioGroup {
    pub fn new() -> Self {
        Self { selected: Some(0) }
    }
}
impl Render for BasicRadioGroup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(0.145, 0., 0., 1.).into();
        let white: Hsla = Oklcha::new(1., 0., 0., 1.).into();
        let foreground = if dark { white } else { ink };
        let background = if dark { ink } else { white };
        let mut group = RadioGroup::new("best-apple", self.selected)
            .accessibility_label("Best apple")
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.))
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(foreground)
            .on_change(cx.listener(|this, selected: &u8, _, cx| {
                this.selected = Some(*selected);
                cx.notify();
            }));
        for (value, label) in [(0u8, "Fuji"), (1, "Gala"), (2, "Granny Smith")] {
            let checked = self.selected == Some(value);
            let control = RadioItem::new(("apple", value as usize), value)
                .size(px(16.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(foreground)
                .rounded_full()
                .bg(if checked { foreground } else { background })
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(2.))
                        .outline_color(foreground)
                })
                .children(checked.then(|| div().size(px(8.)).rounded_full().bg(background)));
            group = group.item(
                Field::new(("apple-field", value as usize), control)
                    .label(FieldLabel::new(label))
                    .flex()
                    .flex_row_reverse()
                    .items_center()
                    .gap(px(8.))
                    .h(px(20.)),
            );
        }
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.))
            .text_color(foreground)
            .text_size(px(14.))
            .line_height(px(20.))
            .child(
                div()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("Best apple"),
            )
            .child(group)
    }
}
