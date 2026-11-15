pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

use kinu_gallery::ui::components::{hover::*, tokens::*};

use gpui::{Bounds, Hsla, SpringState, px, rgb};

use std::time::Duration;

pub mod hover_fade_regressions {
    pub use kinu_gallery::ui::utils::motion;
    pub mod subject {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../registry/utils/hover.rs"
        ));
        mod tests {
            use super::*;
            use std::time::{Duration, Instant};
            #[test]
            fn existing_initial_opaque_and_explicit_initial_fade_are_distinct() {
                let now = Instant::now();
                let motion = crate::verification::tokens().motion.fast;
                let mut opaque = HoverFade::mounted(true, None, now);
                opaque.retarget(1., motion, now);
                assert_eq!(opaque.sample(now), (1., true));
                let mut entering = HoverFade::mounted(true, Some(0.), now);
                entering.retarget(1., motion, now);
                assert_eq!(entering.sample(now), (0., false));
                assert_eq!(entering.sample(now + Duration::from_millis(80)), (1., true));
                entering.retarget(0., motion, now + Duration::from_millis(80));
                assert_eq!(
                    entering.sample(now + Duration::from_millis(140)),
                    (0., true)
                );
                let hidden = HoverFade::mounted(false, Some(1.), now);
                assert_eq!(hidden.sample(now), (0., true));
            }
            #[test]
            fn interrupted_opacity_keeps_continuity_and_finishes_without_idle_frames() {
                let now = Instant::now();
                let motion = crate::verification::tokens().motion.fast;
                let mut fade = HoverFade::mounted(true, Some(0.), now);
                fade.retarget(1., motion, now);
                let reverse = now + Duration::from_millis(40);
                let before = fade.sample(reverse).0;
                fade.retarget(0., motion, reverse);
                assert_eq!(fade.sample(reverse).0, before);
                let reenter = reverse + Duration::from_millis(30);
                let before = fade.sample(reenter).0;
                fade.retarget(1., motion, reenter);
                assert_eq!(fade.sample(reenter).0, before);
                assert!(!fade.sample(reenter + Duration::from_millis(79)).1);
                assert_eq!(fade.sample(reenter + Duration::from_millis(80)), (1., true));
                assert_eq!(fade.sample(reenter + Duration::from_secs(60)), (1., true));
            }

            #[gpui::test]
            fn opacity_runs_with_reduced_motion_and_stops_requesting_frames(
                cx: &mut gpui::TestAppContext,
            ) {
                cx.update(crate::verification::install_theme);
                use gpui::{Context, ParentElement, Render, Styled};
                struct Example;
                impl Render for Example {
                    fn render(
                        &mut self,
                        _: &mut Window,
                        _: &mut Context<Self>,
                    ) -> impl IntoElement {
                        div()
                            .id("preview")
                            .relative()
                            .w(gpui::px(128.))
                            .h(gpui::px(40.))
                            .child(
                                HoverHighlight::new(
                                    "hover",
                                    HoverSnapshot {
                                        active: Some("option".into()),
                                        bounds: Some(Bounds::new(
                                            gpui::Point::default(),
                                            gpui::size(gpui::px(100.), gpui::px(28.)),
                                        )),
                                        session: 1,
                                    },
                                    gpui::black(),
                                    gpui::px(4.),
                                    crate::verification::tokens().motion.fast,
                                )
                                .initial_opacity(0.),
                            )
                    }
                }
                for reduced in [false, true] {
                    cx.update(|cx| cx.set_reduce_motion(reduced));
                    let (_, cx) = cx.add_window_view(|_, _| Example);
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                    cx.run_until_parked();
                    assert!(cx.update(|window, cx| window.simulate_next_frame(cx)) > 0);
                    cx.executor().advance_clock(Duration::from_millis(100));
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                    cx.run_until_parked();
                    cx.update(|window, cx| window.simulate_next_frame(cx));
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                    cx.run_until_parked();
                    assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
                }
            }
        }
    }
}

mod motion_tests {
    use super::*;

