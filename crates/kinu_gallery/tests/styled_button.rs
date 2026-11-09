use gpui::{
    Context, IntoElement, Modifiers, Render, TestAppContext, Window, div, point, prelude::*, px,
    rgb,
};
use kinu_gallery::{
    styled_button::{Button, ButtonSize, ButtonVariant},
    theme::Theme,
};
use kinu_ui::ColorScheme;
use std::{cell::Cell, rc::Rc};

struct Example {
    variant: ButtonVariant,
    disabled: bool,
    activations: Rc<Cell<usize>>,
}
impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let activations = self.activations.clone();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                Button::new("action")
                    .variant(self.variant)
                    .accessibility_label("Save")
                    .child("Save")
                    .disabled(self.disabled)
                    .on_click(move |_, _, _| activations.set(activations.get() + 1)),
            )
    }
}
fn install_theme(cx: &mut TestAppContext) {
    cx.update(|cx| {
        kinu_gallery::theme::install(cx).expect("Valid bundled theme");
        ColorScheme::set_override(Some(ColorScheme::Light), cx);
    });
}
fn draw(cx: &mut gpui::VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}
fn border(cx: &mut gpui::VisualTestContext) -> gpui::Quad {
    cx.update(|w, _| {
        w.painted_quads()
            .into_iter()
            .find(|q| q.border_widths.top.0 == w.scale_factor())
            .expect("styled button border")
    })
}
#[gpui::test]
fn variants_use_owned_semantic_tokens_in_both_environments(cx: &mut TestAppContext) {
    install_theme(cx);
    let (view, cx) = cx.add_window_view(|_, _| Example {
        variant: ButtonVariant::Default,
        disabled: false,
        activations: Rc::new(Cell::new(0)),
    });
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let theme = match scheme {
            ColorScheme::Light => kinu_gallery::component_catalog::palette(0).light,
            ColorScheme::Dark => kinu_gallery::component_catalog::palette(0).dark,
        };
        for (variant, surface, edge) in [
            (
                ButtonVariant::Default,
                theme.primary.into(),
                gpui::transparent_black(),
            ),
            (
                ButtonVariant::Destructive,
                theme.destructive.opacity(if scheme == ColorScheme::Dark {
                    0.2
                } else {
                    0.1
                }),
                gpui::transparent_black(),
            ),
            (
                ButtonVariant::Outline,
                if scheme == ColorScheme::Dark {
                    theme.input.opacity(0.3)
                } else {
                    theme.background.into()
                },
                if scheme == ColorScheme::Dark {
                    theme.input.into()
                } else {
                    theme.border.into()
                },
            ),
            (
                ButtonVariant::Secondary,
                theme.secondary.into(),
                gpui::transparent_black(),
            ),
            (
                ButtonVariant::Ghost,
                gpui::transparent_black(),
                gpui::transparent_black(),
            ),
            (
                ButtonVariant::Link,
                gpui::transparent_black(),
                gpui::transparent_black(),
            ),
        ] {
            view.update(cx, |v, cx| {
                v.variant = variant;
                ColorScheme::set_override(Some(scheme), cx);
                cx.notify();
            });
            cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
            draw(cx);
            cx.update(|w, _| {
                let quads = w.painted_quads();
                assert_eq!(
                    quads
                        .iter()
                        .any(|q| q.border_color == edge && q.border_widths.top.0 > 0.),
                    edge.a > 0.,
                    "{variant:?} / {scheme:?}"
                );
                if surface.a > 0. {
                    assert!(
                        quads
                            .iter()
                            .any(|q| q.background.as_solid() == Some(surface)),
                        "{variant:?} / {scheme:?}"
                    );
                } else {
                    assert!(
                        quads.is_empty(),
                        "transparent {variant:?} unexpectedly paints a surface"
                    );
                }
            });
        }
    }
}
#[gpui::test]
fn styled_control_keeps_primitive_activation_and_disabled_policy(cx: &mut TestAppContext) {
    install_theme(cx);
    let activations = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view(|_, _| Example {
        variant: ButtonVariant::Outline,
        disabled: false,
        activations: activations.clone(),
    });
    cx.update(|w, _| w.activate_window());
    draw(cx);
    let quad = border(cx);
    let scale = cx.update(|w, _| w.scale_factor());
    let center = point(
        px(quad.bounds.center().x.0 / scale),
        px(quad.bounds.center().y.0 / scale),
    );
    cx.simulate_click(center, Modifiers::default());
    draw(cx);
    assert!(cx.update(|w, cx| w.focused(cx).is_some()));
    cx.simulate_key_press("enter");
    draw(cx);
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(activations.get(), 3);
    view.update(cx, |v, cx| {
        v.disabled = true;
        cx.notify();
    });
    draw(cx);
    cx.simulate_click(center, Modifiers::default());
    cx.simulate_key_press("enter");
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(activations.get(), 3);
}
struct Custom;
impl Render for Custom {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                Button::new("custom")
                    .size(ButtonSize::Lg)
                    .h(px(52.))
                    .bg(rgb(0x123456))
                    .child("Custom"),
            )
    }
}
#[gpui::test]
fn application_style_overrides_are_applied_after_component_defaults(cx: &mut TestAppContext) {
    install_theme(cx);
    let (_, cx) = cx.add_window_view(|_, _| Custom);
    draw(cx);
    let quad = cx.update(|w, _| {
        w.painted_quads()
            .into_iter()
            .find(|q| q.background.as_solid() == Some(rgb(0x123456).into()))
            .expect("application background override")
    });
    let scale = cx.update(|w, _| w.scale_factor());
    assert_eq!(quad.bounds.size.height.0 / scale, 52.);
    assert!(cx.update(|w, _| {
        w.painted_quads().iter().any(|q| {
            q.bounds == quad.bounds && q.background.as_solid() == Some(rgb(0x123456).into())
        })
    }));
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn native_text_system() -> std::sync::Arc<dyn gpui::PlatformTextSystem> {
    #[cfg(target_os = "macos")]
    {
        std::sync::Arc::new(gpui_apple::AppleTextSystem::new())
    }
    #[cfg(target_os = "linux")]
    {
        std::sync::Arc::new(gpui_wgpu::CosmicTextSystem::new_without_system_fonts(
            "Inter",
        ))
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
macro_rules! bundled_fonts {
    ($(($name:literal, $folder:literal, $file:literal)),+ $(,)?) => {
        const BUNDLED_FAMILIES: [(&str, [&'static [u8]; 4]); 5] = [$(($name, [
            include_bytes!(concat!("../../../registry/assets/fonts/", $folder, "/static/", $file, "-400.ttf")),
            include_bytes!(concat!("../../../registry/assets/fonts/", $folder, "/static/", $file, "-500.ttf")),
            include_bytes!(concat!("../../../registry/assets/fonts/", $folder, "/static/", $file, "-600.ttf")),
            include_bytes!(concat!("../../../registry/assets/fonts/", $folder, "/static/", $file, "-700.ttf")),
        ])),+];
    };
}
#[cfg(any(target_os = "macos", target_os = "linux"))]
bundled_fonts!(
    ("Geist", "geist", "Geist"),
    ("Inter", "inter", "Inter"),
    ("Figtree", "figtree", "Figtree"),
    ("JetBrains Mono", "jetbrainsmono", "JetBrainsMono"),
    ("Noto Sans", "notosans", "NotoSans"),
);

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn bundled_native_text_system() -> std::sync::Arc<dyn gpui::PlatformTextSystem> {
    let bytes = BUNDLED_FAMILIES
        .iter()
        .flat_map(|(_, faces)| faces.iter().map(|bytes| std::borrow::Cow::Borrowed(*bytes)))
        .collect();
    let system = native_text_system();
    system
        .add_fonts(bytes)
        .expect("Bundled static fonts must load in the native text system");
    system
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn bundled_fonts_resolve_real_regular_medium_and_semibold_faces() {
    let system = bundled_native_text_system();
    let names = system.all_font_names();
    let mut problems = Vec::new();
    for (family, _) in BUNDLED_FAMILIES {
        if !names.iter().any(|name| name == family) {
            problems.push(format!("Missing bundled family {family}"));
            continue;
        }
        let ids = [
            gpui::FontWeight::NORMAL,
            gpui::FontWeight::MEDIUM,
            gpui::FontWeight::SEMIBOLD,
            gpui::FontWeight::BOLD,
        ]
        .map(|weight| {
            let mut font = gpui::font(family);
            font.weight = weight;
            system
                .font_id(&font)
                .unwrap_or_else(|error| panic!("{family} {weight:?}: {error:#}"))
        });
        if ids
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != ids.len()
        {
            problems.push(format!(
                "{family}: weights 400, 500, 600, 700 share a face: {ids:?}"
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn native_text_shaping_preserves_case_mapping_and_tracking() {
    let platform = bundled_native_text_system();
    let system = gpui::WindowTextSystem::new(std::sync::Arc::new(gpui::TextSystem::new(platform)));
    for text in ["Save", "straße", "ǰ"] {
        let mut upper = gpui::TextStyle::default().to_run(text.len());
        upper.font = gpui::font("Inter");
        upper.text_transform = gpui::TextTransform::Uppercase;
        upper.letter_spacing = px(1.2);
        let displayed = text.to_uppercase();
        let reference = gpui::TextRun {
            len: displayed.len(),
            text_transform: gpui::TextTransform::None,
            ..upper.clone()
        };
        let layout = system.layout_line(text, px(14.), &[upper], None);
        let expected = system.layout_line(&displayed, px(14.), &[reference], None);
        assert_eq!(layout.width, expected.width, "{text}");
        assert_eq!(layout.len, text.len());
        assert_eq!(
            layout
                .runs
                .iter()
                .flat_map(|r| &r.glyphs)
                .map(|g| (g.id, g.position))
                .collect::<Vec<_>>(),
            expected
                .runs
                .iter()
                .flat_map(|r| &r.glyphs)
                .map(|g| (g.id, g.position))
                .collect::<Vec<_>>()
        );
        assert!(
            layout
                .runs
                .iter()
                .flat_map(|r| &r.glyphs)
                .all(|g| text.is_char_boundary(g.index))
        );
    }
    let mut run = gpui::TextStyle::default().to_run(4);
    run.font = gpui::font("Inter");
    let plain = system.layout_line("SAVE", px(14.), &[run.clone()], None);
    run.letter_spacing = px(1.2);
    let tracked = system.layout_line("SAVE", px(14.), &[run], None);
    assert!((f32::from(tracked.width) - f32::from(plain.width) - 3.6).abs() < 0.0001);
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn native_renderer() -> anyhow::Result<Box<dyn gpui::PlatformHeadlessRenderer>> {
    #[cfg(target_os = "macos")]
    {
        Ok(Box::new(
            gpui_apple::metal_renderer::MetalHeadlessRenderer::new(),
        ))
    }
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(gpui_wgpu::WgpuHeadlessRenderer::new()?))
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn native_padding_clip_preserves_border_transparency_and_gradient_position() -> anyhow::Result<()> {
    use gpui::{
        Background, BackgroundClip, Bounds, ContentMask, Corners, Edges, Quad, ScaledPixels, Scene,
        linear_color_stop, linear_gradient, size,
    };
    let mut renderer = native_renderer()?;
    let backgrounds: [Background; 2] = [
        gpui::white().into(),
        linear_gradient(
            90.,
            linear_color_stop(gpui::red(), 0.),
            linear_color_stop(gpui::blue(), 1.),
        )
        .into(),
    ];
    for background in backgrounds {
        let bounds = Bounds::new(
            point(ScaledPixels::from(0.), ScaledPixels::from(0.)),
            size(ScaledPixels::from(80.), ScaledPixels::from(40.)),
        );
        let mut scene = Scene::default();
        scene.insert_primitive(Quad {
            bounds,
            content_mask: ContentMask { bounds },
            background: gpui::blue().into(),
            ..Quad::default()
        });
        let clipped = Quad {
            bounds: Bounds::new(
                point(ScaledPixels::from(4.), ScaledPixels::from(4.)),
                size(ScaledPixels::from(32.), ScaledPixels::from(32.)),
            ),
            content_mask: ContentMask { bounds },
            background,
            border_color: gpui::transparent_black(),
            border_widths: Edges::all(ScaledPixels::from(4.)),
            corner_radii: Corners::all(ScaledPixels::from(8.)),
            background_clip: BackgroundClip::PaddingBox,
            ..Quad::default()
        };
        scene.insert_primitive(clipped);
        scene.insert_primitive(Quad {
            bounds: Bounds::new(
                point(ScaledPixels::from(44.), ScaledPixels::from(4.)),
                clipped.bounds.size,
            ),
            background_clip: BackgroundClip::BorderBox,
            ..clipped
        });
        scene.finish();
        let image = renderer.render_scene_to_image(
            &scene,
            size(gpui::DevicePixels::from(80), gpui::DevicePixels::from(40)),
        )?;
        for (x, y) in [(20, 5), (5, 20)] {
            let actual = image.get_pixel(x, y).0;
            assert!(
                actual
                    .into_iter()
                    .zip([0_u8, 0, 255, 255])
                    .all(|(a, b)| a.abs_diff(b) <= 3),
                "border ({x}, {y}): {actual:?}"
            );
        }
        for x in [8, 12, 20, 30] {
            let clipped = image.get_pixel(x, 20).0;
            let ordinary = image.get_pixel(x + 40, 20).0;
            assert!(
                clipped
                    .into_iter()
                    .zip(ordinary)
                    .all(|(a, b)| a.abs_diff(b) <= 3),
                "gradient origin changed at {x}: {clipped:?} != {ordinary:?}"
            );
        }
    }
    Ok(())
}

fn semantic_colors(theme: &Theme) -> [(&'static str, kinu_gallery::theme::ThemeColor); 31] {
    [
        ("background", theme.background),
        ("foreground", theme.foreground),
        ("card", theme.card),
        ("card-foreground", theme.card_foreground),
        ("popover", theme.popover),
        ("popover-foreground", theme.popover_foreground),
        ("primary", theme.primary),
        ("primary-foreground", theme.primary_foreground),
        ("secondary", theme.secondary),
        ("secondary-foreground", theme.secondary_foreground),
        ("muted", theme.muted),
        ("muted-foreground", theme.muted_foreground),
        ("accent", theme.accent),
        ("accent-foreground", theme.accent_foreground),
        ("destructive", theme.destructive),
        ("border", theme.border),
        ("input", theme.input),
        ("ring", theme.ring),
        ("chart-1", theme.chart_1),
        ("chart-2", theme.chart_2),
        ("chart-3", theme.chart_3),
        ("chart-4", theme.chart_4),
        ("chart-5", theme.chart_5),
        ("sidebar", theme.sidebar),
        ("sidebar-foreground", theme.sidebar_foreground),
        ("sidebar-primary", theme.sidebar_primary),
        (
            "sidebar-primary-foreground",
            theme.sidebar_primary_foreground,
        ),
        ("sidebar-accent", theme.sidebar_accent),
        ("sidebar-accent-foreground", theme.sidebar_accent_foreground),
        ("sidebar-border", theme.sidebar_border),
        ("sidebar-ring", theme.sidebar_ring),
    ]
}
#[test]
fn palette_radius_steps_stay_on_the_theme_scale() {
    let theme = kinu_gallery::component_catalog::palette(0).light;
    assert_eq!(theme.radius_sm(), 6.);
    assert_eq!(theme.radius_md(), 8.);
    assert_eq!(theme.radius_4xl(), 26.);
}

struct LinkExample {
    clicks: Rc<Cell<usize>>,
}
impl Render for LinkExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        gpui::Link::new("navigation", "https://example.com/login")
            .size(px(80.))
            .child("Login")
            .on_click(move |_, window, _| {
                clicks.set(clicks.get() + 1);
                window.prevent_default();
            })
    }
}
#[gpui::test]
fn native_link_activates_with_enter_but_not_space(cx: &mut TestAppContext) {
    install_theme(cx);
    let clicks = Rc::new(Cell::new(0));
    let (_, cx) = cx.add_window_view(|_, _| LinkExample {
        clicks: clicks.clone(),
    });
    draw(cx);
    cx.update(|w, cx| {
        w.activate_window();
        w.focus_next(cx);
    });
    draw(cx);
    assert!(cx.update(|w, cx| w.focused(cx).is_some()));
    cx.simulate_key_press("space");
    draw(cx);
    assert_eq!(clicks.get(), 0);
    cx.simulate_key_press("enter");
    draw(cx);
    assert_eq!(clicks.get(), 1);
}

struct PressedExample {
    popup: bool,
    invalid: bool,
    expanded: bool,
}
impl Render for PressedExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p(px(20.)).child(
            Button::new("press")
                .w(px(120.))
                .variant(ButtonVariant::Outline)
                .invalid(self.invalid)
                .expanded(self.expanded)
                .has_popup(self.popup.then_some(gpui::accesskit::HasPopup::Menu))
                .child("Open"),
        )
    }
}
#[gpui::test]
fn active_translation_popup_exception_invalid_and_expanded_are_drawn(cx: &mut TestAppContext) {
    install_theme(cx);
    let (view, cx) = cx.add_window_view(|_, _| PressedExample {
        popup: false,
        invalid: false,
        expanded: false,
    });
    cx.update(|w, _| w.activate_window());
    draw(cx);
    let initial = border(cx);
    let scale = cx.update(|w, _| w.scale_factor());
    let center = point(
        px(initial.bounds.center().x.0 / scale),
        px(initial.bounds.center().y.0 / scale),
    );
    cx.simulate_mouse_down(center, gpui::MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(
        border(cx).bounds.origin.y.0,
        initial.bounds.origin.y.0 + scale
    );
    cx.simulate_mouse_up(center, gpui::MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(border(cx).bounds.origin.y, initial.bounds.origin.y);
    view.update(cx, |v, cx| {
        v.popup = true;
        cx.notify();
    });
    draw(cx);
    cx.simulate_mouse_down(center, gpui::MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(border(cx).bounds.origin.y, initial.bounds.origin.y);
    cx.simulate_mouse_up(center, gpui::MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
    view.update(cx, |v, cx| {
        v.expanded = true;
        cx.notify();
    });
    draw(cx);
    assert!(cx.update(|w, _| {
        w.painted_quads().iter().any(|q| {
            q.background.as_solid()
                == Some(
                    kinu_gallery::component_catalog::palette(0)
                        .light
                        .muted
                        .into(),
                )
        })
    }));
    view.update(cx, |v, cx| {
        v.invalid = true;
        cx.notify();
    });
    draw(cx);
    assert!(cx.update(|w, _| {
        w.painted_quads().iter().any(|q| {
            q.border_color
                == kinu_gallery::component_catalog::palette(0)
                    .light
                    .destructive
                    .into()
        })
    }));
}

#[test]
fn editing_owned_theme_tokens_also_updates_derived_hover() {
    let secondary = gpui::Oklcha::new(0.65, 0.12, 210., 1.);
    let foreground = gpui::Oklcha::new(0.25, 0.08, 50., 1.);
    let mut theme = kinu_gallery::component_catalog::palette(0).light;
    theme.secondary = secondary.into();
    theme.foreground = foreground.into();
    let expected: gpui::Hsla = secondary.mix(foreground, 0.05).into();
    assert_eq!(
        theme.secondary_hover(),
        expected,
        "Editing the user-owned tokens must update every derived color without editing a second copy"
    );
}

struct FocusGroup;
impl Render for FocusGroup {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p(px(20.)).child(
            kinu_gallery::button_group::ButtonGroup::new("group")
                .child(
                    Button::new("first")
                        .variant(ButtonVariant::Outline)
                        .child("First"),
                )
                .child(Button::new("second").bg(rgb(0x224466)).child("Second"))
                .child(
                    div()
                        .debug_selector(|| "disabled-group-button".into())
                        .child(
                            Button::new("disabled-group")
                                .disabled(true)
                                .child("Disabled"),
                        ),
                ),
        )
    }
}
#[gpui::test]
fn group_focus_ring_paints_above_adjacent_button(cx: &mut TestAppContext) {
    install_theme(cx);
    let (_, cx) = cx.add_window_view(|_, _| FocusGroup);
    draw(cx);
    cx.simulate_key_press("tab");
    cx.update(|w, cx| {
        w.activate_window();
        w.focus_next(cx);
    });
    draw(cx);
    cx.update(|w, _| {
        let quads = w.painted_quads();
        let ring = quads
            .iter()
            .rposition(|q| {
                q.border_color
                    == kinu_gallery::component_catalog::palette(0)
                        .light
                        .ring
                        .opacity(0.5)
            })
            .expect("Focused outline");
        let neighbor = quads
            .iter()
            .position(|q| q.background.as_solid() == Some(rgb(0x224466).into()))
            .expect("Neighbor surface");
        assert!(
            ring > neighbor,
            "A later neighbor must not cover the focused outline"
        );
    });
}

#[gpui::test]
fn disabled_group_button_does_not_focus_its_wrapper(cx: &mut TestAppContext) {
    install_theme(cx);
    let (_, cx) = cx.add_window_view(|_, _| FocusGroup);
    draw(cx);
    let focused = cx.update(|window, cx| {
        window.activate_window();
        window.focus_next(cx);
        window
            .focused(cx)
            .expect("First enabled button receives focus")
    });
    let disabled = cx
        .debug_bounds("disabled-group-button")
        .expect("Disabled group child");
    cx.simulate_click(disabled.center(), Modifiers::default());
    draw(cx);
    assert!(
        cx.update(|window, _| focused.is_focused(window)),
        "Clicking a disabled child must not move focus to its group wrapper"
    );
}

struct ThemeFontProbe {
    seen: Rc<std::cell::RefCell<Vec<(String, gpui::Pixels)>>>,
}
impl Render for ThemeFontProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let seen = self.seen.clone();
        div().line_height(gpui::relative(2.)).child(
            Button::new("font").size(ButtonSize::Sm).child(
                gpui::canvas(
                    move |_, w, _| {
                        seen.borrow_mut()
                            .push((w.text_style().font_family.to_string(), w.line_height()))
                    },
                    |_, _, _, _| {},
                )
                .size(px(1.)),
            ),
        )
    }
}
#[gpui::test]
fn edited_theme_font_and_parent_line_height_reach_button_content(cx: &mut TestAppContext) {
    install_theme(cx);
    let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view(|_, _| ThemeFontProbe { seen: seen.clone() });
    for family in ["Inter", "Figtree"] {
        cx.update(|_, cx| {
            kinu_gallery::component_catalog::palette(0)
                .with_font_sans(family)
                .apply(cx);
        });
        draw(cx);
        let (actual, line) = seen.borrow().last().unwrap().clone();
        assert_eq!(actual, family);
        assert!(
            line == px(26.),
            "Inherited 2.0 line-height is rounded by GPUI: {line:?}"
        );
    }
}

struct SpinnerProbe {
    size: ButtonSize,
    seen: Rc<Cell<gpui::Size<gpui::Pixels>>>,
}
impl Render for SpinnerProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let seen = self.seen.clone();
        let spinner = div()
            .flex()
            .on_children_prepainted(move |bounds, _, _| seen.set(bounds[0].size))
            .child(kinu_gallery::spinner::Spinner::new("spinner"));
        div().child(
            Button::new("spin")
                .size(self.size)
                .child("Downloading")
                .icon_end(spinner)
                .icon_spacing(kinu_gallery::button::IconSpacing::InlineStart),
        )
    }
}
#[gpui::test]
fn spinner_retains_its_explicit_sixteen_pixel_size_inside_buttons(cx: &mut TestAppContext) {
    install_theme(cx);
    let seen = Rc::new(Cell::new(gpui::size(px(0.), px(0.))));
    let (view, cx) = cx.add_window_view(|_, _| SpinnerProbe {
        size: ButtonSize::Xs,
        seen: seen.clone(),
    });
    for (style, size) in [
        (0, ButtonSize::Xs),
        (0, ButtonSize::Sm),
        (6, ButtonSize::Default),
    ] {
        view.update(cx, |v, cx| {
            kinu_gallery::component_catalog::select_style(style, cx);
            v.size = size;
            cx.notify();
        });
        draw(cx);
        assert_eq!(seen.get(), gpui::size(px(16.), px(16.)));
    }
}

#[test]
fn toml_palettes_preserve_all_pre_migration_oklch_components() {
    #[derive(serde::Deserialize)]
    struct Row {
        color: String,
        scheme: String,
        tokens: std::collections::BTreeMap<String, [f64; 4]>,
    }
    #[derive(serde::Deserialize)]
    struct Reference {
        rows: Vec<Row>,
    }
    let reference: Reference =
        serde_json::from_str(include_str!("fixtures/theme-before-toml.json")).unwrap();
    assert_eq!(reference.rows.len(), 14);
    for row in reference.rows {
        let index = kinu_gallery::component_catalog::COLOR_NAMES
            .iter()
            .position(|name| *name == row.color)
            .unwrap();
        let palette = kinu_gallery::component_catalog::palette(index);
        let theme = match row.scheme.as_str() {
            "light" => palette.light,
            "dark" => palette.dark,
            _ => panic!("Unknown scheme"),
        };
        let actual = semantic_colors(&theme);
        assert_eq!(row.tokens.len(), actual.len());
        for (token, color) in actual {
            let components = color.0.components();
            assert_eq!(
                components,
                *row.tokens.get(token).unwrap(),
                "{}/{}/{}",
                row.color,
                row.scheme,
                token
            );
        }
    }
}
#[test]
fn theme_reader_reports_original_token_locations_without_defaults() {
    let source = include_str!("../../../registry/theme.toml");
    let bad = source.replacen("oklch(1 0 0)", "oklch(2 0 0)", 1);
    let line = bad
        .lines()
        .position(|line| line.contains("oklch(2 0 0)"))
        .unwrap()
        + 1;
    let error = kinu_gallery::theme::load(&bad, "consumer/theme.toml")
        .unwrap_err()
        .to_string();
    for expected in [
        format!("consumer/theme.toml:{line}:"),
        "table=light".into(),
        "background".into(),
        "oklch(2 0 0)".into(),
    ] {
        assert!(error.contains(&expected), "{error}");
    }
    let bad = format!("{source}\nbrand-surface = \"#123456\"\n");
    let error = kinu_gallery::theme::load(&bad, "consumer/theme.toml")
        .unwrap_err()
        .to_string();
    for expected in [
        "brand-surface",
        "table=dark",
        "#123456",
        "theme.rs",
        "Theme",
    ] {
        assert!(error.contains(expected), "{error}");
    }
    let missing = source
        .lines()
        .filter(|line| !line.starts_with("primary ="))
        .collect::<Vec<_>>()
        .join("\n");
    let error = kinu_gallery::theme::load(&missing, "consumer/theme.toml")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("primary") && error.contains("<missing>"),
        "{error}"
    );
    let bad = source.replacen("font-sans = \"Geist\"", "font-sans = 42", 1);
    let error = kinu_gallery::theme::load(&bad, "consumer/theme.toml")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("table=root") && error.contains("font-sans") && error.contains("42"),
        "{error}"
    );
    for radius in ["-1px", "NaNpx", "10%", "1e100px", "oops"] {
        let bad = source.replace("0.625rem", radius);
        let error = kinu_gallery::theme::load(&bad, "consumer/theme.toml")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(radius)
                && error.contains("radius")
                && error.contains("consumer/theme.toml:1:"),
            "{error}"
        );
    }
}

struct EmptyThemeView;
impl Render for EmptyThemeView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
#[gpui::test]
fn theme_lookup_requires_install_and_uses_replaced_global(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| EmptyThemeView);
    let error = cx.update(|window, cx| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Theme::current(window, cx)))
    });
    let error = error.expect_err("No implicit theme is permitted");
    let message = error
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| error.downcast_ref::<String>().cloned())
        .unwrap();
    assert!(message.contains("theme::install"), "{message}");
    cx.update(|window, cx| {
        kinu_gallery::theme::install(cx).unwrap();
        let palette = kinu_gallery::component_catalog::palette(1);
        palette.clone().apply(cx);
        ColorScheme::set_override(Some(ColorScheme::Dark), cx);
        assert_eq!(Theme::current(window, cx), palette.dark);
        ColorScheme::set_override(Some(ColorScheme::Light), cx);
        assert_eq!(Theme::current(window, cx), palette.light);
    });
}

