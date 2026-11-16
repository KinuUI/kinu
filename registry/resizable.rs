use crate::theme::Theme;
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, TextRole};
use gpui::{App, BoxShadow, ElementId, StyleRefinement, Styled, Window, point, px};
pub use kinu_ui::{PanelLimits, ResizablePanel, ResizeChange, ResizeReason, ResizeCollapseEdge, ResizeMotion};

/// Creates an editable separator appearance over native controlled panel resizing.
pub fn resizable(
    id: impl Into<ElementId>,
    sizes: Vec<f32>,
    window: &Window,
    cx: &App,
) -> kinu_ui::Resizable {
    kinu_ui::Resizable::new(id, sizes).appearance(presentation(window, cx))
        .collapse_motion(crate::ui::utils::motion::resize_motion(ComponentTheme::current(cx).motion.slow))
}
pub(crate) fn presentation(window: &Window, cx: &App) -> kinu_ui::ResizableAppearance {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let body = TextRole::Body.metrics(tokens.size, &tokens);
    let compact = tokens.size == ControlSize::Compact;
    kinu_ui::ResizableAppearance {
        group: StyleRefinement::default()
            .font_family(tokens.typography.family.clone())
            .font_variations(tokens.typography.normal.variations())
            .text_size(px(body.size))
            .line_height(px(body.line_height))
            .text_color(theme.foreground),
        handle: StyleRefinement::default().bg(theme.border),
        focus: StyleRefinement::default().shadow(vec![BoxShadow {
            color: theme.brand.into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        }]),
        grip: StyleRefinement::default()
            .w(px(if compact { 3. } else { 4. }))
            .h(px(if compact { 20. } else { 24. }))
            .rounded(px(tokens.shape.radii(&tokens).item.min(2.)))
            .bg(theme.border),
    }
}
