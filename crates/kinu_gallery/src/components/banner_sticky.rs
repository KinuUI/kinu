use crate::ui::banner::{BannerContrast, BannerStatus, action_button, banner, dismiss_icon};
use crate::ui::button::ButtonVariant;
use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use gpui::{
    Context,
    InteractiveElement,
    IntoElement,
    ParentElement,
    Render,
    StatefulInteractiveElement,
    Styled,
    Window,
    div,
    px,
    relative,
};
use kinu_ui::{BannerAction, BannerActionPriority, BannerPlacement, ColorScheme};

pub struct BannerStickyPreview {
    open: bool,
}
impl BannerStickyPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { open: true }
    }
}
impl Render for BannerStickyPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let scheme = match ColorScheme::current(window, cx) {
            ColorScheme::Light => ThemeScheme::Light,
            ColorScheme::Dark => ThemeScheme::Dark,
        };
        let colors = tokens.extras(scheme);
        let muted = gpui::rgb(match scheme {
            ThemeScheme::Light => 0xf4f4f5,
            ThemeScheme::Dark => 0x1e1e1e,
        });
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let notice = banner(
            "maintenance",
            self.open,
            BannerStatus::Warning,
            BannerContrast::Low,
            BannerPlacement::Sticky,
            window,
            cx,
        )
        .title("Registry maintenance tonight at 22:00 UTC")
        .action(BannerAction::new(
            "details",
            BannerActionPriority::Secondary,
            {
                move |facts, window, cx| {
                    action_button(facts, ButtonVariant::Secondary, window, cx)
                        .label("Details")
                        .into_any_element()
                }
            },
        ))
        .dismiss_icon(dismiss_icon(cx))
        .on_open_change(move |open, window, cx| change(&open, window, cx));
        let header = div()
            .flex()
            .h(px(44.))
            .flex_none()
            .items_center()
            .gap(px(16.))
            .px(px(16.))
            .border_b_1()
            .border_color(gpui::Hsla::from(colors.border).opacity(0.6))
            .child(div().size(px(20.)).rounded(px(6.)).bg(muted))
            .child(
                div().flex().gap(px(12.)).children(
                    [40., 48., 36.]
                        .into_iter()
                        .map(|width| div().w(px(width)).h(px(10.)).rounded_full().bg(muted)),
                ),
            )
            .child(div().ml_auto().size(px(24.)).rounded_full().bg(muted));
        let rows = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(20.))
            .child(
                div()
                    .h(px(12.))
                    .w(relative(1. / 3.))
                    .rounded_full()
                    .bg(muted),
            )
            .children(
                [
                    92., 84., 88., 60., 95., 78., 86., 70., 50., 90., 82., 94., 66., 88., 74., 58.,
                ]
                .into_iter()
                .map(|width| {
                    div()
                        .h(px(10.))
                        .w(relative(width / 100.))
                        .rounded_full()
                        .bg(muted)
                }),
            );
        div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(560.))
            .h(px(300.))
            .overflow_hidden()
            .rounded(px(12.))
            .border_1()
            .border_color(gpui::Hsla::from(colors.border).opacity(0.6))
            .bg(gpui::Hsla::from(colors.background))
            .child(
                div()
                    .id("page-content")
                    .flex()
                    .flex_col()
                    .min_h(px(0.))
                    .flex_1()
                    .overflow_y_scroll()
                    .child(header)
                    .child(notice.flex_none())
                    .child(rows.flex_none()),
            )
    }
}
