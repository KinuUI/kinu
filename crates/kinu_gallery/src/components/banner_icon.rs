use crate::ui::banner::{BannerContrast, BannerStatus, banner};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, Render, Styled, Window, px};
use kinu_ui::BannerPlacement;

pub struct BannerIconPreview;
impl BannerIconPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for BannerIconPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        banner(
            "new-components",
            true,
            BannerStatus::Default,
            BannerContrast::Low,
            BannerPlacement::Inline,
            window,
            cx,
        )
        .title("3 new components since your last visit")
        .icon(|_, _| {
            Icon::new(IconName::Bell)
                .size(20.)
                .stroke_width(1.5)
                .into_any_element()
        })
        .w_full()
        .max_w(px(520.))
    }
}
