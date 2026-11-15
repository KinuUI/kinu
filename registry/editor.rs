use crate::theme::Theme;
use crate::ui::context_menu::present_context_menu;
use crate::ui::icon::{Icon, IconName};
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, Shape, SurfaceLevel, ThemeScheme, TextRole};
use gpui::{
    App, Entity, IntoElement, ParentElement, Refineable, RenderOnce, StyleRefinement, Styled, Window, px,
};
use kinu_ui::{Editor as EditorPrimitive, EditorAppearance, EditorState};

/// An application-owned document with theme-driven presentation.
/// Editing, native input, selection, history and scrolling belong to EditorState.
#[derive(IntoElement)]
pub struct Editor {
    state: Entity<EditorState>,
    size: Option<ControlSize>,
    shape: Option<Shape>,
    style: StyleRefinement,
}
impl Editor {
    pub fn new(state: &Entity<EditorState>) -> Self {
        Self {
            state: state.clone(),
            size: None,
            shape: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }
    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = Some(shape);
        self
    }
}
impl Styled for Editor {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Editor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut settings = ComponentTheme::current(cx);
        if let Some(size) = self.size { settings.size = size; }
        if let Some(shape) = self.shape { settings.shape = shape; }
        let theme = Theme::current(window, cx);
        self.state.update(cx, |state, cx| {
            state.set_syntax_theme(theme.syntax_highlights(), cx);
            state.set_appearance(EditorAppearance {
                selection: Some(gpui::Hsla::from(theme.brand).opacity(0.25)),
                caret: Some(theme.foreground.into()),
            }, cx);
            state.set_diagnostic_colors(kinu_ui::EditorDiagnosticColors {
                error: Some(theme.destructive.into()), warning: Some(theme.warning.into()),
                info: Some(theme.info.into()), hint: Some(theme.muted_foreground.into()),
            }, cx);
        });
        let transition = gpui::StyleTransition::colors(settings.motion.animations.color.animation());
        let search_settings = settings.clone();
        let completion_surface = settings.clone();
        let completion_rows = settings.clone();
        let action_surface = settings.clone();
        let action_rows = settings.clone();
        let hover_settings = settings.clone();
        let diagnostic_settings = settings.clone();
        let mut primitive = EditorPrimitive::new(&self.state)
            .context_menu(|menu, window, cx| present_context_menu(menu, window, cx))
            .fold_indicator(|state, _, _| {
                use gpui::IntoElement as _;
                Icon::new(if state.folded { IconName::ChevronRight } else { IconName::ChevronDown })
                    .size(12.).into_any_element()
            })
            .search_style(move |part, window, cx| {
                let theme = Theme::current(window, cx);
                let control = search_settings.size.metrics(&search_settings);
                let text = TextRole::Caption.metrics(search_settings.size, &search_settings);
                let common = StyleRefinement::default().font_family(theme.font_sans.clone())
                    .text_size(px(text.size)).line_height(px(text.line_height)).text_color(gpui::Hsla::from(theme.foreground));
                match part {
                    kinu_ui::EditorSearchPart::Panel => common.bg(gpui::Hsla::from(theme.popover))
                        .border_b_1().border_color(gpui::Hsla::from(theme.border)).p(px(control.gap)),
                    kinu_ui::EditorSearchPart::Input => common.h(px(control.control_height)).px(px(control.gap))
                        .border_1().border_color(gpui::Hsla::from(theme.border))
                        .rounded(px(search_settings.shape.radii(&search_settings).container)),
                    kinu_ui::EditorSearchPart::Button => common.h(px(control.control_height)).px(px(control.gap))
                        .flex().items_center().justify_center().rounded(px(search_settings.shape.radii(&search_settings).container)),
                }
            })
            .completion_style(move |window, cx| provider_surface(&completion_surface, window, cx))
            .completion_content(move |item, selected, window, cx| {
                let theme = Theme::current(window, cx);
                provider_row(item.label.clone().into(), item.detail.clone().map(Into::into), &completion_rows, window, cx)
                    .bg(if selected { theme.hover() } else { gpui::transparent_black() })
            })
            .code_action_style(move |window, cx| provider_surface(&action_surface, window, cx))
            .code_action_content(move |item, selected, window, cx| {
                let theme = Theme::current(window, cx);
                provider_row(item.action.title.clone().into(), item.action.disabled.as_ref().map(|disabled| disabled.reason.clone().into()), &action_rows, window, cx)
                    .bg(if selected { theme.hover() } else { gpui::transparent_black() })
                    .opacity(if item.action.disabled.is_some() { 0.5 } else { 1. })
            })
            .hover_content(move |hover, window, cx| {
                use kinu_ui::editor_protocol::HoverContents;
                let paragraphs = match &hover.contents {
                    HoverContents::Scalar(value) => vec![marked_text(value)],
                    HoverContents::Array(values) => values.iter().map(marked_text).collect(),
                    HoverContents::Markup(value) => vec![value.value.clone()],
                };
                let control = hover_settings.size.metrics(&hover_settings);
                let mut content = gpui::div().flex().flex_col().gap(px(control.gap)).p(px(control.horizontal_padding))
                    .children(paragraphs.into_iter().map(|value| gpui::div().child(value)));
                content.style().refine(&provider_surface(&hover_settings, window, cx));
                content
            })
            .diagnostic_content(move |diagnostic, window, cx| {
                let theme = Theme::current(window, cx);
                let control = diagnostic_settings.size.metrics(&diagnostic_settings);
                let text = TextRole::Caption.metrics(diagnostic_settings.size, &diagnostic_settings);
                let (icon, color) = match diagnostic.severity {
                    kinu_ui::EditorDiagnosticSeverity::Error => (IconName::CircleAlert, theme.destructive),
                    kinu_ui::EditorDiagnosticSeverity::Warning => (IconName::TriangleAlert, theme.warning),
                    kinu_ui::EditorDiagnosticSeverity::Info => (IconName::Info, theme.info),
                    kinu_ui::EditorDiagnosticSeverity::Hint => (IconName::Info, theme.muted_foreground),
                };
                let mut content = gpui::div().flex().items_start().gap(px(control.gap)).p(px(control.horizontal_padding))
                    .child(gpui::div().flex_none().h(px(text.line_height)).flex().items_center().text_color(gpui::Hsla::from(color))
                        .child(Icon::new(icon).size(text.size)))
                    .child(gpui::div().flex_1().min_w_0().child(diagnostic.message.clone()));
                content.style().refine(&provider_surface(&diagnostic_settings, window, cx));
                content
            })
            .style_with_state(move |state, window, cx| {
                let theme = Theme::current(window, cx);
                let control = settings.size.metrics(&settings);
                let text = TextRole::Body.metrics(settings.size, &settings);
                // Document surfaces use a container corner rather than a pill control.
                let radius = settings.shape.popup().radii(&settings).container;
                StyleRefinement::default()
                    .w_full().min_w(px(0.)).min_h(px(0.)).h(px(240.))
                    .p(px(control.horizontal_padding))
                    .border_1()
                    .border_color(if state.focused && !state.disabled {
                        gpui::Hsla::from(theme.foreground).opacity(0.4)
                    } else { theme.border.into() })
                    .rounded(px(radius))
                    .bg(if state.hovered && !state.focused && !state.disabled {
                        theme.hover()
                    } else { gpui::transparent_black() })
                    .font_family(theme.font_mono)
                    .font_weight(settings.typography.normal.weight)
                    .text_size(px(text.size))
                    .line_height(px(text.line_height))
                    .text_color(gpui::Hsla::from(theme.foreground))
                    .opacity(if state.disabled { 0.5 } else { 1. })
            })
            .transition(transition);
        primitive.style().refine(&self.style);
        primitive
    }
}