    #[test]
    fn profiles_keep_the_reference_tiers_and_settle_at_their_nominal_time() {
        let motion = crate::verification::tokens().motion;
        for (profile, enter, exit, bounce) in [
            (motion.fast, 80, 60, 0.),
            (motion.moderate, 160, 120, 0.),
            (motion.slow, 240, 160, 0.12),
        ] {
            assert_eq!(profile.enter, Duration::from_millis(enter));
            assert_eq!(profile.exit, Duration::from_millis(exit));
            assert_eq!(profile.bounce, bounce);
            let state = profile.spring.step(
                SpringState {
                    position: 0.,
                    velocity: 0.,
                },
                1.,
                profile.enter.as_secs_f32(),
            );
            assert!((state.position - 1.).abs() <= 0.0011);
            assert_eq!(profile.spring.mass, 1.);
        }
    }
}

mod tokens_tests {
    use super::*;

    #[test]
    fn density_and_palette_match_the_reference_values() {
        let tokens = crate::verification::tokens();
        crate::verification::assert_color_rgba(Hsla::from(tokens.light_theme.brand), rgb(0x6b97ff));
        assert_eq!(tokens.dark_theme.brand, tokens.light_theme.brand);
        assert_eq!(tokens.light_theme.hover().a, 0.04);
        assert_eq!(tokens.dark_theme.hover().a, 0.06);
        let normal = ControlSize::Default.metrics(&crate::verification::tokens());
        let compact = ControlSize::Compact.metrics(&crate::verification::tokens());
        assert_eq!(
            (normal.control_height, normal.text_size, normal.line_height),
            (36., 13., 20.)
        );
        assert_eq!(
            (
                compact.control_height,
                compact.text_size,
                compact.line_height
            ),
            (28., 12., 18.)
        );
    }

    #[test]
    fn flow_uses_the_shared_theme_for_basic_colors_and_font() {
        let mut palette = crate::verification::theme_palette();
        palette.light.foreground = gpui::Oklcha::new(0.6, 0.1, 120., 1.).into();
        palette.light.background = gpui::Oklcha::new(0.95, 0.02, 200., 1.).into();
        palette.light.font_sans = "Application Sans".into();
        let tokens = ComponentTheme::from_palette(&palette);
        assert_eq!(
            Hsla::from(tokens.light_theme.foreground),
            Hsla::from(palette.light.foreground)
        );
        assert_eq!(
            Hsla::from(tokens.light_theme.background),
            Hsla::from(palette.light.background)
        );
        assert_eq!(Hsla::from(tokens.light_theme.border), Hsla::from(palette.light.border));
        assert_eq!(
            Hsla::from(tokens.light_theme.muted_foreground),
            Hsla::from(palette.light.muted_foreground)
        );
        assert_eq!(tokens.typography.family, palette.light.font_sans);
        assert_eq!(Hsla::from(tokens.dark_theme.foreground), Hsla::from(palette.dark.foreground));
    }

    #[test]
    fn editing_the_single_toml_changes_motion_shape_and_typography() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../registry/theme.toml"
        ));
        assert!(source.contains("enter-ms = 80"));
        assert!(source.contains("shape = \"rounded\""));
        let edited = source
            .replace("enter-ms = 80", "enter-ms = 200")
            .replace("shape = \"rounded\"", "shape = \"sharp\"")
            .replace("font-sans = \"Geist\"", "font-sans = \"Application Sans\"");
        let palette = kinu_gallery::theme::load(&edited, "application-theme.toml").unwrap();
        let tokens = ComponentTheme::from_palette(&palette);
        assert_eq!(tokens.motion.fast.enter, Duration::from_millis(200));
        assert!(tokens.shape == Shape::Sharp);
        assert_eq!(tokens.shape.radii(&tokens).item, 1.);
        assert_eq!(tokens.typography.family, "Application Sans");
        assert_eq!(
            Hsla::from(tokens.light_theme.foreground),
            Hsla::from(palette.light.foreground)
        );
    }

    #[test]
    fn editing_one_flow_palette_does_not_modify_another_palette() {
        let reference = crate::verification::tokens();
        let mut customized = reference.clone();
        customized.light_theme.brand = gpui::Oklcha::new(0.6, 0.2, 30., 1.).into();
        assert_ne!(customized.light_theme.brand, reference.light_theme.brand);
        assert_eq!(customized.dark_theme.brand, reference.dark_theme.brand);
    }
}

mod tokens_foundation_tests {
    use super::*;

