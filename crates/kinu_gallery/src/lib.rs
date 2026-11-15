#[cfg(test)]
extern crate self as kinu_gallery;

mod app;
pub mod previews;

pub use app::run;

pub mod page_button {
    include!(concat!(env!("OUT_DIR"), "/page_button.rs"));
}
pub mod page_select {
    include!(concat!(env!("OUT_DIR"), "/page_select.rs"));
}
pub(crate) mod page_component_theme {
    fn palette() -> crate::theme::ThemePalette {
        crate::component_catalog::palette(0).with_font_sans("Inter Variable")
    }

    /// Keeps documentation controls independent of example color and preset selections.
    pub fn presentation() -> kinu_gallery_components::ui::utils::presentation::ComponentTheme {
        kinu_gallery_components::ui::utils::presentation::ComponentTheme::from_palette(&palette())
    }

    #[cfg(test)]
    pub fn current(window: &gpui::Window, cx: &gpui::App) -> crate::theme::Theme {
        let palette = palette();
        match kinu_ui::ColorScheme::current(window, cx) {
            kinu_ui::ColorScheme::Light => palette.light,
            kinu_ui::ColorScheme::Dark => palette.dark,
        }
    }
}

#[cfg(test)]
mod page_component_sources {
    #[test]
    fn header_components_are_the_complete_cli_generated_sources() {
        let environment =
            kinu_cli::SourceEnvironment::new("nova", "neutral", "theme", "components")
                .expect("Documentation component environment");
        for (name, source) in [
            (
                "button",
                include_str!(concat!(env!("OUT_DIR"), "/page_button.rs")),
            ),
            (
                "select",
                include_str!(concat!(env!("OUT_DIR"), "/page_select.rs")),
            ),
        ] {
            let expected =
                kinu_cli::component_sources(name, &environment).expect("CLI component source");
            assert_eq!(expected.as_slice(), &[source]);
        }
    }
}

/// Compatibility paths for consumers of the earlier nested gallery modules.
pub mod components {
    pub use kinu_gallery_components::ui::*;
    pub use kinu_gallery_components::ui::utils::*;
    pub use kinu_gallery_components::ui::utils::presentation as tokens;
    pub use kinu_gallery_components::ui::dropdown_menu as dropdown;
}

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub use crate::components;
}
pub use kinu_gallery_components::ui::{button, icon, spinner};
pub use kinu_gallery_theme as theme;

#[cfg(test)]
mod shared_theme_identity {
    #[test]
    fn overlay_state_colors_follow_the_shared_base_in_both_schemes() {
        use kinu_gallery_components::ui::utils::presentation::ComponentTheme;
        let source = include_str!("../../../registry/theme.toml");
        let baseline = crate::theme::load(source, "theme.toml").unwrap();
        let mut document: toml::Table = toml::from_str(source).unwrap();
        document["light"]["overlay"] = toml::Value::String("#2488cc".into());
        document["dark"]["overlay"] = toml::Value::String("rgb(204 136 68 / 50%)".into());
        let palette = crate::theme::load(&toml::to_string(&document).unwrap(), "theme.toml").unwrap();
        let colors = ComponentTheme::from_palette(&palette);
        for (actual, base, weights) in [
            (&colors.light_theme, gpui::Hsla::from(gpui::rgb(0x2488cc)), [0.04, 0.07, 0.08, 0.065]),
            (&colors.dark_theme, gpui::Hsla::from(gpui::rgb(0xcc8844)).opacity(0.5), [0.06, 0.10, 0.25, 0.20]),
        ] {
            for (actual, weight) in [actual.hover(), actual.active(), actual.tint(), actual.tint_hover()].into_iter().zip(weights) {
                let actual = gpui::Rgba::from(actual);
                let expected = gpui::Rgba::from(base.opacity(weight));
                for (actual, expected) in [(actual.r, expected.r), (actual.g, expected.g), (actual.b, expected.b), (actual.a, expected.a)] {
                    assert!((actual - expected).abs() < 0.00001, "State colors must derive from the shared overlay");
                }
            }
        }
        assert_eq!(palette.light.brand, baseline.light.brand);
        assert_eq!(palette.dark.brand, baseline.dark.brand);
        assert_eq!(palette.light.selected, baseline.light.selected);
        assert_eq!(palette.dark.selected, baseline.dark.selected);
        assert_eq!(palette.light.destructive, baseline.light.destructive);
    }

