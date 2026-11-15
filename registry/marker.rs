use crate::theme::Theme;
use crate::ui::utils::presentation::{ComponentTheme, TextRole};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, Refineable,
    RenderOnce, StyleRefinement, Styled, Window, div, px,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkerVariant {
    #[default]
    Default,
    Separator,
    Border,
}

pub(crate) struct Presentation {
    pub(crate) root: StyleRefinement,
    pub(crate) icon: StyleRefinement,
    pub(crate) content: StyleRefinement,
    pub(crate) before: Option<StyleRefinement>,
    pub(crate) after: Option<StyleRefinement>,
}
pub(crate) fn presentation(variant: MarkerVariant, window: &Window, cx: &App) -> Presentation {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let metrics = TextRole::Body.metrics(tokens.size, &tokens);
    let mut root = StyleRefinement::default().relative().flex().w_full().items_center()
        .gap(px(8.)).min_h(px(16.)).text_left()
        .font_family(tokens.typography.family.clone())
        .text_size(px(metrics.size)).line_height(px(metrics.line_height))
        .font_variations(tokens.typography.normal.variations())
        .text_color(theme.muted_foreground);
    let mut content = StyleRefinement::default().min_w(px(0.));
    let mut before = None;
    let mut after = None;
    match variant {
        MarkerVariant::Default => {}
        MarkerVariant::Separator => {
            let line = StyleRefinement::default()
                .h(px(1.))
                .min_w(px(0.))
                .flex_1()
                .bg(theme.border);
            before = Some(line.clone().mr(px(4.)));
            after = Some(line.ml(px(4.)));
            content = content.flex_none().text_center();
        }
        MarkerVariant::Border => {
            root = root.border_b_1().border_color(theme.border).pb(px(8.));
        }
    }
    Presentation {
        root,
        icon: StyleRefinement::default()
            .size(px(16.))
            .flex_none(),
        content,
        before,
        after,
    }
}

type Icon = Box<dyn FnOnce(&StyleRefinement) -> AnyElement>;

/// A source-owned label with optional artwork and surrounding or bottom rules.
#[derive(IntoElement)]
pub struct Marker {
    id: ElementId,
    variant: MarkerVariant,
    icon: Option<Icon>,
    content: AnyElement,
    style: StyleRefinement,
    icon_style: StyleRefinement,
    content_style: StyleRefinement,
}
impl Marker {
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            variant: MarkerVariant::Default,
            icon: None,
            content: content.into_any_element(),
            style: StyleRefinement::default(),
            icon_style: StyleRefinement::default(),
            content_style: StyleRefinement::default(),
        }
    }
    pub fn variant(mut self, variant: MarkerVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn icon<E: IntoElement + Styled + 'static>(mut self, mut icon: E) -> Self {
        self.icon = Some(Box::new(move |defaults| {
            let caller = icon.style().clone();
            let mut resolved = defaults.clone();
            resolved.refine(&caller);
            *icon.style() = resolved;
            icon.into_any_element()
        }));
        self
    }
    pub fn icon_style(mut self, style: StyleRefinement) -> Self {
        self.icon_style = style;
        self
    }
    pub fn content_style(mut self, style: StyleRefinement) -> Self {
        self.content_style = style;
        self
    }
}
impl Styled for Marker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Marker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = presentation(self.variant, window, cx);
        let mut root = div().id(self.id);
        root.style().refine(&p.root);
        root.style().refine(&self.style);
        if let Some(style) = p.before {
            let mut line = div();
            *line.style() = style;
            root = root.child(line);
        }
        if let Some(icon) = self.icon {
            let mut wrapper = div().child(icon(&p.icon));
            wrapper.style().refine(&p.icon);
            wrapper.style().refine(&self.icon_style);
            root = root.child(kinu_ui::DecorativeElement::new(wrapper));
        }
        let mut content = div().child(self.content);
        content.style().refine(&p.content);
        content.style().refine(&self.content_style);
        root = root.child(content);
        if let Some(style) = p.after {
            let mut line = div();
            *line.style() = style;
            root = root.child(line);
        }
        root
    }
}