    #[test]
    fn shape_and_font_values_preserve_reference_contracts() {
        assert_eq!(
            Shape::Pill.radii(&crate::verification::tokens()),
            ShapeRadii {
                item: 20.,
                focus: 22.,
                container: 24.,
                merged: 16.
            }
        );
        assert_eq!(Shape::Pill.popup(), Shape::Rounded);
        assert_eq!(Shape::Sharp.popup(), Shape::Sharp);
        assert_eq!(nested_radius(12., 4., 1.), 7.);
        assert_eq!(nested_radius(1., 4., 1.), 0.);
        let font = crate::verification::tokens().typography;
        assert_eq!(
            font.family,
            crate::verification::theme_palette().light.font_sans
        );
        assert_eq!(
            (font.normal.weight.0, font.normal.optical_size),
            (400., 14.)
        );
        assert_eq!(
            (font.semibold.weight.0, font.semibold.optical_size),
            (550., 18.)
        );
        assert_eq!((font.bold.weight.0, font.bold.optical_size), (700., 25.));
    }

    #[test]
    fn surfaces_preserve_light_dark_colors_and_shadow_layers() {
        crate::verification::assert_color_rgba(
            SurfaceLevel::Two.color(ThemeScheme::Light, &crate::verification::tokens()),
            rgb(0xfcfcfc),
        );
        crate::verification::assert_color_rgba(
            SurfaceLevel::Eight.color(ThemeScheme::Dark, &crate::verification::tokens()),
            rgb(0x484848),
        );
        let light = SurfaceLevel::Eight.shadows(ThemeScheme::Light, &crate::verification::tokens());
        assert_eq!(light.len(), 8);
        assert_eq!(light[7].offset.y, px(96.));
        assert_eq!(light[7].blur_radius, px(96.));
        assert_eq!(light[7].spread_radius, px(-48.));
        let dark = SurfaceLevel::Three.shadows(ThemeScheme::Dark, &crate::verification::tokens());
        assert_eq!(dark.len(), 5);
        assert!(dark[0].inset && dark[1].inset);
        assert_eq!(dark[0].color.a, 0.02);
        assert_eq!(dark[2].color.a, 0.12);
        assert_eq!(dark[4].offset.y, px(3.));
    }
}

mod tokens_typography_tests {
    use super::*;

    #[test]
    fn all_six_roles_follow_both_reference_size_steps() {
        for (role, normal, compact) in [
            (TextRole::Display, (28., 34.), (24., 30.)),
            (TextRole::Title, (16., 22.), (15., 20.)),
            (TextRole::Subtitle, (14., 20.), (13., 18.)),
            (TextRole::Body, (13., 20.), (12., 18.)),
            (TextRole::Caption, (12., 16.), (11., 14.)),
            (TextRole::Micro, (11., 14.), (10., 12.)),
        ] {
            let normal_metrics = role.metrics(ControlSize::Default, &crate::verification::tokens());
            let compact_metrics = role.metrics(ControlSize::Compact, &crate::verification::tokens());
            assert_eq!((normal_metrics.size, normal_metrics.line_height), normal);
            assert_eq!((compact_metrics.size, compact_metrics.line_height), compact);
        }
        assert_eq!(
            ControlSize::Default
                .metrics(&crate::verification::tokens())
                .text_size,
            TextRole::Body
                .metrics(ControlSize::Default, &crate::verification::tokens())
                .size
        );
        let font = crate::verification::tokens().typography;
        assert_eq!(
            font.semibold.variations().iter().collect::<Vec<_>>(),
            vec![
                (gpui::FontAxis::OPTICAL_SIZE, 18.),
                (gpui::FontAxis::WEIGHT, 550.),
            ]
        );
    }
}

mod hover_tests {
    use super::*;
    use gpui::px;

    fn item(id: &'static str, y: f32, enabled: bool) -> HoverItem {
        HoverItem {
            id: id.into(),
            bounds: Bounds::new(gpui::point(px(10.), px(y)), gpui::size(px(100.), px(28.))),
            enabled,
        }
    }

    #[test]
    fn disabled_rows_and_empty_space_are_not_default_hover_targets() {
        let mut hover = HoverMotion::new();
        let items = [
            item("first", 10., true),
            item("disabled", 42., false),
            item("last", 74., true),
        ];
        hover.update(
            gpui::point(px(20.), px(20.)),
            &items,
            HoverAxis::Vertical,
            HoverTarget::Containing,
        );
        assert_eq!(hover.snapshot().active, Some("first".into()));
        hover.update(
            gpui::point(px(20.), px(50.)),
            &items,
            HoverAxis::Vertical,
            HoverTarget::Containing,
        );
        assert!(hover.snapshot().active.is_none());
        hover.update(
            gpui::point(px(20.), px(40.)),
            &items,
            HoverAxis::Vertical,
            HoverTarget::Containing,
        );
        assert!(hover.snapshot().active.is_none());
    }