    #[test]
    fn overlay_recipes_store_opacities_instead_of_resolved_colors() {
        let document: toml::Table = toml::from_str(include_str!("../../../registry/theme.toml")).unwrap();
        for scheme in ["light", "dark"] {
            for state in ["hover", "active", "tint", "tint-hover"] {
                assert!(document[scheme].get(state).is_none(), "{scheme}.{state} must be derived");
                assert!(document[scheme].get(format!("{state}-opacity")).is_some());
            }
        }
    }

    #[test]
    fn overlay_opacities_reject_invalid_values_with_a_theme_location() {
        for opacity in [-0.1, 1.1, f64::INFINITY, f64::NAN] {
            let mut document: toml::Table = toml::from_str(include_str!("../../../registry/theme.toml")).unwrap();
            document["light"]["hover-opacity"] = toml::Value::Float(opacity);
            let error = crate::theme::load(&toml::to_string(&document).unwrap(), "theme.toml").unwrap_err().to_string();
            assert!(error.contains("theme.toml:"), "{error}");
        }
    }

    #[test]
    fn overlay_recipes_preserve_the_reference_default_alphas() {
        let palette = crate::theme::load(include_str!("../../../registry/theme.toml"), "theme.toml").unwrap();
        for (theme, neutral, expected) in [(&palette.light, 0.0, [0.04, 0.07, 0.08, 0.065]), (&palette.dark, 1.0, [0.06, 0.10, 0.25, 0.20])] {
            for (color, alpha) in [theme.hover(), theme.active(), theme.tint(), theme.tint_hover()].into_iter().zip(expected) {
                assert!((color.a - alpha).abs() < 0.00001);
                let rgb = gpui::Rgba::from(color);
                for channel in [rgb.r, rgb.g, rgb.b] {
                    assert!((channel - neutral).abs() < 0.00001, "Default overlay must retain the reference neutral RGB");
                }
            }
        }
    }

    #[test]
    fn shared_scheme_owns_status_surface_and_shadow_colors() {
        let source = include_str!("../../../registry/theme.toml");
        let mut document: toml::Table = toml::from_str(source).unwrap();
        assert!(document["components"].get("light").is_none());
        assert!(document["components"].get("dark").is_none());
        document["light"].as_table_mut().unwrap().insert("info".into(), toml::Value::String("#8844cc".into()));
        document["light"]["surfaces"]["three"] = toml::Value::String("#aabbcc".into());
        document["light"]["shadows"]["three"].as_array_mut().unwrap()[0]
            .as_table_mut().unwrap().insert("color".into(), toml::Value::String("#778899".into()));
        let palette = crate::theme::load(&toml::to_string(&document).unwrap(), "theme.toml").unwrap();
        let tokens = kinu_gallery_components::ui::utils::presentation::ComponentTheme::from_palette(&palette);
        let actual = gpui::Rgba::from(gpui::Hsla::from(tokens.extras(kinu_gallery_components::ui::utils::presentation::ThemeScheme::Light).info));
        let expected = gpui::rgb(0x8844cc);
        use kinu_gallery_components::ui::utils::presentation::{ThemeScheme, SurfaceLevel};
        let surface = gpui::Rgba::from(SurfaceLevel::Three.color(ThemeScheme::Light, &tokens));
        let expected_surface = gpui::rgb(0xaabbcc);
        assert!((surface.r - expected_surface.r).abs() < 0.00001);
        assert!((surface.g - expected_surface.g).abs() < 0.00001);
        assert!((surface.b - expected_surface.b).abs() < 0.00001);
        let shadows = SurfaceLevel::Three.shadows(ThemeScheme::Light, &tokens);
        let expected_shadow = gpui::rgb(0x778899);
        let shadow = gpui::Rgba::from(shadows[0].color);
        assert!((shadow.r - expected_shadow.r).abs() < 0.00001);
        assert!((shadow.g - expected_shadow.g).abs() < 0.00001);
        assert!((shadow.b - expected_shadow.b).abs() < 0.00001);
        let cloned = tokens.clone();
        assert!(std::sync::Arc::ptr_eq(&tokens.extras(ThemeScheme::Light).shadows, &cloned.extras(ThemeScheme::Light).shadows));
        assert!(cloned.extras(ThemeScheme::Light).shadows.three.runtime.lock().unwrap().is_some());
        assert!((actual.r - expected.r).abs() < 0.00001);
        assert!((actual.g - expected.g).abs() < 0.00001);
        assert!((actual.b - expected.b).abs() < 0.00001);
    }

