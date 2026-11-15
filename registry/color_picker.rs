use crate::theme::Theme;
use crate::ui::components::{
    dropdown::{DropdownStyle, present_dropdown_menu},
    slider::{CompactSliderPresentation, present_compact_slider},
};
use crate::ui::utils::{
    presentation::{ThemeScheme, Shape, SurfaceLevel, TextRole, ComponentTheme, nested_radius},
};
use crate::ui::icon::{Icon, IconName};
use gpui::{
    AnyElement, App, BoxShadow, CursorStyle, Div, ElementId, IntoElement, ParentElement,
    StyleRefinement, Styled, Window, checkerboard, div, hsla, linear_color_stop, linear_gradient,
    prelude::*, px, relative,
};
pub use kinu_ui::{
    ColorFormat, ColorPickerChange, ColorPickerChannel, ColorPickerSwatch, ColorPickerValue,
};
use kinu_ui::{
    ColorPicker, ColorPickerPresentation, ColorScheme, NumberFieldInput,
    Slider, TextInputAppearance,
};
use std::rc::Rc;

#[derive(Clone)]
pub struct ColorPickerStyle {
    pub tokens: ComponentTheme,
    pub surface: SurfaceLevel,
}
impl ColorPickerStyle {
    /// Reads presentation settings from the application's shared theme.
    pub fn current(surface: SurfaceLevel, cx: &gpui::App) -> Self {
        Self::new(ComponentTheme::current(cx), surface)
    }
    pub fn new(tokens: ComponentTheme, surface: SurfaceLevel) -> Self {
        Self { tokens, surface }
    }
}
fn scheme(window: &Window, cx: &App) -> ThemeScheme {
    if ColorScheme::current(window, cx) == ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    }
}
fn thumb_radius(tokens: &ComponentTheme) -> f32 {
    if tokens.shape == Shape::Sharp {
        0.
    } else {
        9.
    }
}
fn picker_plane(
    mut plane: Div,
    facts: &kinu_ui::ColorPlaneFacts,
    tokens: &ComponentTheme,
    accent: gpui::Hsla,
) -> Div {
    let radius = nested_radius(tokens.shape.radii(tokens).container, 12., 0.);
    let hue = hsla((facts.value.hue() / 360.) as f32, 1., 0.5, 1.);
    let white = hsla(0., 0., 1., 1.);
    let black = hsla(0., 0., 0., 1.);
    plane = plane
        .w_full()
        .h(px(156.))
        .cursor(CursorStyle::None)
        .when(facts.focused, |plane| {
            plane.outline_width(px(2.)).outline_color(accent)
        })
        .rounded(px(radius))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .overflow_hidden()
                .pointer_events(false)
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(white, 0.),
                    linear_color_stop(hue, 1.),
                ))
                .child(div().absolute().inset_0().bg(linear_gradient(
                    0.,
                    linear_color_stop(black, 0.),
                    linear_color_stop(hsla(0., 0., 0., 0.), 1.),
                ))),
        )
        .child(
            div()
                .absolute()
                .size(px(18.))
                .rounded(px(thumb_radius(tokens)))
                .left(relative(facts.value.saturation() as f32))
                .top(relative((1. - facts.value.value()) as f32))
                .translate_x(px(-9.))
                .translate_y(px(-9.))
                .border_1()
                .border_color(white)
                .shadow(vec![
                    BoxShadow::new(px(0.), px(0.), black).spread_radius(px(1.)),
                ])
                .bg(facts
                    .value
                    .with_alpha(1.)
                    .expect("Opaque alpha is valid")
                    .rgba())
                .pointer_events(false),
        );
    if !facts.dragging
        && let Some(position) = facts.hover_position
    {
        plane = plane.child(
            div()
                .absolute()
                .size(px(18.))
                .rounded(px(thumb_radius(tokens)))
                .left(relative(position.x))
                .top(relative(position.y))
                .translate_x(px(-9.))
                .translate_y(px(-9.))
                .border_2()
                .border_color(hsla(0., 0., 1., 0.55))
                .shadow(vec![
                    BoxShadow::new(px(0.), px(0.), hsla(0., 0., 0., 0.2)).spread_radius(px(1.)),
                ])
                .pointer_events(false),
        );
    }
    plane
}
fn hue_background() -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .children((0..6).map(|index| {
            div().flex_1().h_full().bg(linear_gradient(
                90.,
                linear_color_stop(hsla(index as f32 / 6., 1., 0.5, 1.), 0.),
                linear_color_stop(hsla((index + 1) as f32 / 6., 1., 0.5, 1.), 1.),
            ))
        }))
        .pointer_events(false)
}
fn alpha_background(value: ColorPickerValue, tokens: &ComponentTheme, scheme: ThemeScheme) -> Div {
    let mut opaque = value.rgba();
    opaque.a = 1.;
    let mut transparent = opaque;
    transparent.a = 0.;
    let colors = tokens.extras(scheme);
    div()
        .absolute()
        .inset_0()
        .bg(colors.checker_b)
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(checkerboard(colors.checker_a, 4.)),
        )
        .child(div().absolute().inset_0().bg(linear_gradient(
            90.,
            linear_color_stop(transparent, 0.),
            linear_color_stop(opaque, 0.98),
        )))
        .pointer_events(false)
}
fn rail(
    slider: Slider,
    id: ElementId,
    background: impl Fn() -> Div + 'static,
    color: gpui::Hsla,
    tokens: &ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    present_compact_slider(
        slider.thumb_alignment(kinu_ui::SliderThumbAlignment::Edge),
        id,
        CompactSliderPresentation::new(tokens.clone())
            .track_style(StyleRefinement::default().border_0())
            .track(move |track| track.child(background()))
            .thumb(move |thumb| {
                thumb
                    .bg(color)
                    .border_1()
                    .border_color(hsla(0., 0., 1., 0.9))
                    .shadow(vec![
                        BoxShadow::new(px(0.), px(0.), hsla(0., 0., 0., 0.3)).spread_radius(px(1.)),
                    ])
            }),
        window,
        cx,
    )
}

