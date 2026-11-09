use gpui::{Context, Task, Window, prelude::*, px, rgb};
use kinu_ui::{Button, ColorScheme};
use std::time::Duration;

/// A loading button that retains focus while activation is disabled.
#[derive(Default)]
pub struct LoadingButton {
    loading: bool,
    task: Option<Task<()>>,
}

impl LoadingButton {
    pub fn new() -> Self {
        Self {
            loading: false,
            task: None,
        }
    }
}

impl Render for LoadingButton {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground = rgb(if dark { 0xffffff } else { 0x0a0a0a });
        let background = rgb(if dark { 0x0a0a0a } else { 0xffffff });
        let hover = rgb(if dark { 0x262626 } else { 0xf5f5f5 });
        let active = rgb(if dark { 0x404040 } else { 0xe5e5e5 });
        let disabled = rgb(if dark { 0xa1a1a1 } else { 0x737373 });
        let label = if self.loading { "Submitting" } else { "Submit" };
        // Keep an explicit accessible name when the focused button changes its visible label.
        // Some screen readers do not announce text changes inside a focused control.
        Button::new("submit")
            .accessibility_label(label)
            .disabled(self.loading)
            .focusable_when_disabled(true)
            .h(px(32.))
            .px(px(12.))
            .gap(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .rounded(px(0.))
            .border_color(foreground)
            .bg(background)
            .text_color(foreground)
            .font_family(".SystemUIFont")
            .font_weight(gpui::FontWeight::NORMAL)
            .text_size(px(14.))
            .line_height(gpui::relative(1.))
            .whitespace_nowrap()
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active))
            .focus_visible(move |style| {
                style.border_color(foreground).shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(0.), foreground.into()).spread_radius(px(1.)),
                ])
            })
            .when(self.loading, |button| {
                button.border_color(disabled).text_color(disabled)
            })
            .child(label)
            .on_click(cx.listener(|this, _, _, cx| {
                this.loading = true;
                this.task = Some(cx.spawn(async move |view, cx| {
                    cx.background_executor().timer(Duration::from_secs(4)).await;
                    view.update(cx, |this, cx| {
                        this.loading = false;
                        this.task = None;
                        cx.notify();
                    })
                    .expect("LoadingButton owns its pending task");
                }));
                cx.notify();
            }))
    }
}
