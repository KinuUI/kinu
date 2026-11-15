use crate::ui::utils::{motion::popup_motion, presentation::{ComponentTheme, ControlSize, SurfaceLevel, TextRole, ThemeScheme}};
use crate::theme::Theme;
use crate::ui::button::{ButtonSize, ButtonVariant, button_variants};
use crate::ui::icon::{Icon, IconName};
use crate::ui::spinner::Spinner;
use gpui::{
    App, ElementId, Entity, IntoElement, StyleRefinement, Styled, Window,
    div, px,
};
pub use kinu_ui::{
    ToastAction, ToastActionBehavior, ToastDismissReason, ToastId, ToastKind, ToastManager,
    ToastManagerError, ToastMessage, ToastMotion, ToastPriority, ToastSwipeDirection, ToastTimeout,
};
use kinu_ui::{ToastAppearance, ToastGlyph, ToastStack};
use std::rc::Rc;

pub fn toast_motion(cx: &App) -> ToastMotion {
    let tokens = ComponentTheme::current(cx);
    let transition = popup_motion(tokens.motion.moderate, px(0.)).enter;
    let gap = if tokens.size == ControlSize::Compact { 8. } else { 12. };
    ToastMotion {
        transition: transition.clone(), height_transition: transition,
        content_transition: tokens.motion.fast.entering(),
        gap: px(gap), peek: px(gap), scale_step: 0.1, visible_limit: 3,
    }
}
/// Styles the native stack; notification storage and input rules remain in kinu_ui.
pub fn toaster(
    id: impl Into<ElementId>,
    manager: Entity<ToastManager>,
    window: &Window,
    cx: &App,
) -> ToastStack {
    ToastStack::new(id, manager, presentation(window, cx))
}
pub(crate) fn presentation(window: &Window, cx: &App) -> ToastAppearance {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light };
    let level = SurfaceLevel::current(window).elevated(2);
    let compact = tokens.size == ControlSize::Compact;
    let body = TextRole::Body.metrics(tokens.size, &tokens);
    let title = TextRole::Subtitle.metrics(tokens.size, &tokens);
    let icon_size = if compact { 14. } else { 16. };
    let close = button_variants(ButtonVariant::Ghost, ButtonSize::IconSm, window, cx);
    let action = button_variants(ButtonVariant::Outline, ButtonSize::Sm, window, cx);
    let destructive = theme.destructive;
    let close_size = close.icon_size;
    ToastAppearance {
        surface: StyleRefinement::default().relative().h_full()
            .rounded(px(tokens.shape.radii(&tokens).container))
            .bg(level.color(scheme, &tokens)).shadow(level.shadows(scheme, &tokens))
            .text_color(theme.foreground).font_family(tokens.typography.family.clone())
            .font_weight(tokens.typography.normal.weight).font_variations(tokens.typography.normal.variations())
            .text_size(px(body.size)).line_height(px(body.line_height)),
        focus: StyleRefinement::default().outline_width(px(1.)).outline_offset(px(0.))
            .outline_color(gpui::Hsla::from(theme.brand)),
        content: StyleRefinement::default().flex().h_full().items_center()
            .gap(px(if compact { 8. } else { 12. })).overflow_hidden().p(px(if compact { 12. } else { 16. })),
        title: StyleRefinement::default().text_size(px(title.size)).line_height(px(title.line_height))
            .font_weight(tokens.typography.semibold.weight).font_variations(tokens.typography.semibold.variations()),
        description: StyleRefinement::default().text_size(px(body.size)).line_height(px(body.line_height))
            .text_color(theme.muted_foreground),
        close_hit_slop: px(8.),
        close: close.base,
        close_hover: close.hover,
        close_focus: close.focus,
        close_active: close.active,
        action: action.base,
        action_hover: action.hover,
        action_focus: action.focus,
        action_active: action.active,
        control_transition: gpui::StyleTransition::new(
            tokens.motion.animations.control.animation(),
        ),
        glyph: Rc::new(move |glyph| match glyph {
            ToastGlyph::Close => Icon::new(IconName::X).stroke_width(1.5).size(close_size).into_any_element(),
            ToastGlyph::Kind(ToastKind::Default) => div().into_any_element(),
            ToastGlyph::Kind(ToastKind::Success) => Icon::new(IconName::CircleCheck)
                .size(icon_size)
                .into_any_element(),
            ToastGlyph::Kind(ToastKind::Info) => {
                Icon::new(IconName::Info).size(icon_size).into_any_element()
            }
            ToastGlyph::Kind(ToastKind::Warning) => Icon::new(IconName::TriangleAlert)
                .size(icon_size)
                .into_any_element(),
            ToastGlyph::Kind(ToastKind::Error) => Icon::new(IconName::OctagonX)
                .size(icon_size)
                .text_color(destructive)
                .into_any_element(),
            ToastGlyph::Kind(ToastKind::Loading) => Spinner::new("toast-loading")
                .size(px(icon_size))
                .into_any_element(),
        }),
        viewport_width: px(if compact { 336. } else { 384. }),
        viewport_inset: px(16.),
    }
}
