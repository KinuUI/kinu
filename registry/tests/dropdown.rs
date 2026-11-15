use super::*;

#[test]
fn decorative_projection_uses_native_measurements_and_excludes_disabled_targets() {
    let mut facts = MenuListPresentation {
        owner_id: "owner".into(),
        rows: [
            ("first", 0., true),
            ("disabled", 36., false),
            ("last", 72., true),
        ]
        .into_iter()
        .map(|(id, top, enabled)| kinu_ui::MenuRowPresentation {
            id: id.into(),
            bounds: Some(Bounds::new(
                gpui::point(px(0.), px(top)),
                gpui::size(px(280.), px(36.)),
            )),
            kind: MenuRowKind::Command,
            enabled,
        })
        .collect::<Vec<_>>()
        .into(),
        decorative_active_id: None,
        focused: Some("first".into()),
        keyboard_focused: Some("first".into()),
        keyboard_origin: false,
        pointer_position: Some(gpui::point(px(100.), px(65.))),
        viewport_bounds: Bounds::new(gpui::Point::default(), gpui::size(px(288.), px(116.))),
        open: true,
        open_session: 1,
    };
    assert_eq!(project(&facts), Some("last".into()));
    facts.keyboard_origin = true;
    assert_eq!(project(&facts), Some("first".into()));
    facts.keyboard_focused = Some("disabled".into());
    assert_eq!(project(&facts), None);
    facts.open = false;
    assert_eq!(project(&facts), None);
}

#[test]
fn named_stroke_reveal_starts_complete_and_preserves_reversal_continuity() {
    let now = std::time::Instant::now();
    let tokens = crate::verification::tokens();
    let easing = tokens.motion.curves;
    let draw = Duration::from_millis(tokens.motion.animations.check_draw.duration_ms);
    let retract = Duration::from_millis(tokens.motion.animations.check_retract.duration_ms);
    let mut stroke = StrokeReveal::new(1, true, now, easing);
    assert_eq!(stroke.sample(now), (1., true));
    stroke.update(2, false, false, now, draw, retract, easing);
    assert_eq!(stroke.sample(now), (0., true));
    stroke.update(2, true, false, now, draw, retract, easing);
    let half = now + Duration::from_millis(40);
    let progress = stroke.sample(half).0;
    assert!(progress > 0. && progress < 1.);
    stroke.update(2, false, false, half, draw, retract, easing);
    assert_eq!(stroke.sample(half).0, progress);
    assert_eq!(stroke.sample(half + Duration::from_millis(40)), (0., true));
}

#[test]
fn popup_choreography_uses_the_shared_fast_tier() {
    let tokens = crate::verification::tokens();
    let motion = popup_motion(tokens.motion.fast, px(4.));
    assert_eq!(motion.enter.duration, Duration::from_millis(80));
    assert_eq!(motion.exit.duration, Duration::from_millis(60));
    assert_eq!(motion.initial_opacity, 0.);
    assert_eq!(motion.initial_scale, 0.96);
    assert_eq!(motion.enter_offset, px(4.));
}
