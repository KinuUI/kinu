use crate::ui::banner::{BannerContrast, BannerStatus, banner};
use gpui::{Context, IntoElement, Render, Window};
use kinu_ui::BannerPlacement;

pub struct FlowBannerAnatomy;
impl FlowBannerAnatomy {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for FlowBannerAnatomy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        banner(
            "notice",
            true,
            BannerStatus::Info,
            BannerContrast::Low,
            BannerPlacement::Inline,
            window,
            cx,
        )
        .title("Information")
        .description("More detail about this notice.")
    }
}
