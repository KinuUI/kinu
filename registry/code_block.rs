use crate::theme::Theme;
use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::scrollbar;
use crate::ui::utils::scroll_fade::scroll_fade;
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, Shape, SurfaceLevel, ThemeScheme, TextRole};
use gpui::{prelude::*, App, Div, Entity, IntoElement, Pixels, Refineable, RenderOnce, SharedString, StyleRefinement, Window, div, px};
use kinu_ui::{CodeBlock as Primitive, CodeBlockFacts, CodeBlockState};
pub use kinu_ui::CodeBlockLineVariant;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CodeBlockVariant { #[default] Default, Destructive }
type Slot = Rc<dyn Fn(&mut Window, &mut App) -> Div>;
/// A code or output surface. Source, selection and copy feedback belong to the native state.
#[derive(IntoElement)]
pub struct CodeBlock {
    state: Entity<CodeBlockState>, title: Option<SharedString>, copy: bool, wrap: bool,
    numbers: bool, start: usize, variants: Vec<(usize, CodeBlockLineVariant)>,
    height: Option<Pixels>, fade: Option<kinu_ui::ScrollFade>, size: Option<ControlSize>, shape: Option<Shape>, variant: CodeBlockVariant,
    actions: Option<Slot>, footer: Option<Slot>, style: StyleRefinement,
    content_style:StyleRefinement,row_style:StyleRefinement,
}
impl CodeBlock {
    pub fn new(state: &Entity<CodeBlockState>) -> Self { Self { state: state.clone(), title: None, copy: false, wrap: false,
        numbers: false, start: 1, variants: Vec::new(), height: None, fade: None, size: None, shape: None, variant: CodeBlockVariant::Default,
        actions: None, footer: None, style: StyleRefinement::default(),content_style:Default::default(),row_style:Default::default() } }
    pub fn title(mut self, title: impl Into<SharedString>) -> Self { self.title = Some(title.into()); self }
    pub fn copy_button(mut self, visible: bool) -> Self { self.copy = visible; self }
    pub fn wrap(mut self, wrap: bool) -> Self { self.wrap = wrap; self }
    pub fn line_numbers(mut self, numbers: bool) -> Self { self.numbers = numbers; self }
    pub fn start_line(mut self, first: usize) -> Self { self.start = first; self }
    pub fn line_variant(mut self, index: usize, variant: CodeBlockLineVariant) -> Self { self.variants.push((index, variant)); self }
    pub fn max_content_height(mut self, height: Pixels) -> Self { self.height = Some(height); self }
    pub fn scroll_fade(mut self, fade: kinu_ui::ScrollFade) -> Self { self.fade = Some(fade); self }
    pub fn size(mut self, size: ControlSize) -> Self { self.size = Some(size); self }
    pub fn shape(mut self, shape: Shape) -> Self { self.shape = Some(shape); self }
    pub fn variant(mut self, variant: CodeBlockVariant) -> Self { self.variant = variant; self }
    pub fn actions(mut self, render: impl Fn(&mut Window, &mut App) -> Div + 'static) -> Self { self.actions = Some(Rc::new(render)); self }
    pub fn footer(mut self, render: impl Fn(&mut Window, &mut App) -> Div + 'static) -> Self { self.footer = Some(Rc::new(render)); self }
    pub fn content_style(mut self,style:StyleRefinement)->Self{self.content_style=style;self}
    pub fn row_style(mut self,style:StyleRefinement)->Self{self.row_style=style;self}
}
impl Styled for CodeBlock { fn style(&mut self) -> &mut StyleRefinement { &mut self.style } }
fn action_row(state: &Entity<CodeBlockState>, copied: bool, show_copy: bool, custom: Option<&Slot>, window: &mut Window, cx: &mut App) -> Div {
    let mut row = div().flex().items_center().gap(px(4.));
    if let Some(render) = custom { row = row.child(render(window, cx)); }
    if show_copy {
        let state = state.clone();
        row = row.child(Button::new("copy-code").variant(ButtonVariant::Ghost).size(ButtonSize::IconXs)
            .icon_only(true).accessibility_label(if copied { "Copied" } else { "Copy" })
            .child(Icon::new(if copied { IconName::Check } else { IconName::Copy }))
            .on_click(move |_, _, cx| state.update(cx, |state, cx| state.copy_all(cx))));
    }
    row
}
impl RenderOnce for CodeBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut settings = ComponentTheme::current(cx);
        if let Some(size) = self.size { settings.size = size; }
        if let Some(shape) = self.shape { settings.shape = shape; }
        let theme = Theme::current(window, cx);
        let text = TextRole::Body.metrics(settings.size, &settings);
        let caption = TextRole::Caption.metrics(settings.size, &settings);
        let control = settings.size.metrics(&settings);
        let pad = control.horizontal_padding;
        let color: gpui::Hsla = if self.variant == CodeBlockVariant::Destructive { theme.destructive.into() } else { theme.foreground.into() };
        let background = if self.variant == CodeBlockVariant::Destructive { gpui::Hsla::from(theme.destructive).opacity(0.08) }
            else { SurfaceLevel::current(window).elevated(1).color(if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light }, &settings) };
        let mut content_style=StyleRefinement::default().font_family(theme.font_mono.clone()).text_size(px(text.size)).line_height(px(text.line_height)).text_color(color).py(px(control.gap));
        content_style.refine(&self.content_style);
        let mut row_style=StyleRefinement::default().px(px(pad));row_style.refine(&self.row_style);
        let mut native = Primitive::new(&self.state).line_numbers(self.numbers).start_line(self.start).wrap(self.wrap)
            .content_style(content_style)
            .row_style(row_style)
            .gutter_style(StyleRefinement::default().mr(px(control.gap)).text_color(gpui::Hsla::from(theme.muted_foreground)))
            .marker_style(StyleRefinement::default().w(px(text.size)).text_color(gpui::Hsla::from(theme.muted_foreground)))
            .removed_marker_style(StyleRefinement::default().text_color(gpui::Hsla::from(theme.destructive)))
            .line_style(CodeBlockLineVariant::Added, StyleRefinement::default().bg(theme.hover()))
            .line_style(CodeBlockLineVariant::Removed, StyleRefinement::default().bg(gpui::Hsla::from(theme.destructive).opacity(0.1)))
            .line_style(CodeBlockLineVariant::Highlighted, StyleRefinement::default().bg(theme.hover()))
            .focus_style(StyleRefinement::default().shadow(vec![gpui::BoxShadow { inset: false, color: gpui::Hsla::from(theme.ring).opacity(0.5), offset: gpui::point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(3.) }]))
            .selection_color(gpui::Hsla::from(theme.brand).opacity(0.25))
            .highlight_resolver({ let theme = theme.clone(); move |name| theme.syntax_style(name).unwrap_or_default() })
            .scrollbar({ let settings = settings.clone(); let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light }; move |axis, _, _| scrollbar(axis, settings.clone(), scheme) })
            .scroll_fade(self.fade.unwrap_or_else(|| scroll_fade(if self.wrap { gpui::Axis::Vertical } else { gpui::Axis::Horizontal })))
            .w_full().min_w_0().font_family(theme.font_sans.clone()).font_weight(settings.typography.normal.weight).font_variations(settings.typography.normal.variations()).text_color(color)
            .rounded(px(settings.shape.popup().radii(&settings).container)).bg(background).overflow_hidden();
        for (index, variant) in self.variants { native = native.line_variant(index, variant); }
        if let Some(height) = self.height { native = native.max_content_height(height); }
        let show_copy = self.copy;
        let custom = self.actions;
        let state = self.state.clone();
        if let Some(title) = self.title {
            native = native.header(move |facts, window, cx| {
                div().flex().items_center().min_w_0().gap(px(control.gap)).px(px(pad)).pt(px(control.gap))
                    .font_family(theme.font_sans.clone()).text_size(px(caption.size)).line_height(px(caption.line_height))
                    .child(div().flex_1().min_w_0().overflow_x_hidden().whitespace_nowrap().child(title.clone()))
                    .child(action_row(&state, facts.copied, show_copy, custom.as_ref(), window, cx))
            });
        } else if show_copy || custom.is_some() {
            native = native.actions(move |facts: CodeBlockFacts, window, cx| {
                action_row(&state, facts.copied, show_copy, custom.as_ref(), window, cx)
                    .absolute().top(px(control.gap)).right(px(control.gap))
                    .opacity(if facts.hovered || facts.focused { 1. } else { 0. })
            });
        }
        if let Some(footer) = self.footer { native = native.footer(move |_, window, cx| div().px(px(pad)).pb(px(control.gap)).child(footer(window, cx))); }
        native.style().refine(&self.style);
        native
    }
}
