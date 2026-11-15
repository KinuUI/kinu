use crate::ui::components::{
    scroll_area::scrollbar,
};
use crate::ui::utils::{
    motion::{AnimatedArtwork, StrokeReveal, popup_motion},
    selection::{
        SelectionBackgrounds, SelectionListFacts, SelectionListRow, SelectionRow,
        selection_background,
    },
    presentation::{CapTrimmed, ThemeScheme, Shape, ControlSize, SurfaceLevel, TextRole, ComponentTheme},
};
use crate::ui::icon::{Icon, IconName};
use gpui::{
    App, ElementId, IntoElement, ParentElement, StyleRefinement, StyleTransition, Styled, Window,
    div, px,
};
use kinu_ui::{
    ColorScheme, ComboboxActionAppearance, ComboboxAppearance, ComboboxChipMotion,
    ComboboxControlAppearance, ComboboxGlyph, ComboboxListLayers, ComboboxListPresentation,
    ComboboxPartsPresentation, ScrollFade, Selection,
};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ComboboxVariant {
    Bordered,
    Borderless,
}
/// Editable appearance; native Combobox owns editing, filtering, selection and focus.
#[derive(Clone)]
pub struct ComboboxStyle {
    pub tokens: ComponentTheme,
    pub variant: ComboboxVariant,
    pub surface: SurfaceLevel,
    pub icon: Option<IconName>,
    pub selected_background: bool,
}
impl ComboboxStyle {
    /// Reads presentation settings from the application's shared theme.
    pub fn current(cx: &gpui::App) -> Self {
        Self::new(ComponentTheme::current(cx))
    }
    pub fn new(tokens: ComponentTheme) -> Self {
        Self {
            tokens: tokens.clone(),
            variant: ComboboxVariant::Bordered,
            surface: SurfaceLevel::Three,
            icon: None,
            selected_background: true,
        }
    }
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}
fn scheme(window: &Window, cx: &App) -> ThemeScheme {
    if ColorScheme::current(window, cx) == ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    }
}
fn transition(tokens: &ComponentTheme) -> StyleTransition {
    StyleTransition::new(
        tokens.motion.animations.color.animation(),
    )
    .properties([
        gpui::StyleTransitionProperty::TextColor,
        gpui::StyleTransitionProperty::Background,
        gpui::StyleTransitionProperty::CornerRadii,
        gpui::StyleTransitionProperty::BoxShadow,
        gpui::StyleTransitionProperty::Opacity,
    ])
}

fn action_appearance(
    kind: ComboboxGlyph,
    tokens: &ComponentTheme,
    scheme: ThemeScheme,
) -> ComboboxActionAppearance {
    let colors = tokens.extras(scheme);
    let radius = if kind == ComboboxGlyph::Clear {
        match tokens.shape {
            Shape::Rounded => 6.,
            Shape::Pill => 9999.,
            Shape::Sharp => 1.,
        }
    } else {
        6.
    };
    ComboboxActionAppearance {
        base: StyleRefinement::default()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(px(if tokens.size == ControlSize::Compact {
                20.
            } else {
                24.
            }))
            .rounded(px(radius))
            .text_color(gpui::Hsla::from(colors.muted_foreground)),
        hover: if kind == ComboboxGlyph::Clear {
            StyleRefinement::default()
                .bg(colors.hover())
                .text_color(gpui::Hsla::from(colors.foreground))
        } else {
            StyleRefinement::default().text_color(gpui::Hsla::from(colors.foreground))
        },
        active: if kind == ComboboxGlyph::Clear {
            StyleRefinement::default().bg(colors.active())
        } else {
            StyleRefinement::default()
        },
        focus: StyleRefinement::default().shadow(vec![
            gpui::BoxShadow::new(px(0.), px(0.), gpui::Hsla::from(colors.brand)).spread_radius(px(1.)),
        ]),
    }
}

