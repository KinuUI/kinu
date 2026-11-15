use crate::ui::icon::{Icon, IconName};
use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px};
use kinu_ui::{
    CheckState, CheckboxGroup, CheckboxGroupItem, CheckboxGroupParent, ColorScheme, Field,
    FieldLabel,
};

pub struct ParentCheckboxGroup {
    selected: Vec<u8>,
}
impl ParentCheckboxGroup {
    pub fn new() -> Self {
        Self {
            selected: Vec::new(),
        }
    }
}
impl Render for ParentCheckboxGroup {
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
            let state = if self.selected.contains(&value) {
                CheckState::Checked
            } else {
                CheckState::Unchecked
            };
            let control = checkbox(
                CheckboxGroupItem::new(("apple", value as usize), value),
                state,
                foreground,
                background,
            )
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(2.))
                    .outline_color(foreground)
            });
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
        let state = group.parent_state();
        let parent = checkbox(
            CheckboxGroupParent::new("all-apples"),
            state,
            foreground,
            background,
        )
        .focus_visible(move |style| {
            style
                .outline_width(px(2.))
                .outline_offset(px(2.))
                .outline_color(foreground)
        });
        group
            .parent(
                Field::new("all-apples-field", parent)
                    .label(FieldLabel::new("Apples"))
                    .flex()
                    .flex_row_reverse()
                    .items_center()
                    .gap(px(8.))
                    .h(px(20.))
                    .ml(px(-16.)),
            )
            .ml(px(16.))
    }
}
fn checkbox<C: gpui::Styled + gpui::ParentElement>(
    mut control: C,
    state: CheckState,
    foreground: Hsla,
    background: Hsla,
) -> C {
    let mut style = div()
        .size(px(16.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(foreground)
        .rounded_none()
        .bg(if state == CheckState::Unchecked {
            background
        } else {
            foreground
        });
    control.style().refine(style.style());
    control.children((state != CheckState::Unchecked).then(|| {
        Icon::new(if state == CheckState::Mixed {
            IconName::MinusNonScaling
        } else {
            IconName::Check
        })
        .size(if state == CheckState::Mixed { 12. } else { 16. })
        .text_color(background)
    }))
}
