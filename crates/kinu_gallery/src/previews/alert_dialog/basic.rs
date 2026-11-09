use gpui::{
    Context, ElementId, FontWeight, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px,
    rgb,
};
use kinu_ui::{AlertDialog, Button, ColorScheme, PopupActions};

pub struct BasicAlertDialog {
    open: bool,
    actions: PopupActions,
}
impl BasicAlertDialog {
    pub fn new() -> Self {
        Self {
            open: false,
            actions: PopupActions::new(),
        }
    }
}
fn button(id: impl Into<ElementId>, label: &'static str, ink: Hsla, paper: Hsla) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.))
        .px(px(12.))
        .border_1()
        .border_color(ink)
        .bg(paper)
        .text_color(ink)
        .text_size(px(14.))
        .line_height(gpui::relative(1.))
        .child(label)
}
impl Render for BasicAlertDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = rgb(if dark { 0xffffff } else { 0x171717 }).into();
        let paper: Hsla = rgb(if dark { 0x171717 } else { 0xffffff }).into();
        let red: Hsla = Oklcha::new(
            if dark { 0.704 } else { 0.505 },
            if dark { 0.191 } else { 0.213 },
            if dark { 22.216 } else { 27.518 },
            1.,
        )
        .into();
        let cancel = self.actions.clone();
        let discard = self.actions.clone();
        let content = div()
            .w(px(384.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .border_1()
            .border_color(ink)
            .bg(paper)
            .text_color(ink)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .id("alert-title")
                            .role(gpui::Role::Heading)
                            .text_size(px(16.))
                            .line_height(px(24.))
                            .font_weight(FontWeight::BOLD)
                            .child("Discard draft?"),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .child("You can't undo this action."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(12.))
                    .child(
                        button("cancel", "Cancel", ink, paper).on_click(move |_, window, cx| {
                            cancel.close(window, cx).expect("mounted alert dialog");
                        }),
                    )
                    .child(
                        button("discard", "Discard", ink, paper)
                            .text_color(red)
                            .on_click(move |_, window, cx| {
                                discard.close(window, cx).expect("mounted alert dialog");
                            }),
                    ),
            );
        let view = cx.entity().downgrade();
        AlertDialog::new("discard-alert", self.open)
            .trigger(button("open-alert", "Discard draft", ink, paper).text_color(red))
            .content(content)
            .title("Discard draft?")
            .description("You can't undo this action.")
            .actions(self.actions.clone())
            .on_open_change(move |open, _, _, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.open = open;
                    cx.notify();
                });
            })
    }
}
