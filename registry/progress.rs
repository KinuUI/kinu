use crate::theme::MotionSettings;
use crate::theme::Theme;
use crate::ui::utils::presentation::{ComponentTheme, TextRole};
use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, Refineable, RenderOnce,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, px,
};
use kinu_ui::{Progress as ProgressPrimitive, ProgressState};

pub(crate) struct Presentation {
    pub(crate) root: StyleRefinement,
    pub(crate) track: StyleRefinement,
    pub(crate) indicator: StyleRefinement,
    pub(crate) label: StyleRefinement,
    pub(crate) value: StyleRefinement,
}

pub(crate) fn presentation(state: ProgressState, window: &Window, cx: &App) -> Presentation {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let metrics = TextRole::Body.metrics(tokens.size, &tokens);
    let radius = tokens.shape.radii(&tokens).item;
    let root = StyleRefinement::default()
        .flex()
        .flex_wrap()
        .gap(px(12.))
        .font_family(theme.font_sans.clone())
        .text_color(theme.foreground);
    let track = StyleRefinement::default()
        .relative().flex().w_full().items_center().overflow_hidden()
        .h(px(4.)).rounded(px(radius)).bg(theme.tint());
    let mut indicator = StyleRefinement::default().h_full().bg(theme.brand);
    if let Some(fraction) = state.fraction() {
        indicator = indicator.w(gpui::relative(fraction as f32));
    }
    let label = StyleRefinement::default()
        .text_size(px(metrics.size)).line_height(px(metrics.line_height))
        .font_variations(tokens.typography.normal.variations());
    let value = StyleRefinement::default()
        .ml_auto()
        .text_size(px(metrics.size))
        .line_height(px(metrics.line_height))
        .text_color(theme.muted_foreground)
        .font_features(gpui::FontFeatures(std::sync::Arc::new(vec![(
            "tnum".into(),
            1,
        )])));
    Presentation {
        root,
        track,
        indicator,
        label,
        value,
    }
}

/// An editable progress presentation driven by an application-owned range value.
#[derive(IntoElement)]
pub struct Progress {
    primitive: ProgressPrimitive,
    state: ProgressState,
    label: Option<SharedString>,
    value_label: Option<SharedString>,
    children: Vec<gpui::AnyElement>,
    style: StyleRefinement,
}

impl Progress {
    pub fn new(id: impl Into<ElementId>, state: ProgressState) -> Self {
        Self {
            primitive: ProgressPrimitive::new(id, state),
            state,
            label: None,
            value_label: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.primitive = self.primitive.accessibility_label(label.clone());
        self.label = Some(label);
        self
    }
    pub fn value_label(mut self, value: impl Into<SharedString>) -> Self {
        self.value_label = Some(value.into());
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.primitive = self.primitive.accessibility_label(label);
        self
    }
    pub fn value_text(mut self, text: impl Into<SharedString>) -> Self {
        self.primitive = self.primitive.value_text(text);
        self
    }
}

impl Styled for Progress {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Progress {
    fn extend(&mut self, children: impl IntoIterator<Item = gpui::AnyElement>) {
        self.children.extend(children);
    }
}

impl RenderOnce for Progress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let presentation = presentation(self.state, window, cx);
        let mut root = self.primitive;
        if let Some(label) = self.label {
            let mut element = div().child(label);
            element.style().refine(&presentation.label);
            root = root.child(element);
        }
        if let Some(value) = self.value_label {
            let mut element = div().child(value);
            element.style().refine(&presentation.value);
            root = root.child(element);
        }
        root = root.children(self.children);
        let mut indicator = div().id("indicator").transition(gpui::StyleTransition::new(
            MotionSettings::current(cx).animations.control.animation(),
        ));
        indicator.style().refine(&presentation.indicator);
        let mut track = div().child(indicator);
        track.style().refine(&presentation.track);
        root = root.child(track);
        root.style().refine(&presentation.root);
        root.style().refine(&self.style);
        root
    }
}