    #[test]
    fn travel_keeps_one_session_but_reentry_starts_at_the_new_item() {
        let mut hover = HoverMotion::new();
        let items = [item("first", 10., true), item("last", 74., true)];
        hover.update(
            gpui::point(px(20.), px(20.)),
            &items,
            HoverAxis::Vertical,
            HoverTarget::Containing,
        );
        let first_session = hover.snapshot().session;
        hover.update(
            gpui::point(px(20.), px(80.)),
            &items,
            HoverAxis::Vertical,
            HoverTarget::Containing,
        );
        assert_eq!(hover.snapshot().session, first_session);
        hover.clear();
        assert!(
            hover.snapshot().bounds.is_some(),
            "Keep the last rectangle while fading out"
        );
        hover.update(
            gpui::point(px(20.), px(20.)),
            &items,
            HoverAxis::Vertical,
            HoverTarget::Containing,
        );
        assert_eq!(hover.snapshot().session, first_session + 1);
    }

    #[test]
    fn streamed_hover_rows_preserve_overlap_ties_disabled_and_session_rules() {
        struct MeasuredRow {
            name: &'static str,
            y: f32,
            enabled: bool,
        }
        let rows = [
            MeasuredRow {
                name: "disabled",
                y: 10.,
                enabled: false,
            },
            MeasuredRow {
                name: "first",
                y: 10.,
                enabled: true,
            },
            MeasuredRow {
                name: "overlap",
                y: 10.,
                enabled: true,
            },
            MeasuredRow {
                name: "last",
                y: 74.,
                enabled: true,
            },
        ];
        let visits = std::cell::Cell::new(0);
        let mut hover = HoverMotion::new();
        let mut update = |y, target| {
            hover.update(
                gpui::point(px(20.), px(y)),
                rows.iter().map(|row| {
                    visits.set(visits.get() + 1);
                    item(row.name, row.y, row.enabled)
                }),
                HoverAxis::Vertical,
                target,
            )
        };
        assert!(update(20., HoverTarget::Containing));
        assert_eq!(visits.get(), 2, "Stop at the first enabled containing row");
        drop(update);
        assert_eq!(hover.snapshot().active, Some("first".into()));
        let session = hover.snapshot().session;
        assert!(!hover.update(
            gpui::point(px(20.), px(56.)),
            rows.iter().map(|row| item(row.name, row.y, row.enabled)),
            HoverAxis::Vertical,
            HoverTarget::Nearest,
        ));
        assert_eq!(
            hover.snapshot().active,
            Some("first".into()),
            "Equal-distance ties keep the first row"
        );
        assert_eq!(hover.snapshot().session, session);
        assert!(hover.update(
            gpui::point(px(20.), px(56.)),
            rows.iter().map(|row| item(row.name, row.y, row.enabled)),
            HoverAxis::Vertical,
            HoverTarget::Containing,
        ));
        assert!(hover.snapshot().active.is_none());
        assert_eq!(
            hover.target(),
            Some(&"first".into()),
            "Exit keeps the last rectangle's owner"
        );
        assert!(hover.update(
            gpui::point(px(20.), px(80.)),
            rows.iter().map(|row| item(row.name, row.y, row.enabled)),
            HoverAxis::Vertical,
            HoverTarget::Containing,
        ));
        assert_eq!(hover.snapshot().active, Some("last".into()));
        assert_eq!(hover.snapshot().session, session + 1);
    }

    #[test]
    fn explicit_nearest_mode_uses_current_measured_coordinates() {
        let mut hover = HoverMotion::new();
        let mut items = [item("first", 10., true), item("last", 74., true)];
        hover.update(
            gpui::point(px(20.), px(60.)),
            &items,
            HoverAxis::Vertical,
            HoverTarget::Nearest,
        );
        assert_eq!(hover.snapshot().active, Some("last".into()));
        items[1].bounds.origin.y = px(200.);
        hover.update(
            gpui::point(px(20.), px(60.)),
            &items,
            HoverAxis::Vertical,
            HoverTarget::Nearest,
        );
        assert_eq!(hover.snapshot().active, Some("first".into()));
    }
}

