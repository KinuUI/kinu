use crate::ui::dialog::{self, DialogSize};
use crate::ui::utils::motion::popup_motion;
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, SurfaceLevel, TextRole, ThemeScheme};
use gpui::{
    App, Div, ElementId, InteractiveElement, ParentElement, Refineable, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, px,
};
pub use kinu_ui::{
    DrawerEdge, DrawerOpenChangeReason, DrawerSnapMode, DrawerSnapPoint, PopupActions,
};

pub(crate) struct DrawerPresentation {
    pub surface: StyleRefinement,
    pub header: StyleRefinement,
    pub title: StyleRefinement,
    pub description: StyleRefinement,
    pub footer: StyleRefinement,
    pub handle: StyleRefinement,
    pub handle_grip: StyleRefinement,
    pub overlay: gpui::Hsla,
    pub blur_radius: gpui::Pixels,
}
pub(crate) fn presentation(edge: DrawerEdge, window: &Window, cx: &App) -> DrawerPresentation {
    let tokens = ComponentTheme::current(cx);
    let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark {
        ThemeScheme::Dark
    } else { ThemeScheme::Light };
    let level = SurfaceLevel::current(window).elevated(2);
    let colors = tokens.extras(scheme);
    let viewport = window.viewport_size();
    let vertical = matches!(edge, DrawerEdge::Top | DrawerEdge::Bottom);
    let compact = tokens.size == ControlSize::Compact;
    let inset = if compact { 12. } else { 16. };
    let body = TextRole::Body.metrics(tokens.size, &tokens);
    let heading = TextRole::Title.metrics(tokens.size, &tokens);
    let radius = px(tokens.shape.radii(&tokens).container);
    let mut surface = StyleRefinement::default().relative().flex().flex_col().min_h(px(0.))
        .bg(level.color(scheme, &tokens)).shadow(level.shadows(scheme, &tokens))
        .text_color(gpui::Hsla::from(colors.foreground))
        .font_family(tokens.typography.family.clone())
        .font_weight(tokens.typography.normal.weight)
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(body.size)).line_height(px(body.line_height));
    surface = if vertical {
        surface.w(viewport.width).max_h((viewport.height - px(96.)).max(px(0.)))
    } else {
        surface.w(dialog::dialog_width(DialogSize::Small, tokens.size, viewport.width))
            .h(viewport.height)
    };
    surface = match edge {
        DrawerEdge::Bottom => surface.rounded_tl(radius).rounded_tr(radius),
        DrawerEdge::Top => surface.rounded_bl(radius).rounded_br(radius),
        DrawerEdge::Left | DrawerEdge::Right => surface,
    };
    let header = StyleRefinement::default().flex().flex_col().flex_none().gap(px(6.))
        .p(px(inset)).pt(px(24.)).pb(px(0.));
    let title = StyleRefinement::default().text_size(px(heading.size)).line_height(px(heading.line_height))
        .font_weight(tokens.typography.semibold.weight)
        .font_variations(tokens.typography.semibold.variations());
    let description = StyleRefinement::default().text_color(gpui::Hsla::from(colors.muted_foreground))
        .text_size(px(body.size)).line_height(px(body.line_height));
    let mut handle_grip = StyleRefinement::default().bg(gpui::Hsla::from(colors.muted_foreground))
        .rounded(px(2.)).flex_none();
    handle_grip = if vertical { handle_grip.w(px(if compact { 32. } else { 40. })).h(px(4.)) }
        else { handle_grip.h(px(if compact { 32. } else { 40. })).w(px(4.)) };
    let handle = match edge {
        DrawerEdge::Bottom => StyleRefinement::default().top(px(0.)).left(px(0.)).w_full().h(px(20.))
            .flex().items_center().justify_center(),
        DrawerEdge::Top => StyleRefinement::default().bottom(px(0.)).left(px(0.)).w_full().h(px(20.))
            .flex().items_center().justify_center(),
        DrawerEdge::Left => StyleRefinement::default().right(px(0.)).top(px(0.)).h_full().w(px(12.))
            .flex().items_center().justify_center(),
        DrawerEdge::Right => StyleRefinement::default().left(px(0.)).top(px(0.)).h_full().w(px(12.))
            .flex().items_center().justify_center(),
    };
    let backdrop = dialog::backdrop(window, cx);
    DrawerPresentation {
        surface, header, title, description, handle, handle_grip,
        footer: StyleRefinement::default().mt_auto().flex().flex_col().flex_none()
            .gap(px(8.)).p(px(inset)).pt(px(0.)),
        overlay: backdrop.color,
        blur_radius: backdrop.blur_radius,
    }
}

/// Styles the native controlled drawer while preserving its drag, focus, and dismissal rules.
pub fn drawer(
    id: impl Into<ElementId>,
    open: bool,
    edge: DrawerEdge,
    trigger: kinu_ui::Button,
    mut content: Div,
    window: &Window,
    cx: &App,
) -> kinu_ui::Drawer {
    let p = presentation(edge, window, cx);
    content.style().refine(&p.surface);
    let mut grip = div();
    grip.style().refine(&p.handle_grip);
    let mut handle = div().absolute().child(grip);
    handle.style().refine(&p.handle);
    kinu_ui::Drawer::new(id, open)
        .edge(edge)
        .backdrop_opacity(|progress| 1. - progress)
        .trigger(trigger)
        .content(content)
        .drag_handle(handle)
        .motion(kinu_ui::PopupMotion {
            initial_opacity: 1.,
            initial_scale: 1.,
            ..popup_motion(ComponentTheme::current(cx).motion.moderate, px(0.))
        })
        .motion_distance(
            gpui::TranslationLength {
                absolute: px(2.).into(),
                fraction: 1.,
            },
            gpui::TranslationLength {
                absolute: px(2.).into(),
                fraction: 1.,
            },
        )
        .backdrop(kinu_ui::PopupBackdrop {
            color: p.overlay,
            blur_radius: p.blur_radius,
        })
        .backdrop_motion(kinu_ui::PopupFade {
            enter: ComponentTheme::current(cx).motion.moderate.entering(),
            exit: ComponentTheme::current(cx).motion.moderate.exiting(),
            initial_opacity: 0.,
        })
}
/// Uses viewport-height content for a caller-controlled set of snap points.
pub fn snapping_drawer(
    id: impl Into<ElementId>,
    open: bool,
    edge: DrawerEdge,
    trigger: kinu_ui::Button,
    content: Div,
    points: Vec<DrawerSnapPoint>,
    active: Option<DrawerSnapPoint>,
    window: &Window,
    cx: &App,
) -> kinu_ui::Drawer {
    drawer(
        id,
        open,
        edge,
        trigger,
        content.h(window.viewport_size().height),
        window,
        cx,
    )
    .snap_points(points, active)
    .backdrop_opacity(|progress| (1. - progress).max(0.5))
}

pub fn drawer_header(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    edge: DrawerEdge,
    window: &Window,
    cx: &App,
) -> Div {
    let p = presentation(edge, window, cx);
    let mut title = div()
        .id(id)
        .role(gpui::Role::Heading)
        .aria_level(2)
        .child(title.into());
    title.style().refine(&p.title);
    let mut description = div().child(description.into());
    description.style().refine(&p.description);
    let mut header = div().child(title).child(description);
    header.style().refine(&p.header);
    header
}
pub fn drawer_footer(window: &Window, cx: &App) -> Div {
    let mut footer = div();
    footer
        .style()
        .refine(&presentation(DrawerEdge::Bottom, window, cx).footer);
    footer
}