struct CachedThemeButton {
    child: gpui::Entity<Example>,
}
impl Render for CachedThemeButton {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.child.clone().cached(gpui::StyleRefinement::default())
    }
}
#[gpui::test]
fn replacing_global_palette_refreshes_cached_button_without_view_notification(
    cx: &mut TestAppContext,
) {
    install_theme(cx);
    let (_, cx) = cx.add_window_view(|_, cx| CachedThemeButton {
        child: cx.new(|_| Example {
            variant: ButtonVariant::Default,
            disabled: false,
            activations: Rc::new(Cell::new(0)),
        }),
    });
    draw(cx);
    let original = border(cx).background.as_solid().unwrap();
    let palette = kinu_gallery::component_catalog::palette(1);
    let expected: gpui::Hsla = palette.light.primary.into();
    assert_ne!(original, expected, "The replacement must visibly differ");
    cx.update(|_, cx| palette.apply(cx));
    cx.run_until_parked();
    assert_eq!(border(cx).background.as_solid(), Some(expected));
}

#[gpui::test]
fn gallery_style_selection_refreshes_cached_geometry_without_a_distributed_global(
    cx: &mut TestAppContext,
) {
    install_theme(cx);
    let (_, cx) = cx.add_window_view(|_, cx| CachedThemeButton {
        child: cx.new(|_| Example {
            variant: ButtonVariant::Default,
            disabled: false,
            activations: Rc::new(Cell::new(0)),
        }),
    });
    draw(cx);
    let initial = border(cx).bounds.size.height.0;
    cx.update(|_, cx| kinu_gallery::component_catalog::select_style(1, cx));
    cx.run_until_parked();
    let expected = cx.update(|w, _| 36.0 * w.scale_factor());
    assert_ne!(initial, expected);
    assert_eq!(border(cx).bounds.size.height.0, expected);
    let template = include_str!("../../../registry/button.rs");
    for removed in [
        "ButtonStyle",
        "ButtonMetrics",
        "fn index(",
        "SelectedButtonStyle",
        "metrics[",
    ] {
        assert!(!template.contains(removed), "{removed}");
    }
}