fn provider_surface(settings: &ComponentTheme, window: &Window, cx: &App) -> StyleRefinement {
    let theme = Theme::current(window, cx);
    let metrics = TextRole::Caption.metrics(settings.size, settings);
    let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark {
        ThemeScheme::Dark
    } else { ThemeScheme::Light };
    StyleRefinement::default().w(px(320.)).min_h(px(0.))
        .rounded(px(settings.shape.popup().radii(settings).container))
        .bg(SurfaceLevel::Three.color(scheme, settings))
        .shadow(SurfaceLevel::Three.shadows(scheme, settings))
        .font_family(theme.font_sans).font_weight(settings.typography.normal.weight)
        .font_variations(settings.typography.normal.variations())
        .text_size(px(metrics.size)).line_height(px(metrics.line_height))
        .text_color(gpui::Hsla::from(theme.foreground))
}
fn provider_row(label: gpui::SharedString, detail: Option<gpui::SharedString>, settings: &ComponentTheme, window: &Window, cx: &App) -> gpui::Div {
    let theme = Theme::current(window, cx);
    let control = settings.size.metrics(settings);
    let text = TextRole::Caption.metrics(settings.size, settings);
    gpui::div().flex().items_center().w_full().h(px(control.control_height))
        .gap(px(control.gap)).px(px(control.horizontal_padding))
        .rounded(px(settings.shape.popup().radii(settings).item))
        .font_family(theme.font_sans).font_weight(settings.typography.normal.weight)
        .font_variations(settings.typography.normal.variations())
        .text_size(px(text.size)).line_height(px(text.line_height))
        .text_color(gpui::Hsla::from(theme.foreground))
        .child(gpui::div().flex_none().child(Icon::new(IconName::Code).size(text.size)))
        .child(gpui::div().flex_1().min_w_0().truncate().child(label))
        .children(detail.map(|detail| gpui::div().flex_none().text_color(gpui::Hsla::from(theme.muted_foreground)).child(detail)))
}
fn marked_text(value: &kinu_ui::editor_protocol::MarkedString) -> String {
    match value {
        kinu_ui::editor_protocol::MarkedString::String(value) => value.clone(),
        kinu_ui::editor_protocol::MarkedString::LanguageString(value) => value.value.clone(),
    }
}
