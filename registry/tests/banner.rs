use super::*;

#[test]
fn status_tones_and_contrast_preserve_all_ten_treatments_in_both_schemes() {
    let tokens = crate::verification::tokens();
    for scheme in [ThemeScheme::Light, ThemeScheme::Dark] {
        for status in [
            BannerStatus::Default,
            BannerStatus::Info,
            BannerStatus::Success,
            BannerStatus::Warning,
            BannerStatus::Error,
        ] {
            let color = tone(status, tokens.clone(), scheme);
            assert_eq!(color.a, 1.);
            let low = appearance(
                status,
                BannerContrast::Low,
                BannerPlacement::Inline,
                tokens.clone(),
                scheme,
            );
            assert_eq!(
                low.surface.background,
                Some((tokens.extras(scheme)).hover().into())
            );
            let fill = color.opacity(if status == BannerStatus::Default {
                0.08
            } else {
                0.12
            });
            let high = appearance(
                status,
                BannerContrast::High,
                BannerPlacement::Inline,
                tokens.clone(),
                scheme,
            );
            assert_eq!(high.surface.background, Some(fill.into()));
            let fixed = appearance(
                status,
                BannerContrast::High,
                BannerPlacement::Sticky,
                tokens.clone(),
                scheme,
            );
            assert_eq!(
                fixed.surface.background,
                Some(gpui::Hsla::from((tokens.extras(scheme)).background).blend(fill).into())
            );
        }
    }
    for (status, light, dark) in [
        (BannerStatus::Info, 0x3b82f6, 0x93c5fd),
        (BannerStatus::Success, 0x22c55e, 0x86efac),
        (BannerStatus::Warning, 0xf59e0b, 0xfcd34d),
    ] {
        crate::verification::assert_color_rgba(
            tone(status, tokens.clone(), ThemeScheme::Light),
            gpui::rgb(light),
        );
        crate::verification::assert_color_rgba(
            tone(status, tokens.clone(), ThemeScheme::Dark),
            gpui::rgb(dark),
        );
    }
}

#[test]
fn banner_motion_uses_shared_tiers_with_the_original_delayed_scale_and_exit_threshold() {
    let tokens = crate::verification::tokens();
    let motion = motion(tokens);
    assert_eq!(
        motion.enter_row.duration,
        std::time::Duration::from_millis(320)
    );
    assert_eq!(
        motion.enter_content.duration,
        std::time::Duration::from_millis(240)
    );
    assert_eq!(motion.enter_delay, std::time::Duration::from_millis(80));
    assert_eq!(
        motion.exit_row.duration,
        std::time::Duration::from_millis(240)
    );
    assert_eq!(motion.initial_scale, 0.4);
    assert_eq!(motion.exit_scale, 0.6);
    assert_eq!(
        motion.reduced_enter.duration,
        std::time::Duration::from_millis(80)
    );
    assert_eq!(
        motion.reduced_exit.duration,
        std::time::Duration::from_millis(60)
    );
}

#[test]
fn dismiss_shape_preserves_default_geometry_and_reads_custom_theme_radii() {
    use crate::ui::utils::presentation::Shape;
    use gpui::Refineable;
    for shape in [Shape::Rounded, Shape::Pill, Shape::Sharp] {
        let mut tokens = crate::verification::tokens();
        tokens.shape = shape;
        let appearance = appearance(
            BannerStatus::Default,
            BannerContrast::Low,
            BannerPlacement::Inline,
            tokens.clone(),
            ThemeScheme::Light,
        );
        let mut resolved = gpui::Style::default();
        resolved.refine(&appearance.dismiss);
        let old_radius = match shape {
            Shape::Rounded => 8.,
            Shape::Pill => 9999.,
            Shape::Sharp => 1.,
        };
        let expected = gpui::Corners::all(px(old_radius))
            .clamp_radii_for_quad_size(gpui::size(px(28.), px(28.)));
        assert_eq!(
            resolved
                .corner_radii
                .to_pixels(px(16.))
                .clamp_radii_for_quad_size(gpui::size(px(28.), px(28.))),
            expected
        );
        let settings = std::sync::Arc::make_mut(&mut tokens.settings);
        let radii = match shape {
            Shape::Rounded => &mut settings.shapes.rounded,
            Shape::Pill => &mut settings.shapes.pill,
            Shape::Sharp => &mut settings.shapes.sharp,
        };
        radii.item = 6.5;
        radii.container = 17.;
        for scheme in [ThemeScheme::Light, ThemeScheme::Dark] {
            let custom = super::appearance(
                BannerStatus::Default,
                BannerContrast::Low,
                BannerPlacement::Inline,
                tokens.clone(),
                scheme,
            );
            assert_eq!(custom.dismiss.corner_radii.top_left, Some(px(6.5).into()));
            assert_eq!(custom.surface.corner_radii.top_left, Some(px(17.).into()));
        }
    }
}
