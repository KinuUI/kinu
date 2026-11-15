use crate::ui::banner::{BannerContrast, BannerStatus, action_button, banner, dismiss_icon};
use crate::ui::button::ButtonVariant;
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{BannerAction, BannerActionPriority, BannerPlacement};

pub struct BannerPreview {
    open: bool,
}
impl BannerPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { open: true }
    }
}
impl Render for BannerPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        div().w_full().max_w(px(520.)).child(
            banner(
                "notice",
                self.open,
                BannerStatus::Success,
                BannerContrast::Low,
                BannerPlacement::Inline,
                window,
                cx,
            )
            .title("Kinu is installed")
            .description("Button, Card and Dialog were added to components/ui.")
            .action(BannerAction::new("docs", BannerActionPriority::Primary, {
                move |facts, window, cx| {
                    action_button(facts, ButtonVariant::Primary, window, cx)
                        .label("Open the docs")
                        .into_any_element()
                }
            }))
            .action(BannerAction::new("add", BannerActionPriority::Secondary, {
                move |facts, window, cx| {
                    action_button(facts, ButtonVariant::Secondary, window, cx)
                        .label("Add more")
                        .into_any_element()
                }
            }))
            .dismiss_icon(dismiss_icon(cx))
            .on_open_change(move |open, window, cx| change(&open, window, cx)),
        )
    }
}
