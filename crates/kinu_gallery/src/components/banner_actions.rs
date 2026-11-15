use crate::ui::banner::{BannerContrast, BannerStatus, action_button, banner};
use crate::ui::button::ButtonVariant;
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use kinu_ui::{BannerAction, BannerActionPriority, BannerPlacement};

pub struct BannerActionsPreview;
impl BannerActionsPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
fn action(
    id: &'static str,
    label: &'static str,
    variant: ButtonVariant,
    priority: BannerActionPriority,
) -> BannerAction {
    BannerAction::new(id, priority, {
        move |facts, window, cx| {
            action_button(facts, variant, window, cx)
                .label(label)
                .into_any_element()
        }
    })
}
impl Render for BannerActionsPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let trailing = banner(
            "enjoying",
            true,
            BannerStatus::Info,
            BannerContrast::Low,
            BannerPlacement::Inline,
            window,
            cx,
        )
        .title("Enjoying Kinu?")
        .action(action(
            "star",
            "Star on GitHub",
            ButtonVariant::Primary,
            BannerActionPriority::Primary,
        ))
        .action(action(
            "share",
            "Share",
            ButtonVariant::Secondary,
            BannerActionPriority::Secondary,
        ))
        .action(action(
            "later",
            "Later",
            ButtonVariant::Ghost,
            BannerActionPriority::Quiet,
        ));
        let below = banner(
            "registry",
            true,
            BannerStatus::Info,
            BannerContrast::Low,
            BannerPlacement::Inline,
            window,
            cx,
        )
        .title("The registry has new components")
        .description("Run the install command again to pull the latest versions.")
        .action(action(
            "copy",
            "Copy command",
            ButtonVariant::Primary,
            BannerActionPriority::Primary,
        ))
        .action(action(
            "new",
            "What's new",
            ButtonVariant::Secondary,
            BannerActionPriority::Secondary,
        ))
        .action(action(
            "later",
            "Later",
            ButtonVariant::Ghost,
            BannerActionPriority::Quiet,
        ));
        div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(520.))
            .gap(px(12.))
            .child(trailing)
            .child(below)
    }
}