    #[test]
    fn shared_brand_controls_flow_without_recoloring_neutral_accent_or_primary() {
        let source = include_str!("../../../registry/theme.toml");
        let baseline = crate::theme::load(source, "theme.toml").unwrap();
        let mut document: toml::Table = toml::from_str(source).unwrap();
        document["light"].as_table_mut().unwrap().insert("brand".into(), toml::Value::String("#8844cc".into()));
        document["dark"].as_table_mut().unwrap().insert("brand".into(), toml::Value::String("#44cc88".into()));
        let changed = crate::theme::load(&toml::to_string(&document).unwrap(), "theme.toml").unwrap();
        let flow = kinu_gallery_components::ui::utils::presentation::ComponentTheme::from_palette(&changed);
        for (actual, expected) in [(flow.light_theme.brand, gpui::rgb(0x8844cc)), (flow.dark_theme.brand, gpui::rgb(0x44cc88))] {
            let actual = gpui::Rgba::from(actual);
            assert!((actual.r - expected.r).abs() < 0.00001);
            assert!((actual.g - expected.g).abs() < 0.00001);
            assert!((actual.b - expected.b).abs() < 0.00001);
        }
        assert_eq!(changed.light.primary, baseline.light.primary);
        assert_eq!(changed.dark.primary, baseline.dark.primary);
        assert_eq!(changed.light.accent, baseline.light.accent);
        assert_eq!(changed.dark.accent, baseline.dark.accent);
    }

    #[test]
    fn border_recipe_follows_the_foreground_without_changing_literal_overrides() {
        let source = include_str!("../../../registry/theme.toml");
        let baseline = crate::theme::load(source, "theme.toml").unwrap();
        let mut document: toml::Table = toml::from_str(source).unwrap();
        for scheme in ["light", "dark"] {
            document[scheme]["border"] = toml::Value::Table(toml::Table::from_iter([
                ("from".into(), toml::Value::String("foreground".into())),
                ("opacity".into(), toml::Value::Float(0.12)),
            ]));
            document[scheme]["foreground"] = toml::Value::String("oklch(0.65 0.17 245 / 0.5)".into());
        }
        let palette = crate::theme::load(&toml::to_string(&document).unwrap(), "theme.toml").unwrap();
        for theme in [&palette.light, &palette.dark] {
            let expected = theme.foreground.0.opacity(0.12).components();
            for (actual, expected) in theme.border.0.components().into_iter().zip(expected) {
                assert!((actual - expected).abs() < 0.0000001, "Border recipe must retain OKLCH and base alpha");
            }
        }
        let mut literal: toml::Table = toml::from_str(source).unwrap();
        literal["light"]["border"] = toml::Value::String("#cc4488".into());
        let authored_literal = crate::theme::load(&toml::to_string(&literal).unwrap(), "theme.toml").unwrap();
        literal["light"]["foreground"] = toml::Value::String("#2488cc".into());
        let literal = crate::theme::load(&toml::to_string(&literal).unwrap(), "theme.toml").unwrap();
        assert_eq!(literal.light.border, authored_literal.light.border);
        assert_eq!(palette.light.input, baseline.light.input);
        assert_eq!(palette.dark.ring, baseline.dark.ring);
    }

