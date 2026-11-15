use crate::theme::Theme;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::collapsible::{Collapsible, CollapsiblePanel, PanelRetention};
use crate::ui::icon::{Icon, IconName};
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, TextRole};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct BasicCollapsibleExample {
    open: bool,
}
impl BasicCollapsibleExample {
    pub fn new() -> Self {
        Self { open: false }
    }
}
impl Render for BasicCollapsibleExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let tokens = ComponentTheme::current(cx);
        let compact = tokens.size == ControlSize::Compact;
        let inset = if compact { 12. } else { 16. };
        let gap = if compact { 6. } else { 8. };
        let body = TextRole::Body.metrics(tokens.size, &tokens);
        let subtitle = TextRole::Subtitle.metrics(tokens.size, &tokens);
        let semibold = tokens.typography.semibold;
        let trigger = Button::new("order-trigger")
            .variant(ButtonVariant::Ghost)
            .icon_only(true)
            .accessibility_label("Toggle details")
            .icon_start(Icon::new(IconName::ChevronsUpDown))
            .into_primitive(window, cx);
        Collapsible::new(
            "order-details",
            self.open,
            trigger,
            CollapsiblePanel::new(PanelRetention::Unmount)
                .flex()
                .flex_col()
                .gap(px(gap))
                .child(detail_row("Shipping address", "100 Market St, San Francisco", &theme, &tokens))
                .child(detail_row("Items", "2x Studio Headphones", &theme, &tokens)),
        )
        .trigger_layout(move |trigger| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(inset))
                .px(px(inset))
                .child(div()
                    .text_size(px(subtitle.size))
                    .line_height(px(subtitle.line_height))
                    .font_variations(semibold.variations())
                    .child("Order #4189"))
                .child(trigger)
                .into_any_element()
        })
        .persistent_content(
            div()
                .flex()
                .items_center()
                .justify_between()
                .rounded(px(tokens.shape.radii(&tokens).item))
                .border_1()
                .border_color(theme.border)
                .px(px(inset))
                .py(px(gap))
                .child(div().text_color(theme.muted_foreground).child("Status"))
                .child(div().font_variations(semibold.variations()).child("Shipped")),
        )
        .w(px(350.))
        .max_w_full()
        .flex()
        .flex_col()
        .gap(px(gap))
        .font_family(tokens.typography.family.clone())
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(body.size))
        .line_height(px(body.line_height))
        .text_color(theme.foreground)
        .on_open_change(cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        }))
    }
}
fn detail_row(title: &'static str, value: &'static str, theme: &Theme, tokens: &ComponentTheme) -> impl IntoElement {
    let compact = tokens.size == ControlSize::Compact;
    div()
        .flex()
        .flex_col()
        .rounded(px(tokens.shape.radii(tokens).item))
        .border_1()
        .border_color(theme.border)
        .px(px(if compact { 12. } else { 16. }))
        .py(px(if compact { 6. } else { 8. }))
        .child(div().font_variations(tokens.typography.semibold.variations()).child(title))
        .child(div().text_color(theme.muted_foreground).child(value))
}
