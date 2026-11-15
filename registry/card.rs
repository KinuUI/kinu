use crate::theme::Theme;
use crate::ui::utils::{
    hover::{HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverSnapshot, HoverTarget},
    motion::TimedValue,
    presentation::{
        FontWeightStyle, ThemeScheme, ControlSize, SurfaceLevel, TextRole, ComponentTheme,
    },
};
use crate::ui::icon::{Icon, IconName};
use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, ParentElement, Pixels, Refineable, RenderOnce,
    SharedString, StyleRefinement, StyleTransition, Window, div, prelude::*, px,
};
use kinu_ui::ColorScheme;
use std::{cell::Cell, rc::Rc};

#[derive(Clone, PartialEq)]
struct CardVisualTokens {
    tokens: ComponentTheme,
    dimmed: bool,
}
fn current_tokens(explicit: Option<ComponentTheme>, window: &Window, cx: &App) -> ComponentTheme {
    explicit
        .or_else(|| {
            window
                .element_context::<CardVisualTokens>()
                .map(|value| value.tokens.clone())
        })
        .unwrap_or_else(|| ComponentTheme::current(cx))
}

type Activate = Rc<dyn Fn(&mut Window, &mut App)>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardOrientation {
    Stacked,
    Inline,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardBorder {
    None,
    Outlined,
}

/// A source-owned transparent card with explicit visual slots.
#[derive(IntoElement)]
pub struct Card {
    id: ElementId,
    title: SharedString,
    accessibility_label: Option<SharedString>,
    title_content: Option<AnyElement>,
    description: Option<SharedString>,
    description_content: Option<AnyElement>,
    media: Option<AnyElement>,
    image: Option<AnyElement>,
    action: Option<AnyElement>,
    content: Option<AnyElement>,
    footer: Option<AnyElement>,
    selected: bool,
    disabled: bool,
    activate: Option<Activate>,
    href: Option<SharedString>,
    dismiss: Option<Activate>,
    dismiss_on_hover: bool,
    tokens: Option<ComponentTheme>,
    style: StyleRefinement,
    group: Option<GroupItem>,
    header_style: CardHeaderStyle,
    image_style: StyleRefinement,
    surface_style: Option<CardSurfaceStyle>,
}
impl Card {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            accessibility_label: None,
            title_content: None,
            description: None,
            description_content: None,
            media: None,
            image: None,
            action: None,
            content: None,
            footer: None,
            selected: false,
            disabled: false,
            activate: None,
            href: None,
            dismiss: None,
            dismiss_on_hover: true,
            tokens: None,
            style: StyleRefinement::default(),
            group: None,
            header_style: CardHeaderStyle::default(),
            image_style: StyleRefinement::default(),
            surface_style: None,
        }
    }
    /// Overrides the activator's accessible name independently of the rendered title.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
    /// Replaces the visible title while retaining the constructor's accessible-name default.
    pub fn title_content(mut self, content: impl IntoElement) -> Self {
        self.title_content = Some(content.into_any_element());
        self
    }
    /// Replaces the visible description with caller-owned content.
    pub fn description_content(mut self, content: impl IntoElement) -> Self {
        self.description_content = Some(content.into_any_element());
        self
    }
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }
    pub fn media(mut self, element: impl IntoElement) -> Self {
        self.media = Some(element.into_any_element());
        self
    }
    pub fn image(mut self, element: impl IntoElement) -> Self {
        self.image = Some(element.into_any_element());
        self
    }
    pub fn action(mut self, element: impl IntoElement) -> Self {
        self.action = Some(element.into_any_element());
        self
    }
    pub fn content(mut self, element: impl IntoElement) -> Self {
        self.content = Some(element.into_any_element());
        self
    }
    pub fn footer(mut self, element: impl IntoElement) -> Self {
        self.footer = Some(element.into_any_element());
        self
    }
    /// Refines the header layout and its text column without replacing card behavior.
    pub fn header_style(mut self, style: CardHeaderStyle) -> Self { self.header_style = style; self }
    /// Refines the image wrapper's dimensions and clipping.
    pub fn image_style(mut self, style: StyleRefinement) -> Self { self.image_style = style; self }
    /// Configures a card's resting and hovered surface.
    pub fn surface_style(mut self, style: CardSurfaceStyle) -> Self { self.surface_style = Some(style); self }
    /// Opens a native link when the card is activated, unless the callback prevents default.
    pub fn href(mut self, url: impl Into<SharedString>) -> Self {
        self.href = Some(url.into());
        self
    }
    pub fn on_dismiss(mut self, dismiss: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.dismiss = Some(Rc::new(dismiss));
        self
    }
    pub fn dismiss_on_hover(mut self, only_hover: bool) -> Self {
        self.dismiss_on_hover = only_hover;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn tokens(mut self, tokens: ComponentTheme) -> Self {
        self.tokens = Some(tokens.clone());
        self
    }
    pub fn on_click(mut self, click: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.activate = Some(Rc::new(click));
        self
    }
}
impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone)]
struct GroupItem {
    orientation: CardOrientation,
    separated: bool,
    outlined: bool,
    bottom: bool,
    right: bool,
    measured: Rc<Cell<Bounds<Pixels>>>,
}
fn colors<'a>(tokens: &'a ComponentTheme, window: &Window, cx: &App) -> &'a Theme {
    tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    })
}
fn focus_ring(color: gpui::Hsla) -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow::new(px(0.), px(0.), color).spread_radius(px(1.))]
}
fn title(text: SharedString, selected: bool, tokens: ComponentTheme, style: StyleRefinement) -> AnyElement {
    let metrics = TextRole::Subtitle.metrics(tokens.size, &tokens);
    let weight = if selected {
        tokens.typography.semibold
    } else {
        tokens.typography.normal
    };
    let text_style = |text: SharedString| {
        let mut element = div().min_w_0().whitespace_normal()
            .text_size(px(metrics.size)).line_height(px(metrics.line_height)).child(text);
        element.style().refine(&style);
        element
    };
    div()
        .relative()
        .min_w_0()
        .child(
            text_style(text.clone())
                .font_variations(tokens.typography.semibold.variations())
                .invisible(),
        )
        .child(
            text_style(text)
                .id("card-title")
                .absolute()
                .inset_0()
                .font_variations(weight.variations())
                .transition(StyleTransition::typography(
                    tokens
                        .motion
                        .fast
                        .entering()
                        .with_easing(tokens.motion.curves.surface.curve()),
                )),
        )
        .into_any_element()
}
struct CardPresentation {
    hovered: bool,
    scope: gpui::FocusHandle,
    dismiss: gpui::FocusHandle,
}
impl RenderOnce for Card {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = current_tokens(self.tokens.clone(), window, cx);
        let color = colors(&tokens, window, cx);
        let card_surface = SurfaceLevel::Three.color(
            if ColorScheme::current(window, cx) == ColorScheme::Dark {
                ThemeScheme::Dark
            } else {
                ThemeScheme::Light
            },
            &tokens,
        );
        let compact = matches!(tokens.size, ControlSize::Compact);
        let inset = if compact { 12. } else { 16. };
        let inline = self
            .group
            .as_ref()
            .is_some_and(|g| g.orientation == CardOrientation::Inline);
        let has_image = self.image.is_some();
        let mut media = self.media;
        let clickable = self.activate.is_some() || self.href.is_some();
        let visual = window.use_keyed_state((self.id.clone(), "card-visual"), cx, |_, cx| {
            CardPresentation {
                hovered: false,
                scope: cx.focus_handle(),
                dismiss: cx.focus_handle(),
            }
        });
        let (scope, dismiss_focus, show_dismiss) = {
            let state = visual.read(cx);
            (
                state.scope.clone(),
                state.dismiss.clone(),
                !self.dismiss_on_hover || state.hovered || state.scope.contains_focused(window, cx),
            )
        };
        let dismissible = self.dismiss.is_some();
        let standalone = self.group.is_none();
        let framed = self
            .group
            .as_ref()
            .is_some_and(|g| g.separated && g.outlined);
        let selected = self.selected;
        let accessible_name = self
            .accessibility_label
            .unwrap_or_else(|| self.title.clone());
        let mut root = div()
            .id(self.id)
            .focus_scope(&scope)
            .relative()
            .min_w_0()
            .min_h(px(60.))
            .flex()
            .font_family(tokens.typography.family.clone())
            .font_variations(tokens.typography.normal.variations())
            .text_color(gpui::Hsla::from(color.foreground));
        if inline {
            root = root
                .flex_row()
                .items_center()
                .gap(px(if compact { 10. } else { 12. }));
            if !has_image {
                root = root.pl(px(inset));
            }
        } else {
            root = root.flex_col().pb(px(inset));
        }
        if standalone || framed {
            root = root
                .rounded(px(tokens.shape.radii(&tokens).container))
                .overflow_hidden();
        }
        if framed {
            root = root.border_1().border_color(gpui::Hsla::from(color.border).opacity(0.6));
        }
        if self.disabled {
            root = root.opacity(0.5);
        }
        if selected {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(tokens.shape.radii(&tokens).container))
                    .bg(color.active()),
            );
        }
        if let Some(g) = &self.group {
            if g.bottom {
                root = root.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(1.))
                        .bg(gpui::Hsla::from(color.border).opacity(0.6)),
                );
            }
            if g.right {
                root = root.child(
                    div()
                        .absolute()
                        .right_0()
                        .top_0()
                        .bottom(px(if g.bottom { 1. } else { 0. }))
                        .w(px(1.))
                        .bg(gpui::Hsla::from(color.border).opacity(0.6)),
                );
            }
        }
        if !self.disabled {
            if let Some(url) = self.href {
                let activate = self.activate;
                root = root.child(
                    kinu_ui::Link::new("card-activate", url)
                        .absolute()
                        .inset_0()
                        .aria_label(accessible_name.clone())
                        .rounded(px(tokens.shape.radii(&tokens).container))
                        .focus_visible({
                            let __theme_color_brand = color.brand;
                            move |style| style.shadow(focus_ring(gpui::Hsla::from(__theme_color_brand)))
                        })
                        .on_click(move |_, window, cx| {
                            if let Some(activate) = &activate {
                                activate(window, cx);
                            }
                            cx.stop_propagation();
                        }),
                );
            } else if let Some(activate) = self.activate {
                root = root.child(
                    kinu_ui::Button::new("card-activate")
                        .pressed(selected.then_some(true))
                        .absolute()
                        .inset_0()
                        .accessibility_label(accessible_name.clone())
                        .rounded(px(tokens.shape.radii(&tokens).container))
                        .focus_visible({
                            let __theme_color_brand = color.brand;
                            move |style| style.shadow(focus_ring(gpui::Hsla::from(__theme_color_brand)))
                        })
                        .on_click(move |_, window, cx| activate(window, cx)),
                );
            }
        }
        if let Some(surface) = self.surface_style {
            root.style().refine(&surface.rest);
            root = root.hover(move |_| surface.hovered.clone()).transition(StyleTransition::new(
                tokens.motion.animations.color.animation())
                .properties([gpui::StyleTransitionProperty::Background, gpui::StyleTransitionProperty::BoxShadow]));
        } else if standalone && clickable && !self.disabled {
            root = root
                .hover({
                    let __theme_color_hover = color.hover();
                    move |s| s.bg(__theme_color_hover)
                })
                .transition(StyleTransition::colors(
                    tokens
                        .motion
                        .fast
                        .entering()
                        .with_easing(tokens.motion.curves.surface.curve()),
                ));
        }
        if let Some(image) = self.image {
            let mut image_box = div().flex_none().overflow_hidden().rounded(px(2.))
                .when(inline, |style| style.size(px(160.)))
                .when(!inline, |style| style.w_full().min_w_full().min_h_0().aspect_ratio(16. / 9.));
            image_box.style().refine(&self.image_style);
            root = root.child(image_box.child(image));
        }
        let mut header = div().flex().items_start().gap(px(4.)).min_w_0();
        let metrics = TextRole::Subtitle.metrics(tokens.size, &tokens);
        let mut text = div().flex().flex_col().gap(px(4.)).min_w_0().flex_1();
        if let Some(media) = if !inline { media.take() } else { None } {
            text = text.child(div().mb(px(8.)).child(media));
        }
        let heading = match self.title_content {
            Some(content) => content,
            None => {
                let heading = title(self.title, selected, tokens.clone(), self.header_style.title.clone());
                if inline {
                    cap_trim(
                        heading,
                        TextRole::Subtitle,
                        tokens.typography.semibold,
                        tokens.clone(),
                        cx,
                    )
                } else {
                    heading
                }
            }
        };
        text = text.child(heading);
        if let Some(content) = self.description_content {
            text = text.child(content);
        } else if let Some(description) = self.description {
            text = text.child(
                div()
                    .text_size(px(metrics.size))
                    .line_height(px(metrics.line_height))
                    .text_color(gpui::Hsla::from(color.muted_foreground))
                    .child(description),
            );
        }
        if inline && dismissible && show_dismiss {
            header = header.pr(px(40.));
        }
        text.style().refine(&self.header_style.text);
        header = header.child(text);
        if let Some(action) = self.action {
            header = header.child(div().relative().flex_none().child(action));
        }
        if inline && !has_image {
            header = header.flex_1().py(px(if compact { 10. } else { 14. }));
        }
        if !inline {
            header = header.px(px(inset)).pt(px(inset));
        }
        header.style().refine(&self.header_style.layout);
        let mut body = div().flex().flex_col().min_w_0();
        if inline && has_image {
            body = body
                .flex_1()
                .justify_center()
                .gap(px(8.))
                .py(px(if compact { 10. } else { 14. }))
                .pr(px(inset));
        }
        body = body.child(header);
        if let Some(content) = self.content {
            body = body.child(
                div()
                    .when(!inline, |s| {
                        s.px(px(inset)).pt(px(if compact { 10. } else { 12. }))
                    })
                    .child(content),
            );
        }
        let footer = self.footer.map(|footer| {
            div()
                .relative()
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(4.))
                .child(footer)
        });
        if inline && !has_image {
            // Leading media is a slot, not discovered from the descendant tree.
            // The header and trailing actions remain independent siblings of the stretched activator.
            if let Some(media) = media.take() {
                root = root.child(media);
            }
            root = root.child(body.flex_1());
            if let Some(footer) = footer {
                root = root.child(footer.flex_none().pr(px(inset)));
            }
        } else {
            if let Some(footer) = footer {
                body = body.child(footer.when(!inline, |s| {
                    s.px(px(inset)).pt(px(if compact { 10. } else { 12. }))
                }));
            }
            root = root.child(body);
        }
        if let Some(dismiss) = self.dismiss {
            let size = if compact { 13. } else { 15. };
            let mut close = kinu_ui::Button::new("card-dismiss")
                .track_focus(&dismiss_focus)
                .accessibility_label("Dismiss")
                .absolute()
                .right(px(8.))
                .top(px(8.))
                .size(px(28.))
                .rounded(px(tokens.shape.radii(&tokens).item))
                .flex()
                .items_center()
                .justify_center()
                .text_color(gpui::Hsla::from(color.muted_foreground))
                .opacity(if show_dismiss { 1. } else { 0. })
                .composite_opacity()
                .pointer_interactive(show_dismiss)
                .hover({
                    let __theme_color_foreground = color.foreground;
                    let __theme_color_hover = color.hover();
                    move |style| {
                    style
                        .bg(if has_image { card_surface } else { __theme_color_hover })
                        .text_color(gpui::Hsla::from(__theme_color_foreground))
                }
                })
                .focus_visible({
                    let __theme_color_brand = color.brand;
                    move |style| style.shadow(focus_ring(gpui::Hsla::from(__theme_color_brand)))
                })
                .transition(StyleTransition::opacity(tokens.motion.fast.entering()))
                .on_click(move |_, window, cx| dismiss(window, cx));
            if has_image {
                let radius = px(tokens.shape.radii(&tokens).item);
                close = close.child(
                    gpui::canvas(
                        |bounds, _, _| bounds,
                        move |_, bounds, window, _| {
                            window.paint_backdrop_blur(bounds, gpui::Corners::all(radius), px(8.));
                            window.paint_quad(gpui::fill(bounds, card_surface.opacity(0.7)).corner_radii(radius));
                        },
                    )
                    .absolute()
                    .inset_0(),
                );
            }
            root = root.child(close.child(Icon::new(IconName::X).size(size).stroke_width(1.5)));
        }
        let observed = visual.clone();
        root = root.on_hover(move |hovered, _, cx| {
            observed.update(cx, |state, cx| {
                if state.hovered != *hovered {
                    state.hovered = *hovered;
                    cx.notify();
                }
            });
        });
        if let Some(g) = self.group {
            root = root.on_prepainted(move |bounds, _, _| g.measured.set(bounds));
        }
        root.style().refine(&self.style);
        let element = root.pointer_events(!self.disabled).into_any_element();
        gpui::ElementContextScope::new(
            CardVisualTokens {
                tokens: tokens.clone(),
                dimmed: self.disabled,
            },
            element,
        )
    }
}

