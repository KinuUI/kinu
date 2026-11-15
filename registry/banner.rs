use crate::ui::components::{
    button::{Button, ButtonSize, ButtonVariant},
};
use crate::ui::utils::{
    motion::{MotionProfile, popup_motion},
    presentation::{ThemeScheme, ControlSize, TextRole, ComponentTheme},
};
use crate::ui::icon::{Icon, IconName};
use gpui::{
    App, ElementId, Hsla, IntoElement, ParentElement, Role, StyleRefinement, Styled, Window, div,
    px,
};
use kinu_ui::{
    BannerActionPresentation, BannerAppearance, BannerMotion, BannerPlacement, ColorScheme,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerStatus {
    Default,
    Info,
    Success,
    Warning,
    Error,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerContrast {
    Low,
    High,
}

fn scheme(window: &Window, cx: &App) -> ThemeScheme {
    match ColorScheme::current(window, cx) {
        ColorScheme::Light => ThemeScheme::Light,
        ColorScheme::Dark => ThemeScheme::Dark,
    }
}
fn tone(status: BannerStatus, tokens: ComponentTheme, scheme: ThemeScheme) -> Hsla {
    let extra = tokens.extras(scheme);
    match status {
        BannerStatus::Default => gpui::Hsla::from((tokens.extras(scheme)).foreground),
        BannerStatus::Error => gpui::Hsla::from((tokens.extras(scheme)).destructive),
        BannerStatus::Info => extra.info.into(),
        BannerStatus::Success => extra.success.into(),
        BannerStatus::Warning => extra.warning.into(),
    }
}

fn glyph(status: BannerStatus, tokens: ComponentTheme, scheme: ThemeScheme) -> gpui::AnyElement {
    let size = match tokens.size {
        ControlSize::Default => 20.,
        ControlSize::Compact => 16.,
    };
    let color = tone(status, tokens.clone(), scheme);
    if status == BannerStatus::Default {
        return Icon::new(IconName::Info)
            .size(size)
            .stroke_width(1.5)
            .text_color(color)
            .into_any_element();
    }
    let shape = if status == BannerStatus::Warning {
        IconName::BannerWarningFilled
    } else {
        IconName::BannerCircleFilled
    };
    let mark = match status {
        BannerStatus::Info => IconName::BannerInfoMark,
        BannerStatus::Success => IconName::BannerSuccessMark,
        BannerStatus::Warning => IconName::BannerWarningMark,
        BannerStatus::Error => IconName::BannerErrorMark,
        BannerStatus::Default => unreachable!("neutral glyph is returned above"),
    };
    div()
        .relative()
        .size(px(size))
        .child(Icon::new(shape).size(size).text_color(color))
        .child(
            div().absolute().inset_0().child(
                Icon::new(mark)
                    .size(size)
                    .text_color(gpui::Hsla::from((tokens.extras(scheme)).background)),
            ),
        )
        .into_any_element()
}
fn motion(tokens: ComponentTheme) -> BannerMotion {
    let moderate = tokens.motion.moderate;
    let row = MotionProfile {
        enter: moderate.enter * 2,
        spring: gpui::SpringConfig::new(
            moderate.spring.stiffness / 4.,
            moderate.spring.damping / 2.,
            moderate.spring.mass,
        ),
        ..moderate
    };
    let fast = popup_motion(tokens.motion.fast, px(0.));
    BannerMotion {
        enter_row: popup_motion(row, px(0.)).enter,
        enter_content: popup_motion(tokens.motion.slow, px(0.)).enter,
        enter_delay: tokens.motion.fast.enter,
        exit_row: gpui::Animation::new(moderate.exit * 2)
            .with_easing(tokens.motion.curves.in_out.curve()),
        initial_scale: 0.4,
        exit_scale: 0.6,
        reduced_enter: fast.enter,
        reduced_exit: fast.exit,
    }
}
fn appearance(
    status: BannerStatus,
    contrast: BannerContrast,
    placement: BannerPlacement,
    tokens: ComponentTheme,
    scheme: ThemeScheme,
) -> BannerAppearance {
    let compact = tokens.size == ControlSize::Compact;
    let colors = tokens.extras(scheme);
    let metrics = TextRole::Subtitle.metrics(tokens.size, &tokens);
    let fill = match contrast {
        BannerContrast::Low => colors.hover(),
        BannerContrast::High => {
            tone(status, tokens.clone(), scheme).opacity(if status == BannerStatus::Default {
                0.08
            } else {
                0.12
            })
        }
    };
    let fill = match placement {
        BannerPlacement::Inline => fill,
        BannerPlacement::Sticky => gpui::Hsla::from(colors.background).blend(fill),
    };
    let surface = StyleRefinement::default()
        .p(px(if compact { 12. } else { 16. }))
        .rounded(px(if placement == BannerPlacement::Sticky {
            0.
        } else {
            tokens.shape.radii(&tokens).container
        }))
        .bg(fill)
        .font_family(tokens.typography.family.clone())
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(metrics.size))
        .line_height(px(metrics.line_height))
        .text_color(gpui::Hsla::from(colors.foreground));
    let dismiss = StyleRefinement::default()
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.))
        .my(px(if compact { -5. } else { -4. }))
        .mr(px(-6.))
        .ml(px(if compact { 6. } else { 8. }))
        .text_color(gpui::Hsla::from(colors.muted_foreground))
        .rounded(px(tokens.shape.radii(&tokens).item))
        .flex_none();
    BannerAppearance {
        surface,
        body: StyleRefinement::default(),
        title: StyleRefinement::default().font_variations(tokens.typography.semibold.variations()),
        description: StyleRefinement::default().mt(px(2.)),
        icon: StyleRefinement::default()
            .flex()
            .items_center()
            .justify_center()
            .h(px(metrics.line_height))
            .text_color(tone(status, tokens.clone(), scheme))
            .mr(px(if compact { 10. } else { 12. })),
        actions_trailing: StyleRefinement::default()
            .gap(px(8.))
            .my(px(if compact { -5. } else { -4. }))
            .ml(px(if compact { 10. } else { 12. })),
        actions_below: StyleRefinement::default()
            .gap(px(8.))
            .mt(px(if compact { 6. } else { 8. })),
        dismiss,
        dismiss_hover: StyleRefinement::default()
            .bg(colors.hover())
            .text_color(gpui::Hsla::from(colors.foreground)),
        dismiss_focus: StyleRefinement::default().shadow(vec![
            gpui::BoxShadow::new(px(0.), px(0.), gpui::Hsla::from(colors.brand)).spread_radius(px(1.)),
        ]),
        dismiss_transition: Some(gpui::StyleTransition::colors(
            gpui::Animation::new(tokens.motion.fast.enter)
                .with_easing(tokens.motion.animations.color.easing.curve()),
        )),
    }
}

