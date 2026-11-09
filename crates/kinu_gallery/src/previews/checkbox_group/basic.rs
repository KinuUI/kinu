use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px, svg};
use kinu_ui::{CheckboxGroup, CheckboxGroupItem, ColorScheme, Field, FieldLabel};

const CHECK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor"><path d="m2.5 8.5 4 4 7-9"/></svg>"##;

pub struct BasicCheckboxGroup {
    selected: Vec<u8>,
}
impl BasicCheckboxGroup {
    pub fn new() -> Self {
        Self { selected: vec![0] }
    }
}
impl Render for BasicCheckboxGroup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(0.145, 0., 0., 1.).into();
        let white: Hsla = Oklcha::new(1., 0., 0., 1.).into();
        let foreground = if dark { white } else { ink };
        let background = if dark { ink } else { white };
        let mut group = CheckboxGroup::new("apples", self.selected.clone())
            .accessibility_label("Apples")
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.))
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(foreground)
            .on_change(cx.listener(|this, values: &Vec<u8>, _, cx| {
                this.selected = values.clone();
                cx.notify();
            }));
        for (value, label) in [(0u8, "Fuji"), (1, "Gala"), (2, "Granny Smith")] {
            let checked = self.selected.contains(&value);
            let control = CheckboxGroupItem::new(("apple", value as usize), value)
                .size(px(16.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(foreground)
                .rounded_none()
                .bg(if checked { foreground } else { background })
                .focus_visible(move |style| {
                    style
                        .outline_width(px(2.))
                        .outline_offset(px(2.))
                        .outline_color(foreground)
                })
                .children(checked.then(|| {
                    svg()
                        .data(CHECK.as_bytes())
                        .size(px(16.))
                        .text_color(background)
                }));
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
            .child(div().font_weight(gpui::FontWeight::BOLD).child("Apples"))
            .child(group)
    }
}
