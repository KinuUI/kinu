use super::*;

fn state() -> TextInputState {
    TextInputState {
        hovered: false,
        disabled: false,
        read_only: false,
        invalid: false,
        focused: false,
        focus_visible: false,
        multiline: false,
    }
}

#[test]
fn input_colors_settle_after_eighty_ms_and_interruption_does_not_jump() {
    let now = Instant::now();
    let tokens = crate::verification::tokens();
    let easing = tokens.motion.animations.color.easing;
    let duration = Duration::from_millis(tokens.motion.animations.color.duration_ms);
    let neutral = InputSurface {
        background: gpui::transparent_black(),
        border: gpui::black().opacity(0.12),
    };
    let hovered = InputSurface {
        background: gpui::black().opacity(0.04),
        border: neutral.border,
    };
    let mut motion = InputMotion::new(neutral, now, easing);
    assert!(motion.sample(now).1);
    assert!(!motion.update(hovered, now, false, duration, easing).1);
    let halfway = motion.sample(now + Duration::from_millis(40)).0;
    let interrupted = motion
        .update(neutral, now + Duration::from_millis(40), false, duration, easing)
        .0;
    assert_eq!(halfway.background, interrupted.background);
    assert_eq!(halfway.border, interrupted.border);
    assert!(!motion.sample(now + Duration::from_millis(119)).1);
    let (settled, done) = motion.sample(now + Duration::from_millis(120));
    assert!(done);
    assert_eq!(settled.background, neutral.background);
    assert_eq!(settled.border, neutral.border);
    assert!(
        motion
            .update(hovered, now + Duration::from_millis(121), true, duration, easing)
            .1
    );
}

#[test]
fn input_sizes_typography_and_disabled_opacity_follow_the_shared_ladder() {
    for size in [
        crate::ui::utils::presentation::ControlSize::Default,
        crate::ui::utils::presentation::ControlSize::Compact,
    ] {
        let mut tokens = crate::verification::tokens();
        tokens.size = size;
        let metrics = size.metrics(&tokens);
        for scheme in [ThemeScheme::Light, ThemeScheme::Dark] {
            let colors = tokens.extras(scheme);
            let surface = InputSurface {
                background: gpui::transparent_black(),
                border: gpui::Hsla::from(colors.border),
            };
            let normal = presentation(tokens.clone(), state(), scheme, surface);
            assert_eq!(
                normal.style.size.height,
                Some(px(metrics.control_height).into())
            );
            assert_eq!(
                normal.style.padding.left,
                Some(px(metrics.horizontal_padding).into())
            );
            assert_eq!(
                normal.style.text.font_size,
                Some(px(metrics.text_size).into())
            );
            let mut disabled = state();
            disabled.disabled = true;
            assert_eq!(
                presentation(tokens.clone(), disabled, scheme, surface)
                    .style
                    .opacity,
                Some(0.5)
            );
        }
    }
}