struct Row {
    id: ElementId,
    measured: Rc<Cell<Bounds<Pixels>>>,
    local: Bounds<Pixels>,
    visual: Bounds<Pixels>,
    enabled: bool,
}
struct Presentation {
    rows: Vec<Row>,
    hover: HoverMotion,
}
impl Presentation {
    fn snapshot(&self) -> HoverSnapshot {
        let mut s = self.hover.snapshot();
        if let Some(id) = self.hover.target() {
            s.bounds = self.rows.iter().find(|r| &r.id == id).map(|r| r.local);
        }
        s
    }
}
/// Owns layout and a single two-dimensional decorative hover layer.
#[derive(IntoElement)]
pub struct CardGroup {
    id: ElementId,
    cards: Vec<Card>,
    orientation: CardOrientation,
    columns: usize,
    border: CardBorder,
    separated: bool,
    fluid_hover: bool,
    tokens: Option<ComponentTheme>,
    style: StyleRefinement,
}
impl CardGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            cards: Vec::new(),
            orientation: CardOrientation::Stacked,
            columns: 1,
            border: CardBorder::None,
            separated: false,
            fluid_hover: true,
            tokens: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn card(mut self, card: Card) -> Self {
        self.cards.push(card);
        self
    }
    pub fn orientation(mut self, value: CardOrientation) -> Self {
        self.orientation = value;
        self
    }
    pub fn columns(mut self, value: usize) -> Self {
        assert!(
            value > 0 && value <= usize::from(u16::MAX),
            "Card columns must be between 1 and 65535, got {value}"
        );
        self.columns = value;
        self
    }
    pub fn border(mut self, value: CardBorder) -> Self {
        self.border = value;
        self
    }
    pub fn separated(mut self, value: bool) -> Self {
        self.separated = value;
        self
    }
    pub fn fluid_hover(mut self, value: bool) -> Self {
        self.fluid_hover = value;
        self
    }
    pub fn tokens(mut self, value: ComponentTheme) -> Self {
        self.tokens = Some(value);
        self
    }
}
impl Styled for CardGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
fn dividers(
    index: usize,
    count: usize,
    columns: usize,
    active: Option<usize>,
    selected: Option<usize>,
) -> (bool, bool) {
    let touches = |next| {
        active == Some(index)
            || active == Some(next)
            || selected == Some(index)
            || selected == Some(next)
    };
    (
        index + columns < count && !touches(index + columns),
        index % columns + 1 < columns && index + 1 < count && !touches(index + 1),
    )
}
impl RenderOnce for CardGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = ComponentTheme::resolve(self.tokens.clone(), cx);
        let state =
            window.use_keyed_state((self.id.clone(), "flow-card-presentation"), cx, |_, _| {
                Presentation {
                    rows: Vec::new(),
                    hover: HoverMotion::new(),
                }
            });
        state.update(cx, |state, _| {
            state
                .rows
                .retain(|r| self.cards.iter().any(|c| c.id == r.id));
            for c in &self.cards {
                if let Some(r) = state.rows.iter_mut().find(|r| r.id == c.id) {
                    r.enabled = (c.activate.is_some() || c.href.is_some()) && !c.disabled;
                } else {
                    state.rows.push(Row {
                        id: c.id.clone(),
                        measured: Rc::new(Cell::new(Bounds::default())),
                        local: Bounds::default(),
                        visual: Bounds::default(),
                        enabled: (c.activate.is_some() || c.href.is_some()) && !c.disabled,
                    });
                }
            }
            if state
                .hover
                .snapshot()
                .active
                .as_ref()
                .is_some_and(|id| !state.rows.iter().any(|row| &row.id == id && row.enabled))
            {
                state.hover.clear();
            }
        });
        let color = colors(&tokens, window, cx);
        let snapshot = state.read(cx).snapshot();
        let active = self
            .cards
            .iter()
            .position(|c| snapshot.active.as_ref() == Some(&c.id));
        let selected = self.cards.iter().position(|c| c.selected);
        let count = self.cards.len();
        let mut root = div()
            .id(self.id)
            .relative()
            .grid()
            .grid_cols(self.columns as u16)
            .gap(px(if self.separated { 8. } else { 0. }));
        if self.border == CardBorder::Outlined && !self.separated {
            root = root
                .border_1()
                .border_color(gpui::Hsla::from(color.border).opacity(0.6))
                .rounded(px(tokens.shape.radii(&tokens).container))
                .overflow_hidden();
        }
        if self.fluid_hover {
            root = root.child(HoverHighlight::new(
                "card-hover",
                snapshot,
                color.hover(),
                px(tokens.shape.radii(&tokens).container),
                tokens.motion.fast,
            ));
        }
        for (index, mut c) in self.cards.into_iter().enumerate() {
            let (bottom, right) = dividers(index, count, self.columns, active, selected);
            c.tokens = c.tokens.or(Some(tokens.clone()));
            c.group = Some(GroupItem {
                orientation: self.orientation,
                separated: self.separated,
                outlined: self.border == CardBorder::Outlined,
                bottom: !self.separated && bottom,
                right: !self.separated && right,
                measured: state
                    .read(cx)
                    .rows
                    .iter()
                    .find(|r| r.id == c.id)
                    .unwrap()
                    .measured
                    .clone(),
            });
            root = root.child(c);
        }
        let measured = state.clone();
        let pointer = state.clone();
        let leave = state.clone();
        let enabled = self.fluid_hover;
        root = root
            .on_prepainted(move |bounds, window, cx| {
                measured.update(cx, |state, cx| {
                    let mut changed = false;
                    for row in &mut state.rows {
                        let raw = row.measured.get();
                        let local = Bounds::new(raw.origin - bounds.origin, raw.size);
                        let visual = window.element_to_window(raw);
                        if row.local != local || row.visual != visual {
                            row.local = local;
                            row.visual = visual;
                            changed = true;
                        }
                    }
                    if changed {
                        cx.notify();
                    }
                });
            })
            .on_mouse_move(move |event, _, cx| {
                if enabled {
                    pointer.update(cx, |state, cx| {
                        let items = state.rows.iter().map(|r| HoverItem {
                            id: r.id.clone(),
                            bounds: r.visual,
                            enabled: r.enabled,
                        });
                        if state.hover.update(
                            event.position,
                            items,
                            HoverAxis::Both,
                            HoverTarget::Containing,
                        ) {
                            cx.notify();
                        }
                    });
                }
            })
            .on_hover(move |hovered, _, cx| {
                if !hovered {
                    leave.update(cx, |state, cx| {
                        if state.hover.clear() {
                            cx.notify();
                        }
                    });
                }
            });
        root.style().refine(&self.style);
        root
    }
}