fn field_ring(color: gpui::Hsla) -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow::new(px(0.), px(0.), color).spread_radius(px(1.))]
}
pub fn appearance(style: ComboboxStyle, scheme: ThemeScheme) -> ComboboxAppearance {
    let tokens = style.tokens.clone();
    let colors = tokens.extras(scheme);
    let metrics = tokens.size.metrics(&tokens);
    let size = if tokens.size == ControlSize::Compact {
        14.
    } else {
        16.
    };
    let base = StyleRefinement::default()
        .flex()
        .items_center()
        .cursor_text()
        .min_w(px(if tokens.size == ControlSize::Compact {
            128.
        } else {
            160.
        }))
        .h(px(metrics.control_height))
        .px(px(if tokens.size == ControlSize::Compact {
            8.
        } else {
            10.
        }))
        .gap(px(metrics.gap))
        .rounded(px(tokens.shape.radii(&tokens).item))
        .border_0()
        .shadow(field_ring(if style.variant == ComboboxVariant::Bordered {
            gpui::Hsla::from(colors.border)
        } else {
            gpui::transparent_black()
        }))
        .font_family(tokens.typography.family.clone())
        .font_weight(tokens.typography.normal.weight)
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(metrics.text_size))
        .line_height(px(metrics.line_height))
        .text_color(gpui::Hsla::from(colors.foreground));
    let mut p = ComboboxAppearance::new(
        {
            let tokens = tokens.clone();
            let style = style.clone();
            {
                let __theme_colors_border = colors.border;
                let __theme_colors_destructive = colors.destructive;
                move |state| {
                let mut base = base.clone();
                if state.multiple {
                    base = base
                        .h_auto()
                        .min_h(px(metrics.control_height))
                        .flex_nowrap()
                        .items_start()
                        .py(px(if tokens.size == ControlSize::Compact {
                            4.
                        } else {
                            6.
                        }));
                }
                if state.invalid {
                    base = base.shadow(field_ring(gpui::Hsla::from(__theme_colors_destructive).opacity(0.5)));
                }
                if state.disabled {
                    base = base.opacity(0.5);
                }
                ComboboxControlAppearance {
                    base,
                    focus: StyleRefinement::default()
                        .bg(style.surface.color(scheme, &tokens))
                        .shadow(field_ring(if state.invalid {
                            gpui::Hsla::from(__theme_colors_destructive).opacity(0.5)
                        } else {
                            gpui::Hsla::from(__theme_colors_border)
                        })),
                    transition: Some(transition(&tokens)),
                }
            }
            }
        },
        move |part| {
            Icon::new(match part {
                ComboboxGlyph::Trigger => IconName::ChevronDown,
                ComboboxGlyph::Indicator => IconName::CheckStroke,
                ComboboxGlyph::Clear | ComboboxGlyph::ChipRemove => IconName::X,
            })
            .size(if part == ComboboxGlyph::ChipRemove {
                if size == 14. { 10. } else { 12. }
            } else {
                size
            })
            .into_any_element()
        },
    );
    p.input = StyleRefinement::default()
        .min_w_0()
        .flex_1()
        .h(px(if tokens.size == ControlSize::Compact {
            20.
        } else {
            24.
        }))
        .border_0()
        .rounded_none()
        .p(px(0.))
        .bg(gpui::transparent_black())
        .text_color(gpui::Hsla::from(colors.foreground))
        .text_size(px(metrics.text_size))
        .line_height(px(if tokens.size == ControlSize::Compact {
            20.
        } else {
            24.
        }));
    p.input_placeholder_color = Some(gpui::Hsla::from(colors.muted_foreground));
    p.action = action_appearance(ComboboxGlyph::Trigger, &tokens, scheme).base;
    p.action_hover = StyleRefinement::default().text_color(gpui::Hsla::from(colors.foreground));
    p.action_active = StyleRefinement::default().bg(colors.active());
    p.action_focus = StyleRefinement::default().shadow(vec![
        gpui::BoxShadow::new(px(0.), px(0.), gpui::Hsla::from(colors.brand)).spread_radius(px(1.)),
    ]);
    p.action_transition = Some(StyleTransition::colors(gpui::Animation::new(
        Duration::from_millis(tokens.motion.animations.color.duration_ms),
    )));
    p.popup = StyleRefinement::default()
        .flex()
        .flex_col()
        .min_h_0()
        .max_h(px(300.))
        .rounded(px(tokens.shape.popup().radii(&tokens).container))
        .bg(style.surface.color(scheme, &tokens))
        .shadow(SurfaceLevel::Three.shadows(scheme, &tokens))
        .overflow_hidden()
        .font_family(tokens.typography.family.clone())
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(metrics.text_size))
        .line_height(px(metrics.line_height))
        .text_color(gpui::Hsla::from(colors.foreground));
    p.list = StyleRefinement::default()
        .relative()
        .flex()
        .flex_col()
        .p(px(4.));
    p.scroll_padding = gpui::Edges::all(px(4.));
    p.item = StyleRefinement::default()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .cursor_pointer()
        .h(px(metrics.control_height))
        .gap(px(metrics.gap))
        .px(px(if tokens.size == ControlSize::Compact {
            6.
        } else {
            8.
        }))
        .rounded(px(tokens.shape.popup().radii(&tokens).item))
        .text_color(gpui::Hsla::from(colors.muted_foreground));
    p.item_text = StyleRefinement::default()
        .min_w_0()
        .flex_1()
        .truncate()
        .py(px(4.))
        .my(px(-4.));
    p.item_highlighted = StyleRefinement::default().text_color(gpui::Hsla::from(colors.foreground));
    p.item_disabled = StyleRefinement::default().opacity(0.5);
    p.indicator = StyleRefinement::default()
        .flex_none()
        .size(px(size))
        .text_color(gpui::Hsla::from(colors.foreground));
    p.empty = StyleRefinement::default()
        .px(px(12.))
        .py(px(24.))
        .text_center()
        .text_color(gpui::Hsla::from(colors.muted_foreground));
    let compact = tokens.size == ControlSize::Compact;
    let caption = TextRole::Caption.metrics(tokens.size, &tokens);
    let chip_radius = match tokens.shape {
        Shape::Rounded => 6.,
        Shape::Pill => 9999.,
        Shape::Sharp => 1.,
    };
    p.chip = StyleRefinement::default()
        .flex()
        .flex_none()
        .max_w_full()
        .items_center()
        .h(px(if compact { 20. } else { 24. }))
        .gap(px(2.))
        .pl(px(8.))
        .pr(px(2.))
        .rounded(px(chip_radius))
        .bg(colors.hover())
        .text_color(gpui::Hsla::from(colors.foreground))
        .text_size(px(caption.size))
        .line_height(px(caption.line_height));
    let remove_radius = if tokens.shape == Shape::Rounded {
        4.
    } else {
        chip_radius
    };
    p.chip_remove = StyleRefinement::default()
        .size(px(if compact { 16. } else { 20. }))
        .rounded(px(remove_radius))
        .cursor_pointer();
    p.chip_remove_hover = StyleRefinement::default()
        .bg(colors.active())
        .text_color(gpui::Hsla::from(colors.foreground));
    p
}
fn list_facts(facts: &ComboboxListPresentation, session: u64) -> SelectionListFacts {
    SelectionListFacts {
        rows: facts
            .rows
            .iter()
            .map(|row| SelectionListRow {
                id: row.id.clone(),
                bounds: row.bounds,
                enabled: row.enabled,
                selected: row.selected && !facts.multiple,
            })
            .collect(),
        decorative_active_id: facts.active_id.clone(),
        keyboard_focused: if facts.keyboard_origin {
            facts.active_id.clone()
        } else {
            None
        },
        keyboard_origin: facts.keyboard_origin,
        viewport_bounds: facts.viewport_bounds,
        open: facts.open,
        open_session: session,
    }
}

