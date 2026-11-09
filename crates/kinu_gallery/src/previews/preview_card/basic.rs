use gpui::{
    BoxShadow, Context, FontWeight, HighlightStyle, Hsla, IntoElement, Oklcha, Render, StyledText,
    Window, div, img, prelude::*, px,
};
use kinu_ui::{Button, ColorScheme, PreviewCard};

pub struct BasicPreviewCard {
    open: bool,
}
impl BasicPreviewCard {
    pub fn new() -> Self {
        Self { open: false }
    }
}
impl Render for BasicPreviewCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let paper: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let trigger = Button::new("typography")
            .accessibility_label("typography")
            .flex()
            .items_center()
            .justify_center()
            .h(px(24.))
            .p(px(0.))
            .text_size(px(16.))
            .line_height(px(24.))
            .text_color(ink)
            .underline()
            .focus_visible(move |style| style.outline_width(px(2.)).outline_color(ink))
            .child("typography")
            .on_click(|_, _, cx| cx.open_url("https://en.wikipedia.org/wiki/Typography"));
        let content = div()
            .w(px(242.))
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .border_1()
            .border_color(ink)
            .bg(paper)
            .text_color(ink)
            .shadow(if dark { Vec::new() } else { vec![BoxShadow::new(px(4.), px(4.), gpui::hsla(0., 0., 0., 0.12))] })
            .child(img("https://images.unsplash.com/photo-1619615391095-dfa29e1672ef?q=80&w=448&h=300").w(px(224.)).h(px(150.)))
            .child(div().text_size(px(14.)).line_height(px(20.)).child(
                StyledText::new("Typography is the art and science of arranging type to make written language clear, visually appealing, and effective in communication.")
                    .with_highlights([(0..10, HighlightStyle { font_weight: Some(FontWeight::BOLD), ..Default::default() })])
            ));
        let view = cx.entity().downgrade();
        div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .text_size(px(16.))
            .line_height(px(24.))
            .text_color(ink)
            .child("The principles of good ")
            .child(
                PreviewCard::new("typography-preview", self.open)
                    .trigger(trigger)
                    .content(content)
                    .side_offset(px(8.))
                    .on_open_change(move |open, _, _, cx| {
                        let _ = view.update(cx, |view, cx| {
                            view.open = open;
                            cx.notify();
                        });
                    }),
            )
            .child(" remain in the digital age.")
    }
}
