use crate::theme::Theme;
use crate::ui::color_picker::{
    ColorFormat, ColorPickerChange, ColorPickerStyle, ColorPickerValue, color_picker,
};
use crate::ui::utils::presentation::{ThemeScheme, SurfaceLevel, TextRole, ComponentTheme};
use gpui::prelude::*;
use gpui::{Context, IntoElement, Render, Window, div, px};

pub struct ColorPickerControlledPreview {
    value: ColorPickerValue,
    format: ColorFormat,
    format_open: bool,
}

impl ColorPickerControlledPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: ColorPickerValue::parse("#6B97FF")
                .expect("Valid Color Picker example initial color #6B97FF"),
            format: ColorFormat::Hex,
            format_open: false,
        }
    }
}

impl Render for ColorPickerControlledPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let panel = color_picker(
            "color-picker",
            self.value,
            self.format,
            self.format_open,
            ColorPickerStyle::current(SurfaceLevel::One, cx),
            window,
            cx,
        )
        .on_change(cx.listener(|this, change: &ColorPickerChange, _, cx| {
            this.value = change.value;
            this.format = change.format;
            cx.notify();
        }))
        .on_format_open_change(cx.listener(|this, open: &bool, _, cx| {
            this.format_open = *open;
            cx.notify();
        }));
        let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        };
        let metrics = TextRole::Body.metrics(tokens.size, &tokens);
        let mono_family = Theme::current(window, cx).font_mono;
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.))
            .child(panel)
            .child(
                div()
                    .text_size(px(metrics.size))
                    .line_height(px(metrics.line_height))
                    .text_color(gpui::Hsla::from((tokens.extras(scheme)).muted_foreground))
                    .flex()
                    .child("Current: ")
                    .child(
                        div()
                            .font_family(mono_family)
                            .child(self.value.format(self.format)),
                    ),
            )
    }
}