    #[test]
    fn surface_references_follow_the_authored_ladder_and_preserve_literal_overrides() {
        let mut document: toml::Table = toml::from_str(include_str!("../../../registry/theme.toml")).unwrap();
        for scheme in ["light", "dark"] {
            document[scheme]["background"] = toml::Value::Table(toml::Table::from_iter([
                ("from".into(), toml::Value::String("surfaces.one".into())),
            ]));
            document[scheme]["card"] = toml::Value::Table(toml::Table::from_iter([
                ("from".into(), toml::Value::String("surfaces.three".into())),
            ]));
            document[scheme]["surfaces"]["one"] = toml::Value::String("oklch(0.65 0.17 245 / 0.5)".into());
            document[scheme]["surfaces"]["three"] = toml::Value::String("oklch(0.45 0.14 35 / 0.75)".into());
        }
        let source = toml::to_string(&document).unwrap();
        let palette = crate::theme::load(&source, "custom-theme.toml").unwrap();
        for theme in [&palette.light, &palette.dark] {
            assert_eq!(theme.background, theme.surfaces.one);
            assert_eq!(theme.card, theme.surfaces.three);
        }
        document["light"]["background"] = toml::Value::String("#2488cc".into());
        document["dark"]["card"] = toml::Value::String("#cc4488".into());
        let literal = crate::theme::load(&toml::to_string(&document).unwrap(), "custom-theme.toml").unwrap();
        for scheme in ["light", "dark"] {
            document[scheme]["surfaces"]["one"] = toml::Value::String("#445566".into());
            document[scheme]["surfaces"]["three"] = toml::Value::String("#778899".into());
        }
        let changed = crate::theme::load(&toml::to_string(&document).unwrap(), "custom-theme.toml").unwrap();
        assert_eq!(changed.light.background, literal.light.background);
        assert_eq!(changed.dark.card, literal.dark.card);
        assert_eq!(changed.light.card, changed.light.surfaces.three);
        assert_eq!(changed.dark.background, changed.dark.surfaces.one);
        assert_eq!(changed.light.muted, palette.light.muted);
        assert_eq!(changed.dark.popover, palette.dark.popover);
    }

    #[test]
    fn invalid_surface_references_report_the_authored_token_location() {
        let source = include_str!("../../../registry/theme.toml");
        for (token, recipe) in [
            ("background", "{ from = \"background\" }"),
            ("background", "{ from = \"dark.surfaces.one\" }"),
            ("card", "{ from = \"surfaces.missing\" }"),
            ("card", "{ from = \"surfaces.three\", opacity = 0.5 }"),
        ] {
            let mut document: toml::Table = toml::from_str(source).unwrap();
            let parsed: toml::Table = toml::from_str(&format!("value = {recipe}")).unwrap();
            document["light"][token] = parsed["value"].clone();
            let error = crate::theme::load(&toml::to_string(&document).unwrap(), "custom-theme.toml").unwrap_err().to_string();
            assert!(error.contains("custom-theme.toml:"), "{error}");
            assert!(error.contains(&format!("token={token}")), "{error}");
        }
        let mut document: toml::Table = toml::from_str(source).unwrap();
        document["light"]["background"] = toml::Value::Table(toml::Table::from_iter([
            ("from".into(), toml::Value::String("surfaces.one".into())),
        ]));
        document["light"]["surfaces"].as_table_mut().unwrap().remove("one");
        let error = crate::theme::load(&toml::to_string(&document).unwrap(), "custom-theme.toml").unwrap_err().to_string();
        assert!(error.contains("token=background"), "{error}");
        assert!(error.contains("surfaces.one"), "{error}");
    }

    #[test]
    fn stock_color_references_follow_each_scheme_for_every_color_preset() {
        let stock = crate::theme::load(include_str!("../../../registry/theme.toml"), "theme.toml").unwrap();
        let palettes = std::iter::once(stock).chain(
            (0..crate::component_catalog::COLOR_NAMES.len()).map(crate::component_catalog::palette),
        );
        for palette in palettes {
            for theme in [&palette.light, &palette.dark] {
                assert_eq!(theme.background, theme.surfaces.one);
                assert_eq!(theme.card, theme.surfaces.three);
                for (actual, expected) in theme.border.0.components().into_iter()
                    .zip(theme.foreground.0.opacity(0.12).components()) {
                    assert!((actual - expected).abs() < 0.0000001);
                }
            }
        }
    }