fn control_style(tokens: &ComponentTheme, window: &Window, cx: &App) -> StyleRefinement {
    let colors = tokens.extras(scheme(window, cx));
    let metrics = TextRole::Body.metrics(tokens.size, tokens);
    StyleRefinement::default()
        .flex()
        .items_center()
        .justify_center()
        .min_w_0()
        .h(px(tokens.size.metrics(tokens).control_height))
        .rounded(px(tokens.shape.radii(tokens).item))
        .text_color(gpui::Hsla::from(colors.muted_foreground))
        .text_size(px(metrics.size))
        .line_height(px(metrics.line_height))
        .font_weight(tokens.typography.normal.weight)
        .font_variations(tokens.typography.normal.variations())
}
/// Decorates the native controlled panel; all color edits, drafts, input, focus and AX stay native.
pub fn color_picker(
    id: impl Into<ElementId>,
    value: ColorPickerValue,
    format: ColorFormat,
    format_open: bool,
    style: ColorPickerStyle,
    window: &Window,
    cx: &App,
) -> ColorPicker {
    let id = id.into();
    let tokens = style.tokens.clone();
    let colors = tokens.extras(scheme(window, cx));
    let surface = match style.surface {
        SurfaceLevel::One | SurfaceLevel::Two => SurfaceLevel::Three,
        surface => surface,
    };
    let root = StyleRefinement::default()
        .w(px(280.))
        .p(px(12.))
        .gap(px(8.))
        .rounded(px(tokens.shape.radii(&tokens).container))
        .bg(surface.color(scheme(window, cx), &tokens))
        .shadow(SurfaceLevel::One.shadows(scheme(window, cx), &tokens))
        .font_family(tokens.typography.family.clone())
        .text_color(gpui::Hsla::from(colors.foreground));
    let plane_tokens = tokens.clone();
    let hue_tokens = tokens.clone();
    let hue_id: ElementId = (id.clone(), "hue-presentation").into();
    let alpha_id: ElementId = (id.clone(), "alpha-presentation").into();
    let alpha_tokens = tokens.clone();
    let channel_tokens = tokens.clone();
    let hex_tokens = tokens.clone();
    let menu_tokens = tokens.clone();
    let trigger_tokens = tokens.clone();
    let chevron_id: ElementId = (id.clone(), "format-chevron").into();
    let swatch_tokens = tokens.clone();
    let swatch_group_id: ElementId = (id.clone(), "strip").into();
    let eye_tokens = tokens.clone();
    let menu_id: ElementId = (id.clone(), "format-style").into();
    let presentation = ColorPickerPresentation::new()
        .root(root)
        .popup(
            StyleRefinement::default()
                .rounded(px(tokens.shape.radii(&tokens).container))
                .shadow(SurfaceLevel::Three.shadows(scheme(window, cx), &tokens)),
        )
        .rails(StyleRefinement::default().gap(px(0.)))
        .toolbar(StyleRefinement::default().grid().grid_cols(2).gap(px(8.)))
        .channels(StyleRefinement::default().gap(px(4.)))
        .swatches_style(StyleRefinement::default().gap(px(4.)).flex_wrap())
        .plane(Rc::new(move |plane, facts, window, cx| {
            picker_plane(
                plane,
                facts,
                &plane_tokens,
                gpui::Hsla::from((plane_tokens.extras(scheme(window, cx))).brand),
            )
        }))
        .hue(move |slider, value, window, cx| {
            rail(
                slider,
                hue_id.clone(),
                hue_background,
                hsla((value.hue() / 360.) as f32, 1., 0.5, 1.),
                &hue_tokens,
                window,
                cx,
            )
        })
        .alpha(move |slider, value, window, cx| {
            let background_tokens = alpha_tokens.clone();
            let current_scheme = scheme(window, cx);
            div()
                .mt(px(-1.))
                .child(rail(
                    slider,
                    alpha_id.clone(),
                    move || alpha_background(value, &background_tokens, current_scheme),
                    value.with_alpha(1.).expect("Opaque alpha is valid").hsla(),
                    &alpha_tokens,
                    window,
                    cx,
                ))
                .into_any_element()
        })
        .format(move |menu, window, cx| {
            div()
                .flex_1()
                .min_w_0()
                .child(present_color_format_menu(
                    menu,
                    menu_id.clone(),
                    DropdownStyle {
                        tokens: menu_tokens.clone(),
                        surface: surface.elevated(2),
                    },
                    window,
                    cx,
                ))
                .into_any_element()
        })
        .format_trigger(move |mut button, _, window, cx| {
            let colors = trigger_tokens.extras(scheme(window, cx));
            let compact = trigger_tokens.size == crate::ui::utils::presentation::ControlSize::Compact;
            button.style().refine(
                &control_style(&trigger_tokens, window, cx).px(px(if compact { 6. } else { 8. })),
            );
            button
                .w_full()
                .bg(if format_open {
                    colors.active()
                } else {
                    gpui::transparent_black()
                })
                .text_color(if format_open {
                    gpui::Hsla::from(colors.foreground)
                } else {
                    gpui::Hsla::from(colors.muted_foreground)
                })
                .hover({
                    let __theme_colors_foreground = colors.foreground;
                    let __theme_colors_hover = colors.hover();
                    move |style| style.bg(__theme_colors_hover).text_color(gpui::Hsla::from(__theme_colors_foreground))
                })
                .active({
                    let __theme_colors_active = colors.active();
                    move |style| style.bg(__theme_colors_active)
                })
                .focus_visible({
                    let __theme_colors_brand = colors.brand;
                    move |style| {
                    style.outline_width(px(1.)).outline_color(gpui::Hsla::from(__theme_colors_brand))
                }
                })
                .transition(color_control_transition(&trigger_tokens))
                .child(FormatChevron {
                    id: chevron_id.clone(),
                    open: format_open,
                    tokens: trigger_tokens.clone(),
                })
                .gap(px(trigger_tokens.size.metrics(&trigger_tokens).gap))
                .justify_between()
                .flex_1()
        })
        .channel(move |number, channel, window, cx| {
            let colors = channel_tokens.extras(scheme(window, cx));
            let style = control_style(&channel_tokens, window, cx)
                .w_full()
                .px(px(8.))
                .text_center()
                .text_color(gpui::Hsla::from(colors.foreground));
            let content = number
                .scrub_cursor(|_, _, _| color_scrub_cursor().into_any_element())
                .flex_1()
                .min_w_0()
                .input(
                    NumberFieldInput::new()
                        .appearance({
                            let __theme_colors_brand = colors.brand;
                            move |state, _, _| TextInputAppearance {
                            style: if state.focused {
                                style
                                    .clone()
                                    .outline_width(px(1.))
                                    .outline_color(gpui::Hsla::from(__theme_colors_brand))
                            } else {
                                style.clone()
                            },
                            ..Default::default()
                        }
                        }),
                );
            color_control_surface(
                (
                    ElementId::from("color-channel-surface"),
                    format!("{channel:?}"),
                )
                    .into(),
                content,
                &channel_tokens,
                colors,
            )
        })
        .hex(move |mut input, window, cx| {
            let colors = hex_tokens.extras(scheme(window, cx));
            let caption = TextRole::Caption.metrics(hex_tokens.size, &hex_tokens);
            let root_style = control_style(&hex_tokens, window, cx).w_full().px(px(8.));
            input.style().refine(
                &StyleRefinement::default()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .text_color(gpui::Hsla::from(colors.foreground)),
            );
            let group = kinu_ui::InputGroup::new("hex-control-group", "")
                .with_input(input)
                .start(
                    div()
                        .text_size(px(caption.size))
                        .line_height(px(caption.line_height))
                        .text_color(gpui::Hsla::from(colors.muted_foreground))
                        .mr(px(4.))
                        .child("#"),
                    kinu_ui::InputGroupAddonKind::Content,
                )
                .appearance(kinu_ui::InputGroupAppearance {
                    control: Rc::new({
                        let __theme_colors_brand = colors.brand;
                        move |_| kinu_ui::InputGroupControlAppearance {
                        root: root_style.clone(),
                        input: StyleRefinement::default(),
                        focus: StyleRefinement::default()
                            .outline_width(px(1.))
                            .outline_color(gpui::Hsla::from(__theme_colors_brand)),
                        transition: None,
                    }
                    }),
                    addon: Rc::new(|_, _| StyleRefinement::default()),
                    placeholder: None,
                });
            color_control_surface("color-hex-surface".into(), group, &hex_tokens, colors)
        })
        .swatch_group(move |strip, items, window, cx| {
            present_color_swatches(
                swatch_group_id.clone(),
                strip,
                items,
                swatch_tokens.clone(),
                window,
                cx,
            )
        })
        .eyedropper({
            let __theme_colors_active = colors.active();
            let __theme_colors_brand = colors.brand;
            let __theme_colors_foreground = colors.foreground;
            let __theme_colors_hover = colors.hover();
            move |mut button, window, cx| {
            button
                .style()
                .refine(&control_style(&eye_tokens, window, cx).px(px(8.)));
            button
                .w_full()
                .flex_1()
                .hover(move |style| style.bg(__theme_colors_hover).text_color(gpui::Hsla::from(__theme_colors_foreground)))
                .active(move |style| style.bg(__theme_colors_active))
                .focus_visible(move |style| {
                    style.outline_width(px(1.)).outline_color(gpui::Hsla::from(__theme_colors_brand))
                })
                .child(Icon::new(IconName::Pipette).size(16.).stroke_width(1.5))
                .into_any_element()
        }
        });
    ColorPicker::new(id, value, format, format_open).presentation(presentation)
}
/// A named-color tile over the same shared transparency pattern as the alpha rail.
pub fn color_tile_with_tokens(
    value: ColorPickerValue,
    edge: gpui::Pixels,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let extras = tokens.extras(scheme(window, cx));
    let radius = tokens.shape.radii(&tokens).item;
    let hairline = hsla(0., 0., 127. / 255., 0.25);
    div()
        .relative()
        .size(edge)
        .flex_shrink_0()
        .rounded(px(radius))
        .overflow_hidden()
        .bg(extras.checker_b)
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(checkerboard(extras.checker_a, 4.)),
        )
        .child(div().absolute().inset_0().bg(value.rgba()))
        .shadow(vec![
            BoxShadow::new(px(0.), px(0.), hairline)
                .spread_radius(px(1.))
                .inset(),
        ])
        .into_any_element()
}

