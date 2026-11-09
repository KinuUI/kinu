use gpui::{Axis, TestAppContext, VisualTestContext, point, px};
use kinu_gallery::previews::scroll_area::{BASIC_SOURCE, BOTH_SOURCE, FADE_SOURCE};
use kinu_ui::ColorScheme;
use std::time::Duration;
#[path = "support/view.rs"]
pub mod view;
use view::{draw, host_with_width};
mod basic_example {
    include!("../src/previews/scroll_area/basic.rs");
}
mod both_example {
    include!("../src/previews/scroll_area/both.rs");

    #[test]
    fn scrollbar_fade_finishes_at_150ms_and_reverses_continuously() {
        let start = Instant::now();
        let fade = Opacity::hidden().retarget(1., start);
        let midpoint = start + Duration::from_millis(75);
        let halfway = fade.value(midpoint);
        assert!(halfway > 0. && halfway < 1.);
        assert!(fade.active(start + Duration::from_millis(149)));
        assert!(!fade.active(start + Duration::from_millis(150)));
        assert_eq!(fade.value(start + Duration::from_millis(150)), 1.);
        let reversed = fade.retarget(0., midpoint);
        assert!((reversed.value(midpoint) - halfway).abs() < 0.000001);
        assert!(reversed.value(midpoint + Duration::from_millis(75)) < halfway);
        assert_eq!(reversed.value(midpoint + Duration::from_millis(150)), 0.);
        assert!(!reversed.active(midpoint + Duration::from_millis(150)));
    }
}
mod fade_example {
    include!("../src/previews/scroll_area/fade.rs");
    #[test]
    fn fade_distances_follow_both_edges_and_cap_at_forty_pixels() {
        let mut state = ScrollAreaState::default();
        state.max_position.y = px(200.);
        assert_eq!(fade_lengths(px(192.), &state), (px(0.), px(40.)));
        state.position.y = px(20.);
        assert_eq!(fade_lengths(px(192.), &state), (px(20.), px(40.)));
        state.position.y = px(170.);
        assert_eq!(fade_lengths(px(192.), &state), (px(40.), px(30.)));
        state.position.y = px(200.);
        assert_eq!(fade_lengths(px(192.), &state), (px(40.), px(0.)));
    }
}
fn frame(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        draw(cx);
    }
}
fn foreground(lightness: f64) -> gpui::Hsla {
    gpui::Oklcha::new(lightness, 0., 0., 1.).into()
}
fn visible_color(actual: Option<gpui::Hsla>, expected: gpui::Hsla) -> bool {
    actual.is_some_and(|color| {
        color.h == expected.h
            && color.s == expected.s
            && color.l == expected.l
            && color.a > 0.
            && color.a <= expected.a
    })
}
fn thumb(cx: &mut VisualTestContext, axis: Axis, color: gpui::Hsla) -> gpui::Quad {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                let cross = match axis {
                    Axis::Vertical => quad.bounds.size.width.0,
                    Axis::Horizontal => quad.bounds.size.height.0,
                };
                cross == 16. * scale && visible_color(quad.background.as_solid(), color)
            })
            .max_by(|a, b| {
                a.background
                    .as_solid()
                    .unwrap()
                    .a
                    .total_cmp(&b.background.as_solid().unwrap().a)
            })
            .expect("Visible scrollbar thumb")
    })
}
fn show_bars(cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(point(px(40.), px(40.)), None, gpui::Modifiers::default());
    frame(cx);
    cx.executor().advance_clock(Duration::from_millis(150));
    frame(cx);
}
#[test]
fn displayed_sources_and_anatomy_compile_as_independent_files() {
    assert_eq!(
        BASIC_SOURCE,
        include_str!("../src/previews/scroll_area/basic.rs")
    );
    assert_eq!(
        BOTH_SOURCE,
        include_str!("../src/previews/scroll_area/both.rs")
    );
    assert_eq!(
        FADE_SOURCE,
        include_str!("../src/previews/scroll_area/fade.rs")
    );
    let _: fn() -> kinu_button_consumer::scroll_area_basic::BasicScrollArea =
        kinu_button_consumer::scroll_area_basic::BasicScrollArea::new;
    let _: fn() -> kinu_button_consumer::scroll_area_both::BothScrollbars =
        kinu_button_consumer::scroll_area_both::BothScrollbars::new;
    let _: fn() -> kinu_button_consumer::scroll_area_fade::FadeScrollArea =
        kinu_button_consumer::scroll_area_fade::FadeScrollArea::new;
    let _ = kinu_button_consumer::scroll_area_anatomy::anatomy();
    for source in [BASIC_SOURCE, BOTH_SOURCE, FADE_SOURCE] {
        assert!(source.contains("pub fn new() -> Self"));
        assert!(source.contains("impl Render for"));
        for forbidden in [
            "crate::",
            "super::",
            "Gallery",
            "PageTheme",
            "PreviewTheme",
            "debug_selector",
            "demo_",
            "preview_",
        ] {
            assert!(
                !source.contains(forbidden),
                "Unexpected host dependency: {forbidden}"
            );
        }
    }
}
#[gpui::test]
fn basic_geometry_colors_keyboard_scroll_and_theme_keep_the_viewport_fixed(
    cx: &mut TestAppContext,
) {
    let (_, cx) = host_with_width(cx, basic_example::BasicScrollArea::new, px(384.));
    frame(cx);
    for (scheme, lightness, paper) in [
        (ColorScheme::Light, 0.145, 1.),
        (ColorScheme::Dark, 1., 0.145),
    ] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        frame(cx);
        let border = view::border(cx, px(384.));
        let scale = cx.update(|window, _| window.scale_factor());
        assert_eq!(border.bounds.size.height.0, 136. * scale);
        assert_eq!(border.border_color, foreground(lightness));
        assert!(cx.update(|window, _| {
            window.painted_quads().iter().any(|quad| {
                quad.bounds == border.bounds
                    && quad.background.as_solid() == Some(foreground(paper))
            })
        }));
        show_bars(cx);
        let before = thumb(cx, Axis::Vertical, foreground(lightness));
        cx.update(|window, cx| {
            window.blur(cx);
            window.focus_next(cx);
        });
        cx.simulate_key_press("pagedown");
        frame(cx);
        let after = thumb(cx, Axis::Vertical, foreground(lightness));
        assert!(after.bounds.origin.y > before.bounds.origin.y);
        assert_eq!(view::border(cx, px(384.)).bounds, border.bounds);
        cx.simulate_key_press("home");
        frame(cx);
        assert_eq!(
            thumb(cx, Axis::Vertical, foreground(lightness))
                .bounds
                .origin
                .y,
            before.bounds.origin.y
        );
    }
}
#[gpui::test]
fn boundary_bounce_moves_content_without_moving_the_frame(cx: &mut TestAppContext) {
    let mut text_cx = view::text_context(cx);
    let cx = &mut text_cx;
    let (_, cx) = host_with_width(cx, basic_example::BasicScrollArea::new, px(384.));
    frame(cx);
    let border = view::border(cx, px(384.)).bounds;
    let minimum_text_y = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            window
                .painted_monochrome_sprites()
                .iter()
                .map(|glyph| glyph.bounds.origin.y.0)
                .reduce(f32::min)
                .expect("Article text")
        })
    };
    let initial = minimum_text_y(cx);
    for (phase, delta) in [
        (gpui::TouchPhase::Started, 1.),
        (gpui::TouchPhase::Moved, 80.),
    ] {
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(80.), px(60.)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(delta))),
            modifiers: gpui::Modifiers::default(),
            touch_phase: phase,
            source: gpui::ScrollSource::Pointer,
        });
        frame(cx);
    }
    assert_eq!(view::border(cx, px(384.)).bounds, border);
    assert!(
        minimum_text_y(cx) > initial,
        "Only the article moves past the upper boundary"
    );
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(80.), px(60.)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(0.))),
        modifiers: gpui::Modifiers::default(),
        touch_phase: gpui::TouchPhase::Ended,
        source: gpui::ScrollSource::Pointer,
    });
    frame(cx);
}
#[gpui::test]
fn both_axes_grid_and_tracks_keep_the_corner_clear(cx: &mut TestAppContext) {
    let (_, cx) = host_with_width(cx, both_example::BothScrollbars::new, px(320.));
    frame(cx);
    for (scheme, lightness, cell_lightness) in [
        (ColorScheme::Light, 0.145, 0.922),
        (ColorScheme::Dark, 1., 0.269),
    ] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        frame(cx);
        let scale = cx.update(|window, _| window.scale_factor());
        let border = view::border(cx, px(320.));
        assert_eq!(border.bounds.size.height.0, 320. * scale);
        assert_eq!(border.border_color, foreground(lightness));
        let cells = cx.update(|window, _| {
            window
                .painted_quads()
                .into_iter()
                .filter(|quad| {
                    quad.bounds.size.width.0 == 100. * scale
                        && quad.bounds.size.height.0 == 100. * scale
                        && quad.background.as_solid() == Some(foreground(cell_lightness))
                })
                .collect::<Vec<_>>()
        });
        assert!(cells.len() >= 9);
        assert_eq!(
            cells[1].bounds.origin.x.0 - cells[0].bounds.origin.x.0,
            112. * scale
        );
        show_bars(cx);
        let vertical = thumb(cx, Axis::Vertical, foreground(lightness));
        let horizontal = thumb(cx, Axis::Horizontal, foreground(lightness));
        cx.update(|window, _| {
            let track_color = gpui::hsla(
                0.,
                0.,
                if scheme == ColorScheme::Dark { 1. } else { 0. },
                0.12,
            );
            let tracks = window
                .painted_quads()
                .into_iter()
                .filter(|quad| visible_color(quad.background.as_solid(), track_color))
                .collect::<Vec<_>>();
            let vertical = tracks
                .iter()
                .find(|quad| quad.bounds.size.width.0 == 16. * scale)
                .expect("Vertical track");
            let horizontal = tracks
                .iter()
                .find(|quad| quad.bounds.size.height.0 == 16. * scale)
                .expect("Horizontal track");
            assert!(vertical.bounds.bottom() <= horizontal.bounds.top());
            assert!(horizontal.bounds.right() <= vertical.bounds.left());
        });
        cx.update(|window, cx| {
            window.blur(cx);
            window.focus_next(cx);
        });
        cx.simulate_key_press("right");
        frame(cx);
        assert!(
            thumb(cx, Axis::Horizontal, foreground(lightness))
                .bounds
                .origin
                .x
                > horizontal.bounds.origin.x
        );
        assert_eq!(
            thumb(cx, Axis::Vertical, foreground(lightness))
                .bounds
                .origin
                .y,
            vertical.bounds.origin.y
        );
        cx.simulate_key_press("down");
        frame(cx);
        assert!(
            thumb(cx, Axis::Vertical, foreground(lightness))
                .bounds
                .origin
                .y
                > vertical.bounds.origin.y
        );
        assert_eq!(view::border(cx, px(320.)).bounds, border.bounds);
        cx.simulate_key_press("home");
        frame(cx);
    }
}
#[gpui::test]
fn fade_uses_its_own_background_and_unmasked_root_focus_outline(cx: &mut TestAppContext) {
    let (_, cx) = host_with_width(cx, fade_example::FadeScrollArea::new, px(384.));
    frame(cx);
    for (scheme, lightness, paper) in [
        (ColorScheme::Light, 0.145, 0.97),
        (ColorScheme::Dark, 1., 0.269),
    ] {
        cx.update(|window, cx| {
            window.blur(cx);
            ColorScheme::set_override(Some(scheme), cx);
        });
        frame(cx);
        let scale = cx.update(|window, _| window.scale_factor());
        assert!(
            cx.update(|window, _| window.painted_quads().iter().any(|quad| quad
                .bounds
                .size
                .width
                .0
                == 384. * scale
                && quad.bounds.size.height.0 == 192. * scale
                && quad.background.as_solid() == Some(foreground(paper))))
        );
        cx.simulate_key_press("tab");
        cx.update(|window, cx| window.focus_next(cx));
        frame(cx);
        cx.update(|window, _| {
            let outline = window
                .painted_quads()
                .into_iter()
                .find(|quad| quad.border_widths.top.0 == 2. * scale)
                .expect("Root keyboard outline");
            assert_eq!(outline.border_color, foreground(lightness));
            assert_eq!(outline.bounds.size.width.0, 388. * scale);
            assert_eq!(outline.bounds.size.height.0, 196. * scale);
        });
    }
}
