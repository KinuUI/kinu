use super::*;
use gpui::{point, size};

fn state(axis: Axis) -> ScrollAreaScrollbarState {
    ScrollAreaScrollbarState {
        area: ScrollAreaState::default(),
        orientation: axis,
        hovered: false,
    }
}

#[test]
fn track_hover_alone_expands_the_thumb_and_drag_uses_the_pressed_tint() {
    for axis in [Axis::Vertical, Axis::Horizontal] {
        for overlay in [gpui::black(), gpui::white()] {
            let mut state = state(axis);
            state.area.hovering = true;
            let resting = thumb_style(&state, overlay, 8.);
            let dimension = |style: &StyleRefinement| match axis {
                Axis::Vertical => style.size.width.clone(),
                Axis::Horizontal => style.size.height.clone(),
            };
            assert_eq!(dimension(&resting), Some(px(4.).into()));
            assert_eq!(resting.background, Some(overlay.opacity(0.08).into()));
            state.hovered = true;
            let hovered = thumb_style(&state, overlay, 8.);
            assert_eq!(dimension(&hovered), Some(px(6.).into()));
            assert_eq!(hovered.background, Some(overlay.opacity(0.12).into()));
            state.area.dragging = Some(axis);
            let pressed = thumb_style(&state, overlay, 8.);
            assert_eq!(pressed.background, Some(overlay.opacity(0.16).into()));
        }
    }
}

#[test]
fn visibility_exit_holds_160ms_then_fades_for_120ms() {
    let tokens = crate::verification::tokens();
    let settings = tokens.settings.timings;
    let animations = tokens.motion.animations;
    let enter = Duration::from_millis(animations.scrollbar_enter.duration_ms);
    let hold = Duration::from_millis(settings.scroll_fade_hold_ms);
    let exit = Duration::from_millis(animations.scrollbar_exit.duration_ms);
    let entering = visibility_animation(
        true,
        enter,
        hold,
        exit,
        tokens.motion.curves.enter.curve(),
    );
    assert_eq!(entering.duration, Duration::from_millis(160));
    assert_eq!((entering.easing)(0.), 0.);
    assert_eq!((entering.easing)(1.), 1.);
    let leaving = visibility_animation(
        false,
        enter,
        hold,
        exit,
        tokens.motion.curves.enter.curve(),
    );
    assert_eq!(leaving.duration, Duration::from_millis(280));
    for elapsed in [0., 80., 159., 160.] {
        assert_eq!((leaving.easing)(elapsed / 280.), 0.);
    }
    assert!((leaving.easing)(220. / 280.) > 0.);
    assert!((leaving.easing)(220. / 280.) < 1.);
    assert_eq!((leaving.easing)(1.), 1.);
    for axis in [Axis::Vertical, Axis::Horizontal] {
        let mut state = state(axis);
        assert!(!visible(&state));
        match axis {
            Axis::Vertical => state.area.has_overflow_y = true,
            Axis::Horizontal => state.area.has_overflow_x = true,
        }
        state.area.hovering = true;
        assert!(visible(&state));
        state.area.hovering = false;
        match axis {
            Axis::Vertical => state.area.scrolling_y = true,
            Axis::Horizontal => state.area.scrolling_x = true,
        }
        assert!(visible(&state));
    }
}

mod widget {
    use super::*;
    use gpui::{
        Context, Entity, IntoElement, Modifiers, ParentElement, Render, ScrollDelta, ScrollEvent,
        ScrollHandle, ScrollSource, TestAppContext, TouchPhase, VisualTestContext, div,
    };

