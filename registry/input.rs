use crate::theme::Theme;
use gpui::{
    App, BoxShadow, ElementId, IntoElement, Refineable, RenderOnce, SharedString, StyleRefinement,
    Styled, Window, px, relative,
};
use kinu_ui::{ColorScheme, Input as InputPrimitive};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputBorder {
    Input,
    Transparent,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputChrome {
    Field,
    Underline,
}
/// Values embedded by `cargo kinu add input`; edit them to customize this component.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputStyle {
    pub height: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub radius_factor: f32,
    pub ring_width: f32,
    pub ring_alpha: f32,
    pub shadow: bool,
    pub fill_light: f32,
    pub fill_dark: f32,
    pub disabled_fill_light: Option<f32>,
    pub disabled_fill_dark: Option<f32>,
    pub invalid_ring_light: f32,
    pub invalid_ring_dark: f32,
    pub invalid_border_light: f32,
    pub invalid_border_dark: f32,
    pub border: InputBorder,
    pub chrome: InputChrome,
}
impl gpui::Global for InputStyle {}
impl InputStyle {
    /// Reads an application override, otherwise the values embedded by the CLI.
    pub fn current(cx: &App) -> Self {
        cx.try_global::<Self>()
            .copied()
            .unwrap_or_else(default_style)
    }
    /// Replaces the application's component style and refreshes cached views.
    pub fn apply(self, cx: &mut App) {
        cx.set_global(self);
        cx.refresh_windows();
    }
}
fn default_style() -> InputStyle {
    InputStyle {
        height: 32.0,
        padding_x: 10.0,
        padding_y: 4.0,
        font_size: 14.0,
        line_height: 1.4285714285714286,
        radius_factor: 1.0,
        ring_width: 3.0,
        ring_alpha: 0.5,
        shadow: false,
        fill_light: 0.0,
        fill_dark: 0.3,
        disabled_fill_light: Some(0.5),
        disabled_fill_dark: Some(0.8),
        invalid_ring_light: 0.2,
        invalid_ring_dark: 0.4,
        invalid_border_light: 1.0,
        invalid_border_dark: 0.5,
        border: InputBorder::Input,
        chrome: InputChrome::Field,
    }
}

struct InputPresentation {
    base: StyleRefinement,
    focus: StyleRefinement,
}
fn fill_alpha(style: InputStyle, disabled: bool, dark: bool) -> f32 {
    if disabled {
        let replacement = if dark {
            style.disabled_fill_dark
        } else {
            style.disabled_fill_light
        };
        if let Some(alpha) = replacement {
            return alpha;
        }
    }
    if dark {
        style.fill_dark
    } else {
        style.fill_light
    }
}
fn surface(theme: &Theme, alpha: f32) -> gpui::Hsla {
    if alpha == 0. {
        gpui::transparent_black()
    } else {
        theme.input.opacity(alpha)
    }
}
/// Desktop metrics use the `md:` text classes. File-input rules are omitted:
/// this wrapper has no file value.
fn presentation(invalid: bool, disabled: bool, window: &Window, cx: &App) -> InputPresentation {
    let theme = Theme::current(window, cx);
    let style = InputStyle::current(cx);
    let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
    let clear = gpui::transparent_black();
    let mut base = StyleRefinement::default()
        .w_full()
        .min_w(px(0.))
        .h(px(style.height))
        .rounded(px(theme.radius * style.radius_factor))
        .bg(surface(&theme, fill_alpha(style, disabled, dark)))
        .bg_clip_padding()
        .text_color(theme.foreground)
        .font_family(theme.font_sans.clone())
        .font_weight(gpui::FontWeight(400.))
        .text_size(px(style.font_size))
        .line_height(relative(style.line_height));
    let border = match style.border {
        InputBorder::Input => gpui::Hsla::from(theme.input),
        InputBorder::Transparent => clear,
    };
    match style.chrome {
        InputChrome::Field => {
            base = base
                .px(px(style.padding_x))
                .py(px(style.padding_y))
                .border_1()
                .border_color(border);
        }
        InputChrome::Underline => {
            // One border color cannot paint a transparent top and sides with a
            // colored bottom. Those three borders stay in the padding instead.
            base = base
                .pt(px(style.padding_y + 1.))
                .pb(px(style.padding_y))
                .pl(px(style.padding_x + 1.))
                .pr(px(style.padding_x + 1.))
                .border_b(px(1.))
                .border_color(gpui::Hsla::from(theme.input));
        }
    }
    if style.shadow {
        base = base.shadow(vec![
            BoxShadow::new(px(0.), px(1.), gpui::black().opacity(0.05)).blur_radius(px(2.)),
        ]);
    }
    let mut focus = StyleRefinement::default().border_color(theme.ring);
    if style.ring_width > 0. {
        focus = focus
            .outline_width(px(style.ring_width))
            .outline_color(theme.ring.opacity(style.ring_alpha));
    }
    if invalid {
        let border_alpha = if dark {
            style.invalid_border_dark
        } else {
            style.invalid_border_light
        };
        let invalid_border = theme.destructive.opacity(border_alpha);
        base = base.border_color(invalid_border);
        focus = focus.border_color(invalid_border);
        let ring_alpha = if dark {
            style.invalid_ring_dark
        } else {
            style.invalid_ring_light
        };
        if style.ring_width > 0. {
            let ring = theme.destructive.opacity(ring_alpha);
            base = base.outline_width(px(style.ring_width)).outline_color(ring);
            focus = focus.outline_color(ring);
        }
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
