use gpui::{Context, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px, relative};
use kinu_ui::{ColorScheme, Meter, MeterValue};

pub struct BasicMeter {
    value: f64,
}
impl BasicMeter {
    pub fn new() -> Self {
        Self { value: 24. }
    }
}
impl Render for BasicMeter {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let track: Hsla = Oklcha::new(if dark { 0.269 } else { 0.922 }, 0., 0., 1.).into();
        let value = MeterValue::new(self.value, 0., 100.);
        let formatted = format!("{:.0}%", value.fraction() * 100.);
        Meter::new("storage", value)
            .accessibility_label("Storage Used")
            .value_text(formatted.clone())
            .w(px(240.))
            .max_w_full()
            .grid()
            .grid_cols(2)
            .gap_y(px(8.))
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(foreground)
            .child(div().child("Storage Used"))
            .child(div().text_right().child(formatted))
            .child(
                div()
                    .col_span(2)
                    .overflow_hidden()
                    .h(px(12.))
                    .bg(track)
                    .child(
                        div()
                            .h_full()
                            .w(relative(value.fraction() as f32))
                            .bg(foreground),
                    ),
            )
    }
}
