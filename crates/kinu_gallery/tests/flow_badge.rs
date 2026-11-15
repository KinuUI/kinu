pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

use gpui::{Hsla, rgb};
use kinu_gallery::components::badge::BadgeColor;

#[test]
fn hue_palette_matches_the_pinned_badge_source() {
    let tokens = crate::verification::tokens();
    let expected = [
        0xa3a3a3, 0xef4444, 0xf97316, 0xf59e0b, 0xeab308, 0x84cc16, 0x22c55e, 0x10b981, 0x14b8a6,
        0x06b6d4, 0x3b82f6, 0x6366f1, 0x8b5cf6, 0xa855f7, 0xd946ef, 0xec4899, 0xf43f5e,
    ];
    assert_eq!(BadgeColor::ALL.len(), expected.len() + 1);
    for (color, value) in BadgeColor::ALL.into_iter().skip(1).zip(expected) {
        for scheme in [&tokens.light_theme, &tokens.dark_theme] {
            crate::verification::assert_color_rgba(color.color(scheme, &tokens), rgb(value));
        }
    }
}

#[test]
fn neutral_fill_and_dot_use_distinct_theme_tokens() {
    let tokens = crate::verification::tokens();
    let palette = crate::verification::theme_palette();
    assert_eq!(
        BadgeColor::Gray.fill(&tokens.light_theme, &tokens),
        Hsla::from(palette.light.accent)
    );
    assert_eq!(
        BadgeColor::Gray.fill(&tokens.dark_theme, &tokens),
        Hsla::from(palette.dark.accent)
    );
    assert_eq!(BadgeColor::Gray.dot(&tokens.light_theme, &tokens), Hsla::from(tokens.light_theme.muted_foreground));
    assert_eq!(BadgeColor::Gray.dot(&tokens.dark_theme, &tokens), Hsla::from(tokens.dark_theme.muted_foreground));
}

#[test]
fn colored_fill_is_fifteen_percent_srgb_mix_in_both_schemes() {
    let tokens = crate::verification::tokens();
    for colors in [&tokens.light_theme, &tokens.dark_theme] {
        for color in BadgeColor::ALL
            .into_iter()
            .filter(|c| *c != BadgeColor::Gray)
        {
            let actual = color.fill(colors, &tokens).to_rgb();
            let background = Hsla::from(colors.background).to_rgb();
            let hue = color.color(colors, &tokens).to_rgb();
            for (value, base, tint) in [
                (actual.r, background.r, hue.r),
                (actual.g, background.g, hue.g),
                (actual.b, background.b, hue.b),
            ] {
                assert!((value - (base * 0.85 + tint * 0.15)).abs() < 0.00001);
            }
        }
    }
}

#[test]
fn accent_customization_is_local_to_the_supplied_tokens() {
    let preset = crate::verification::tokens();
    let mut custom = preset.clone();
    custom.light_theme.brand = gpui::Oklcha::new(0.6, 0.15, 245., 1.).into();
    assert_eq!(BadgeColor::Accent.dot(&custom.light_theme, &custom), Hsla::from(custom.light_theme.brand));
    assert_ne!(
        BadgeColor::Accent.fill(&custom.light_theme, &custom),
        BadgeColor::Accent.fill(&preset.light_theme, &preset)
    );
    assert_eq!(
        BadgeColor::Accent.fill(&custom.dark_theme, &custom),
        BadgeColor::Accent.fill(&preset.dark_theme, &preset)
    );
}

#[test]
fn named_hues_read_the_application_owned_additional_palette() {
    let mut palette = crate::verification::theme_palette();
    let foreground = palette.light.foreground;
    let red = gpui::Oklcha::new(0.65, 0.15, 40., 1.);
    std::sync::Arc::make_mut(palette.components.as_mut().expect("Flow theme settings"))
        .palette.red = red.into();
    let tokens = kinu_gallery_components::ui::utils::presentation::ComponentTheme::from_palette(&palette);
    assert_eq!(BadgeColor::Red.color(&tokens.light_theme, &tokens), Hsla::from(red));
    assert_eq!(BadgeColor::Red.color(&tokens.dark_theme, &tokens), Hsla::from(red));
    assert_eq!(Hsla::from(tokens.light_theme.foreground), Hsla::from(foreground));
}
