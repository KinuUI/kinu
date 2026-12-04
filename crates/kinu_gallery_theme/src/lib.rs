#[path = "../../../registry/theme.rs"]
mod definition;

pub use definition::*;

#[cfg(test)]
mod color_notation_tests {
    #[test]
    fn standard_theme_uses_oklch_for_every_literal_color() {
        let source = include_str!("../../../registry/theme.toml");
        let sources = [
            ("theme", source),
            ("registry/generated/colors/mauve/dark.toml", include_str!("../../../registry/generated/colors/mauve/dark.toml")),
            ("registry/generated/colors/mauve/light.toml", include_str!("../../../registry/generated/colors/mauve/light.toml")),
            ("registry/generated/colors/mist/dark.toml", include_str!("../../../registry/generated/colors/mist/dark.toml")),
            ("registry/generated/colors/mist/light.toml", include_str!("../../../registry/generated/colors/mist/light.toml")),
            ("registry/generated/colors/neutral/dark.toml", include_str!("../../../registry/generated/colors/neutral/dark.toml")),
            ("registry/generated/colors/neutral/light.toml", include_str!("../../../registry/generated/colors/neutral/light.toml")),
            ("registry/generated/colors/olive/dark.toml", include_str!("../../../registry/generated/colors/olive/dark.toml")),
            ("registry/generated/colors/olive/light.toml", include_str!("../../../registry/generated/colors/olive/light.toml")),
            ("registry/generated/colors/stone/dark.toml", include_str!("../../../registry/generated/colors/stone/dark.toml")),
            ("registry/generated/colors/stone/light.toml", include_str!("../../../registry/generated/colors/stone/light.toml")),
            ("registry/generated/colors/taupe/dark.toml", include_str!("../../../registry/generated/colors/taupe/dark.toml")),
            ("registry/generated/colors/taupe/light.toml", include_str!("../../../registry/generated/colors/taupe/light.toml")),
            ("registry/generated/colors/zinc/dark.toml", include_str!("../../../registry/generated/colors/zinc/dark.toml")),
            ("registry/generated/colors/zinc/light.toml", include_str!("../../../registry/generated/colors/zinc/light.toml")),
        ];
        let documents: Vec<_> = sources.iter().map(|(path, source)| (*path, toml::from_str::<toml::Value>(source).unwrap())).collect();
        let mut pending: Vec<_> = documents.iter().map(|(path, value)| (String::from(*path), value)).collect();
        let mut colors = 0;
        while let Some((path, value)) = pending.pop() {
            match value {
                toml::Value::Table(table) => {
                    for (key, value) in table {
                        pending.push((format!("{path}.{key}"), value));
                    }
                }
                toml::Value::Array(array) => {
                    for (index, value) in array.iter().enumerate() {
                        pending.push((format!("{path}[{index}]"), value));
                    }
                }
                toml::Value::String(literal) => {
                    if literal.parse::<gpui::Oklcha>().is_ok() {
                        assert!(literal.starts_with("oklch("), "{path}: {literal}");
                        colors += 1;
                    }
                }
                _ => {}
            }
        }
        assert!(colors > 0);
        super::load(source, "theme.toml").unwrap();
    }
}

#[cfg(test)]
mod motion_profile_tests {
    use super::*;

    #[test]
    fn color_profile_keeps_the_reference_duration_and_curve() {
        let palette = load(include_str!("../../../registry/theme.toml"), "theme.toml").unwrap();
        let color = palette.motion.unwrap().animations.color;
        assert_eq!(color.duration_ms, 80);
        let reference = gpui::cubic_bezier(0.4, 0., 0.2, 1.);
        let animation = color.animation();
        assert_eq!(animation.duration, std::time::Duration::from_millis(80));
        for sample in [0., 0.125, 0.25, 0.5, 0.75, 0.875, 1.] {
            assert!(((animation.easing)(sample) - reference(sample)).abs() < 0.00001);
        }
    }

