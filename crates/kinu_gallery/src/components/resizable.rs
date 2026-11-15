use crate::theme::Theme;
use crate::ui::utils::presentation::{ComponentTheme, ControlSize};
use crate::ui::resizable::{ResizablePanel, ResizeChange, resizable};
use gpui::{Axis, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};

pub struct BasicResizableExample {
    horizontal: Vec<f32>,
    vertical: Vec<f32>,
}
impl BasicResizableExample {
    pub fn new() -> Self {
        Self {
            horizontal: vec![50., 50.],
            vertical: vec![25., 75.],
        }
    }
}
impl Render for BasicResizableExample {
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
        let nested = resizable("vertical", self.vertical.clone(), window, cx)
            .axis(Axis::Vertical)
            .with_handle(true)
            .panel(ResizablePanel::new(cell("Two")))
            .panel(ResizablePanel::new(cell("Three")))
            .on_change(cx.listener(|this, change: &ResizeChange, _, cx| {
                this.vertical = change.sizes.clone();
                cx.notify();
            }));
        resizable("horizontal", self.horizontal.clone(), window, cx)
            .with_handle(true)
            .w_full()
            .max_w(px(384.))
            .h(px(200.))
            .border_1()
            .border_color(theme.border)
            .rounded(px(tokens.shape.radii(&tokens).container))
            .panel(ResizablePanel::new(cell("One")))
            .panel(ResizablePanel::new(nested))
            .on_change(cx.listener(|this, change: &ResizeChange, _, cx| {
                this.horizontal = change.sizes.clone();
                cx.notify();
            }))
    }
}
