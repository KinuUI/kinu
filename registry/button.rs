use crate::theme::IconSize;
use crate::theme::Theme;
use gpui::{
    App, BoxShadow, ClickEvent, ElementContextScope, ElementId, IntoElement, ParentElement,
    Refineable, RenderOnce, SharedString, StyleRefinement, Styled, Window, px,
};
use kinu_ui::{Button as ButtonPrimitive, ButtonType, ColorScheme};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Default,
    Destructive,
    Outline,
    Secondary,
    Ghost,
    Link,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    #[default]
    Default,
    Xs,
    Sm,
    Lg,
    Icon,
    IconXs,
    IconSm,
    IconLg,
}
impl ButtonSize {
    fn index(self) -> usize {
        match self {
            Self::Default => 0,
            Self::Xs => 1,
            Self::Sm => 2,
            Self::Lg => 3,
            Self::Icon => 4,
            Self::IconXs => 5,
            Self::IconSm => 6,
            Self::IconLg => 7,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutlineStyle {
    Classic,
    Input,
    Compact,
    Transparent,
    Light,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonMetrics {
    pub height: f32,
    pub gap: f32,
    pub padding: f32,
    pub icon_padding: f32,
    pub font_size: f32,
    pub line_height: Option<f32>,
    pub icon_size: f32,
    pub radius_factor: f32,
    pub radius_cap: f32,
    pub group_radius_factor: f32,
}
/// Values embedded by `cargo kinu add button`; edit them to customize this component.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonStyle {
    pub uppercase: bool,
    pub tracking: f32,
    pub weight: f32,
    pub ring_width: f32,
    pub ring_alpha: f32,
    pub shadow: bool,
    pub always_underline: bool,
    pub outline: OutlineStyle,
    pub metrics: [ButtonMetrics; 8],
}
impl gpui::Global for ButtonStyle {}
impl ButtonStyle {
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
    pub fn metrics(self, size: ButtonSize) -> ButtonMetrics {
        self.metrics[size.index()]
    }
}
fn default_style() -> ButtonStyle {
    ButtonStyle {
        uppercase: false,
        tracking: 0.0,
        weight: 500.0,
        ring_width: 3.0,
        ring_alpha: 0.5,
        shadow: false,
        always_underline: false,
        outline: OutlineStyle::Classic,
        metrics: [
            ButtonMetrics {
                height: 32.0,
                gap: 6.0,
                padding: 10.0,
                icon_padding: 8.0,
                font_size: 14.0,
                line_height: Some(1.4285714285714286),
                icon_size: 16.0,
                radius_factor: 1.0,
                radius_cap: 1000000.0,
                group_radius_factor: 1.0,
            },
            ButtonMetrics {
                height: 24.0,
                gap: 4.0,
                padding: 8.0,
                icon_padding: 6.0,
                font_size: 12.0,
                line_height: Some(1.3333333333333333),
                icon_size: 12.0,
                radius_factor: 0.8,
                radius_cap: 10.0,
                group_radius_factor: 1.0,
            },
            ButtonMetrics {
                height: 28.0,
                gap: 4.0,
                padding: 10.0,
                icon_padding: 6.0,
                font_size: 12.8,
                line_height: None,
                icon_size: 14.0,
                radius_factor: 0.8,
                radius_cap: 12.0,
                group_radius_factor: 1.0,
            },
            ButtonMetrics {
                height: 36.0,
                gap: 6.0,
                padding: 10.0,
                icon_padding: 8.0,
                font_size: 14.0,
                line_height: Some(1.4285714285714286),
                icon_size: 16.0,
                radius_factor: 1.0,
                radius_cap: 1000000.0,
                group_radius_factor: 1.0,
            },
            ButtonMetrics {
                height: 32.0,
                gap: 0.0,
                padding: 0.0,
                icon_padding: 0.0,
                font_size: 14.0,
                line_height: Some(1.4285714285714286),
                icon_size: 16.0,
                radius_factor: 1.0,
                radius_cap: 1000000.0,
                group_radius_factor: 1.0,
            },
            ButtonMetrics {
                height: 24.0,
                gap: 0.0,
                padding: 0.0,
                icon_padding: 0.0,
                font_size: 14.0,
                line_height: Some(1.4285714285714286),
                icon_size: 12.0,
                radius_factor: 0.8,
                radius_cap: 10.0,
                group_radius_factor: 1.0,
            },
            ButtonMetrics {
                height: 28.0,
                gap: 0.0,
                padding: 0.0,
                icon_padding: 0.0,
                font_size: 14.0,
                line_height: Some(1.4285714285714286),
                icon_size: 16.0,
                radius_factor: 0.8,
                radius_cap: 12.0,
                group_radius_factor: 1.0,
            },
            ButtonMetrics {
                height: 36.0,
                gap: 0.0,
                padding: 0.0,
                icon_padding: 0.0,
                font_size: 14.0,
                line_height: Some(1.4285714285714286),
                icon_size: 16.0,
                radius_factor: 1.0,
                radius_cap: 1000000.0,
                group_radius_factor: 1.0,
            },
        ],
    }
}

/// Pure presentation values, reusable by controls that retain their own semantics.
pub struct ButtonPresentation {
    pub base: StyleRefinement,
    pub hover: StyleRefinement,
    pub focus: StyleRefinement,
    pub active: StyleRefinement,
}
/// Returns presentation without changing the element's role or activation policy.
pub fn button_variants(
    variant: ButtonVariant,
    size: ButtonSize,
    window: &Window,
    cx: &App,
) -> ButtonPresentation {
    presentation(variant, size, ButtonState::default(), window, cx)
}

#[derive(Default)]
struct ButtonState {
    invalid: bool,
    expanded: bool,
    popup: bool,
    start_icon: bool,
    end_icon: bool,
}
fn presentation(
    variant: ButtonVariant,
    size: ButtonSize,
    state: ButtonState,
    window: &Window,
    cx: &App,
) -> ButtonPresentation {
    let ButtonState {
        invalid,
        expanded,
        popup,
        start_icon,
        end_icon,
    } = state;
    let theme = Theme::current(window, cx);
    let style = ButtonStyle::current(cx);
    let metrics = style.metrics(size);
    let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
    let clear = gpui::transparent_black();
    let mut base = StyleRefinement::default()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(metrics.gap))
        .h(px(metrics.height))
        .px(px(metrics.padding))
        .border_1()
        .border_color(clear)
        .bg_clip_padding()
        .rounded(px(
            (theme.radius * metrics.radius_factor).min(metrics.radius_cap)
        ))
        .text_color(theme.foreground)
        .font_family(theme.font_sans.clone())
        .font_weight(gpui::FontWeight(style.weight))
        .text_size(px(metrics.font_size))
        .letter_spacing(px(metrics.font_size * style.tracking))
        .whitespace_nowrap();
    if let Some(line_height) = metrics.line_height {
        base = base.line_height(gpui::relative(line_height));
    }
    if style.uppercase {
        base = base.uppercase();
    }
    if size.index() >= 4 {
        base = base.w(px(metrics.height));
    }
    if start_icon {
        base = base.pl(px(metrics.icon_padding));
    }
    if end_icon {
        base = base.pr(px(metrics.icon_padding));
    }
    let mut hover = StyleRefinement::default();
    let mut focus = StyleRefinement::default()
        .border_color(theme.ring)
        .outline_width(px(style.ring_width))
        .outline_color(theme.ring.opacity(style.ring_alpha));
    let active = if popup {
        StyleRefinement::default()
    } else {
        StyleRefinement::default().translate_y(px(1.))
    };
    match variant {
        ButtonVariant::Default => {
            base = base.bg(theme.primary).text_color(theme.primary_foreground);
            hover = hover.bg(theme.primary.opacity(0.8));
        }
        ButtonVariant::Secondary => {
            base = base
                .bg(theme.secondary)
                .text_color(theme.secondary_foreground);
            hover = hover.bg(theme.secondary_hover());
        }
        ButtonVariant::Outline => {
            base = base.border_color(theme.border);
            let surface = match (style.outline, dark) {
                (OutlineStyle::Classic, false) | (OutlineStyle::Light, false) => {
                    theme.background.into()
                }
                (OutlineStyle::Classic, true)
                | (OutlineStyle::Input, _)
                | (OutlineStyle::Compact, true) => theme.input.opacity(0.3),
                _ => clear,
            };
            base = base.bg(surface);
            if style.outline == OutlineStyle::Classic && dark {
                base = base.border_color(theme.input);
            }
            let surface = match (style.outline, dark) {
                (OutlineStyle::Classic, true)
                | (OutlineStyle::Input, _)
                | (OutlineStyle::Compact, _) => theme.input.opacity(0.5),
                (OutlineStyle::Light, true) | (OutlineStyle::Transparent, true) => {
                    theme.input.opacity(0.3)
                }
                _ => theme.muted.into(),
            };
            hover = hover.bg(surface).text_color(theme.foreground);
            if style.shadow {
                base = base.shadow(vec![
                    BoxShadow::new(px(0.), px(1.), gpui::black().opacity(0.05)).blur_radius(px(2.)),
                ]);
            }
            if expanded {
                base = base.bg(theme.muted).text_color(theme.foreground);
            }
        }
        ButtonVariant::Ghost => {
            hover = hover
                .bg(if dark {
                    theme.muted.opacity(0.5)
                } else {
                    theme.muted.into()
                })
                .text_color(theme.foreground);
            if expanded {
                base = base.bg(theme.muted).text_color(theme.foreground);
            }
        }
        ButtonVariant::Destructive => {
            base = base
                .bg(theme.destructive.opacity(if dark { 0.2 } else { 0.1 }))
                .text_color(theme.destructive);
            hover = hover.bg(theme.destructive.opacity(if dark { 0.3 } else { 0.2 }));
            focus = focus
                .border_color(theme.destructive.opacity(0.4))
                .outline_color(theme.destructive.opacity(if dark { 0.4 } else { 0.2 }));
        }
        ButtonVariant::Link => {
            base = base.text_color(theme.primary);
            hover = hover.underline();
            if style.always_underline {
                base = base.underline();
            }
        }
    }
    if let Some(group) = window.element_context::<ButtonGroupPosition>() {
        let radius = px(theme.radius * metrics.group_radius_factor);
        if group.vertical {
            base = base
                .rounded_tl(if group.first { radius } else { px(0.) })
                .rounded_tr(if group.first { radius } else { px(0.) })
                .rounded_bl(if group.last { radius } else { px(0.) })
                .rounded_br(if group.last { radius } else { px(0.) });
            if !group.first {
                base = base.border_t(px(0.));
            }
        } else {
            base = base
                .rounded_tl(if group.first { radius } else { px(0.) })
                .rounded_bl(if group.first { radius } else { px(0.) })
                .rounded_tr(if group.last { radius } else { px(0.) })
                .rounded_br(if group.last { radius } else { px(0.) });
            if !group.first {
                base = base.border_l(px(0.));
            }
        }
    }
    if invalid {
        let ring = theme.destructive.opacity(if dark { 0.4 } else { 0.2 });
        base = base
            .border_color(theme.destructive.opacity(if dark { 0.5 } else { 1. }))
            .outline_width(px(style.ring_width))
            .outline_color(ring);
        focus = focus.outline_color(ring);
    }
    ButtonPresentation {
        base,
        hover,
        focus,
        active,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSpacing {
    InlineStart,
    InlineEnd,
}

/// A source-owned presentation of kinu_ui's button behavior.
#[derive(IntoElement)]
pub struct Button {
    primitive: ButtonPrimitive,
    variant: ButtonVariant,
    size: ButtonSize,
    invalid: bool,
    expanded: bool,
    popup: bool,
    start_icon: Option<gpui::AnyElement>,
    end_icon: Option<gpui::AnyElement>,
    icon_spacing: Option<IconSpacing>,
    style: StyleRefinement,
    children: Vec<gpui::AnyElement>,
}
impl Button {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            primitive: ButtonPrimitive::new(id),
            variant: ButtonVariant::Default,
            size: ButtonSize::Default,
            invalid: false,
            expanded: false,
            popup: false,
            start_icon: None,
            end_icon: None,
            icon_spacing: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.primitive = self.primitive.disabled(disabled);
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self.primitive = self.primitive.invalid(invalid);
        self
    }
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self.primitive = self.primitive.expanded(expanded);
        self
    }
    pub fn has_popup(mut self, popup: Option<gpui::accesskit::HasPopup>) -> Self {
        self.primitive = self.primitive.has_popup(popup);
        self.popup = popup.is_some();
        self
    }
    pub fn icon_start(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self
    }
    pub fn icon_end(mut self, icon: impl IntoElement) -> Self {
        self.end_icon = Some(icon.into_any_element());
        self
    }
    /// Selects the inline padding marker independently of the icon's visual position.
    pub fn icon_spacing(mut self, side: IconSpacing) -> Self {
        self.icon_spacing = Some(side);
        self
    }
    pub fn button_type(mut self, kind: ButtonType) -> Self {
        self.primitive = self.primitive.button_type(kind);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.primitive = self.primitive.accessibility_label(label);
        self
    }
    pub fn focusable_when_disabled(mut self, focusable: bool) -> Self {
        self.primitive = self.primitive.focusable_when_disabled(focusable);
        self
    }
    pub fn on_click(
        mut self,
        activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primitive = self.primitive.on_click(activate);
        self
    }
}
impl ParentElement for Button {
    fn extend(&mut self, children: impl IntoIterator<Item = gpui::AnyElement>) {
        self.children.extend(children);
    }
}
impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let presentation = presentation(
            self.variant,
            self.size,
            ButtonState {
                invalid: self.invalid,
                expanded: self.expanded,
                popup: self.popup,
                start_icon: self
                    .icon_spacing
                    .map_or(self.start_icon.is_some(), |s| s == IconSpacing::InlineStart),
                end_icon: self
                    .icon_spacing
                    .map_or(self.end_icon.is_some(), |s| s == IconSpacing::InlineEnd),
            },
            window,
            cx,
        );
        let icon_size = ButtonStyle::current(cx).metrics(self.size).icon_size;
        let mut primitive = self.primitive;
        if let Some(icon) = self.start_icon {
            primitive = primitive.child(icon);
        }
        primitive = primitive.children(self.children);
        if let Some(icon) = self.end_icon {
            primitive = primitive.child(icon);
        }
        primitive.style().refine(&presentation.base);
        primitive.style().refine(&self.style);
        let button = primitive
            .hover(|_| presentation.hover)
            .focus_visible(|_| presentation.focus)
            .active(|_| presentation.active)
            .disabled_style(|s| s.opacity(0.5));
        ElementContextScope::new(IconSize(icon_size), button)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct ButtonGroupPosition {
    pub first: bool,
    pub last: bool,
    pub vertical: bool,
}