    #[test]
    fn color_profile_accepts_an_edited_duration_and_curve_together() {
        let source = include_str!("../../../registry/theme.toml");
        let edited = source.replace(
            "[motion.animations.color]\nduration-ms = 80\neasing = { x1 = 0.4, y1 = 0.0, x2 = 0.2, y2 = 1.0 }",
            "[motion.animations.color]\nduration-ms = 125\neasing = { x1 = 0.0, y1 = 0.0, x2 = 1.0, y2 = 1.0 }",
        );
        assert_ne!(source, edited);
        let palette = load(&edited, "edited-theme.toml").unwrap();
        let profile = palette.motion.unwrap().animations.color;
        assert_eq!(profile.duration_ms, 125);
        let curve = profile.curve();
        assert!((curve(0.25) - 0.25).abs() < 0.00001);
    }
    #[test]
    fn all_explicit_profiles_preserve_the_pre_migration_reference_samples() {
        let palette = load(include_str!("../../../registry/theme.toml"), "theme.toml").unwrap();
        let profiles = palette.motion.unwrap().animations;
        for (profile, milliseconds, [x1, y1, x2, y2]) in [
            (profiles.accordion_enter, 60, [0.42, 0.0, 0.58, 1.0]),
            (profiles.accordion_exit, 40, [0.42, 0.0, 0.58, 1.0]),
            (profiles.tab_label, 60, [0.0, 0.0, 1.0, 1.0]),
            (profiles.radio_dot_exit, 40, [0.0, 0.0, 1.0, 1.0]),
            (profiles.loading_spinner, 1000, [0.65, 0.0, 0.35, 1.0]),
            (profiles.loading_spinner_reduced, 2000, [0.65, 0.0, 0.35, 1.0]),
            (profiles.color, 80, [0.4, 0.0, 0.2, 1.0]),
            (profiles.press_enter, 80, [0.23, 1.0, 0.32, 1.0]),
            (profiles.press_exit, 180, [0.23, 1.0, 0.32, 1.0]),
            (profiles.check_draw, 80, [0.0, 0.0, 0.58, 1.0]),
            (profiles.check_retract, 40, [0.42, 0.0, 1.0, 1.0]),
            (profiles.arrow_rotation, 150, [0.0, 0.0, 0.58, 1.0]),
            (profiles.label_weight, 100, [0.4, 0.0, 0.2, 1.0]),
            (profiles.slider_label, 150, [0.42, 0.0, 0.58, 1.0]),
            (profiles.scrollbar_enter, 160, [0.0, 0.0, 0.58, 1.0]),
            (profiles.scrollbar_exit, 120, [0.0, 0.0, 0.58, 1.0]),
        ] {
            assert_eq!(profile.duration_ms, milliseconds);
            let previous_curve = gpui::cubic_bezier(x1, y1, x2, y2);
            let curve = profile.curve();
            for sample in [0., 0.125, 0.25, 0.5, 0.75, 0.875, 1.] {
                assert!((curve(sample) - previous_curve(sample)).abs() < 0.00001);
            }
        }
    }

    #[test]
    fn zero_duration_permissions_remain_specific_to_the_original_roles() {
        let source = include_str!("../../../registry/theme.toml");
        let instant_color = source.replace("[motion.animations.color]\nduration-ms = 80", "[motion.animations.color]\nduration-ms = 0");
        assert_ne!(source, instant_color);
        assert_eq!(load(&instant_color, "instant.toml").unwrap().motion.unwrap().animations.color.duration_ms, 0);
        for (name, duration) in [("control", 150), ("loading-spinner", 1000), ("loading-spinner-reduced", 2000), ("scrollbar-exit", 120)] {
            let old = format!("[motion.animations.{name}]\nduration-ms = {duration}");
            let new = format!("[motion.animations.{name}]\nduration-ms = 0");
            let invalid = source.replace(&old, &new);
            assert_ne!(source, invalid);
            let error = load(&invalid, "invalid-motion.toml").unwrap_err().to_string();
            assert!(error.contains("Duration must be positive"), "{name}: {error}");
            assert!(error.contains("invalid-motion.toml"), "{error}");
        }
    }

