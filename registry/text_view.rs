use crate::theme::Theme;
use crate::ui::code_block::CodeBlock;
use crate::ui::checkbox::Checkbox;
use crate::ui::separator::Separator;
use crate::ui::table::table_with_tokens;
use crate::ui::scroll_area::{scrollbar_with_placement, ScrollbarPlacement};
use crate::ui::utils::scroll_fade::scroll_fade;
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, FontWeightStyle, TextRole, ThemeScheme};
use gpui::{prelude::*, App, Edges, Entity, IntoElement, Pixels, Refineable, RenderOnce, StyleRefinement, UnderlineStyle, Window, px};
use kinu_ui::{CheckState, TextView as Primitive, TextViewAppearance, TextViewLink, TextViewNode, TextViewState};
use std::rc::Rc;
const DISC_MARKER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3" fill="currentColor"/></svg>"#;
const CIRCLE_MARKER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="2.25" fill="none" stroke="currentColor" stroke-width="1.5"/></svg>"#;
const SQUARE_MARKER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="9" y="9" width="6" height="6" fill="currentColor"/></svg>"#;
type NodeRenderer = Rc<dyn Fn(&TextViewNode, &mut Window, &mut App) -> Option<gpui::AnyElement>>;
type LinkHandler = Rc<dyn Fn(&TextViewLink, &mut Window, &mut App)>;

