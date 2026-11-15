use super::*;

#[test]
fn both_sizes_preserve_outer_edges_and_soften_compact_press_geometry() {
    for size in [ControlSize::Default, ControlSize::Compact] {
        let m = metrics(size);
        for hovered in [false, true] {
            for pressed in [false, true] {
                let on = geometry(true, hovered, pressed, m);
                let off = geometry(false, hovered, pressed, m);
                assert_eq!(on.x + on.width, m.width - 2.);
                assert_eq!(off.x, 2.);
                assert_eq!(on.y + on.height / 2., m.height / 2.);
            }
        }
    }
    let compact = metrics(ControlSize::Compact);
    assert_eq!(
        (compact.width, compact.height, compact.thumb),
        (28., 16., 12.)
    );
    assert_eq!((compact.press_extend, compact.press_shrink), (3., 3.));
}

#[test]
fn spring_retargets_preserve_position_and_velocity_and_initial_values_are_settled() {
    let now = Instant::now();
    let profile = crate::verification::tokens().motion.moderate;
    let mut value = SpringValue::new(2., now);
    assert_eq!(value.sample(2., profile, now), (2., true));
    value.sample(16., profile, now);
    value.sample(16., profile, now + std::time::Duration::from_millis(40));
    let state = value.state;
    value.sample(2., profile, now + std::time::Duration::from_millis(40));
    assert_eq!(value.state.position, state.position);
    assert_eq!(value.state.velocity, state.velocity);
    assert!(state.position > 2. && state.position < 16.);
}
