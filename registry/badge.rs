use crate::theme::Theme;
use crate::ui::utils::presentation::{ThemeScheme, ControlSize, TextRole, ComponentTheme};
use gpui::{
    App, Hsla, IntoElement, ParentElement, Refineable, RenderOnce, SharedString, StyleRefinement,
    Styled, Window, div, px,
};
use kinu_ui::ColorScheme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeVariant {
    Solid,
    Dot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeColor {
    Accent,
    Gray,
    Red,
    Orange,
    Amber,
    Yellow,
    Lime,
    Green,
    Emerald,
    Teal,
    Cyan,
    Blue,
    Indigo,
    Violet,
    Purple,
    Fuchsia,
    Pink,
    Rose,
}

impl BadgeColor {
    pub const ALL: [Self; 18] = [
        Self::Accent,
        Self::Gray,
        Self::Red,
        Self::Orange,
        Self::Amber,
        Self::Yellow,
        Self::Lime,
        Self::Green,
        Self::Emerald,
        Self::Teal,
        Self::Cyan,
        Self::Blue,
        Self::Indigo,
        Self::Violet,
        Self::Purple,
        Self::Fuchsia,
        Self::Pink,
        Self::Rose,
    ];

    pub fn color(self, colors: &Theme, tokens: &ComponentTheme) -> Hsla {
        match self {
            Self::Accent => gpui::Hsla::from(colors.brand),
            Self::Gray => tokens.settings.palette.gray.into(),
            Self::Red => tokens.settings.palette.red.into(),
            Self::Orange => tokens.settings.palette.orange.into(),
            Self::Amber => tokens.settings.palette.amber.into(),
            Self::Yellow => tokens.settings.palette.yellow.into(),
            Self::Lime => tokens.settings.palette.lime.into(),
            Self::Green => tokens.settings.palette.green.into(),
            Self::Emerald => tokens.settings.palette.emerald.into(),
            Self::Teal => tokens.settings.palette.teal.into(),
            Self::Cyan => tokens.settings.palette.cyan.into(),
            Self::Blue => tokens.settings.palette.blue.into(),
            Self::Indigo => tokens.settings.palette.indigo.into(),
            Self::Violet => tokens.settings.palette.violet.into(),
            Self::Purple => tokens.settings.palette.purple.into(),
            Self::Fuchsia => tokens.settings.palette.fuchsia.into(),
            Self::Pink => tokens.settings.palette.pink.into(),
            Self::Rose => tokens.settings.palette.rose.into(),
        }
    }

    pub fn fill(self, colors: &Theme, tokens: &ComponentTheme) -> Hsla {
        match self {
            Self::Gray => gpui::Hsla::from(colors.accent),
            _ => gpui::Hsla::from(colors.background)
                .blend(self.color(colors, tokens).opacity(0.15)),
        }
    }

    pub fn dot(self, colors: &Theme, tokens: &ComponentTheme) -> Hsla {
        match self {
            Self::Gray => gpui::Hsla::from(colors.muted_foreground),
            _ => self.color(colors, tokens),
        }
    }
}

/// A non-interactive status label. Presentation overrides are applied last.
#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    variant: BadgeVariant,
    color: BadgeColor,
    size: Option<ControlSize>,
    tokens: Option<ComponentTheme>,
    style: StyleRefinement,
}

impl Badge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            variant: BadgeVariant::Solid,
            color: BadgeColor::Gray,
            size: None,
            tokens: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn color(mut self, color: BadgeColor) -> Self {
        self.color = color;
        self
    }
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }
    pub fn tokens(mut self, tokens: ComponentTheme) -> Self {
        self.tokens = Some(tokens.clone());
        self
    }
}

impl Styled for Badge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Badge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = ComponentTheme::resolve(self.tokens.clone(), cx);
        let size = self.size.unwrap_or(tokens.size);
        let (height, padding, gap, dot) = match size {
            ControlSize::Default => (24., 10., 6., 7.),
            ControlSize::Compact => (20., 8., 4., 6.),
        };
        let metrics = TextRole::Caption.metrics(size, &tokens);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let mut font = gpui::font(tokens.typography.family.clone());
        font.variations = tokens.typography.normal.variations();
        let id = cx.text_system().resolve_font(&font);
        let baseline =
            cx.text_system()
                .baseline_offset(id, px(metrics.size), px(metrics.line_height));
        let cap = cx.text_system().cap_height(id, px(metrics.size));
        let label = div()
            .mt(-(baseline - cap))
            .mb(-(px(metrics.line_height) - baseline))
            .child(self.label);
        let mut root = div()
            .flex()
            .flex_none()
            .items_center()
            .whitespace_nowrap()
            .h(px(height))
            .px(px(padding))
            .gap(px(gap))
            .rounded(px(tokens.shape.radii(&tokens).item))
            .font_family(tokens.typography.family.clone())
            .font_weight(tokens.typography.normal.weight)
            .font_variations(tokens.typography.normal.variations())
            .text_size(px(metrics.size))
            .line_height(px(metrics.line_height))
            .text_color(gpui::Hsla::from(colors.foreground));
        match self.variant {
            BadgeVariant::Solid => root = root.bg(self.color.fill(colors, &tokens)),
            BadgeVariant::Dot => {
                root = root.border_1().border_color(gpui::Hsla::from(colors.border)).child(
                    div()
                        .flex_none()
                        .size(px(dot))
                        .rounded_full()
                        .bg(self.color.dot(colors, &tokens)),
                )
            }
        }
        root = root.child(label);
        root.style().refine(&self.style);
        root
    }
}