/// Formatted documents with shared controls and caller-selected text presentation.
#[derive(IntoElement)]
pub struct TextView {
    state: Entity<TextViewState>,
    size: Option<ControlSize>,
    height: Option<Pixels>,
    style: StyleRefinement,
    node: Option<NodeRenderer>,
    link: Option<LinkHandler>,
    task: Option<Rc<dyn Fn(&TextViewNode,bool,&mut Window,&mut App)>>,
    host: Option<kinu_ui::document_host::DocumentHost>,
    list_marker_style: kinu_ui::text_view::ListMarkerStyle,
    scrollbar_placement: ScrollbarPlacement,
    bullet_marker_style: Option<gpui::TextStyleRefinement>,
}
impl TextView {
    pub fn new(state: &Entity<TextViewState>) -> Self {
        Self { state: state.clone(), size: None, height: None, style: StyleRefinement::default(), node: None, link: None, task: None, host: None, list_marker_style: kinu_ui::text_view::ListMarkerStyle::Uniform, scrollbar_placement: ScrollbarPlacement::Inset, bullet_marker_style: None }
    }
    /// Sets list-depth presentation independently of document text metrics.
    pub fn list_marker_style(mut self, style: kinu_ui::text_view::ListMarkerStyle) -> Self { self.list_marker_style = style; self }
    /// Uses text-marker typography instead of the default unordered graphics.
    pub fn bullet_marker_style(mut self, style: gpui::TextStyleRefinement) -> Self { self.bullet_marker_style = Some(style); self }
    /// Places the visible thumb without changing scroll state or the edge hit target.
    pub fn scrollbar_placement(mut self, placement: ScrollbarPlacement) -> Self { self.scrollbar_placement = placement; self }
    pub fn on_task_toggle(mut self,handler:impl Fn(&TextViewNode,bool,&mut Window,&mut App)+'static)->Self{self.task=Some(Rc::new(handler));self}
    pub fn document_host(mut self, host: kinu_ui::document_host::DocumentHost) -> Self { self.host = Some(host); self }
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
        let document_color = |theme: &Theme| gpui::Hsla::from(theme.muted_foreground).opacity(1.)
            .blend(gpui::Hsla::from(theme.foreground).opacity(0.75));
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
        appearance.text.body.color = Some(document_color(&theme));
        appearance.text.h1 = text_style(TextRole::Display, settings.typography.bold);
        appearance.text.h2 = text_style(TextRole::Title, settings.typography.semibold);
        appearance.text.h3 = text_style(TextRole::Subtitle, settings.typography.semibold);
        appearance.text.h4 = appearance.text.h3.clone();
        appearance.text.h5 = appearance.text.h3.clone();
        appearance.text.h6 = appearance.text.h3.clone();
        appearance.text.table_header = Default::default();
        appearance.text.list_marker = StyleRefinement::default()
            .font_features(crate::ui::utils::presentation::tabular_numbers()).text;
        let graphic_markers = self.bullet_marker_style.is_none();
        appearance.text.bullet_marker = self.bullet_marker_style;
        appearance.text.strong = StyleRefinement::default().font_weight(settings.typography.semibold.weight)
            .font_variations(settings.typography.semibold.variations()).text;
        appearance.text.table_header = appearance.text.strong.clone();
        appearance.text.table_header.color = Some(theme.foreground.into());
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
        appearance.task_size = px(if compact { 14. } else { 16. });
        appearance.task_gap = px(if compact { 4. } else { 8. });
        appearance.item_gap = px(4.);
        appearance.marker_gap = px(4.);
        appearance.quote = StyleRefinement::default().border_l_2().border_color(theme.border).pl(px(body.size));
        appearance.image = StyleRefinement::default().rounded(px(8.));
        appearance.list_marker_style = self.list_marker_style;
        appearance.selection = Some(gpui::Hsla::from(theme.brand).opacity(0.25));
        let code_settings = settings.clone();
        let mut table_settings = settings.clone();
        for theme in [&mut table_settings.light_theme, &mut table_settings.dark_theme] {
            theme.muted_foreground = gpui::Oklcha::from(gpui::Rgba::from(document_color(theme))).into();
        }
        let checkbox_settings = settings.clone();
        let readonly_checkbox_settings=checkbox_settings.clone();
        let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light };
        let scrollbar_placement = self.scrollbar_placement;
        let marker_style = self.list_marker_style;
        let marker_size = px(if compact { 14. } else { 16. });
        let mut native = Primitive::new(&self.state).appearance(appearance)
            .when(graphic_markers, |view| view.bullet_marker(move |depth, color, _, _| {
                let level = match marker_style { kinu_ui::text_view::ListMarkerStyle::Uniform => 0, kinu_ui::text_view::ListMarkerStyle::Hierarchical => depth % 3 };
                let data = match level { 0 => DISC_MARKER, 1 => CIRCLE_MARKER, _ => SQUARE_MARKER };
                gpui::svg().data(data).size(marker_size).text_color(color).pointer_events(false).into_any_element()
            }))
            .code_block(move |state, _, _, _| CodeBlock::new(state).size(code_settings.size).copy_button(true).into_any_element())
            .table_factory(move |id, columns, rows, window, cx| {
                table_with_tokens(id, table_settings.clone(), window, cx).columns(columns).rows(rows)
            })
            .separator(|id, _, _| Separator::new(id).into_any_element())
            .task_control(move |id, checked, _, _| {
                Checkbox::new(id, if checked { CheckState::Checked } else { CheckState::Unchecked })
                    .tokens(readonly_checkbox_settings.clone()).disabled(true).into_any_element()
            })
            .scrollbar(move |axis, _, _| scrollbar_with_placement(axis, settings.clone(), scheme, scrollbar_placement))
            .scroll_fade(scroll_fade(gpui::Axis::Vertical));
        let task=self.task;
        if let Some(handler)=task {
            let settings=checkbox_settings;
            native=native.on_task_toggle(move|node,value,window,cx|handler(node,value,window,cx))
                .editable_task_control(move|id,checked,action,_,_|Checkbox::new(id,if checked{CheckState::Checked}else{CheckState::Unchecked}).tokens(settings.clone()).on_change(move|value,window,cx|action(*value==CheckState::Checked,window,cx)).into_any_element());
        }
        if let Some(host) = self.host { native = native.document_host(host); }
        if let Some(height) = self.height { native = native.viewport_height(height); }
        if let Some(render) = self.node { native = native.render_node(move |node, window, cx| render(node, window, cx)); }
        if let Some(handler) = self.link { native = native.on_link_click(move |link, window, cx| handler(link, window, cx)); }
        native.style().refine(&self.style);
        native
    }
}
