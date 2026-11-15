use crate::ui::checkbox::Checkbox;
use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use gpui::{Context, IntoElement, Render, Window, div, px};
use gpui::prelude::*;
use kinu_ui::{CheckState, ColorScheme, Field, FieldLabel};

pub struct CheckboxCompactPreview {
    value: CheckState,
    hovered: bool,
}
impl CheckboxCompactPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: CheckState::Unchecked,
            hovered: false,
        }
    }
}
impl Render for CheckboxCompactPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = crate::ui::utils::presentation::ControlSize::Compact;
        let metrics = tokens.size.metrics(&tokens);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let control = Checkbox::new("notifications", self.value)
            .tokens(tokens.clone())
            .group_hovered(self.hovered)
            .on_change(cx.listener(|this, value: &CheckState, _, cx| {
                this.value = *value;
                cx.notify();
            }));
        div()
            .id("checkbox-label-row")
            .font_family(tokens.typography.family.clone())
            .font_variations(tokens.typography.normal.variations())
            .flex()
            .items_center()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.hovered = *hovered;
                cx.notify();
            }))
            .child(
                Field::new("notifications-field", control)
                    .label(FieldLabel::new("Enable notifications"))
                    .flex()
                    .flex_row_reverse()
                    .items_center()
                    .gap(px(metrics.gap))
                    .text_size(px(metrics.text_size))
                    .line_height(px(metrics.line_height))
                    .text_color(gpui::Hsla::from(colors.foreground)),
            )
    }
}