/// An explicit icon tile or connected logo pair for a card's media slot.
#[derive(IntoElement)]
pub struct CardMedia {
    content: MediaContent,
    tokens: Option<ComponentTheme>,
    logo_size: Pixels,
    logo_alt: Option<SharedString>,
}
enum MediaContent {
    Icon(AnyElement),
    IconBuilder(ActionIcon),
    Logos(Vec<gpui::ImageSource>),
}
impl CardMedia {
    pub fn new(icon: impl IntoElement) -> Self {
        Self {
            content: MediaContent::Icon(icon.into_any_element()),
            tokens: None,
            logo_size: px(22.),
            logo_alt: None,
        }
    }
    pub fn icon(icon: impl Fn(CardIconStyle) -> AnyElement + 'static) -> Self {
        Self {
            content: MediaContent::IconBuilder(Rc::new(icon)),
            tokens: None,
            logo_size: px(22.),
            logo_alt: None,
        }
    }
    pub fn logo_size(mut self, size: Pixels) -> Self {
        assert!(
            f32::from(size).is_finite() && size > px(0.),
            "Card logo size must be finite and positive"
        );
        self.logo_size = size;
        self
    }
    pub fn logo_alt(mut self, label: impl Into<SharedString>) -> Self {
        self.logo_alt = Some(label.into());
        self
    }
    pub fn logo(source: impl Into<gpui::ImageSource>) -> Self {
        Self {
            content: MediaContent::Logos(vec![source.into()]),
            tokens: None,
            logo_size: px(22.),
            logo_alt: None,
        }
    }
    pub fn connected(
        first: impl Into<gpui::ImageSource>,
        second: impl Into<gpui::ImageSource>,
    ) -> Self {
        Self {
            content: MediaContent::Logos(vec![first.into(), second.into()]),
            tokens: None,
            logo_size: px(22.),
            logo_alt: None,
        }
    }
    pub fn tokens(mut self, tokens: ComponentTheme) -> Self {
        self.tokens = Some(tokens.clone());
        self
    }
}
impl RenderOnce for CardMedia {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = current_tokens(self.tokens.clone(), window, cx);
        let color = colors(&tokens, window, cx);
        match self.content {
            MediaContent::Icon(icon) => div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(32.))
                .rounded(px(tokens.shape.radii(&tokens).item))
                .bg(color.hover())
                .text_color(gpui::Hsla::from(color.muted_foreground))
                .child(icon)
                .into_any_element(),
            MediaContent::IconBuilder(icon) => div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(32.))
                .rounded(px(tokens.shape.radii(&tokens).item))
                .bg(color.hover())
                .text_color(gpui::Hsla::from(color.muted_foreground))
                .child(icon(CardIconStyle {
                    size: px(if matches!(tokens.size, ControlSize::Compact) {
                        16.
                    } else {
                        18.
                    }),
                    stroke_width: 1.5,
                }))
                .into_any_element(),
            MediaContent::Logos(logos) => {
                let mut row = div().flex().flex_none().items_center().gap(px(6.));
                let edge = gpui::Hsla::from(color.overlay).opacity(0.1);
                for (index, logo) in logos.into_iter().enumerate() {
                    if index > 0 {
                        row = row.child(div().w(px(8.)).h(px(1.)).bg(gpui::Hsla::from(color.border)));
                    }
                    row = row.child(
                        div()
                            .id(("logo", index))
                            .size(self.logo_size)
                            .relative()
                            .when_some(self.logo_alt.clone(), |element, label| {
                                element.role(gpui::Role::Image).aria_label(label)
                            })
                            .child(
                                gpui::img(logo)
                                    .size(self.logo_size)
                                    .object_fit(gpui::ObjectFit::Contain)
                                    .rounded(px(tokens.shape.radii(&tokens).item)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .rounded(px(tokens.shape.radii(&tokens).item))
                                    .shadow(vec![
                                        gpui::BoxShadow::new(px(0.), px(0.), edge)
                                            .spread_radius(px(1.))
                                            .inset(),
                                    ]),
                            ),
                    );
                }
                row.into_any_element()
            }
        }
    }
}

