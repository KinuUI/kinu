use crate::theme::Theme;
use crate::ui::code_block::CodeBlock;
use crate::ui::checkbox::Checkbox;
use crate::ui::separator::Separator;
use crate::ui::table::table_with_tokens;
use crate::ui::scroll_area::scrollbar;
use crate::ui::utils::scroll_fade::scroll_fade;
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, FontWeightStyle, TextRole, ThemeScheme};
use gpui::{prelude::*, App, Edges, Entity, IntoElement, Pixels, Refineable, RenderOnce, StyleRefinement, UnderlineStyle, Window, px};
use kinu_ui::{CheckState, TextView as Primitive, TextViewAppearance, TextViewLink, TextViewNode, TextViewState};
use std::rc::Rc;
type NodeRenderer = Rc<dyn Fn(&TextViewNode, &mut Window, &mut App) -> Option<gpui::AnyElement>>;
type LinkHandler = Rc<dyn Fn(&TextViewLink, &mut Window, &mut App)>;

/// Formatted text using the same typography and theme as application controls.
#[derive(IntoElement)]
pub struct TextView {
    state: Entity<TextViewState>,
    size: Option<ControlSize>,
    height: Option<Pixels>,
    style: StyleRefinement,
    node: Option<NodeRenderer>,
    link: Option<LinkHandler>,
}
impl TextView {
    pub fn new(state: &Entity<TextViewState>) -> Self {
        Self { state: state.clone(), size: None, height: None, style: StyleRefinement::default(), node: None, link: None }
    }
    pub fn size(mut self, size: ControlSize) -> Self { self.size = Some(size); self }
    pub fn viewport_height(mut self, height: Pixels) -> Self { self.height = Some(height); self }
    pub fn render_node(mut self, render: impl Fn(&TextViewNode, &mut Window, &mut App) -> Option<gpui::AnyElement> + 'static) -> Self { self.node = Some(Rc::new(render)); self }
    pub fn on_link_click(mut self, handler: impl Fn(&TextViewLink, &mut Window, &mut App) + 'static) -> Self { self.link = Some(Rc::new(handler)); self }
}
impl Styled for TextView { fn style(&mut self) -> &mut StyleRefinement { &mut self.style } }
impl RenderOnce for TextView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut settings = ComponentTheme::current(cx);
        if let Some(size) = self.size { settings.size = size; }
        let theme = Theme::current(window, cx);
        let body = TextRole::Body.metrics(settings.size, &settings);
        let caption = TextRole::Caption.metrics(settings.size, &settings);
        let text_style = |role: TextRole, weight: FontWeightStyle| {
            let metrics = role.metrics(settings.size, &settings);
            StyleRefinement::default().font_family(theme.font_sans.clone())
                .font_weight(weight.weight).font_variations(weight.variations())
                .text_size(px(metrics.size)).line_height(px(metrics.line_height)).text_color(theme.foreground).text
        };
        let compact = settings.size == ControlSize::Compact;
        let mut appearance = TextViewAppearance::default();
        appearance.text.body = text_style(TextRole::Body, settings.typography.normal);
        appearance.text.body.color = Some(theme.muted_foreground.into());
        appearance.text.h1 = text_style(TextRole::Display, settings.typography.bold);
        appearance.text.h2 = text_style(TextRole::Title, settings.typography.semibold);
        appearance.text.h3 = text_style(TextRole::Subtitle, settings.typography.semibold);
        appearance.text.h4 = appearance.text.h3.clone();
        appearance.text.h5 = appearance.text.h3.clone();
        appearance.text.h6 = appearance.text.h3.clone();
        appearance.text.table_header = Default::default();
        appearance.text.strong = StyleRefinement::default().font_weight(settings.typography.semibold.weight)
            .font_variations(settings.typography.semibold.variations()).text;
        appearance.text.code = StyleRefinement::default().font_family(theme.font_mono.clone())
            .text_size(px(caption.size)).text_color(theme.foreground).text;
        appearance.text.link = StyleRefinement::default().text_color(theme.foreground).text;
        appearance.text.link.underline = Some(UnderlineStyle { thickness: px(1.), color: Some(gpui::Hsla::from(theme.foreground).opacity(0.35)), wavy: false });
        appearance.text.inline_code_background = Some(gpui::Hsla::from(theme.foreground).opacity(0.07));
        appearance.text.inline_code_padding = Edges { top: 0.1, right: 0.3, bottom: 0.1, left: 0.3 };
        appearance.text.inline_code_radius = px(4.);
        appearance.block_gap = px(if compact { 8. } else { 12. });
        appearance.after_heading_gap = px(if compact { 4. } else { 8. });
        appearance.heading_gap = px(if compact { 16. } else { 24. });
        appearance.subheading_gap = px(if compact { 12. } else { 20. });
        appearance.rule_gap = appearance.heading_gap;
        appearance.list_indent = px(if compact { 18. } else { 24. });
        appearance.nested_indent = px(if compact { 16. } else { 20. });
        appearance.item_gap = px(4.);
        appearance.marker_gap = px(4.);
        appearance.quote = StyleRefinement::default().border_l_2().border_color(theme.border).pl(px(body.size));
        appearance.image = StyleRefinement::default().rounded(px(8.));
        appearance.selection = Some(gpui::Hsla::from(theme.brand).opacity(0.25));
        let code_settings = settings.clone();
        let table_settings = settings.clone();
        let checkbox_settings = settings.clone();
        let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light };
        let mut native = Primitive::new(&self.state).appearance(appearance)
            .code_block(move |state, _, _, _| CodeBlock::new(state).size(code_settings.size).copy_button(true).into_any_element())
            .table_factory(move |id, columns, rows, window, cx| {
                table_with_tokens(id, table_settings.clone(), window, cx).columns(columns).rows(rows)
            })
            .separator(|id, _, _| Separator::new(id).into_any_element())
            .task_control(move |id, checked, _, _| {
                Checkbox::new(id, if checked { CheckState::Checked } else { CheckState::Unchecked })
                    .tokens(checkbox_settings.clone()).disabled(true).into_any_element()
            })
            .scrollbar(move |axis, _, _| scrollbar(axis, settings.clone(), scheme))
            .scroll_fade(scroll_fade(gpui::Axis::Vertical));
        if let Some(height) = self.height { native = native.viewport_height(height); }
        if let Some(render) = self.node { native = native.render_node(move |node, window, cx| render(node, window, cx)); }
        if let Some(handler) = self.link { native = native.on_link_click(move |link, window, cx| handler(link, window, cx)); }
        native.style().refine(&self.style);
        native
    }
}
