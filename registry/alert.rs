use crate::theme::Theme;
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, TextRole};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement,
    Refineable, RenderOnce, Role, StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
    px,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertVariant {
    #[default]
    Default,
    Destructive,
}

struct Presentation {
    root: StyleRefinement,
    body: StyleRefinement,
    title: StyleRefinement,
    description: StyleRefinement,
    icon: StyleRefinement,
    icon_container: StyleRefinement,
    action: StyleRefinement,
    paragraph_gap: f32,
}
fn presentation(variant: AlertVariant, window: &Window, cx: &App) -> Presentation {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let compact = tokens.size == ControlSize::Compact;
    let title = TextRole::Subtitle.metrics(tokens.size, &tokens);
    let body = TextRole::Body.metrics(tokens.size, &tokens);
    let icon_color = match variant {
        AlertVariant::Default => gpui::Hsla::from(theme.foreground),
        AlertVariant::Destructive => gpui::Hsla::from(theme.destructive),
    };
    let fill = match variant {
        AlertVariant::Default => theme.hover(),
        AlertVariant::Destructive => gpui::Hsla::from(theme.destructive).opacity(0.12),
    };
    Presentation {
        root: StyleRefinement::default()
            .flex().w_full().min_w(px(0.)).items_start()
            .gap(px(if compact { 10. } else { 12. }))
            .p(px(if compact { 12. } else { 16. }))
            .rounded(px(tokens.shape.radii(&tokens).container))
            .bg(fill)
            .font_family(tokens.typography.family.clone())
            .font_variations(tokens.typography.normal.variations())
            .text_size(px(body.size)).line_height(px(body.line_height))
            .text_color(theme.foreground),
        body: StyleRefinement::default().flex().flex_col().flex_1().min_w(px(0.)),
        title: StyleRefinement::default()
            .text_size(px(title.size)).line_height(px(title.line_height))
            .font_variations(tokens.typography.semibold.variations()),
        description: StyleRefinement::default(),
        icon: StyleRefinement::default().flex_none()
            .size(px(if compact { 16. } else { 20. })).text_color(icon_color),
        icon_container: StyleRefinement::default().flex().flex_none()
            .items_center().justify_center().h(px(title.line_height)),
        action: StyleRefinement::default().flex().flex_wrap().items_center()
            .gap(px(8.)).mt(px(if compact { 6. } else { 8. })),
        paragraph_gap: if compact { 6. } else { 8. },
    }
}

type Icon = Box<dyn FnOnce(&StyleRefinement) -> AnyElement>;

/// A source-owned status message with optional artwork and an action slot.
#[derive(IntoElement)]
pub struct Alert {
    id: ElementId,
    variant: AlertVariant,
    title: Option<AnyElement>,
    paragraphs: Vec<AnyElement>,
    icon: Option<Icon>,
    action: Option<AnyElement>,
    style: StyleRefinement,
    title_style: StyleRefinement,
    description_style: StyleRefinement,
    action_style: StyleRefinement,
}
impl Alert {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            variant: AlertVariant::Default,
            title: None,
            paragraphs: Vec::new(),
            icon: None,
            action: None,
            style: StyleRefinement::default(),
            title_style: StyleRefinement::default(),
            description_style: StyleRefinement::default(),
            action_style: StyleRefinement::default(),
        }
    }
    pub fn variant(mut self, variant: AlertVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn title(mut self, title: impl IntoElement) -> Self {
        self.title = Some(title.into_any_element());
        self
    }
    pub fn description(mut self, description: impl IntoElement) -> Self {
        self.paragraphs = vec![description.into_any_element()];
        self
    }
    /// Adds a paragraph with the active density's spacing between paragraphs.
    pub fn paragraph(mut self, paragraph: impl IntoElement) -> Self {
        self.paragraphs.push(paragraph.into_any_element());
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
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
    pub fn title_style(mut self, style: StyleRefinement) -> Self {
        self.title_style = style;
        self
    }
    pub fn description_style(mut self, style: StyleRefinement) -> Self {
        self.description_style = style;
        self
    }
    pub fn action_style(mut self, style: StyleRefinement) -> Self {
        self.action_style = style;
        self
    }
}
impl Styled for Alert {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Alert {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = presentation(self.variant, window, cx);
        let mut root = div().id(self.id).role(Role::Alert);
        root.style().refine(&p.root);
        root.style().refine(&self.style);
        if let Some(icon) = self.icon {
            let mut slot = div().child(kinu_ui::DecorativeElement::new(icon(&p.icon)));
            slot.style().refine(&p.icon_container);
            root = root.child(slot);
        }
        let mut body = div();
        body.style().refine(&p.body);
        let has_title = self.title.is_some();
        if let Some(title) = self.title {
            let mut element = div().child(title);
            element.style().refine(&p.title);
            element.style().refine(&self.title_style);
            body = body.child(element);
        }
        if !self.paragraphs.is_empty() {
            let last = self.paragraphs.len() - 1;
            let mut description = div().flex().flex_col();
            description.style().refine(&p.description);
            if has_title { description = description.mt(px(2.)); }
            description.style().refine(&self.description_style);
            for (index, paragraph) in self.paragraphs.into_iter().enumerate() {
                let mut element = div().child(paragraph);
                if index != last {
                    element = element.mb(px(p.paragraph_gap));
                }
                description = description.child(element);
            }
            body = body.child(description);
        }
        if let Some(action) = self.action {
            let mut element = div().child(action);
            element.style().refine(&p.action);
            element.style().refine(&self.action_style);
            body = body.child(element);
        }
        root.child(body)
    }
}