    #[test]
    fn timing_thresholds_keep_their_pre_migration_values() {
        let palette = load(include_str!("../../../registry/theme.toml"), "theme.toml").unwrap();
        let timers = palette.components.unwrap().timings;
        assert_eq!(timers.slider_preview_ms, 100);
        assert_eq!(timers.tooltip_delay_ms, 200);
        assert_eq!(timers.scroll_fade_hold_ms, 160);
        assert_eq!(timers.group_converge_ms, 310);
        assert_eq!(timers.group_diverge_ms, 240);
        assert_eq!(timers.selection_acknowledgement_ms, 300);
        assert_eq!(timers.date_picker_selection_ack_ms, 200);
        assert_eq!(timers.corner_delay_min_ms, 70);
        assert_eq!(timers.corner_delay_max_ms, 100);
        assert_eq!(timers.corner_delay_distance_ms, 2.0);
    }

}

#[cfg(test)]
mod syntax_palette_tests {
    use super::*;

    #[test]
    fn syntax_categories_share_one_theme_resolver() {
        let palette = load(include_str!("../../../registry/theme.toml"), "theme.toml").unwrap();
        for theme in [&palette.light, &palette.dark] {
            assert_eq!(theme.syntax_style("keyword.function").unwrap().color, Some(theme.syntax.keyword.into()));
            assert_eq!(theme.syntax_style("constant.builtin").unwrap().color, Some(theme.syntax.constant.into()));
            assert_eq!(theme.syntax_style("number").unwrap().color, Some(theme.syntax.number.into()));
            assert_eq!(theme.syntax_style("string.escape").unwrap().color, Some(theme.syntax.escape.into()));
            assert_eq!(theme.syntax_style("typeParameter").unwrap().color, Some(theme.syntax.r#type.into()));
            assert_eq!(theme.syntax_style("emphasis").unwrap().font_style, Some(gpui::FontStyle::Italic));
            assert_eq!(theme.syntax_style("emphasis.strong").unwrap().font_weight, Some(gpui::FontWeight::BOLD));
            for (name, style) in theme.syntax_highlights() {
                assert_eq!(Some(style), theme.syntax_style(&name));
            }
        }
    }

    #[test]
    fn syntax_palette_edits_propagate_without_changing_other_scheme_or_ui_colors() {
        let source = include_str!("../../../registry/theme.toml");
        let original = load(source, "theme.toml").unwrap();
        let edited = source.replacen("keyword = \"oklch(0.5245948236432066 0.19895194469399646 3.9582152292432995 / 1)\"", "keyword = \"#123456\"", 1);
        assert_ne!(source, edited);
        let changed = load(&edited, "edited-theme.toml").unwrap();
        assert_ne!(original.light.syntax_style("keyword.function"), changed.light.syntax_style("keyword.function"));
        assert_eq!(original.dark.syntax, changed.dark.syntax);
        assert_eq!(original.light.brand, changed.light.brand);
    }

    #[test]
    fn syntax_palette_requires_known_complete_typed_colors() {
        let source = include_str!("../../../registry/theme.toml");
        for broken in [
            source.replacen("keyword = \"oklch(0.5245948236432066 0.19895194469399646 3.9582152292432995 / 1)\"", "keywrod = \"oklch(0.5245948236432066 0.19895194469399646 3.9582152292432995 / 1)\"", 1),
            source.replacen("keyword = \"oklch(0.5245948236432066 0.19895194469399646 3.9582152292432995 / 1)\"\n", "", 1),
            source.replacen("keyword = \"oklch(0.5245948236432066 0.19895194469399646 3.9582152292432995 / 1)\"", "keyword = 42", 1),
        ] {
            assert_ne!(source, broken);
            let error = load(&broken, "edited-theme.toml").unwrap_err().to_string();
            assert!(error.contains("edited-theme.toml:") && error.contains("table=light") && error.contains("syntax"), "{error}");
        }
    }
}
