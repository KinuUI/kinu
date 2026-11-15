use crate::theme::AnimationSettings;
use crate::theme::MotionSettings;
use crate::theme::Theme;
use crate::ui::utils::presentation::ComponentTheme;
use gpui::{
    AnimationExt, App, ElementId, IntoElement, Refineable, RenderOnce, StyleRefinement, Styled,
    Window, div, px,
};

pub(crate) fn presentation(window: &Window, cx: &App) -> StyleRefinement {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    StyleRefinement::default()
        .bg(theme.accent)
        .rounded(px(tokens.shape.radii(&tokens).item))
}

pub(crate) fn pulse_opacity(progress: f32, peak: f32, settings: AnimationSettings) -> f32 {
    let eased = gpui::bounce(settings.curve())(progress);
    peak + (0.5 - peak) * eased
}

/// An editable loading placeholder with a theme-controlled opacity pulse.
#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    style: StyleRefinement,
}
impl Skeleton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
        }
    }
}
impl Styled for Skeleton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Skeleton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut element = div();
        element.style().refine(&presentation(window, cx));
        element.style().refine(&self.style);
        let peak = self.style.opacity.unwrap_or(1.);
        let settings = MotionSettings::current(cx).animations.skeleton;
        element.with_animation(
            self.id,
            settings.animation().with_easing(gpui::linear).repeat(),
            move |element, progress| element.opacity(pulse_opacity(progress, peak, settings)),
        )
    }
}
