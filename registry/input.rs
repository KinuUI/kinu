use crate::theme::Theme;
use gpui::{
    App, ElementId, IntoElement, Refineable, RenderOnce, SharedString, StyleRefinement, Styled,
    Window, px, relative,
};
use kinu_ui::{ColorScheme, Input as InputPrimitive};

pub(crate) struct InputPresentation {
    pub(crate) base: StyleRefinement,
    pub(crate) focus: StyleRefinement,
}

pub(crate) fn presentation(
    invalid: bool,
    disabled: bool,
    window: &Window,
    cx: &App,
) -> InputPresentation {
    let theme = Theme::current(window, cx);
    let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
    let mut base = StyleRefinement::default()
        .w_full()
        .min_w(px(0.))
        .h(px(32.0))
        .rounded(px(theme.radius))
        .bg(if disabled {
            if dark {
                theme.input.opacity(0.8)
            } else {
                theme.input.opacity(0.5)
            }
        } else {
            if dark {
                theme.input.opacity(0.3)
            } else {
                gpui::transparent_black()
            }
        })
        .bg_clip_padding()
        .text_color(theme.foreground)
        .font_family(theme.font_sans.clone())
        .font_weight(gpui::FontWeight(400.))
        .text_size(px(14.0))
        .line_height(relative(10.0 / 7.0));
    base = base
        .px(px(10.0))
        .py(px(4.0))
        .border_1()
        .border_color(gpui::Hsla::from(theme.input));
    let mut focus = StyleRefinement::default().border_color(theme.ring);
    focus = focus
        .outline_width(px(3.0))
        .outline_color(theme.ring.opacity(0.5));
    if invalid {
        let invalid_border = theme.destructive.opacity(if dark { 0.5 } else { 1.0 });
        base = base.border_color(invalid_border);
        focus = focus.border_color(invalid_border);
        let ring = theme.destructive.opacity(if dark { 0.4 } else { 0.2 });
        base = base.outline_width(px(3.0)).outline_color(ring);
        focus = focus.outline_color(ring);
    }
    InputPresentation { base, focus }
}

/// A source-owned presentation of kinu_ui's single-line input.
/// The caller passes the current string. Editing stays in the primitive.
/// `invalid` changes the border and ring only; it does not set an accessibility invalid state.
#[derive(IntoElement)]
pub struct Input {
    primitive: InputPrimitive,
    disabled: bool,
    invalid: bool,
    style: StyleRefinement,
}
impl Input {
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        Self {
            primitive: InputPrimitive::new(id, value),
            disabled: false,
            invalid: false,
            style: StyleRefinement::default(),
        }
    }
    pub fn placeholder(mut self, value: impl Into<SharedString>) -> Self {
        self.primitive = self.primitive.placeholder(value);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.primitive = self.primitive.disabled(disabled);
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.primitive = self.primitive.read_only(read_only);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.primitive = self.primitive.accessibility_label(label);
        self
    }
    /// Visual border and ring. Field still owns the validation state.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primitive = self.primitive.on_change(handler);
        self
    }
    pub fn on_submit(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primitive = self.primitive.on_submit(handler);
        self
    }
}
impl Styled for Input {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Input {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let presentation = presentation(self.invalid, self.disabled, window, cx);
        let mut primitive = self
            .primitive
            .placeholder_color(theme.muted_foreground)
            .caret_color(theme.foreground)
            .focus_visible(move |_| presentation.focus);
        primitive.style().refine(&presentation.base);
        primitive.style().refine(&self.style);
        if self.disabled {
            primitive = primitive.opacity(0.5);
        }
        primitive
    }
}