/// The full-bleed image slot; the card owns stacked versus inline dimensions.
#[derive(IntoElement)]
pub struct CardImage {
    source: gpui::ImageSource,
    label: SharedString,
}
impl CardImage {
    pub fn new(source: impl Into<gpui::ImageSource>, label: impl Into<SharedString>) -> Self {
        Self {
            source: source.into(),
            label: label.into(),
        }
    }
}
impl RenderOnce for CardImage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = current_tokens(None, window, cx);
        let edge = gpui::Hsla::from((colors(&tokens, window, cx)).overlay).opacity(0.1);
        div()
            .relative()
            .size_full()
            .id("card-image")
            .role(gpui::Role::Image)
            .aria_label(self.label)
            .child(
                gpui::img(self.source)
                    .size_full()
                    .object_fit(gpui::ObjectFit::Cover)
                    .rounded(px(2.)),
            )
            .child(div().absolute().inset_0().rounded(px(2.)).shadow(
                vec![gpui::BoxShadow::new(px(0.),px(0.),edge).spread_radius(px(1.)).inset()],
            ))
    }
}

/// A feature row, suitable for the card's content slot.
#[derive(IntoElement)]
pub struct CardFeature {
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<AnyElement>,
    tokens: Option<ComponentTheme>,
}
impl CardFeature {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            icon: None,
            tokens: None,
        }
    }
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
    pub fn tokens(mut self, tokens: ComponentTheme) -> Self {
        self.tokens = Some(tokens.clone());
        self
    }
}
impl RenderOnce for CardFeature {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = current_tokens(self.tokens.clone(), window, cx);
        let c = colors(&tokens, window, cx);
        let m = tokens.size.metrics(&tokens);
        let caption = TextRole::Caption.metrics(tokens.size, &tokens);
        let mut text = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .min_w_0()
            .child(cap_trim(
                div()
                    .font_variations(tokens.typography.semibold.variations())
                    .text_size(px(m.text_size))
                    .line_height(px(m.line_height))
                    .child(self.title)
                    .into_any_element(),
                TextRole::Body,
                tokens.typography.semibold,
                tokens.clone(),
                cx,
            ));
        if let Some(description) = self.description {
            text = text.child(
                div()
                    .text_size(px(caption.size))
                    .line_height(px(caption.line_height))
                    .text_color(gpui::Hsla::from(c.muted_foreground))
                    .child(description),
            );
        }
        div()
            .flex()
            .items_start()
            .gap(px(m.gap))
            .text_color(gpui::Hsla::from(c.foreground))
            .children(
                self.icon
                    .map(|icon| div().flex_none().mt(px(2.)).text_color(gpui::Hsla::from(c.muted_foreground)).child(icon)),
            )
            .child(text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Link,
}
/// Icon presentation requested by a footer action. The caller owns the actual glyph.
#[derive(Clone, Copy)]
pub struct CardIconStyle {
    pub size: Pixels,
    pub stroke_width: f32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CardIconPosition {
    Start,
    End,
}
type ActionIcon = Rc<dyn Fn(CardIconStyle) -> AnyElement>;
type Click = Rc<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App)>;
struct ActionPresentation {
    hovered: bool,
    disabled: bool,
    stroke: TimedValue,
}
/// A caption-sized footer action sharing native button or link activation.
#[derive(IntoElement)]
pub struct CardButton {
    id: ElementId,
    label: SharedString,
    variant: CardButtonVariant,
    tokens: Option<ComponentTheme>,
    style: StyleRefinement,
    href: Option<SharedString>,
    external: bool,
    disabled: bool,
    click: Option<Click>,
    icon: Option<ActionIcon>,
    icon_position: Option<CardIconPosition>,
}
impl CardButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: CardButtonVariant::Ghost,
            tokens: None,
            style: StyleRefinement::default(),
            href: None,
            external: false,
            disabled: false,
            click: None,
            icon: None,
            icon_position: None,
        }
    }
    pub fn variant(mut self, value: CardButtonVariant) -> Self {
        self.variant = value;
        self
    }
    pub fn tokens(mut self, value: ComponentTheme) -> Self {
        self.tokens = Some(value);
        self
    }
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    pub fn href(mut self, url: impl Into<SharedString>) -> Self {
        self.href = Some(url.into());
        self
    }
    pub fn external(mut self, value: bool) -> Self {
        self.external = value;
        self
    }
    pub fn icon(mut self, icon: impl Fn(CardIconStyle) -> AnyElement + 'static) -> Self {
        self.icon = Some(Rc::new(icon));
        self
    }
    pub fn icon_position(mut self, value: CardIconPosition) -> Self {
        self.icon_position = Some(value);
        self
    }
    pub fn on_click(
        mut self,
        click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.click = Some(Rc::new(click));
        self
    }
}
impl Styled for CardButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
struct ActionStyles {
    base: StyleRefinement,
    hover: StyleRefinement,
    active: StyleRefinement,
}
fn action_styles(
    variant: CardButtonVariant,
    tokens: ComponentTheme,
    color: &Theme,
) -> ActionStyles {
    let metrics = TextRole::Caption.metrics(tokens.size, &tokens);
    let mut base = StyleRefinement::default()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(28.))
        .px(px(10.))
        .rounded(px(tokens.shape.radii(&tokens).item))
        .font_family(tokens.typography.family.clone())
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(metrics.size))
        .line_height(px(metrics.line_height));
    let (hover, active) = match variant {
        CardButtonVariant::Primary => {
            base = base.bg(gpui::Hsla::from(color.foreground)).text_color(gpui::Hsla::from(color.background));
            (
                StyleRefinement::default().bg(gpui::Hsla::from(color.foreground).opacity(0.9)),
                StyleRefinement::default().bg(gpui::Hsla::from(color.foreground).opacity(0.8)),
            )
        }
        CardButtonVariant::Secondary => {
            base = base.bg(gpui::Hsla::from(color.accent)).text_color(gpui::Hsla::from(color.foreground));
            (
                StyleRefinement::default().bg(gpui::Hsla::from(color.accent).opacity(0.8)),
                StyleRefinement::default().bg(gpui::Hsla::from(color.accent)),
            )
        }
        CardButtonVariant::Ghost => {
            base = base.text_color(gpui::Hsla::from(color.muted_foreground));
            (
                StyleRefinement::default()
                    .bg(color.hover())
                    .text_color(gpui::Hsla::from(color.foreground)),
                StyleRefinement::default().bg(color.active()),
            )
        }
        CardButtonVariant::Link => {
            base = base.px(px(0.)).h_auto().text_color(gpui::Hsla::from(color.foreground));
            (
                StyleRefinement::default().underline(),
                StyleRefinement::default(),
            )
        }
    };
    ActionStyles {
        base,
        hover,
        active,
    }
}
fn cap_trim(
    content: AnyElement,
    role: TextRole,
    weight: FontWeightStyle,
    tokens: ComponentTheme,
    cx: &App,
) -> AnyElement {
    let metrics = role.metrics(tokens.size, &tokens);
    let mut font = gpui::font(tokens.typography.family.clone());
    font.variations = weight.variations();
    let id = cx.text_system().resolve_font(&font);
    let baseline = cx
        .text_system()
        .baseline_offset(id, px(metrics.size), px(metrics.line_height));
    let cap = cx.text_system().cap_height(id, px(metrics.size));
    div()
        .mt(-(baseline - cap))
        .mb(-(px(metrics.line_height) - baseline))
        .child(content)
        .into_any_element()
}
impl RenderOnce for CardButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = current_tokens(self.tokens.clone(), window, cx);
        let color = colors(&tokens, window, cx);
        let state = window.use_keyed_state((self.id.clone(), "card-action-visual"), cx, |_, cx| {
            ActionPresentation {
                hovered: false,
                disabled: false,
                stroke: TimedValue::new(1.5, cx.background_executor().now()),
            }
        });
        let unavailable = self.disabled || state.read(cx).disabled;
        let parent_dimmed = window
            .element_context::<CardVisualTokens>()
            .is_some_and(|value| value.dimmed);
        let now = cx.background_executor().now();
        let reduced = cx.reduce_motion();
        let stroke = state.update(cx, |state, _| {
            let easing = tokens.motion.curves.surface.curve();
            state.stroke.retarget(
                if state.hovered && !unavailable {
                    2.
                } else {
                    1.5
                },
                now,
                if reduced {
                    std::time::Duration::ZERO
                } else {
                    tokens.motion.fast.enter
                },
                &easing,
            );
            state.stroke.sample(now, easing)
        });
        if !stroke.1 {
            window.request_animation_frame();
            cx.notify(window.current_view());
        }
        let position = self.icon_position.unwrap_or(if self.external {
            CardIconPosition::End
        } else {
            CardIconPosition::Start
        });
        let icon = self.icon.map(|icon| {
            icon(CardIconStyle {
                size: px(if matches!(tokens.size, ControlSize::Compact) {
                    12.
                } else {
                    14.
                }),
                stroke_width: stroke.0,
            })
        });
        let mut content = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .min_w_0();
        let mut icon = icon;
        if position == CardIconPosition::Start {
            content = content.children(icon.take());
        }
        content = content.child(cap_trim(
            self.label.clone().into_any_element(),
            TextRole::Caption,
            tokens.typography.normal,
            tokens.clone(),
            cx,
        ));
        if position == CardIconPosition::End {
            content = content.children(icon);
        }
        if self.external {
            content = content.child(
                Icon::new(IconName::ArrowUpRight)
                    .size(13.)
                    .stroke_width(stroke.0),
            );
        }
        let observed = state.clone();
        let visual =
            div()
                .id("action-hover")
                .absolute()
                .inset_0()
                .on_hover(move |hovered, _, cx| {
                    observed.update(cx, |state, cx| {
                        if state.hovered != *hovered {
                            state.hovered = *hovered;
                            cx.notify();
                        }
                    });
                });
        let reported = state.clone();
        let changed = move |press: &gpui::PressState, _: &mut Window, cx: &mut App| {
            reported.update(cx, |state, cx| {
                if state.disabled != press.disabled {
                    state.disabled = press.disabled;
                    cx.notify();
                }
            });
        };
        let mut styles = action_styles(self.variant, tokens.clone(), color);
        if unavailable && !parent_dimmed {
            styles.base = styles.base.opacity(0.5);
        }
        styles.base.refine(&self.style);
        if let Some(url) = self.href {
            let click = self.click;
            let mut link = kinu_ui::Link::new(self.id, url)
                .aria_label(self.label)
                .disabled(self.disabled)
                .on_press_change(changed)
                .hover(|_| styles.hover)
                .active(|_| styles.active)
                .focus_visible({
                    let __theme_color_brand = color.brand;
                    move |style| style.shadow(focus_ring(gpui::Hsla::from(__theme_color_brand)))
                })
                .transition(StyleTransition::colors(tokens.motion.fast.entering()))
                .on_click(move |event, window, cx| {
                    if let Some(click) = &click {
                        click(event, window, cx);
                    }
                    cx.stop_propagation();
                });
            link.style().refine(&styles.base);
            link.child(visual).child(content).into_any_element()
        } else {
            let mut button = kinu_ui::Button::new(self.id)
                .accessibility_label(self.label)
                .disabled(self.disabled)
                .on_press_change(changed)
                .hover(|_| styles.hover)
                .active(|_| styles.active)
                .focus_visible({
                    let __theme_color_brand = color.brand;
                    move |style| style.shadow(focus_ring(gpui::Hsla::from(__theme_color_brand)))
                })
                .transition(StyleTransition::colors(tokens.motion.fast.entering()));
            if let Some(click) = self.click {
                button = button.on_click(move |event, window, cx| click(event, window, cx));
            }
            button.style().refine(&styles.base);
            button.child(visual).child(content).into_any_element()
        }
    }
}

