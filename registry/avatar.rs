use crate::theme::Theme;
use crate::ui::utils::presentation::{ComponentTheme, TextRole};
use gpui::{
    AnyElement, App, ElementId, ImageSource, IntoElement, ObjectFit, ParentElement, Refineable,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, div, px,
};
use kinu_ui::{Avatar as AvatarPrimitive, AvatarFallback, AvatarImage, AvatarState, ColorScheme};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarSize {
    #[default]
    Default,
    Sm,
    Lg,
}

pub(crate) struct Presentation {
    pub(crate) root: StyleRefinement,
    pub(crate) image: StyleRefinement,
    pub(crate) fallback: StyleRefinement,
    pub(crate) border: StyleRefinement,
}

pub(crate) fn presentation(size: AvatarSize, window: &Window, cx: &App) -> Presentation {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let role = match size { AvatarSize::Sm => TextRole::Caption, AvatarSize::Default | AvatarSize::Lg => TextRole::Body };
    let metrics = role.metrics(tokens.size, &tokens);
    let root = StyleRefinement::default()
        .relative()
        .flex()
        .flex_none()
        .rounded_full()
        .font_family(tokens.typography.family.clone())
        .font_variations(tokens.typography.normal.variations())
        .size(px(match size {
            AvatarSize::Default => 32.,
            AvatarSize::Sm => 24.,
            AvatarSize::Lg => 40.,
        }));
    let image = StyleRefinement::default()
        .size_full()
        .aspect_square()
        .rounded_full();
    let fallback = StyleRefinement::default()
        .flex()
        .size_full()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme.muted)
        .text_color(theme.muted_foreground)
        .text_size(px(metrics.size))
        .line_height(px(metrics.line_height));
    Presentation {
        root,
        image,
        fallback,
        border: StyleRefinement::default()
            .absolute()
            .inset_0()
            .rounded_full()
            .border_1()
            .border_color(theme.border),
    }
}

type LoadingStatusHandler = Box<dyn Fn(&AvatarState, &mut Window, &mut App)>;

/// An editable avatar whose image loading and fallback timing belong to the primitive.
#[derive(IntoElement)]
pub struct Avatar {
    primitive: AvatarPrimitive,
    size: AvatarSize,
    image: Option<AvatarImage>,
    fallback: Option<AnyElement>,
    fallback_delay: Duration,
    loading_status_change: Option<LoadingStatusHandler>,
    image_style: StyleRefinement,
    fallback_style: StyleRefinement,
    style: StyleRefinement,
}

impl Avatar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            primitive: AvatarPrimitive::new(id),
            size: AvatarSize::Default,
            image: None,
            fallback: None,
            fallback_delay: Duration::ZERO,
            loading_status_change: None,
            image_style: StyleRefinement::default(),
            fallback_style: StyleRefinement::default(),
            style: StyleRefinement::default(),
        }
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    pub fn image(mut self, source: impl Into<ImageSource>) -> Self {
        self.image = Some(AvatarImage::new(source).object_fit(ObjectFit::Cover));
        self
    }

    pub fn fallback(mut self, content: impl IntoElement) -> Self {
        self.fallback = Some(content.into_any_element());
        self
    }

    pub fn fallback_delay(mut self, delay: Duration) -> Self {
        self.fallback_delay = delay;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.primitive = self.primitive.accessibility_label(label);
        self
    }

    pub fn on_loading_status_change(
        mut self,
        handler: impl Fn(&AvatarState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.loading_status_change = Some(Box::new(handler));
        self
    }

    pub fn image_style(mut self, style: StyleRefinement) -> Self {
        self.image_style = style;
        self
    }

    pub fn fallback_style(mut self, style: StyleRefinement) -> Self {
        self.fallback_style = style;
        self
    }
}

impl Styled for Avatar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Avatar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let presentation = presentation(self.size, window, cx);
        let mut primitive = self.primitive.size_full();
        if let Some(mut image) = self.image {
            image.style().refine(&presentation.image);
            image.style().refine(&self.image_style);
            if let Some(handler) = self.loading_status_change {
                image = image.on_loading_status_change(move |state, window, cx| {
                    handler(state, window, cx);
                });
            }
            primitive = primitive.image(image);
        }
        if let Some(content) = self.fallback {
            let mut fallback = AvatarFallback::new()
                .delay(self.fallback_delay)
                .child(content);
            fallback.style().refine(&presentation.fallback);
            fallback.style().refine(&self.fallback_style);
            primitive = primitive.fallback(fallback);
        }
        let mut root = div();
        root.style().refine(&presentation.root);
        root.style().refine(&self.style);
        let mut border = div();
        border.style().refine(&presentation.border);
        let mode = match ColorScheme::current(window, cx) {
            ColorScheme::Light => gpui::BlendMode::Darken,
            ColorScheme::Dark => gpui::BlendMode::Lighten,
        };
        root.child(primitive).child(gpui::blend_mode(mode, border))
    }
}
