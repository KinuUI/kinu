use crate::ui::color_picker::{
    ColorFormat, ColorPickerChange, ColorPickerStyle, ColorPickerSwatch, ColorPickerValue,
    color_picker,
};
use crate::ui::utils::presentation::SurfaceLevel;
use gpui::{Context, IntoElement, Render, Window};

pub struct ColorPickerSwatchesPreview {
    value: ColorPickerValue,
    format: ColorFormat,
    format_open: bool,
    swatches: Vec<ColorPickerSwatch>,
}

impl ColorPickerSwatchesPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: ColorPickerValue::parse("#6B97FF")
                .expect("Valid Color Picker example initial color #6B97FF"),
            format: ColorFormat::Hex,
            format_open: false,
            swatches: [
                "#000000",
                "#FFFFFF",
                "#FF3B30",
                "#F0F0F0",
                "#E5E5E5",
                "#D0D0D0",
                "rgba(0,0,0,0.5)",
            ]
            .into_iter()
            .map(|source| ColorPickerSwatch {
                value: ColorPickerValue::parse(source)
                    .expect("Valid Color Picker reference swatch color"),
                label: "".into(),
            })
            .collect(),
        }
    }
}

impl Render for ColorPickerSwatchesPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
        }))
        .swatches(self.swatches.clone());
        panel
    }
}