struct FilterPresentation {
    open_session: u64,
    query: gpui::SharedString,
    revision: u64,
}

fn filter_presentation_session(
    id: &ElementId,
    facts: &ComboboxListPresentation,
    window: &mut Window,
    cx: &mut App,
) -> u64 {
    let state = window.use_keyed_state((id.clone(), "combobox-filter-presentation"), cx, |_, _| {
        FilterPresentation {
            open_session: facts.open_session,
            query: facts.query.clone(),
            revision: 0,
        }
    });
    state.update(cx, |state, _| {
        if state.open_session != facts.open_session || state.query != facts.query {
            state.open_session = facts.open_session;
            state.query = facts.query.clone();
            state.revision = state
                .revision
                .checked_add(1)
                .expect("Combobox presentation revision overflow");
        }
        state.revision
    })
}
/// Returns the native controlled widget with copy-owned visual values.
pub fn combobox<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    selected: Selection<T>,
    query: impl Into<gpui::SharedString>,
    open: bool,
    style: ComboboxStyle,
    window: &Window,
    cx: &App,
) -> kinu_ui::Combobox<T> {
    let id = id.into();
    presentation(
        id.clone(),
        kinu_ui::Combobox::new_selection(id, selected, query, open),
        style,
        window,
        cx,
    )
}