#[gpui::test]
fn named_size_branches_preserve_every_preset_dimension_and_icon_size(cx: &mut TestAppContext) {
    #[derive(serde::Deserialize)]
    struct Preset {
        metrics: Vec<Metrics>,
    }
    #[derive(serde::Deserialize)]
    struct Metrics {
        height: f32,
        gap: f32,
        padding: f32,
        font_size: f32,
        line_height: Option<f32>,
        icon_size: f32,
        radius_factor: f32,
        radius_cap: f32,
    }
    let reference: std::collections::BTreeMap<String, Preset> =
        serde_json::from_str(include_str!("fixtures/button-style-baseline.json")).unwrap();
    install_theme(cx);
    let (_, cx) = cx.add_window_view(|_, _| Example {
        variant: ButtonVariant::Default,
        disabled: false,
        activations: Rc::new(Cell::new(0)),
    });
    let sizes = [
        ButtonSize::Default,
        ButtonSize::Xs,
        ButtonSize::Sm,
        ButtonSize::Lg,
        ButtonSize::Icon,
        ButtonSize::IconXs,
        ButtonSize::IconSm,
        ButtonSize::IconLg,
    ];
    for (style, name) in kinu_gallery::component_catalog::STYLE_NAMES
        .iter()
        .enumerate()
    {
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            cx.update(|window, cx| {
                kinu_gallery::component_catalog::select_style(style, cx);
                ColorScheme::set_override(Some(scheme), cx);
                let theme = Theme::current(window, cx);
                for (index, size) in sizes.iter().enumerate() {
                    let m = &reference[*name].metrics[index];
                    let actual = kinu_gallery::button::button_variants(
                        ButtonVariant::Default,
                        *size,
                        window,
                        cx,
                    );
                    let mut expected = gpui::StyleRefinement::default()
                        .h(px(m.height))
                        .gap(px(m.gap))
                        .px(px(m.padding))
                        .text_size(px(m.font_size))
                        .rounded(px((theme.radius * m.radius_factor).min(m.radius_cap)));
                    if let Some(line) = m.line_height {
                        expected = expected.line_height(gpui::relative(line));
                    }
                    if matches!(
                        size,
                        ButtonSize::Icon
                            | ButtonSize::IconXs
                            | ButtonSize::IconSm
                            | ButtonSize::IconLg
                    ) {
                        expected = expected.w(px(m.height));
                    }
                    assert_eq!(actual.base.size, expected.size, "{name}/{size:?}");
                    assert_eq!(actual.base.gap, expected.gap, "{name}/{size:?}");
                    assert_eq!(
                        actual.base.corner_radii, expected.corner_radii,
                        "{name}/{size:?}"
                    );
                    assert_eq!(actual.base.padding, expected.padding, "{name}/{size:?}");
                    assert_eq!(
                        actual.base.text.font_size, expected.text.font_size,
                        "{name}/{size:?}"
                    );
                    assert_eq!(
                        actual.base.text.line_height, expected.text.line_height,
                        "{name}/{size:?}"
                    );
                    assert_eq!(actual.icon_size, m.icon_size, "{name}/{size:?}");
                }
            });
        }
    }
}