/// Refinements for a card header's outer layout and title/description column.
#[derive(Clone, Default)]
pub struct CardHeaderStyle {
    pub layout: StyleRefinement,
    pub text: StyleRefinement,
    pub title: StyleRefinement,
}

/// A stable caller-owned card and its requested visibility. Keep a dismissed item
/// registered while the stack completes its exit; its content is never retained internally.
pub struct CardStackItem {
    id: ElementId,
    visible: bool,
    content: AnyElement,
}
impl CardStackItem {
    pub fn new(id: impl Into<ElementId>, visible: bool, content: impl IntoElement) -> Self {
        Self { id: id.into(), visible, content: content.into_any_element() }
    }
}

/// Visual layout for a pile of caller-owned cards, independent of CardGroup.
#[derive(IntoElement)]
pub struct CardStack {
    id: ElementId,
    items: Vec<CardStackItem>,
    expand_on_hover: bool,
    initial_height: Pixels,
    tokens: ComponentTheme,
}
impl CardStack {
    pub fn new(id: impl Into<ElementId>, initial_height: Pixels, tokens: ComponentTheme) -> Self {
        assert!(f32::from(initial_height).is_finite() && initial_height > px(0.), "CardStack initial height must be finite and positive");
        Self { id: id.into(), items: Vec::new(), expand_on_hover: false, initial_height, tokens }
    }
    pub fn item(mut self, item: CardStackItem) -> Self {
        assert!(!self.items.iter().any(|other| other.id == item.id), "CardStack requires unique card IDs: {:?}", item.id);
        self.items.push(item); self
    }
    pub fn expand_on_hover(mut self, expand: bool) -> Self { self.expand_on_hover = expand; self }
}
struct StackPose {
    y: gpui::SpringState,
    scale: gpui::SpringState,
    opacity: gpui::SpringState,
    targets: (f32, f32, f32),
    updated: std::time::Instant,
    presence: kinu_ui::PopupPresence,
    closing: Option<(std::time::Instant, f32, f32)>,
    height: Pixels,
    index: usize,
}
struct CardStackPresentation {
    hovered: bool,
    initialized: bool,
    cards: std::collections::HashMap<ElementId, StackPose>,
    height: gpui::SpringState,
    height_target: f32,
    updated: std::time::Instant,
}
fn stack_spring(state: &mut gpui::SpringState, target: f32, spring: gpui::SpringConfig, elapsed: f32, reduced: bool) -> bool {
    if reduced { *state = gpui::SpringState { position: target, velocity: 0. }; return false; }
    *state = spring.step(*state, target, elapsed);
    let moving = !spring.is_settled(*state, target, 0.001);
    if !moving { *state = gpui::SpringState { position: target, velocity: 0. }; }
    moving
}
impl RenderOnce for CardStack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let now = cx.background_executor().now();
        let reduced = cx.reduce_motion();
        let runtime = window.use_keyed_state((self.id.clone(), "card-stack-presentation"), cx, |_, _| CardStackPresentation {
            hovered: false, initialized: false, cards: std::collections::HashMap::new(),
            height: gpui::SpringState::default(), height_target: 0., updated: now,
        });
        let front = self.items.iter().find(|item| item.visible).map(|item| item.id.clone());
        let count = self.items.iter().filter(|item| item.visible).count();
        let exit_duration = self.tokens.motion.moderate.exit;
        let spring = self.tokens.motion.moderate.spring;
        let (height, frames, moving) = runtime.update(cx, |state, _| {
            let expanded = self.expand_on_hover && state.hovered;
            let card_height = front.as_ref().and_then(|id| state.cards.get(id)).map_or(self.initial_height, |card| card.height);
            let target_height = if count == 0 { 0. } else if expanded {
                count as f32 * f32::from(card_height) + count.saturating_sub(1) as f32 * 4.
            } else { f32::from(card_height) + count.saturating_sub(1).min(2) as f32 * 12. };
            if !state.initialized { state.height.position = target_height; }
            if state.height_target != target_height {
                state.height_target = target_height;
                state.updated = now;
            }
            let elapsed = now.saturating_duration_since(state.updated).as_secs_f32();
            let mut moving = stack_spring(&mut state.height, target_height, spring, elapsed, reduced);
            state.updated = now;
            let mut index = 0;
            let mut frames = Vec::new();
            for item in &self.items {
                let rank = if item.visible { let rank = index; index += 1; rank } else {
                    state.cards.get(&item.id).map_or(0, |card| card.index)
                };
                let peek = rank.min(2) as f32;
                let target_y = if expanded { -(rank as f32) * (f32::from(card_height) + 4.) } else { -peek * 12. };
                let target_scale = if expanded { 1. } else { 1. - peek * 0.05 };
                let target_opacity = if expanded || rank <= 2 { 1. } else { 0. };
                let fresh = !state.cards.contains_key(&item.id);
                let entering = fresh && state.initialized;
                let card = state.cards.entry(item.id.clone()).or_insert_with(|| StackPose {
                    y: gpui::SpringState { position: if entering { 14. } else { target_y }, velocity: 0. },
                    scale: gpui::SpringState { position: if entering { 0.96 } else { target_scale }, velocity: 0. },
                    opacity: gpui::SpringState { position: if entering { 0. } else { target_opacity }, velocity: 0. },
                    targets: (target_y, target_scale, target_opacity),
                    updated: now, presence: kinu_ui::PopupPresence::new(if item.visible { kinu_ui::PopupVisibility::Visible } else { kinu_ui::PopupVisibility::Hidden }),
                    closing: None, height: card_height, index: rank,
                });
                let previous = card.presence.phase();
                card.presence = card.presence.with_visibility(
                    if item.visible { kinu_ui::PopupVisibility::Visible } else { kinu_ui::PopupVisibility::Hidden },
                    if reduced { kinu_ui::PopupExit::Immediate } else { kinu_ui::PopupExit::Timed(exit_duration) }, now);
                if item.visible {
                    if previous != kinu_ui::PopupPhase::Open && !fresh {
                        card.y = gpui::SpringState { position: 14., velocity: 0. };
                        card.scale = gpui::SpringState { position: 0.96, velocity: 0. };
                        card.opacity = gpui::SpringState { position: 0., velocity: 0. };
                        card.updated = now;
                    }
                    let targets = (target_y, target_scale, target_opacity);
                    if card.targets != targets {
                        card.targets = targets;
                        card.updated = now;
                    }
                    card.closing = None; card.index = rank;
                    let elapsed = now.saturating_duration_since(card.updated).as_secs_f32();
                    moving |= stack_spring(&mut card.y, target_y, spring, elapsed, reduced);
                    moving |= stack_spring(&mut card.scale, target_scale, spring, elapsed, reduced);
                    moving |= stack_spring(&mut card.opacity, target_opacity, spring, elapsed, reduced);
                } else if card.presence.phase() == kinu_ui::PopupPhase::Closing {
                    let (started, scale, opacity) = *card.closing.get_or_insert((now, card.scale.position, card.opacity.position));
                    let progress = (now.saturating_duration_since(started).as_secs_f32() / exit_duration.as_secs_f32()).clamp(0., 1.);
                    let amount = self.tokens.motion.moderate.exit_easing.curve()(progress);
                    card.scale.position = scale + (0.9 - scale) * amount;
                    card.opacity.position = opacity * (1. - amount);
                    moving = true;
                }
                card.updated = now;
                if card.presence.is_present() {
                    frames.push((item.id.clone(), card.y.position, card.scale.position, card.opacity.position.clamp(0., 1.), card.height,
                        card.presence.is_interactive() && (expanded || rank <= 2), card.index));
                }
            }
            state.cards.retain(|id, _| self.items.iter().any(|item| &item.id == id));
            state.initialized = true;
            (state.height.position.max(0.), frames, moving)
        });
        if moving { window.request_animation_frame(); cx.notify(window.current_view()); }
        let mut children = Vec::new();
        let mut order = Vec::new();
        for item in self.items {
            let Some((_, y, scale, opacity, measured_height, interactive, rank)) = frames.iter().find(|frame| frame.0 == item.id) else { continue; };
            let measured = runtime.clone(); let item_id = item.id.clone();
            let content = div().id(item.id).relative().w_full().min_w_0().child(item.content)
                .on_prepainted(move |bounds, _, cx| {
                    measured.update(cx, |state, cx| {
                        if let Some(card) = state.cards.get_mut(&item_id) {
                            if bounds.size.height > px(0.) && card.height != bounds.size.height {
                                card.height = bounds.size.height; cx.notify();
                            }
                        }
                    });
                });
            let scale = *scale;
            // GPUI scales about the centre. Compensating by half of the lost
            // height keeps the bottom-centre origin fixed, including during exit.
            let content = div().absolute().left_0().right_0().bottom_0()
                .translate_y(px(*y) + *measured_height * ((1. - scale) * 0.5))
                .scale(scale).opacity(*opacity).child(content);
            order.push((*rank, children.len()));
            children.push(CardStackInputScope { interactive: *interactive, child: content.into_any_element() }.into_any_element());
        }
        // Preserve the caller's logical order while painting back cards first.
        order.sort_by(|left, right| right.0.cmp(&left.0));
        let indices = order.into_iter().map(|(_, index)| index).collect::<Vec<_>>();
        let prepaint_indices = indices.clone();
        let observed = runtime.clone();
        let root = div().relative().w_full().h(px(height)).flex_none()
            .children(children)
            .with_dynamic_prepaint_order(move |_, _| prepaint_indices.iter().copied().collect())
            .with_dynamic_paint_order(move |_, _| indices.iter().copied().collect())
            .id(self.id)
            .on_hover(move |hovered, _, cx| { observed.update(cx, |state, cx| {
                if state.hovered != *hovered { state.hovered = *hovered; cx.notify(); }
            }); });
        root
    }
}
struct CardStackInputScope { interactive: bool, child: AnyElement }
impl IntoElement for CardStackInputScope {
    type Element = Self;
    fn into_element(self) -> Self { self }
}
impl gpui::Element for CardStackInputScope {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window, cx: &mut App) -> (gpui::LayoutId, ()) {
        let layout = if self.interactive { self.child.request_layout(window, cx) } else {
            window.with_inert_content(|window| self.child.request_layout(window, cx))
        }; (layout, ())
    }
    fn prepaint(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        if self.interactive { self.child.prepaint(window, cx); } else { window.with_inert_content(|window| self.child.prepaint(window, cx)); }
    }
    fn paint(&mut self, _: Option<&gpui::GlobalElementId>, _: Option<&gpui::InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        if self.interactive { self.child.paint(window, cx) } else { window.with_inert_content(|window| self.child.paint(window, cx)) }
    }
}

impl CardSurfaceStyle {
    /// The inset-edged surface used by compact cards resting on a parent surface.
    pub fn elevated(substrate: SurfaceLevel, scheme: ThemeScheme, tokens: &ComponentTheme) -> Self {
        let shadows = |level: SurfaceLevel| {
            let mut shadows = level.shadows(scheme, tokens);
            if scheme == ThemeScheme::Light {
                if let Some(ring) = shadows.first_mut() { ring.inset = true; }
            }
            shadows
        };
        Self {
            rest: StyleRefinement::default().bg(substrate.elevated(1).color(scheme, tokens)).shadow(shadows(SurfaceLevel::Two)),
            hovered: StyleRefinement::default().bg(substrate.elevated(2).color(scheme, tokens)).shadow(shadows(SurfaceLevel::Three)),
        }
    }
}

/// Resting and hovered paint-only surface refinements for a card.
#[derive(Clone, Default)]
pub struct CardSurfaceStyle {
    pub rest: StyleRefinement,
    pub hovered: StyleRefinement,
}