/// The editable trigger presentation used by both popup examples.
pub fn color_picker_trigger_with_tokens(
    id: impl Into<ElementId>,
    value: ColorPickerValue,
    label: impl Into<gpui::SharedString>,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> crate::ui::button::Button {
    let label = label.into();
    let colors = tokens.extras(scheme(window, cx));
    let compact = tokens.size == crate::ui::utils::presentation::ControlSize::Compact;
    crate::ui::button::Button::new(id)
        .tokens(tokens.clone())
        .variant(crate::ui::button::ButtonVariant::Ghost)
        .border_1()
        .border_color(gpui::Hsla::from(colors.border))
        .px(px(if compact { 6. } else { 8. }))
        .accessibility_label(label.clone())
        .child(trigger_label_content(value, label, tokens, window, cx))
}

/// Styles the shared native popover around an already prepared color panel.
pub fn color_picker_popover_with_tokens(
    id: impl Into<ElementId>,
    open: bool,
    trigger: crate::ui::button::Button,
    panel: ColorPicker,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> kinu_ui::Popover {
    let popover = panel.into_popover(id, open, trigger.into_primitive(window, cx));
    present_color_picker_popover(popover, &tokens)
}

struct ColorTriggerHover {
    hover: crate::ui::utils::hover::HoverMotion,
    origin: gpui::Point<gpui::Pixels>,
    segments: [Option<(gpui::Bounds<gpui::Pixels>, gpui::Bounds<gpui::Pixels>)>; 2],
}

fn color_trigger_segment(
    button: kinu_ui::Button,
    index: usize,
    state: gpui::Entity<ColorTriggerHover>,
) -> kinu_ui::Button {
    button.on_prepainted(move |bounds, window, cx| {
        let local = bounds;
        let bounds = window.element_to_window(bounds);
        state.update(cx, |state, cx| {
            state.segments[index] = Some((local, bounds));
            let id: ElementId = ("color-trigger-segment", index).into();
            if state.hover.snapshot().active.as_ref() == Some(&id)
                && state.hover.update(
                    bounds.center(),
                    [crate::ui::utils::hover::HoverItem {
                        id,
                        bounds,
                        enabled: true,
                    }],
                    crate::ui::utils::hover::HoverAxis::Horizontal,
                    crate::ui::utils::hover::HoverTarget::Containing,
                )
            {
                cx.notify();
            }
        });
    })
}

fn present_color_picker_popover(
    popover: kinu_ui::Popover,
    tokens: &ComponentTheme,
) -> kinu_ui::Popover {
    popover
        .positioner(
            kinu_ui::PopoverPositioner::new()
                .side(kinu_ui::PopupSide::Bottom)
                .align(kinu_ui::PopupAlign::Start)
                .side_offset(px(6.)),
        )
        .motion(crate::ui::utils::motion::popup_motion(
            tokens.motion.fast,
            px(4.),
        ))
        .motion_axes(kinu_ui::PopupMotionAxes::Vertical)
}

/// Presents a two-segment color field; native controls retain activation, focus and popup ownership.
pub fn color_picker_removable_popover_with_tokens(
    id: impl Into<ElementId>,
    open: bool,
    value: ColorPickerValue,
    label: impl Into<gpui::SharedString>,
    panel: ColorPicker,
    tokens: ComponentTheme,
    on_remove: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> kinu_ui::Popover {
    let id = id.into();
    let label = label.into();
    let colors = tokens.extras(scheme(window, cx));
    let compact = tokens.size == crate::ui::utils::presentation::ControlSize::Compact;
    let metrics = tokens.size.metrics(&tokens);
    let radius = tokens.shape.radii(&tokens).item;
    let inner_radius = nested_radius(radius, 2., 1.);
    let visual = window.use_keyed_state((id.clone(), "segments-hover"), cx, |_, _| {
        ColorTriggerHover {
            hover: crate::ui::utils::hover::HoverMotion::new(),
            origin: gpui::point(px(0.), px(0.)),
            segments: [None, None],
        }
    });
    let segment_style = StyleRefinement::default()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .h_full()
        .rounded(px(inner_radius))
        .cursor(CursorStyle::PointingHand)
        .font_family(tokens.typography.family.clone())
        .font_weight(tokens.typography.normal.weight)
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(metrics.text_size))
        .line_height(px(metrics.line_height))
        .text_color(gpui::Hsla::from(colors.foreground));
    let mut trigger = kinu_ui::Button::new((id.clone(), "trigger"))
        .accessibility_label(label.clone())
        .focus_visible({
            let __theme_colors_brand = colors.brand;
            move |style| style.outline_width(px(1.)).outline_color(gpui::Hsla::from(__theme_colors_brand))
        })
        .gap(px(metrics.gap))
        .px(px(if compact { 4. } else { 6. }));
    trigger.style().refine(&segment_style);
    let label = trigger_label_content(value, label, tokens.clone(), window, cx);
    trigger = trigger.child(label);
    let mut remove = kinu_ui::Button::new((id.clone(), "remove"))
        .accessibility_label("Remove color")
        .focus_visible({
            let __theme_colors_brand = colors.brand;
            move |style| style.outline_width(px(1.)).outline_color(gpui::Hsla::from(__theme_colors_brand))
        })
        .w(px(if compact { 24. } else { 28. }))
        .text_color(gpui::Hsla::from(colors.muted_foreground))
        .hover({
            let __theme_colors_foreground = colors.foreground;
            move |style| style.text_color(gpui::Hsla::from(__theme_colors_foreground))
        })
        .child(Icon::new(IconName::X).size(14.).stroke_width(1.5))
        .on_click(on_remove);
    remove.style().refine(&segment_style);
    remove = remove.text_color(gpui::Hsla::from(colors.muted_foreground));
    let trigger = color_trigger_segment(trigger, 0, visual.clone());
    let remove = color_trigger_segment(remove, 1, visual.clone());
    let current = visual.read(cx);
    let mut snapshot = current.hover.snapshot();
    snapshot.bounds = current.hover.target().and_then(|target| {
        current
            .segments
            .iter()
            .enumerate()
            .find_map(|(index, segment)| {
                let id: ElementId = ("color-trigger-segment", index).into();
                if &id != target {
                    return None;
                }
                segment.map(|(bounds, _)| {
                    gpui::Bounds::new(bounds.origin - current.origin, bounds.size)
                })
            })
    });
    let highlight = crate::ui::utils::hover::HoverHighlight::new(
        (id.clone(), "hover"),
        snapshot,
        colors.hover(),
        px(inner_radius),
        tokens.motion.fast,
    );
    let measured = visual.clone();
    let pointer = visual.clone();
    let group_id = id.clone();
    let motion_tokens = tokens.clone();
    let popover = panel
        .into_popover(id, open, trigger)
        .trigger_frame({
            let __theme_colors_border = colors.border;
            move |trigger| {
            div().child(
                div()
                    .id((group_id, "field"))
                    .relative()
                    .flex()
                    .items_center()
                    .h(px(metrics.control_height))
                    .p(px(2.))
                    .border_1()
                    .border_color(gpui::Hsla::from(__theme_colors_border))
                    .rounded(px(radius))
                    .child(highlight)
                    .child(trigger)
                    .child(remove)
                    .on_prepainted(move |bounds, _, cx| {
                        let origin = bounds.origin;
                        measured.update(cx, |state, _| state.origin = origin);
                    })
                    .on_mouse_move(move |event, _, cx| {
                        pointer.update(cx, |state, cx| {
                            let items = state
                                .segments
                                .iter()
                                .enumerate()
                                .filter_map(|(index, bounds)| {
                                    bounds.map(|(_, bounds)| crate::ui::utils::hover::HoverItem {
                                        id: ("color-trigger-segment", index).into(),
                                        bounds,
                                        enabled: true,
                                    })
                                })
                                .collect::<Vec<_>>();
                            if state.hover.update(
                                event.position,
                                items,
                                crate::ui::utils::hover::HoverAxis::Horizontal,
                                crate::ui::utils::hover::HoverTarget::Nearest,
                            ) {
                                cx.notify();
                            }
                        });
                    })
                    .on_hover(move |hovered, _, cx| {
                        if !hovered {
                            visual.update(cx, |state, cx| {
                                if state.hover.clear() {
                                    cx.notify();
                                }
                            });
                        }
                    }),
            )
        }
        });
    present_color_picker_popover(popover, &motion_tokens)
}

/// Styles the empty state of an optional fill without adding color-picker behavior.
pub fn color_picker_add_fill_with_tokens(
    id: impl Into<ElementId>,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> kinu_ui::Button {
    let colors = tokens.extras(scheme(window, cx));
    let metrics = crate::ui::utils::presentation::TextRole::Body.metrics(tokens.size, &tokens);
    kinu_ui::Button::new(id)
        .accessibility_label("Add fill")
        .flex()
        .items_center()
        .justify_center()
        .h(px(36.))
        .px(px(12.))
        .border_1()
        .border_dashed()
        .border_color(gpui::Hsla::from(colors.border))
        .rounded(px(8.))
        .font_family(tokens.typography.family.clone())
        .text_size(px(metrics.size))
        .line_height(px(metrics.line_height))
        .text_color(gpui::Hsla::from(colors.muted_foreground))
        .cursor(CursorStyle::PointingHand)
        .hover({
            let __theme_colors_foreground = colors.foreground;
            move |style| style.text_color(gpui::Hsla::from(__theme_colors_foreground))
        })
        .focus_visible({
            let __theme_colors_brand = colors.brand;
            move |style| style.outline_width(px(1.)).outline_color(gpui::Hsla::from(__theme_colors_brand))
        })
        .child("+ Add fill")
}

fn trigger_label_content(
    value: ColorPickerValue,
    label: gpui::SharedString,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> Div {
    let colors = tokens.extras(scheme(window, cx));
    let foreground = gpui::Hsla::from(colors.foreground);
    let muted_foreground = gpui::Hsla::from(colors.muted_foreground);
    let compact = tokens.size == crate::ui::utils::presentation::ControlSize::Compact;
    let metrics = tokens.size.metrics(&tokens);
    let hex = value
        .with_alpha(1.)
        .expect("Opaque alpha is valid")
        .format(ColorFormat::Hex)
        .trim_start_matches('#')
        .to_ascii_uppercase();
    div()
        .flex()
        .items_center()
        .gap(px(metrics.gap))
        .child(div().px(px(4.)).text_color(muted_foreground).child(label))
        .child(color_tile_with_tokens(
            value,
            px(if compact { 16. } else { 20. }),
            tokens,
            window,
            cx,
        ))
        .child(div().text_color(foreground).child(hex))
}

struct ColorSwatchVisual {
    index: usize,
    local: Option<gpui::Bounds<gpui::Pixels>>,
    window: Option<gpui::Bounds<gpui::Pixels>>,
    pressed: bool,
    tooltip_open: bool,
}
struct ColorSwatchStripVisual {
    hover: crate::ui::utils::hover::HoverMotion,
    origin: gpui::Point<gpui::Pixels>,
    cells: Vec<ColorSwatchVisual>,
}

fn present_color_swatches(
    id: ElementId,
    strip: Div,
    items: Vec<kinu_ui::ColorPickerSwatchItem>,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    use crate::ui::utils::hover::{
        HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverTarget,
    };
    let colors = tokens.extras(scheme(window, cx));
    let radius = tokens.shape.radii(&tokens).container;
    let visual = window.use_keyed_state((id.clone(), "strip-visual"), cx, |_, _| {
        ColorSwatchStripVisual {
            hover: HoverMotion::new(),
            origin: gpui::point(px(0.), px(0.)),
            cells: Vec::new(),
        }
    });
    visual.update(cx, |state, _| {
        state.cells.truncate(items.len());
        for item in items.iter().skip(state.cells.len()) {
            assert_eq!(
                item.index,
                state.cells.len(),
                "Native swatch indexes must follow display order"
            );
            state.cells.push(ColorSwatchVisual {
                index: item.index,
                local: None,
                window: None,
                pressed: false,
                tooltip_open: false,
            });
        }
    });
    let current = visual.read(cx);
    let mut hover = current.hover.snapshot();
    let active = items
        .iter()
        .find(|item| hover.active.as_ref() == Some(&("swatch", item.index).into()))
        .map(|item| item.index);
    let selected = items
        .iter()
        .find(|item| item.selected)
        .map(|item| item.index);
    let pressed = current.cells.iter().any(|cell| cell.pressed);
    hover.bounds = current.hover.target().and_then(|target| {
        current.cells.iter().find_map(|cell| {
            let cell_id: ElementId = ("swatch", cell.index).into();
            if &cell_id != target {
                return None;
            }
            cell.local
                .map(|bounds| gpui::Bounds::new(bounds.origin - current.origin, bounds.size))
        })
    });
    let press_hover = pressed && !(active.is_some() && active == selected);
    let hover_color = if press_hover {
        colors.active()
    } else {
        colors.hover()
    };
    let surface_tokens = tokens.clone();
    let highlight = HoverHighlight::new(
        (id.clone(), "hover"),
        hover,
        gpui::transparent_black(),
        px(radius),
        tokens.motion.fast,
    )
    .initial_opacity(0.)
    .surface(move |surface| {
        surface.child(
            div()
                .id("swatch-spread")
                .absolute()
                .inset(px(3.))
                .rounded(px(nested_radius(radius, 3., 0.)))
                .shadow(vec![
                    BoxShadow::new(px(0.), px(0.), hover_color).spread_radius(px(if press_hover {
                        0.
                    } else {
                        1.
                    })),
                ])
                .transition(
                    gpui::StyleTransition::new(
                        (if press_hover {
                            surface_tokens.motion.animations.press_enter
                        } else {
                            surface_tokens.motion.animations.press_exit
                        }).animation(),
                    )
                    .properties([gpui::StyleTransitionProperty::BoxShadow]),
                )
                .child(
                    div()
                        .id("swatch-color")
                        .absolute()
                        .inset_0()
                        .rounded(px(nested_radius(radius, 3., 0.)))
                        .bg(hover_color)
                        .transition(gpui::StyleTransition::colors(
                            surface_tokens.motion.animations.color.animation()
                            .with_easing(surface_tokens.motion.curves.surface.curve()),
                        )),
                ),
        )
    });
    let tooltip_group = kinu_ui::TooltipGroup::new(
        (id.clone(), "names"),
        std::time::Duration::from_millis(300),
        window,
        cx,
    );
    let mut strip = strip
        .id((id.clone(), "swatches"))
        .relative()
        .flex()
        .flex_wrap()
        .gap(px(0.))
        .m(px(-4.))
        .child(highlight);
    for item in items {
        let index = item.index;
        let cell_id: ElementId = (id.clone(), format!("swatch-{index}")).into();
        let lit = active == Some(index);
        let inset = if lit && pressed { 3. } else { 2. };
        let band_opacity = if !item.selected {
            0.
        } else if lit && !pressed {
            0.8
        } else {
            1.
        };
        let band = div()
            .id((cell_id.clone(), "selected"))
            .absolute()
            .left(px(2.))
            .top(px(2.))
            .size(px(36. - 2. * inset))
            .translate_x(px(inset - 2.))
            .translate_y(px(inset - 2.))
            .rounded(px(nested_radius(radius, inset, 0.)))
            .bg(gpui::Hsla::from(colors.foreground))
            .opacity(band_opacity)
            .pointer_events(false)
            .transition(
                gpui::StyleTransition::new(
                    tokens.motion.animations.color.animation()
                    .with_easing(tokens.motion.curves.surface.curve()),
                )
                .properties([
                    gpui::StyleTransitionProperty::Opacity,
                    gpui::StyleTransitionProperty::Translation,
                    gpui::StyleTransitionProperty::Size,
                    gpui::StyleTransitionProperty::CornerRadii,
                ]),
            );
        let measured = visual.clone();
        let press_state = visual.clone();
        let button = item
            .button
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .p(px(4.))
            .size(px(36.))
            .rounded(px(radius))
            .cursor(CursorStyle::PointingHand)
            .focus_visible({
                let __theme_colors_brand = colors.brand;
                move |style| style.outline_width(px(1.)).outline_color(gpui::Hsla::from(__theme_colors_brand))
            })
            .child(band)
            .child(color_tile_with_tokens(
                item.swatch.value,
                px(28.),
                tokens.clone(),
                window,
                cx,
            ))
            .on_prepainted(move |bounds, window, cx| {
                let transformed = window.element_to_window(bounds);
                measured.update(cx, |state, cx| {
                    if let Some(cell) = state.cells.get_mut(index) {
                        cell.local = Some(bounds);
                        cell.window = Some(transformed);
                    }
                    let cell_id: ElementId = ("swatch", index).into();
                    if state.hover.snapshot().active.as_ref() == Some(&cell_id)
                        && state.hover.update(
                            transformed.center(),
                            [HoverItem {
                                id: cell_id,
                                bounds: transformed,
                                enabled: true,
                            }],
                            HoverAxis::Both,
                            HoverTarget::Containing,
                        )
                    {
                        cx.notify();
                    }
                });
            })
            .on_press_change(move |press, _, cx| {
                press_state.update(cx, |state, cx| {
                    if let Some(cell) = state.cells.get_mut(index)
                        && cell.pressed != press.pressed
                    {
                        cell.pressed = press.pressed;
                        cx.notify();
                    }
                });
            });
        if item.swatch.label.is_empty() {
            strip = strip.child(button);
        } else {
            let open = visual
                .read(cx)
                .cells
                .get(index)
                .is_some_and(|cell| cell.tooltip_open);
            let owner = visual.clone();
            let tooltip = crate::ui::components::tooltip::tooltip_with_tokens(
                (cell_id, "name"),
                open,
                item.swatch.label,
                tokens.clone(),
                window,
                cx,
            )
            .trigger(button)
            .group(&tooltip_group)
            .side_offset(px(2.))
            .open_delay(std::time::Duration::from_millis(300))
            .on_open_change(move |open, _, _, cx| {
                owner.update(cx, |state, cx| {
                    if let Some(cell) = state.cells.get_mut(index)
                        && cell.tooltip_open != open
                    {
                        cell.tooltip_open = open;
                        cx.notify();
                    }
                });
            });
            strip = strip.child(tooltip);
        }
    }
    let measured = visual.clone();
    let pointer = visual.clone();
    strip
        .on_prepainted(move |bounds, _, cx| {
            measured.update(cx, |state, _| state.origin = bounds.origin)
        })
        .on_mouse_move(move |event, _, cx| {
            pointer.update(cx, |state, cx| {
                let items = state
                    .cells
                    .iter()
                    .filter_map(|cell| {
                        cell.window.map(|bounds| HoverItem {
                            id: ("swatch", cell.index).into(),
                            bounds,
                            enabled: true,
                        })
                    })
                    .collect::<Vec<_>>();
                if state.hover.update(
                    event.position,
                    items,
                    HoverAxis::Both,
                    HoverTarget::Containing,
                ) {
                    cx.notify();
                }
            });
        })
        .on_hover(move |inside, _, cx| {
            if !inside {
                visual.update(cx, |state, cx| {
                    if state.hover.clear() {
                        cx.notify();
                    }
                });
            }
        })
        .into_any_element()
}

fn color_scrub_cursor() -> gpui::Div {
    use gpui::prelude::*;
    // The 24x14 arrow retains its reference geometry; only its shadow extends outward.
    gpui::div()
        .relative()
        .w(gpui::px(24.))
        .h(gpui::px(14.))
        .child(
            IconName::ColorScrubCursor
                .image()
                .absolute()
                .left(gpui::px(-4.))
                .top(gpui::px(-3.))
                .w(gpui::px(32.))
                .h(gpui::px(22.)),
        )
}

fn present_color_format_menu(
    menu: kinu_ui::Menu<ColorFormat>,
    id: ElementId,
    style: DropdownStyle,
    window: &Window,
    cx: &App,
) -> kinu_ui::Menu<ColorFormat> {
    let tokens = style.tokens.clone();
    let colors = tokens.extras(scheme(window, cx));
    let metrics = TextRole::Body.metrics(tokens.size, &tokens);
    let compact = tokens.size == crate::ui::utils::presentation::ControlSize::Compact;
    let shape = tokens.shape.popup().radii(&tokens);
    let scheme = scheme(window, cx);
    let surface = style.surface;
    let surface_tokens = tokens.clone();
    let row_tokens = tokens.clone();
    let appearance = kinu_ui::MenuAppearance::new(
        {
            let __theme_colors_foreground = colors.foreground;
            move |_| {
            StyleRefinement::default()
                .relative()
                .flex()
                .flex_col()
                .w_auto()
                .min_h_0()
                .max_h(px(480.))
                .rounded(px(shape.container))
                .bg(surface.color(scheme, &surface_tokens))
                .shadow(SurfaceLevel::Three.shadows(scheme, &surface_tokens))
                .font_family(surface_tokens.typography.family.clone())
                .font_weight(surface_tokens.typography.normal.weight)
                .font_variations(surface_tokens.typography.normal.variations())
                .text_size(px(metrics.size))
                .line_height(px(metrics.line_height))
                .text_color(gpui::Hsla::from(__theme_colors_foreground))
        }
        },
        {
            let __theme_colors_foreground = colors.foreground;
            let __theme_colors_muted_foreground = colors.muted_foreground;
            move |facts| {
            let selected = matches!(facts.kind, kinu_ui::MenuRowKind::Radio { checked: true });
            let font = if selected {
                row_tokens.typography.semibold
            } else {
                row_tokens.typography.normal
            };
            kinu_ui::MenuRowAppearance {
                row: StyleRefinement::default()
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(metrics.line_height + if compact { 12. } else { 16. }))
                    .px(px(if compact { 10. } else { 12. }))
                    .rounded(px(shape.item))
                    .cursor_pointer(),
                label: StyleRefinement::default()
                    .min_w_0()
                    .flex_1()
                    .font_weight(font.weight)
                    .font_variations(font.variations())
                    .text_color(if selected {
                        gpui::Hsla::from(__theme_colors_foreground)
                    } else {
                        gpui::Hsla::from(__theme_colors_muted_foreground)
                    }),
                icon: StyleRefinement::default().hidden(),
                shortcut: StyleRefinement::default().hidden(),
                indicator: StyleRefinement::default().hidden(),
                indicator_placement: kinu_ui::MenuIndicatorPlacement::Trailing,
            }
        }
        },
    )
    .group_style(StyleRefinement::default().flex().flex_col().flex_none());
    present_dropdown_menu(menu, id, style, window, cx)
        .appearance(appearance)
        .min_anchor_width(px(0.))
        .motion_axes(kinu_ui::PopupMotionAxes::Vertical)
}

fn color_control_surface(
    id: ElementId,
    content: impl IntoElement + 'static,
    tokens: &ComponentTheme,
    colors: &Theme,
) -> AnyElement {
    div()
        .id(id)
        .flex()
        .flex_1()
        .min_w_0()
        .rounded(px(tokens.shape.radii(tokens).item))
        .hover({
            let __theme_colors_hover = colors.hover();
            move |style| style.bg(__theme_colors_hover)
        })
        .active({
            let __theme_colors_active = colors.active();
            move |style| style.bg(__theme_colors_active)
        })
        .transition(color_control_transition(tokens))
        .child(content)
        .into_any_element()
}

fn color_control_transition(tokens: &ComponentTheme) -> gpui::StyleTransition {
    gpui::StyleTransition::colors(
        tokens.motion.animations.color.animation(),
    )
}

#[derive(IntoElement)]
struct FormatChevron {
    id: ElementId,
    open: bool,
    tokens: ComponentTheme,
}
impl gpui::RenderOnce for FormatChevron {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use crate::ui::utils::motion::TimedValue;
        let target = if self.open { std::f32::consts::PI } else { 0. };
        let now = cx.background_executor().now();
        let state = window.use_keyed_state((self.id, "rotation"), cx, |_, _| {
            TimedValue::new(target, now)
        });
        let (angle, done) = state.update(cx, |state, cx| {
            if cx.reduce_motion() {
                *state = TimedValue::new(target, now);
                return (target, true);
            }
            let easing = self.tokens.motion.animations.color.easing.curve();
            state.retarget(
                target,
                now,
                std::time::Duration::from_millis(
                    self.tokens.motion.animations.arrow_rotation.duration_ms,
                ),
                &easing,
            );
            state.sample(now, easing)
        });
        if !done {
            let state = state.downgrade();
            window.on_next_frame(move |_, cx| {
                if let Some(state) = state.upgrade() {
                    cx.notify(state.entity_id());
                }
            });
        }
        Icon::new(IconName::ChevronDown)
            .size(14.)
            .stroke_width(1.5)
            .text_color(gpui::Hsla::from((self.tokens.extras(scheme(window, cx))).muted_foreground))
            .rotate(gpui::radians(angle))
    }
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn color_tile(
    value: ColorPickerValue,
    edge: gpui::Pixels,
    window: &Window,
    cx: &App,
) -> AnyElement {
    color_tile_with_tokens(value, edge, ComponentTheme::current(cx), window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn color_picker_trigger(
    id: impl Into<ElementId>,
    value: ColorPickerValue,
    label: impl Into<gpui::SharedString>,
    window: &Window,
    cx: &App,
) -> crate::ui::button::Button {
    color_picker_trigger_with_tokens(id, value, label, ComponentTheme::current(cx), window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn color_picker_popover(
    id: impl Into<ElementId>,
    open: bool,
    trigger: crate::ui::button::Button,
    panel: ColorPicker,
    window: &mut Window,
    cx: &mut App,
) -> kinu_ui::Popover {
    color_picker_popover_with_tokens(id, open, trigger, panel, ComponentTheme::current(cx), window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn color_picker_removable_popover(
    id: impl Into<ElementId>,
    open: bool,
    value: ColorPickerValue,
    label: impl Into<gpui::SharedString>,
    panel: ColorPicker,
    on_remove: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> kinu_ui::Popover {
    color_picker_removable_popover_with_tokens(id, open, value, label, panel, ComponentTheme::current(cx), on_remove, window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn color_picker_add_fill(
    id: impl Into<ElementId>,
    window: &Window,
    cx: &App,
) -> kinu_ui::Button {
    color_picker_add_fill_with_tokens(id, ComponentTheme::current(cx), window, cx)
}
