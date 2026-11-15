use crate::ui::color_picker::{
    ColorFormat, ColorPickerChange, ColorPickerStyle, ColorPickerValue, color_picker,
    color_picker_add_fill, color_picker_removable_popover,
};
use crate::ui::utils::presentation::SurfaceLevel;
use gpui::{Context, IntoElement, Render, Window};

pub struct ColorPickerRemovablePreview {
    value: Option<ColorPickerValue>,
    initial: ColorPickerValue,
    format: ColorFormat,
    format_open: bool,
    open: bool,
}
impl ColorPickerRemovablePreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let initial = ColorPickerValue::parse("#6B97FF")
            .expect("Valid removable Color Picker initial color #6B97FF");
        Self {
            value: Some(initial),
            initial,
            format: ColorFormat::Hex,
            format_open: false,
            open: false,
        }
    }
}
impl Render for ColorPickerRemovablePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(value) = self.value else {
            return color_picker_add_fill("add-fill", window, cx)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.value = Some(this.initial);
                    cx.notify();
                }))
                .into_any_element();
        };
        let panel = color_picker(
            "color-picker-panel",
            value,
            self.format,
            self.format_open,
            ColorPickerStyle::current(SurfaceLevel::One, cx),
            window,
            cx,
        )
        .on_change(cx.listener(|this, change: &ColorPickerChange, _, cx| {
            this.value = Some(change.value);
            this.format = change.format;
            cx.notify();
        }))
        .on_format_open_change(cx.listener(|this, open: &bool, _, cx| {
            this.format_open = *open;
            cx.notify();
        }));
        let remove = cx.listener(|this, _, _, cx| {
            this.value = None;
            this.open = false;
            this.format_open = false;
            cx.notify();
        });
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            if !open {
                this.format_open = false;
            }
            cx.notify();
        });
        color_picker_removable_popover(
            "fill-popover",
            self.open,
            value,
            "Fill",
            panel,
            remove,
            window,
            cx,
        )
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
        .into_any_element()
    }
}
