use gpui::{Context, FontWeight, IntoElement, Render, Window, div, prelude::*, px, rgb};
use kinu_ui::{Button, ColorScheme, Drawer, DrawerEdge, PopupActions};

pub struct BasicDrawer {
    open: bool,
    actions: PopupActions,
}
impl BasicDrawer {
    pub fn new() -> Self {
        Self {
            open: false,
            actions: PopupActions::new(),
        }
    }
}
impl Render for BasicDrawer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink = if dark { rgb(0xffffff) } else { rgb(0x171717) };
        let paper = if dark { rgb(0x171717) } else { rgb(0xffffff) };
        let close = self.actions.clone();
        let trigger = Button::new("open-dialog")
            .accessibility_label("Open drawer")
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
            .child("Open drawer");
        let content = div()
            .w(px(320.))
            .h_full()
            .p(px(24.))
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
                            .id("drawer-heading")
                            .role(gpui::Role::Heading)
                            .text_size(px(16.))
                            .line_height(px(24.))
                            .font_weight(FontWeight::BOLD)
                            .child("Drawer"),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .child("Drag the title to dismiss this drawer."),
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
        Drawer::new("side-drawer", self.open)
            .edge(DrawerEdge::Right)
            .drag_handle(div().absolute().top_0().left_0().w_full().h(px(48.)))
            .trigger(trigger)
            .content(content)
            .title("Drawer")
            .description("Drag the title to dismiss this drawer.")
            .actions(self.actions.clone())
            .on_open_change(move |open, _, _, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.open = open;
                    cx.notify();
                });
            })
    }
}