    struct Example {
        handle: ScrollHandle,
    }
    impl Render for Example {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let viewport = ScrollAreaViewport::new()
                .accessibility_label("Metrics")
                .child(
                    ScrollAreaContent::new()
                        .w(px(800.))
                        .h(px(900.))
                        .child(div().child("Metrics")),
                );
            scroll_area_with_tokens(
                "metrics",
                viewport,
                ScrollAreaAxes::Both,
                crate::verification::tokens(),
                window,
                cx,
            )
            .w(px(256.))
            .h(px(224.))
            .track_scroll(&self.handle)
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn both_axes_use_native_scroll_offsets_without_moving_the_viewport(cx: &mut TestAppContext) {
        cx.update(crate::verification::install_theme);
        let (view, cx): (Entity<Example>, _) = cx.add_window_view(|_, _| Example {
            handle: ScrollHandle::new(),
        });
        cx.update(|window, _| window.activate_window());
        draw(cx);
        let original = view.read_with(cx, |view, _| view.handle.bounds());
        assert_eq!(original.size, size(px(256.), px(224.)));
        for delta in [point(px(-60.), px(0.)), point(px(0.), px(-80.))] {
            cx.simulate_event(ScrollEvent {
                position: original.center(),
                delta: ScrollDelta::Pixels(delta),
                modifiers: Modifiers::default(),
                touch_phase: TouchPhase::Started,
                source: ScrollSource::Pointer,
            });
            draw(cx);
        }
        view.read_with(cx, |view, _| {
            assert_eq!(view.handle.bounds(), original);
            assert!(view.handle.offset().x < px(0.));
            assert!(view.handle.offset().y < px(0.));
        });
    }
}

#[test]
fn kept_scrollbar_requires_overflow_on_its_own_axis_for_every_interaction() {
    for axis in [Axis::Vertical, Axis::Horizontal] {
        let mut state = state(axis);
        state.area.hovering = true;
        assert!(
            !visible(&state),
            "Hover cannot reveal a full-height thumb when content fits"
        );
        state.area.hovering = false;
        match axis {
            Axis::Vertical => state.area.scrolling_y = true,
            Axis::Horizontal => state.area.scrolling_x = true,
        }
        assert!(
            !visible(&state),
            "A residual scroll signal cannot reveal a non-scrollable track"
        );
        state.area.dragging = Some(axis);
        assert!(
            !visible(&state),
            "Overflow removal must hide a previously dragged thumb"
        );
        match axis {
            Axis::Vertical => state.area.has_overflow_x = true,
            Axis::Horizontal => state.area.has_overflow_y = true,
        }
        assert!(
            !visible(&state),
            "Overflow on the other axis cannot reveal this track"
        );
        match axis {
            Axis::Vertical => state.area.has_overflow_y = true,
            Axis::Horizontal => state.area.has_overflow_x = true,
        }
        assert!(
            visible(&state),
            "Scrollable content retains the interaction cue"
        );
    }
}

#[test]
fn scrollbar_show_hold_and_fade_timings_are_independent() {
    let tokens = crate::verification::tokens();
    let mut settings = tokens.settings.timings;
    let mut animations = tokens.motion.animations;
    animations.scrollbar_enter.duration_ms = 200;
    settings.scroll_fade_hold_ms = 37;
    animations.scrollbar_exit.duration_ms = 63;
    let entering = visibility_animation(
        true,
        Duration::from_millis(animations.scrollbar_enter.duration_ms),
        Duration::from_millis(settings.scroll_fade_hold_ms),
        Duration::from_millis(animations.scrollbar_exit.duration_ms),
        tokens.motion.curves.enter.curve(),
    );
    let leaving = visibility_animation(
        false,
        Duration::from_millis(animations.scrollbar_enter.duration_ms),
        Duration::from_millis(settings.scroll_fade_hold_ms),
        Duration::from_millis(animations.scrollbar_exit.duration_ms),
        tokens.motion.curves.enter.curve(),
    );
    assert_eq!(entering.duration, Duration::from_millis(200));
    assert_eq!(leaving.duration, Duration::from_millis(100));
    assert_eq!((leaving.easing)(0.36), 0.);
    assert!((leaving.easing)(0.5) > 0.);
    assert!((leaving.easing)(0.5) < 1.);
    assert_eq!((leaving.easing)(1.), 1.);
}
