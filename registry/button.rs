use crate::theme::IconSize;
use crate::theme::Theme;
use gpui::{
    App, ClickEvent, ElementContextScope, ElementId, IntoElement, ParentElement, Refineable,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, px,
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
/// Pure presentation values, reusable by controls that retain their own semantics.
pub struct ButtonPresentation {
    pub base: StyleRefinement,
    pub hover: StyleRefinement,
    pub focus: StyleRefinement,
    pub active: StyleRefinement,
    pub icon_size: f32,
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
    let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
    let clear = gpui::transparent_black();
    let base = StyleRefinement::default()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(clear)
        .bg_clip_padding()
        .rounded(px(theme.radius))
        .text_color(theme.foreground)
        .font_family(theme.font_sans.clone())
        .font_weight(gpui::FontWeight(500.0))
        .letter_spacing(px(0.0))
        .whitespace_nowrap();
    let (mut base, icon_size, group_radius) = match size {
        ButtonSize::Default => {
            let mut sized = base
                .h(px(32.0))
                .gap(px(6.0))
                .px(px(10.0))
                .text_size(px(14.0))
                .line_height(gpui::relative(10.0 / 7.0))
                .rounded(px(theme.radius));
            if start_icon {
                sized = sized.pl(px(8.0));
            }
            if end_icon {
                sized = sized.pr(px(8.0));
            }
            (sized, 16.0, theme.radius * 1.0)
        }
        ButtonSize::Xs => {
            let mut sized = base
                .h(px(24.0))
                .gap(px(4.0))
                .px(px(8.0))
                .text_size(px(12.0))
                .line_height(gpui::relative(4.0 / 3.0))
                .rounded(px((theme.radius * 0.8).min(10.0)));
            if start_icon {
                sized = sized.pl(px(6.0));
            }
            if end_icon {
                sized = sized.pr(px(6.0));
            }
            (sized, 12.0, theme.radius * 1.0)
        }
        ButtonSize::Sm => {
            let mut sized = base
                .h(px(28.0))
                .gap(px(4.0))
                .px(px(10.0))
                .text_size(px(12.8))
                .rounded(px((theme.radius * 0.8).min(12.0)));
            if start_icon {
                sized = sized.pl(px(6.0));
            }
            if end_icon {
                sized = sized.pr(px(6.0));
            }
            (sized, 14.0, theme.radius * 1.0)
        }
        ButtonSize::Lg => {
            let mut sized = base
                .h(px(36.0))
                .gap(px(6.0))
                .px(px(10.0))
                .text_size(px(14.0))
                .line_height(gpui::relative(10.0 / 7.0))
                .rounded(px(theme.radius));
            if start_icon {
                sized = sized.pl(px(8.0));
            }
            if end_icon {
                sized = sized.pr(px(8.0));
            }
            (sized, 16.0, theme.radius * 1.0)
        }
        ButtonSize::Icon => {
            let mut sized = base
                .size(px(32.0))
                .gap(px(0.0))
                .px(px(0.0))
                .text_size(px(14.0))
                .line_height(gpui::relative(10.0 / 7.0))
                .rounded(px(theme.radius));
            if start_icon {
                sized = sized.pl(px(0.0));
            }
            if end_icon {
                sized = sized.pr(px(0.0));
            }
            (sized, 16.0, theme.radius * 1.0)
        }
        ButtonSize::IconXs => {
            let mut sized = base
                .size(px(24.0))
                .gap(px(0.0))
                .px(px(0.0))
                .text_size(px(14.0))
                .line_height(gpui::relative(10.0 / 7.0))
                .rounded(px((theme.radius * 0.8).min(10.0)));
            if start_icon {
                sized = sized.pl(px(0.0));
            }
            if end_icon {
                sized = sized.pr(px(0.0));
            }
            (sized, 12.0, theme.radius * 1.0)
        }
        ButtonSize::IconSm => {
            let mut sized = base
                .size(px(28.0))
                .gap(px(0.0))
                .px(px(0.0))
                .text_size(px(14.0))
                .line_height(gpui::relative(10.0 / 7.0))
                .rounded(px((theme.radius * 0.8).min(12.0)));
            if start_icon {
                sized = sized.pl(px(0.0));
            }
            if end_icon {
                sized = sized.pr(px(0.0));
            }
            (sized, 16.0, theme.radius * 1.0)
        }
        ButtonSize::IconLg => {
            let mut sized = base
                .size(px(36.0))
                .gap(px(0.0))
                .px(px(0.0))
                .text_size(px(14.0))
                .line_height(gpui::relative(10.0 / 7.0))
                .rounded(px(theme.radius));
            if start_icon {
                sized = sized.pl(px(0.0));
            }
            if end_icon {
                sized = sized.pr(px(0.0));
            }
            (sized, 16.0, theme.radius * 1.0)
        }
    };
    let mut hover = StyleRefinement::default();
    let mut focus = StyleRefinement::default()
        .border_color(theme.ring)
        .outline_width(px(3.0))
        .outline_color(theme.ring.opacity(0.5));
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
            base = base.border_color(theme.border).bg(if dark {
                theme.input.opacity(0.3)
            } else {
                theme.background.into()
            });
            if dark {
                base = base.border_color(theme.input);
            }
            hover = hover
                .bg(if dark {
                    theme.input.opacity(0.5)
                } else {
                    theme.muted.into()
                })
                .text_color(theme.foreground);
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
        }
    }
    if let Some(group) = window.element_context::<ButtonGroupPosition>() {
        let radius = px(group_radius);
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
            .outline_width(px(3.0))
            .outline_color(ring);
        focus = focus.outline_color(ring);
    }
    ButtonPresentation {
        base,
        hover,
        focus,
        active,
        icon_size,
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
        let icon_size = presentation.icon_size;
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