/// Decorates an existing native control while retaining editing, selection and input callbacks.
pub fn presentation<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    control: kinu_ui::Combobox<T>,
    style: ComboboxStyle,
    window: &Window,
    cx: &App,
) -> kinu_ui::Combobox<T> {
    let id = id.into();
    let tokens = style.tokens.clone();
    let scheme = scheme(window, cx);
    let colors = tokens.extras(scheme);
    let behind = id.clone();
    let control_appearance = appearance(style.clone(), scheme).control;
    let parts = ComboboxPartsPresentation::new()
        .retain_empty_height()
        .label(|label| CapTrimmed::new(label.clone(), label).into_any_element())
        .chip_list({
            let has_icon = style.icon.is_some();
            move |facts| {
                let style = StyleRefinement::default()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.));
                if facts.control.has_chips && !has_icon {
                    style.ml(px(-4.))
                } else {
                    style
                }
            }
        })
        .chip_label(
            StyleRefinement::default()
                .min_w_0()
                .truncate()
                .py(px(4.))
                .my(px(-4.)),
        )
        .chip_motion({
            let enter = popup_motion(tokens.motion.fast, px(0.)).enter;
            ComboboxChipMotion {
                enter,
                exit: tokens.motion.fast.exiting(),
                initial_opacity: 0.,
                initial_scale: 0.9,
                layout: tokens.motion.fast.spring,
            }
        })
        .chip_input(
            StyleRefinement::default()
                .flex_auto()
                .w_auto()
                .min_w(px(24.)),
        )
        .action({
            let tokens = tokens.clone();
            move |kind| action_appearance(kind, &tokens, scheme)
        })
        .control({
            let tokens = tokens.clone();
            let style = style.clone();
            {
                let __theme_colors_border = colors.border;
                let __theme_colors_hover = colors.hover();
                move |facts| {
                let mut appearance = control_appearance(facts.control);
                if facts.focused {
                    appearance.base = appearance.base.bg(style.surface.color(scheme, &tokens));
                    if !facts.control.invalid {
                        appearance.base = appearance.base.shadow(field_ring(gpui::Hsla::from(__theme_colors_border)));
                    }
                } else if facts.hovered && !facts.control.disabled {
                    appearance.base = appearance.base.bg(__theme_colors_hover);
                    if !facts.control.invalid {
                        appearance.base = appearance.base.shadow(field_ring(gpui::Hsla::from(__theme_colors_border)));
                    }
                }
                appearance
            }
            }
        })
        .indicator_keep_mounted(true)
        .separate_clear_slot(true)
        .item_selected(StyleRefinement::default().text_color(gpui::Hsla::from(colors.foreground)))
        .item_transition(StyleTransition::colors(gpui::Animation::new(
            Duration::from_millis(tokens.motion.animations.color.duration_ms),
        )))
        .indicator({
            let tokens = tokens.clone();
            {
                let __theme_colors_foreground = colors.foreground;
                move |glyph, selection, window, cx| {
                let now = cx.background_executor().now();
                let runtime =
                    window.use_keyed_state((glyph.id.clone(), "flow-combobox-tick"), cx, |_, _| {
                        StrokeReveal::new(
                            selection.open_session,
                            selection.initially_selected,
                            now,
                            tokens.motion.curves,
                        )
                    });
                let (progress, done) = runtime.update(cx, |state, _| {
                    state.update_animations(
                        selection.open_session,
                        selection.selected,
                        selection.initially_selected,
                        now,
            tokens.motion.animations.check_draw,
            tokens.motion.animations.check_retract,
        );
                    state.sample(now)
                });
                if !done {
                    window.request_animation_frame();
                }
                Icon::new(IconName::CheckStroke)
                    .size(if tokens.size == ControlSize::Compact {
                        14.
                    } else {
                        16.
                    })
                    .stroke_width(2.)
                    .stroke_direction(gpui::SvgStrokeDirection::Reverse)
                    .stroke_progress(progress)
                    .text_color(gpui::Hsla::from(__theme_colors_foreground))
                    .into_any_element()
            }
            }
        });
    let parts = match style.icon {
        Some(icon) => {
            let prefix_id: ElementId = (id.clone(), "leading-icon").into();
            let tokens = tokens.clone();
            parts.control_prefix(move |facts, _, _| {
                let colors = tokens.extras(scheme);
                let size = if tokens.size == ControlSize::Compact {
                    14.
                } else {
                    16.
                };
                AnimatedArtwork::new(
                    prefix_id.clone(),
                    if facts.focused {
                        gpui::Hsla::from(colors.foreground)
                    } else {
                        gpui::Hsla::from(colors.muted_foreground)
                    },
                    if facts.focused { 2. } else { 1.5 },
                    Duration::from_millis(tokens.motion.animations.color.duration_ms),
                    tokens.motion.animations.color.easing,
                    move |color, stroke| {
                        Icon::new(icon)
                            .size(size)
                            .stroke_width(stroke)
                            .text_color(color)
                            .into_any_element()
                    },
                )
                .into_any_element()
            })
        }
        None => parts,
    };
    control
        .appearance(appearance(style.clone(), scheme))
        .parts_presentation(parts)
        .auto_highlight(true)
        .side_offset(px(6.))
        .motion(popup_motion(tokens.motion.fast, px(4.)))
        .motion_axes(kinu_ui::PopupMotionAxes::Vertical)
        .list_layers(ComboboxListLayers::new().behind({
            let tokens = tokens.clone();
            let selected_background = style.selected_background;
            {
                let __theme_colors_active = colors.active();
                move |facts, window, cx| {
                let session = filter_presentation_session(&behind, facts, window, cx);
                let mut background_facts = list_facts(facts, session);
                if !selected_background {
                    for row in &mut background_facts.rows {
                        row.selected = false;
                    }
                }
                let hover = selection_background(
                    &behind,
                    &background_facts,
                    tokens.clone(),
                    scheme,
                    window,
                    cx,
                );
                if selected_background && facts.multiple && facts.open {
                    let rows = facts
                        .rows
                        .iter()
                        .map(|row| SelectionRow {
                            bounds: row.bounds.map(|bounds| {
                                gpui::Bounds::new(
                                    bounds.origin - facts.viewport_bounds.origin,
                                    bounds.size,
                                )
                            }),
                            selected: row.selected,
                        })
                        .collect();
                    div()
                        .size_full()
                        .child(SelectionBackgrounds::new(
                            (
                                behind.clone(),
                                gpui::SharedString::from(format!("checked-{session}")),
                            ),
                            rows,
                            px(tokens.shape.popup().radii(&tokens).item),
                            __theme_colors_active,
                            tokens.motion.moderate,
                            tokens.clone(),
                        ))
                        .child(hover)
                        .into_any_element()
                } else {
                    hover
                }
            }
            }
        }))
        .viewport_presentation({
            let tokens = tokens.clone();
            move |viewport, window, cx| {
                viewport
                    .scrollbar(scrollbar(
                        gpui::Axis::Vertical,
                        tokens.clone(),
                        self::scheme(window, cx),
                    ))
                    .scroll_fade(ScrollFade::new(gpui::Axis::Vertical, px(32.)))
            }
        })
}
