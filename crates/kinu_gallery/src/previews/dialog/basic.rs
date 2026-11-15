use gpui::{Context, FontWeight, IntoElement, Render, Window, div, prelude::*, px, rgb};
use kinu_ui::{Button, ColorScheme, Dialog, PopupActions};

pub struct BasicDialog {
    open: bool,
    actions: PopupActions,
}
impl BasicDialog {
    pub fn new() -> Self {
        Self {
            open: false,
            actions: PopupActions::new(),
        }
    }
}
impl Render for BasicDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink = if dark { rgb(0xffffff) } else { rgb(0x171717) };
        let paper = if dark { rgb(0x171717) } else { rgb(0xffffff) };
        let close = self.actions.clone();
        let trigger = Button::new("open-dialog")
            .accessibility_label("View notifications")
            .flex()
            .items_center()
            .justify_center()
            .line_height(gpui::relative(1.))
            .h(px(32.))
            .px(px(12.))
            .border_1()
            .border_color(ink)
            .bg(paper)
            .text_color(ink)
            .text_size(px(14.))
            .child("View notifications");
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
                            .id("dialog-heading")
                            .role(gpui::Role::Heading)
                            .text_size(px(16.))
                            .line_height(px(24.))
                            .font_weight(FontWeight::BOLD)
                            .child("Notifications"),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .child("You are all caught up. Good job!"),
                    ),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("close-dialog")
                        .accessibility_label("Close")
                        .flex()
                        .items_center()
                        .justify_center()
                        .line_height(gpui::relative(1.))
                        .h(px(32.))
                        .px(px(12.))
                        .border_1()
                        .border_color(ink)
                        .bg(paper)
                        .text_color(ink)
                        .text_size(px(14.))
                        .child("Close")
                        .on_click(move |_, window, cx| {
                            close.close(window, cx).expect("mounted dialog action");
                        }),
                ),
            );
        let view = cx.entity().downgrade();
        Dialog::new("notifications-dialog", self.open)
            .trigger(trigger)
            .content(content)
            .title("Notifications")
            .description("You are all caught up. Good job!")
            .actions(self.actions.clone())
            .on_open_change(move |open, _, _, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.open = open;
                    cx.notify();
                });
            })
    }
}
