use gpui::{
    BoxShadow, Context, FontWeight, Hsla, IntoElement, Oklcha, Render, Window, div, prelude::*, px,
};
use kinu_ui::{Button, ColorScheme, Toast, ToastActions};

pub struct BasicToast {
    open: bool,
    count: u32,
    actions: ToastActions,
}
impl BasicToast {
    pub fn new() -> Self {
        Self {
            open: false,
            count: 0,
            actions: ToastActions::new(),
        }
    }
}
impl Render for BasicToast {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let ink: Hsla = Oklcha::new(if dark { 1. } else { 0.145 }, 0., 0., 1.).into();
        let paper: Hsla = Oklcha::new(if dark { 0.145 } else { 1. }, 0., 0., 1.).into();
        let hover: Hsla = Oklcha::new(if dark { 0.269 } else { 0.97 }, 0., 0., 1.).into();
        let active: Hsla = Oklcha::new(if dark { 0.371 } else { 0.922 }, 0., 0., 1.).into();
        let title = format!("Toast {} created", self.count);
        let create = button("create-toast", "Create toast", ink, paper, hover, active).on_click(
            cx.listener(|this, _, _, cx| {
                this.count += 1;
                this.open = true;
                cx.notify();
            }),
        );
        let actions = self.actions.clone();
        let dismiss = button("dismiss-toast", "Dismiss", ink, paper, hover, active)
            .flex_shrink_0()
            .on_click(move |_, window, cx| {
                actions.close(window, cx).expect("mounted toast action");
            });
        let content = div()
            .w_full()
            .border_1()
            .border_color(ink)
            .bg(paper)
            .text_color(ink)
            .shadow(if dark {
                Vec::new()
            } else {
                vec![BoxShadow::new(px(4.), px(4.), gpui::hsla(0., 0., 0., 0.12))]
            })
            .flex()
            .items_center()
            .gap(px(16.))
            .p(px(12.))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::BOLD)
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .child("This is a toast notification."),
                    ),
            )
            .child(dismiss);
        let view = cx.entity().downgrade();
        let toast = Toast::new("created-toast", self.open)
            .w_full()
            .title(title)
            .description("This is a toast notification.")
            .content(content)
            .actions(self.actions.clone())
            .on_open_change(move |open, _, _, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.open = open;
                    cx.notify();
                });
            });
        div()
            .w(px(360.))
            .flex()
            .flex_col()
            .items_start()
            .gap(if self.open { px(16.) } else { px(0.) })
            .child(create)
            .child(toast)
    }
}

fn button(
    id: &'static str,
    label: &'static str,
    ink: Hsla,
    paper: Hsla,
    hover: Hsla,
    active: Hsla,
) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .h(px(32.))
        .px(px(12.))
        .border_1()
        .border_color(ink)
        .rounded_none()
        .bg(paper)
        .text_color(ink)
        .text_size(px(14.))
        .font_weight(FontWeight::NORMAL)
        .line_height(gpui::relative(1.))
        .whitespace_nowrap()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(active))
        .focus_visible(move |style| {
            style
                .outline_width(px(2.))
                .outline_offset(px(-1.))
                .outline_color(ink)
        })
        .child(label)
}
