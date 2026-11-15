use crate::theme::Theme;
use crate::ui::utils::presentation::{ComponentTheme, ControlSize};
use crate::ui::resizable::{ResizablePanel, ResizeChange, resizable};
use gpui::{Axis, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
pub struct VerticalResizableExample {
    sizes: Vec<f32>,
}
impl VerticalResizableExample {
    pub fn new() -> Self {
        Self {
            sizes: vec![25., 75.],
        }
    }
}
impl Render for VerticalResizableExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let tokens = ComponentTheme::current(cx);
        let cell = |text| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(if tokens.size == ControlSize::Compact { 20. } else { 24. }))
                .font_variations(tokens.typography.semibold.variations())
                .child(text)
        };
        resizable("vertical", self.sizes.clone(), window, cx)
            .axis(Axis::Vertical)
            .w_full()
            .max_w(px(384.))
            .h(px(200.))
            .border_1()
            .border_color(theme.border)
            .rounded(px(tokens.shape.radii(&tokens).container))
            .panel(ResizablePanel::new(cell("Header")))
            .panel(ResizablePanel::new(cell("Content")))
            .on_change(cx.listener(|this, change: &ResizeChange, _, cx| {
                this.sizes = change.sizes.clone();
                cx.notify();
            }))
    }
}
