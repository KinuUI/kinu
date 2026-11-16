use crate::theme::Theme;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use crate::ui::resizable;
use crate::ui::tabs::{TabStripItem, tab_strip, tab_strip_label};
use crate::ui::utils::presentation::{ComponentTheme, SurfaceLevel, ThemeScheme};
use gpui::{App, Entity, IntoElement, ParentElement, StyleRefinement, Styled, Window, div, px};
pub use kinu_ui::{
    DockAxis, DockError, DockEvent, DockNode, DockNodeId, DockPanel, DockPanelId, DockPlacement,
    DockSide, DockSnapshot, DockState,
};

/// Styles retained native Dock panels using the application's shared theme.
pub fn dock(state: &Entity<DockState>, window: &Window, cx: &App) -> kinu_ui::Dock {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    };
    let metrics = tokens.size.metrics(&tokens);
    let background = SurfaceLevel::inherited_color(window, scheme, &tokens);
    kinu_ui::Dock::new(state)
        .collapse_motion(crate::ui::utils::motion::resize_motion(tokens.motion.slow))
        .appearance(kinu_ui::DockAppearance {
            tab: StyleRefinement::default().flex_none().p(px(0.)).cursor_pointer(),
            selected_tab: StyleRefinement::default(),
            tab_bar: StyleRefinement::default()
                .items_center()
                .min_w_0()
                .p(px(4.))
                .gap(px(4.))
                .border_b_1()
                .border_color(theme.border),
            close_button: StyleRefinement::default().flex_none(),
            panel: StyleRefinement::default().bg(background),
            drop_indicator: StyleRefinement::default()
                .bg(theme.brand.opacity(0.12))
                .border_1()
                .border_color(theme.brand.opacity(0.5)),
            resize: resizable::presentation(window, cx),
        })
        .tab_label(|id, item, window, cx| {
            tab_strip_label(
                id,
                &TabStripItem {
                    id: item.id.clone(),
                    label: item.label.clone(),
                    selected: item.selected,
                    disabled: false,
                    focus: item.focus.clone(),
                },
                window,
                cx,
            )
        })
        .tab_strip(|id, native, items, window, cx| {
            let items = items
                .into_iter()
                .map(|item| TabStripItem {
                    id: item.id,
                    label: item.label,
                    selected: item.selected,
                    disabled: false,
                    focus: item.focus,
                })
                .collect();
            div()
                .flex_1()
                .min_w_0()
                .child(tab_strip(id, native, items, window, cx))
                .into_any_element()
        })
        .close_button(|id, window, cx| {
            Button::new(id)
                .variant(ButtonVariant::Ghost)
                .icon_only(true)
                .leading_icon(|style| {
                    Icon::new(IconName::X)
                        .size(f32::from(style.size))
                        .stroke_width(style.stroke_width)
                        .into_any_element()
                })
                .into_primitive(window, cx)
        })
        .bg(background)
        .font_family(tokens.typography.family.clone())
        .font_weight(tokens.typography.normal.weight)
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(metrics.text_size))
        .line_height(px(metrics.line_height))
        .text_color(theme.foreground)
        .border_1()
        .border_color(theme.border)
        .rounded(px(tokens.shape.radii(&tokens).container))
        .overflow_hidden()
}