mod surface_context_regressions {
    use gpui::{
        AppContext, Context, Entity, IntoElement, ParentElement, Render, StyleRefinement, Styled,
        TestAppContext, Window, deferred, div, px,
    };
    use kinu_gallery::{
        component_catalog,
        theme::{Theme, ThemePalette},
        ui::utils::presentation::SurfaceLevel,
    };
    use std::{cell::RefCell, rc::Rc, sync::Arc};

    #[test]
    fn elevation_uses_the_bounded_eight_step_ladder() {
        assert_eq!(SurfaceLevel::One.elevated(2), SurfaceLevel::Three);
        assert_eq!(SurfaceLevel::Five.elevated(2), SurfaceLevel::Seven);
        assert_eq!(SurfaceLevel::Seven.elevated(2), SurfaceLevel::Eight);
        assert_eq!(SurfaceLevel::Eight.elevated(u8::MAX), SurfaceLevel::Eight);
    }

    #[derive(Clone)]
    struct Observation {
        name: &'static str,
        level: SurfaceLevel,
        theme: Theme,
        motion: Arc<kinu_gallery::theme::MotionSettings>,
        components: Arc<kinu_gallery::theme::ComponentSettings>,
    }
    struct Probe {
        name: &'static str,
        observations: Rc<RefCell<Vec<Observation>>>,
    }
    impl Render for Probe {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let palette = ThemePalette::current(cx);
            self.observations.borrow_mut().push(Observation {
                name: self.name,
                level: SurfaceLevel::current(window),
                theme: Theme::current(window, cx),
                motion: palette.motion.as_ref().expect("Installed motion").clone(),
                components: palette.components.as_ref().expect("Installed Flow").clone(),
            });
            div().w(px(80.)).h(px(20.))
        }
    }
    struct Host {
        level: SurfaceLevel,
        cached: Entity<Probe>,
        delayed: Entity<Probe>,
        sibling: Entity<Probe>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(320.))
                .h(px(200.))
                .flex()
                .flex_col()
                .child(
                    self.level.scope(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                self.cached
                                    .clone()
                                    .cached(StyleRefinement::default().w(px(80.)).h(px(20.))),
                            )
                            .child(deferred(self.delayed.clone())),
                    ),
                )
                .child(self.sibling.clone())
        }
    }

    #[gpui::test]
    fn surface_scopes_refresh_cached_and_deferred_children_without_changing_the_palette(
        cx: &mut TestAppContext,
    ) {
        cx.update(crate::verification::install_theme);
        let observations = Rc::new(RefCell::new(Vec::new()));
        let (host, cx) = cx.add_window_view(|_, cx| Host {
            level: SurfaceLevel::Five,
            cached: cx.new(|_| Probe {
                name: "cached",
                observations: observations.clone(),
            }),
            delayed: cx.new(|_| Probe {
                name: "deferred",
                observations: observations.clone(),
            }),
            sibling: cx.new(|_| Probe {
                name: "sibling",
                observations: observations.clone(),
            }),
        });
        for index in [0, 6] {
            let palette = component_catalog::palette(index);
            let expected = palette.light.clone();
            let motion = palette.motion.as_ref().expect("Preset motion").clone();
            let flow = palette.components.as_ref().expect("Preset Flow").clone();
            cx.update(|window, cx| {
                palette.apply(cx);
                window.draw(cx).clear(cx);
            });
            for level in [SurfaceLevel::Five, SurfaceLevel::Seven] {
                host.update(cx, |host, cx| {
                    host.level = level;
                    cx.notify();
                });
                crate::verification::draw(cx);
                let observations = observations.borrow();
                for name in ["cached", "deferred", "sibling"] {
                    let item = observations
                        .iter()
                        .rev()
                        .find(|item| item.name == name)
                        .expect("Rendered observation");
                    assert_eq!(
                        item.level,
                        if name == "sibling" {
                            SurfaceLevel::One
                        } else {
                            level
                        }
                    );
                    assert_eq!(item.theme, expected);
                    assert!(Arc::ptr_eq(&item.motion, &motion));
                    assert!(Arc::ptr_eq(&item.components, &flow));
                }
            }
        }
    }
}