    #[test]
    fn invalid_border_recipes_report_the_authored_token_location() {
        for recipe in [
            "{ from = \"missing\", opacity = 0.12 }",
            "{ from = \"border\", opacity = 0.12 }",
            "{ from = \"foreground\", opacity = -0.1 }",
            "{ from = \"foreground\", opacity = 1.1 }",
            "{ from = \"foreground\", opacity = 0.12, unexpected = true }",
        ] {
            let source = include_str!("../../../registry/theme.toml");
            let original = "border = { from = \"foreground\", opacity = 0.12 }";
            let source = source.replacen(original, &format!("border = {recipe}"), 1);
            let error = crate::theme::load(&source, "custom-theme.toml").unwrap_err().to_string();
            assert!(error.contains("custom-theme.toml:"), "{error}");
            assert!(error.contains("token=border"), "{error}");
        }
    }

    #[test]
    fn independent_selection_and_destructive_roles_follow_the_shared_theme() {
        use kinu_gallery_components::ui::utils::presentation::ComponentTheme;
        let baseline = crate::theme::load(include_str!("../../../registry/theme.toml"), "theme.toml").unwrap();
        for scheme in ["light", "dark"] {
            for role in ["selected", "destructive", "destructive-light", "destructive-fill", "destructive-foreground"] {
                let mut document: toml::Table = toml::from_str(include_str!("../../../registry/theme.toml")).unwrap();
                document[scheme][role] = toml::Value::String("#2488cc".into());
                let palette = crate::theme::load(&toml::to_string(&document).unwrap(), "theme.toml").unwrap();
                let tokens = ComponentTheme::from_palette(&palette);
                let (actual, other, original) = match scheme {
                    "light" => (tokens.light_theme, tokens.dark_theme, ComponentTheme::from_palette(&baseline).dark_theme),
                    "dark" => (tokens.dark_theme, tokens.light_theme, ComponentTheme::from_palette(&baseline).light_theme),
                    _ => unreachable!(),
                };
                let value = match role {
                    "selected" => actual.selected,
                    "destructive" => actual.destructive,
                    "destructive-light" => actual.destructive_light,
                    "destructive-fill" => actual.destructive_fill,
                    "destructive-foreground" => actual.destructive_foreground,
                    _ => unreachable!(),
                };
                let value = gpui::Rgba::from(value);
                let expected = gpui::rgb(0x2488cc);
                for (actual, expected) in [(value.r, expected.r), (value.g, expected.g), (value.b, expected.b)] { assert!((actual - expected).abs() < 0.00001); }
                assert_eq!(other.selected, original.selected);
                assert_eq!(other.destructive, original.destructive);
                assert_eq!(palette.light.brand, baseline.light.brand);
                assert_eq!(palette.dark.brand, baseline.dark.brand);
                assert_eq!(palette.light.accent, baseline.light.accent);
                assert_eq!(palette.dark.accent, baseline.dark.accent);
            }
        }
    }

    #[gpui::test]
    fn flow_and_standard_read_the_same_application_palette(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let mut palette = crate::theme::load(
                include_str!("../../../registry/theme.toml"),
                "registry/theme.toml",
            ).expect("Complete shared theme");
            palette.light.foreground = gpui::Oklcha::new(0.6, 0.1, 120., 1.).into();
            palette.light.font_sans = "Application Sans".into();
            std::sync::Arc::make_mut(palette.motion.as_mut().expect("Motion settings"))
                .fast.enter_ms = 200;
            palette.apply(cx);
            let shared: &kinu_gallery_components::theme::ThemePalette =
                crate::theme::ThemePalette::current(cx);
            let flow = kinu_gallery_components::ui::utils::presentation::ComponentTheme::current(cx);
            assert_eq!(flow.light_theme.foreground, shared.light.foreground);
            assert_eq!(flow.typography.family, shared.light.font_sans);
            assert_eq!(flow.motion.fast.enter, std::time::Duration::from_millis(200));
        });
    }
}

#[path = "../../../registry/catalog.rs"]
pub mod component_catalog;
