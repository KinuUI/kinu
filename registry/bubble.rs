use crate::ui::utils::{motion::mix_oklab, presentation::{ComponentTheme, ControlSize, SurfaceLevel, TextRole, ThemeScheme}};
use crate::theme::Theme;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, Link,
    ParentElement, Refineable, RenderOnce, SharedString, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, div, px, relative,
};
use kinu_ui::ColorScheme;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BubbleVariant {
    #[default]
    Default,
    Secondary,
    Muted,
    Tinted,
    Outline,
    Ghost,
    Destructive,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BubbleAlign {
    #[default]
    Start,
    End,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BubbleReactionContent {
    #[default]
    Elements,
    Buttons,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BubbleReactionSide {
    Top,
    #[default]
    Bottom,
}

pub(crate) struct Presentation {
    pub(crate) root: StyleRefinement,
    pub(crate) content: StyleRefinement,
    pub(crate) hover: StyleRefinement,
    pub(crate) focus: StyleRefinement,
    pub(crate) reactions: StyleRefinement,
}
pub(crate) fn presentation(
    variant: BubbleVariant,
    align: BubbleAlign,
    window: &Window,
    cx: &App,
) -> Presentation {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let compact = tokens.size == ControlSize::Compact;
    let text = TextRole::Subtitle.metrics(tokens.size, &tokens);
    let caption = TextRole::Caption.metrics(tokens.size, &tokens);
    let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light };
    let level = SurfaceLevel::current(window).elevated(1);
    let mut root = StyleRefinement::default().relative().flex().flex_col().flex_none()
        .min_w(px(0.)).max_w(relative(0.8)).gap(px(4.));
    let mut content = StyleRefinement::default().min_w(px(0.)).max_w_full().overflow_hidden()
        .rounded(px(tokens.shape.radii(&tokens).item))
        .border_1().border_color(gpui::transparent_black())
        .px(px(if compact { 12. } else { 14. })).py(px(if compact { 6. } else { 8. }))
        .font_family(tokens.typography.family.clone())
        .font_weight(tokens.typography.normal.weight).font_variations(tokens.typography.normal.variations())
        .text_size(px(text.size)).line_height(px(text.line_height)).text_color(theme.foreground);
    if align == BubbleAlign::End { root = root.self_end(); content = content.self_end(); }
    let (fill, hover_fill) = match variant {
        BubbleVariant::Default => {
            let fill = mix_oklab(theme.accent.into(), theme.background.into(), 0.45);
            (fill, fill.blend(theme.hover()))
        },
        BubbleVariant::Secondary => (theme.active(), theme.active().blend(theme.hover())),
        BubbleVariant::Muted => (theme.hover(), theme.active()),
        BubbleVariant::Tinted => (gpui::Hsla::from(theme.brand).opacity(0.15), gpui::Hsla::from(theme.brand).opacity(0.20)),
        BubbleVariant::Outline => {
            content = content.border_color(theme.border);
            (gpui::transparent_black(), theme.hover())
        },
        BubbleVariant::Ghost => {
            root = root.max_w_full();
            content = content.rounded(px(0.)).p(px(0.));
            (gpui::transparent_black(), theme.hover())
        },
        BubbleVariant::Destructive => (gpui::Hsla::from(theme.destructive).opacity(0.12), gpui::Hsla::from(theme.destructive).opacity(0.20)),
    };
    content = content.bg(fill);
    if variant == BubbleVariant::Destructive { content = content.text_color(theme.destructive); }
    let hover = StyleRefinement::default().bg(hover_fill);
    let focus = StyleRefinement::default().outline_width(px(1.)).outline_offset(px(0.)).outline_color(gpui::Hsla::from(theme.brand));
    let reactions = StyleRefinement::default().absolute().flex().items_center().justify_center()
        .rounded(px(tokens.shape.radii(&tokens).container)).bg(level.color(scheme, &tokens))
        .shadow(level.shadows(scheme, &tokens)).gap(px(4.)).px(px(if compact { 4. } else { 6. })).py(px(2.))
        .font_family(tokens.typography.family.clone()).font_weight(tokens.typography.normal.weight)
        .font_variations(tokens.typography.normal.variations()).text_size(px(caption.size))
        .line_height(px(caption.line_height)).text_color(theme.foreground);
    Presentation { root, content, hover, focus, reactions }
}

type Activation = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
enum Interaction {
    Button {
        label: SharedString,
        activate: Activation,
    },
    Link(SharedString),
}
/// An editable conversational surface; message metadata belongs to its surrounding layout.
#[derive(IntoElement)]
pub struct Bubble {
    id: ElementId,
    variant: BubbleVariant,
    align: BubbleAlign,
    content: AnyElement,
    interaction: Option<Interaction>,
    reactions: Option<BubbleReactions>,
    style: StyleRefinement,
    content_style: StyleRefinement,
    hover_style: StyleRefinement,
    focus_style: StyleRefinement,
}
impl Bubble {
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            variant: BubbleVariant::Default,
            align: BubbleAlign::Start,
            content: content.into_any_element(),
            interaction: None,
            reactions: None,
            style: StyleRefinement::default(),
            content_style: StyleRefinement::default(),
            hover_style: StyleRefinement::default(),
            focus_style: StyleRefinement::default(),
        }
    }
    pub fn variant(mut self, variant: BubbleVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn align(mut self, align: BubbleAlign) -> Self {
        self.align = align;
        self
    }
    pub fn content_style(mut self, style: StyleRefinement) -> Self {
        self.content_style = style;
        self
    }
    pub fn hover_style(mut self, style: StyleRefinement) -> Self {
        self.hover_style = style;
        self
    }
    pub fn focus_style(mut self, style: StyleRefinement) -> Self {
        self.focus_style = style;
        self
    }
    pub fn on_click(
        mut self,
        label: impl Into<SharedString>,
        activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interaction = Some(Interaction::Button {
            label: label.into(),
            activate: Rc::new(activate),
        });
        self
    }
    pub fn link(mut self, url: impl Into<SharedString>) -> Self {
        self.interaction = Some(Interaction::Link(url.into()));
        self
    }
    pub fn reactions(mut self, reactions: BubbleReactions) -> Self {
        self.reactions = Some(reactions);
        self
    }
}
impl Styled for Bubble {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Bubble {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut p = presentation(self.variant, self.align, window, cx);
        p.content.refine(&self.content_style);
        p.hover.refine(&self.hover_style);
        p.focus.refine(&self.focus_style);
        let transition =
            gpui::StyleTransition::colors(ComponentTheme::current(cx).motion.animations.control.animation());
        let content = match self.interaction {
            None => {
                let mut content = div().child(self.content);
                *content.style() = p.content;
                content.into_any_element()
            }
            Some(Interaction::Button { label, activate }) => {
                let mut button = kinu_ui::Button::new((self.id.clone(), "content"))
                    .accessibility_label(label)
                    .child(self.content)
                    .hover(|_| p.hover)
                    .focus_visible(|_| p.focus)
                    .transition(transition)
                    .on_click(move |event, window, cx| activate(event, window, cx));
                *button.style() = p.content;
                button.into_any_element()
            }
            Some(Interaction::Link(url)) => {
                let mut link = Link::new((self.id.clone(), "content"), url)
                    .child(self.content)
                    .hover(|_| p.hover)
                    .focus_visible(|_| p.focus)
                    .transition(transition);
                *link.style() = p.content;
                link.into_any_element()
            }
        };
        let mut root = div().id(self.id).child(content);
        root.style().refine(&p.root);
        root.style().refine(&self.style);
        if let Some(reactions) = self.reactions {
            root = root.child(reactions);
        }
        root
    }
}
/// Consecutive bubbles with intrinsic child widths and a consistent vertical gap.
#[derive(IntoElement)]
pub struct BubbleGroup {
    id: ElementId,
    children: Vec<Bubble>,
    style: StyleRefinement,
}
impl BubbleGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }
    pub fn bubble(mut self, bubble: Bubble) -> Self {
        self.children.push(bubble);
        self
    }
}
impl Styled for BubbleGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for BubbleGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut group = div()
            .id(self.id)
            .flex()
            .flex_col()
            .items_start()
            .min_w(px(0.))
            .gap(px(8.))
            .children(self.children);
        group.style().refine(&self.style);
        group
    }
}
/// Reactions attached to a bubble edge; native buttons retain their own input behavior.
#[derive(IntoElement)]
pub struct BubbleReactions {
    id: ElementId,
    side: BubbleReactionSide,
    align: BubbleAlign,
    children: Vec<AnyElement>,
    content_kind: BubbleReactionContent,
    label: Option<SharedString>,
    style: StyleRefinement,
}
impl BubbleReactions {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            side: BubbleReactionSide::Bottom,
            align: BubbleAlign::End,
            children: Vec::new(),
            content_kind: BubbleReactionContent::Elements,
            label: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn side(mut self, side: BubbleReactionSide) -> Self {
        self.side = side;
        self
    }
    pub fn align(mut self, align: BubbleAlign) -> Self {
        self.align = align;
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn button(mut self, button: kinu_ui::Button) -> Self {
        self.content_kind = BubbleReactionContent::Buttons;
        self.children.push(button.into_any_element());
        self
    }
}
impl ParentElement for BubbleReactions {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}
impl Styled for BubbleReactions {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
pub(crate) fn reaction_style(
    side: BubbleReactionSide,
    align: BubbleAlign,
    content_kind: BubbleReactionContent,
    window: &Window,
    cx: &App,
) -> StyleRefinement {
    let mut style = presentation(BubbleVariant::Default, BubbleAlign::Start, window, cx).reactions;
    style = match side {
        BubbleReactionSide::Top => style.top(px(0.)).translate_y(relative(-0.75)),
        BubbleReactionSide::Bottom => style.bottom(px(0.)).translate_y(relative(0.75)),
    };
    style = match align {
        BubbleAlign::Start => style.left(px(12.)),
        BubbleAlign::End => style.right(px(12.)),
    };
    if content_kind == BubbleReactionContent::Buttons {
        style = style.p(px(0.));
    }
    style
}
impl RenderOnce for BubbleReactions {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut root = div().id(self.id).children(self.children);
        if let Some(label) = self.label {
            root = root.role(gpui::Role::Image).aria_label(label);
        }
        root.style().refine(&reaction_style(
            self.side,
            self.align,
            self.content_kind,
            window,
            cx,
        ));
        root.style().refine(&self.style);
        root
    }
}
