use crate::ui::color_picker::{
    ColorFormat, ColorPickerChange, ColorPickerStyle, ColorPickerValue, color_picker,
    color_picker_popover, color_picker_trigger,
};
use crate::ui::utils::presentation::SurfaceLevel;
use gpui::{Context, IntoElement, Render, Window};

pub struct ColorPickerPopoverPreview {
    value: ColorPickerValue,
    format: ColorFormat,
    format_open: bool,
    open: bool,
}
impl ColorPickerPopoverPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            value: ColorPickerValue::parse("#6B97FF")
                .expect("Valid popover Color Picker initial color #6B97FF"),
            format: ColorFormat::Hex,
            format_open: false,
            open: false,
        }
    }
}
impl Render for ColorPickerPopoverPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = color_picker(
            "color-picker-panel",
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
        let trigger = color_picker_trigger("fill", self.value, "Fill", window, cx);
        let open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            if !open {
                this.format_open = false;
            }
            cx.notify();
        });
        color_picker_popover(
            "fill-popover",
            self.open,
            trigger,
            panel,
            window,
            cx,
        )
        .on_open_change(move |value, _, window, cx| open(&value, window, cx))
    }
}