/// Adds editable tone, typography, and motion while native Banner owns its lifecycle and layout.
pub fn banner_with_tokens(
    id: impl Into<ElementId>,
    open: bool,
    status: BannerStatus,
    contrast: BannerContrast,
    placement: BannerPlacement,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> kinu_ui::Banner {
    let scheme = scheme(window, cx);
    kinu_ui::Banner::new(id, open)
        .placement(placement)
        .role(match status {
            BannerStatus::Warning | BannerStatus::Error => Role::Alert,
            _ => Role::Status,
        })
        .appearance(appearance(
            status,
            contrast,
            placement,
            tokens.clone(),
            scheme,
        ))
        .motion(motion(tokens.clone()))
        .actions_breakpoint(px(384.))
        .icon({
            let tokens = tokens.clone();
            move |_, _| glyph(status, tokens.clone(), scheme)
        })
}

/// A fresh named dismiss glyph; activation and accessible naming remain native.
pub fn dismiss_icon_with_tokens(tokens: ComponentTheme) -> impl Fn(&mut Window, &mut App) -> gpui::AnyElement {
    {
        let tokens = tokens.clone();
        move |_, _| {
            Icon::new(IconName::X)
                .size(match tokens.size {
                    ControlSize::Default => 15.,
                    ControlSize::Compact => 13.,
                })
                .stroke_width(1.5)
                .into_any_element()
        }
    }
}

/// Styles a compact action while retaining the native notice's stable focus owner.
pub fn action_button_with_tokens(
    facts: &BannerActionPresentation,
    variant: ButtonVariant,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> Button {
    let button = Button::new(facts.id.clone())
        .track_focus(&facts.focus)
        .tokens(tokens.clone())
        .size(ButtonSize::Compact)
        .variant(variant);
    if variant == ButtonVariant::Ghost {
        button.text_color(gpui::Hsla::from((tokens.extras(scheme(window, cx))).foreground))
    } else {
        button
    }
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn banner(
    id: impl Into<ElementId>,
    open: bool,
    status: BannerStatus,
    contrast: BannerContrast,
    placement: BannerPlacement,
    window: &Window,
    cx: &App,
) -> kinu_ui::Banner {
    banner_with_tokens(id, open, status, contrast, placement, ComponentTheme::current(cx), window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn dismiss_icon(
    cx: &App,
) -> impl Fn(&mut Window, &mut App) -> gpui::AnyElement + use<> {
    dismiss_icon_with_tokens(ComponentTheme::current(cx))
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn action_button(
    facts: &BannerActionPresentation,
    variant: ButtonVariant,
    window: &Window,
    cx: &App,
) -> Button {
    action_button_with_tokens(facts, variant, ComponentTheme::current(cx), window, cx)
}
