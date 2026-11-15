use super::hover::{
    HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverSnapshot, HoverTarget,
};
use super::motion::TimedValue;
use super::tokens::{
    CapTrimmed, ThemeScheme, Shape, ControlSize, SurfaceLevel, TextRole, ComponentTheme,
};
use crate::ui::icon::{Icon, IconName};
use gpui::{
    AnimationExt, AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels, Refineable,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, fill, linear_color_stop,
    linear_gradient, point, px, relative,
};
use kinu_ui::{
    Calendar, CalendarAppearance, CalendarCaptionFrame, CalendarDate, CalendarDayContentFacts,
    CalendarDayDetail, CalendarDayState, CalendarGridFrame, CalendarHeaderFacts,
    CalendarHeaderLayout, CalendarHeaderPresentation, CalendarMonthCompletion, CalendarMonthMotion,
    CalendarMonthSize, CalendarNavigation, CalendarPresentation, CalendarStripFrame, CalendarValue,
    CalendarVisualFacts, ColorScheme,
};
use std::{rc::Rc, time::Duration};

/// Editable visual presentation around the native controlled date grid.
pub fn calendar_with_tokens(
    id: impl Into<ElementId>,
    value: CalendarValue,
    month: CalendarDate,
    today: CalendarDate,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> Calendar {
    presentation(
        Calendar::new(id, value, month, today)
            .restart_range_on_select()
            .orientation(kinu_ui::CalendarOrientation::Auto),
        tokens.clone(),
        window,
        cx,
    )
}

/// Styles an existing calendar without replacing selection, month or focus ownership.
pub fn presentation(calendar: Calendar, tokens: ComponentTheme, window: &Window, cx: &App) -> Calendar {
    let cell_size = match tokens.size {
        ControlSize::Default => px(36.),
        ControlSize::Compact => px(32.),
    };
    sized_presentation(calendar, cell_size, tokens.clone(), window, cx)
}

/// Creates a calendar whose custom cell size also sizes its caption and weekday rows.
pub fn calendar_with_cell_size_with_tokens(
    id: impl Into<ElementId>,
    value: CalendarValue,
    month: CalendarDate,
    today: CalendarDate,
    cell_size: Pixels,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> Calendar {
    assert!(
        f32::from(cell_size).is_finite() && cell_size > px(0.),
        "Flow Calendar: finite positive cell size required, got {cell_size:?}"
    );
    sized_presentation(
        Calendar::new(id, value, month, today)
            .restart_range_on_select()
            .orientation(kinu_ui::CalendarOrientation::Auto),
        cell_size,
        tokens.clone(),
        window,
        cx,
    )
}

fn sized_presentation(
    calendar: Calendar,
    cell_size: Pixels,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> Calendar {
    let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    };
    let colors = tokens.extras(scheme);
    let picking_start = match calendar.selected_value() {
        CalendarValue::Range(Some(range)) if range.end().is_none() => Some(range.start()),
        _ => None,
    };
    let typography = TextRole::Body.metrics(tokens.size, &tokens);
    let caption = TextRole::Caption.metrics(tokens.size, &tokens);
    let radius = calendar_radius(cell_size, &tokens);
    let normal = tokens.typography.normal;
    let semibold = tokens.typography.semibold;
    let tabular_numbers = super::tokens::tabular_numbers();
    let mut appearance = CalendarAppearance::default();
    appearance.root = StyleRefinement::default()
        .p(px(8.))
        .font_family(tokens.typography.family.clone())
        .text_color(gpui::Hsla::from(colors.foreground))
        .text_size(px(typography.size))
        .line_height(px(typography.line_height));
    appearance.months = StyleRefinement::default().flex().gap(px(24.));
    appearance.month = StyleRefinement::default().flex().flex_col();
    appearance.header = StyleRefinement::default().h(cell_size).mb(px(4.)).w_full();
    appearance.caption = StyleRefinement::default()
        .pl(px(8.))
        .font_weight(semibold.weight)
        .font_variations(semibold.variations());
    appearance.cell_size = cell_size;
    appearance.weekday_row =
        StyleRefinement::default().bg(SurfaceLevel::inherited_color(window, scheme, &tokens));
    appearance.week_number = StyleRefinement::default().opacity(0.6);
    appearance.weekday = StyleRefinement::default()
        .font_features(tabular_numbers.clone())
        .h(px((f32::from(cell_size) * 0.8).floor()))
        .flex()
        .items_center()
        .justify_center()
        .text_color(gpui::Hsla::from(colors.muted_foreground))
        .text_size(px(caption.size))
        .line_height(px(caption.line_height))
        .font_weight(normal.weight)
        .font_variations(normal.variations());
    appearance.day = Rc::new({
        let __theme_colors_background = colors.background;
        let __theme_colors_foreground = colors.foreground;
        let __theme_colors_muted_foreground = colors.muted_foreground;
        move |state: CalendarDayState| {
        let weight = if state.today { semibold } else { normal };
        let mut style = StyleRefinement::default()
            .relative()
            .p(px(0.))
            .border_0()
            .rounded(radius)
            .font_features(tabular_numbers.clone())
            .text_size(px(typography.size))
            .line_height(px(typography.line_height))
            .font_weight(weight.weight)
            .font_variations(weight.variations())
            .text_color(gpui::Hsla::from(__theme_colors_foreground))
            .cursor_pointer();
        if state.range_middle {
            style = style.rounded_none();
        } else if state.selected {
            style = style.text_color(gpui::Hsla::from(__theme_colors_background));
            if picking_start.is_none() {
                style = style.bg(gpui::Hsla::from(__theme_colors_foreground));
            }
        } else if state.outside {
            style = style.text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).opacity(0.6);
        }
        if state.disabled {
            style = style.text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).opacity(0.5).cursor_default();
        }
        style
    }
    });
    appearance.day_hover = Rc::new(|_| StyleRefinement::default());
    appearance.day_focus = calendar_focus_style(gpui::Hsla::from(colors.brand));
    appearance.navigation = StyleRefinement::default()
        .p(px(0.))
        .border_0()
        .rounded(radius)
        .text_color(gpui::Hsla::from(colors.foreground));
    appearance.navigation_disabled = StyleRefinement::default().opacity(0.5);
    appearance.navigation_hover = StyleRefinement::default();
    appearance.navigation_focus = appearance.day_focus.clone();
    appearance.navigation_icon =
        Rc::new(|direction| navigation_icon(direction, kinu_ui::CalendarOrientation::Horizontal));
    appearance.transition = Some(gpui::StyleTransition::new(
        tokens.motion.animations.color.animation(),
    ));
    let focus_style = appearance.day_focus.clone();
    calendar
        .appearance(appearance)
        .header_layout(CalendarHeaderLayout::Trailing)
        .presentation(
            CalendarPresentation::new(
                {
                    let tokens = tokens.clone();
                    move |facts, window, cx| {
                        calendar_background(facts, tokens.clone(), scheme, radius, window, cx)
                    }
                },
                {
                    let tokens = tokens.clone();
                    move |facts, window, cx| {
                        calendar_overlay(
                            facts,
                            tokens.clone(),
                            scheme,
                            radius,
                            focus_style.clone(),
                            window,
                            cx,
                        )
                    }
                },
                {
                    let tokens = tokens.clone();
                    move |id, direction, button, window, cx| {
                        let (key, label) = match direction {
                            CalendarNavigation::Previous => {
                                ("calendar-prev-tooltip", "Previous month")
                            }
                            CalendarNavigation::Next => ("calendar-next-tooltip", "Next month"),
                        };
                        let open = window.use_keyed_state((id.clone(), key), cx, |_, _| false);
                        let visible = *open.read(cx);
                        let tooltip = super::tooltip::tooltip_with_tokens(
                            key,
                            visible,
                            label,
                            tokens.clone(),
                            window,
                            cx,
                        )
                        .trigger(button)
                        .w_full()
                        .h_auto()
                        .aspect_ratio(1.)
                        .max_w(cell_size)
                        .max_h(cell_size)
                        .on_open_change(move |value, _, _, cx| {
                            open.update(cx, |open, cx| {
                                if *open != value {
                                    *open = value;
                                    cx.notify();
                                }
                            })
                        })
                        .into_any_element();
                        gpui::deferred(tooltip).with_priority(2).into_any_element()
                    }
                },
            )
            .focus_in_presentation()
            .navigation_icon(navigation_icon)
            .header(move |facts: CalendarHeaderFacts| {
                let layout = if facts.count.get() > 1
                    && facts.orientation == kinu_ui::CalendarOrientation::Horizontal
                {
                    CalendarHeaderLayout::Split
                } else {
                    CalendarHeaderLayout::Trailing
                };
                let week_column = if facts.fill {
                    px(0.)
                } else {
                    cell_size * (facts.columns - 7.)
                };
                CalendarHeaderPresentation {
                    layout,
                    caption: StyleRefinement::default().pl(week_column
                        + if layout == CalendarHeaderLayout::Trailing {
                            px(8.)
                        } else {
                            px(0.)
                        }),
                    previous: if layout == CalendarHeaderLayout::Split {
                        StyleRefinement::default().translate_x(week_column)
                    } else {
                        StyleRefinement::default()
                    },
                    next: StyleRefinement::default(),
                }
            })
            .month_motion(
                CalendarMonthMotion::observed(
                    {
                        let tokens = tokens.clone();
                        move |frame, window, cx| {
                            month_caption(frame, cell_size, tokens.clone(), window, cx)
                        }
                    },
                    {
                        let tokens = tokens.clone();
                        move |frame, window, cx| {
                            month_grid(frame, cell_size, tokens.clone(), window, cx)
                        }
                    },
                )
                .strip(move |frame, window, cx| month_strip(frame, cell_size, window, cx)),
            ),
        )
        .day_underlay({
            let __theme_colors_foreground = colors.foreground;
            move |date, _, _, _| {
            if picking_start == Some(date) {
                div()
                    .size_full()
                    .rounded(radius)
                    .bg(gpui::Hsla::from(__theme_colors_foreground))
                    .into_any_element()
            } else {
                gpui::Empty.into_any_element()
            }
        }
        })
        .prepared_day_content(move |facts: CalendarDayContentFacts, _, _| {
            let date = facts.date;
            let state = facts.state;
            let has_detail = facts.detail.is_some();
            let mut content = div()
                .relative()
                .size_full()
                .flex()
                .flex_col()
                .gap(px(8.))
                .items_center()
                .justify_center()
                .child({
                    let label = date.format("%-d").to_string();
                    CapTrimmed::new(label.clone(), label)
                });
            if let Some(detail) = facts.detail {
                content = content.child(detail.into_content());
            }
            if state.today && !has_detail {
                content = content.child(TodayDot);
            }
            content.into_any_element()
        })
}

fn calendar_radius(cell_size: Pixels, tokens: &ComponentTheme) -> Pixels {
    match tokens.shape {
        Shape::Pill => cell_size / 2.,
        Shape::Rounded | Shape::Sharp => px(tokens.shape.radii(tokens).item),
    }
}

#[derive(gpui::IntoElement)]
struct TodayDot;
impl gpui::RenderOnce for TodayDot {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .absolute()
            .bottom(relative(0.14))
            .left(relative(0.5))
            .ml(px(-2.))
            .size(px(4.))
            .rounded_full()
            .bg(window.text_style().color)
    }
}

/// Applies Flow typography and spacing to a day's descriptive detail line.
pub fn day_detail_with_tokens(
    description: impl Into<gpui::SharedString>,
    content: impl IntoElement,
    tokens: ComponentTheme,
) -> CalendarDayDetail {
    let metrics = TextRole::Caption.metrics(tokens.size, &tokens);
    let description = description.into();
    CalendarDayDetail::new(
        description.clone(),
        div()
            .flex()
            .justify_center()
            .font_weight(tokens.typography.normal.weight)
            .font_variations(tokens.typography.normal.variations())
            .text_size(px(metrics.size))
            .line_height(px(metrics.line_height))
            .child(CapTrimmed::new(description, content)),
    )
}

struct CalendarLayerState {
    days: HoverMotion,
    navigation: HoverMotion,
    focus: HoverMotion,
    committed: Option<kinu_ui::CalendarRange>,
    ghost: Option<CalendarGhost>,
}
struct CalendarGhost {
    range: kinu_ui::CalendarRange,
    fade: TimedValue,
}
struct CalendarLayers {
    days: HoverSnapshot,
    navigation: HoverSnapshot,
    focus: HoverSnapshot,
    ghost: Option<(kinu_ui::CalendarRange, f32)>,
}
fn calendar_snapshots(
    facts: &CalendarVisualFacts,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> CalendarLayers {
    let runtime = window.use_keyed_state((facts.id.clone(), "flow-calendar-layers"), cx, |_, _| {
        CalendarLayerState {
            days: HoverMotion::new(),
            navigation: HoverMotion::new(),
            focus: HoverMotion::new(),
            committed: match facts.value {
                CalendarValue::Range(Some(range)) if range.end().is_some() => Some(range),
                _ => None,
            },
            ghost: None,
        }
    });
    let now = cx.background_executor().now();
    runtime.update(cx, |runtime, _| {
        let committed = match facts.value {
            CalendarValue::Range(Some(range)) if range.end().is_some() => Some(range),
            _ => None,
        };
        if runtime.committed != committed {
            if let Some(previous) = runtime.committed.filter(|_| committed.is_none()) {
                let mut fade = TimedValue::new(1., now);
                fade.retarget(0., now, tokens.motion.moderate.exit, gpui::linear);
                runtime.ghost = Some(CalendarGhost {
                    range: previous,
                    fade,
                });
            }
            runtime.committed = committed;
        }
        let ghost = runtime.ghost.as_ref().and_then(|ghost| {
            let (opacity, finished) = ghost.fade.sample(now, gpui::linear);
            if finished {
                None
            } else {
                window.request_animation_frame();
                Some((ghost.range, opacity))
            }
        });
        if ghost.is_none() {
            runtime.ghost = None;
        }
        if let Some(day) = facts.hovered.and_then(|date| {
            facts
                .days
                .iter()
                .find(|day| day.date == date && !day.state.disabled)
        }) {
            let bounds = day
                .button_bounds
                .expect("Flow Calendar hover requires the measured native button");
            runtime.days.update(
                bounds.center(),
                std::iter::once(HoverItem {
                    id: format!("day-{}", day.date).into(),
                    bounds,
                    enabled: true,
                }),
                HoverAxis::Both,
                HoverTarget::Containing,
            );
        } else {
            runtime.days.clear();
        }
        if let Some(nav) = facts.hovered_navigation.and_then(|direction| {
            facts
                .navigation
                .iter()
                .find(|nav| nav.direction == direction && nav.enabled)
        }) {
            runtime.navigation.update(
                nav.bounds.center(),
                std::iter::once(HoverItem {
                    id: if nav.direction == CalendarNavigation::Previous {
                        "previous".into()
                    } else {
                        "next".into()
                    },
                    bounds: nav.bounds,
                    enabled: true,
                }),
                HoverAxis::Horizontal,
                HoverTarget::Containing,
            );
        } else {
            runtime.navigation.clear();
        }
        if let Some(day) = &facts.focus_visible {
            let bounds = day
                .button_bounds
                .expect("Flow Calendar focus requires the measured native button");
            runtime.focus.update(
                bounds.center(),
                std::iter::once(HoverItem {
                    id: format!("focus-{}", day.date).into(),
                    bounds,
                    enabled: true,
                }),
                HoverAxis::Both,
                HoverTarget::Containing,
            );
        } else {
            runtime.focus.clear();
        }
        let local = |mut snapshot: HoverSnapshot| {
            snapshot.bounds = snapshot
                .bounds
                .map(|bounds| gpui::Bounds::new(bounds.origin - facts.bounds.origin, bounds.size));
            snapshot
        };
        CalendarLayers {
            days: local(runtime.days.snapshot()),
            navigation: local(runtime.navigation.snapshot()),
            focus: local(runtime.focus.snapshot()),
            ghost,
        }
    })
}
fn preview_glides(facts: &CalendarVisualFacts) -> bool {
    matches!((facts.value, facts.display_value), (CalendarValue::Range(Some(original)), CalendarValue::Range(Some(displayed))) if original.end().is_none() && displayed.end().is_some() && facts.hovered.is_some_and(|day| day != original.start()))
}
fn filled_hover(facts: &CalendarVisualFacts) -> bool {
    facts.hovered.is_some_and(|date| match facts.display_value {
        CalendarValue::Single(selected) => selected == Some(date),
        CalendarValue::Range(Some(range)) => date == range.start() || range.end() == Some(date),
        CalendarValue::Range(None) => false,
    })
}
struct CalendarHandover {
    picking_end: Option<CalendarDate>,
    fill: Option<(CalendarDate, std::time::Instant)>,
}
impl CalendarHandover {
    fn update(
        &mut self,
        facts: &CalendarVisualFacts,
        now: std::time::Instant,
        hold: Duration,
    ) -> Option<CalendarDate> {
        let picking =
            matches!(facts.value, CalendarValue::Range(Some(range)) if range.end().is_none());
        if picking {
            self.picking_end = match (facts.value, facts.display_value) {
                (CalendarValue::Range(Some(pending)), CalendarValue::Range(Some(displayed)))
                    if displayed.end().is_some() =>
                {
                    if displayed.start() != pending.start() {
                        Some(displayed.start())
                    } else {
                        displayed.end()
                    }
                }
                _ => None,
            };
        } else if let Some(end) = self.picking_end.take() {
            if matches!(facts.value, CalendarValue::Range(Some(range)) if range.end().is_some() && (range.start() == end || range.end() == Some(end)))
            {
                self.fill = Some((end, now + hold));
            }
        }
        if self.fill.is_some_and(|(day, until)| now >= until || !matches!(facts.value, CalendarValue::Range(Some(range)) if range.end().is_some() && (range.start() == day || range.end() == Some(day)))) { self.fill = None; }
        self.fill.map(|(day, _)| day)
    }
}
fn calendar_handover(
    facts: &CalendarVisualFacts,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> Option<CalendarDate> {
    let state = window.use_keyed_state((facts.id.clone(), "flow-calendar-handover"), cx, |_, _| {
        CalendarHandover {
            picking_end: None,
            fill: None,
        }
    });
    let now = cx.background_executor().now();
    let fill = state.update(cx, |state, _| {
        state.update(facts, now, tokens.motion.moderate.exit)
    });
    if fill.is_some() {
        window.request_animation_frame();
    }
    fill
}

fn calendar_background(
    facts: &CalendarVisualFacts,
    tokens: ComponentTheme,
    scheme: ThemeScheme,
    radius: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyElement {
    let colors = tokens.extras(scheme);
    let layers = calendar_snapshots(facts, tokens.clone(), window, cx);
    let days = layers.days;
    let navigation = layers.navigation;
    let preview = preview_glides(facts);
    let pressed = facts.pressed && !filled_hover(facts);
    let mut background = div().relative().size_full();
    if let Some((range, opacity)) = layers.ghost {
        background = background.child(
            div()
                .absolute()
                .inset_0()
                .opacity(opacity)
                .child(range_bands(facts, range, colors.hover()))
                .child(range_ends(facts, range, gpui::Hsla::from(colors.foreground), radius)),
        );
    }
    if let CalendarValue::Range(Some(range)) = facts.display_value {
        background = background.child(range_bands(facts, range, colors.hover()));
    }
    if let Some(end) = calendar_handover(facts, tokens.clone(), window, cx) {
        background = background.child(range_ends(
            facts,
            kinu_ui::CalendarRange::new(end, Some(end)),
            gpui::Hsla::from(colors.foreground),
            radius,
        ));
    }
    let press_tokens = tokens.clone();
    let days = background
        .child(
            HoverHighlight::new(
                "day-hover",
                days,
                if preview {
                    gpui::Hsla::from(colors.foreground)
                } else {
                    gpui::transparent_black()
                },
                radius,
                tokens.motion.fast,
            )
            .initial_opacity(0.)
            .surface({
                let press_color = if pressed { colors.active() } else { colors.hover() };
                move |surface| {
                    if preview {
                        surface
                    } else {
                        surface.child(calendar_press_surface(pressed, press_color, radius, &press_tokens))
                    }
                }
            }),
        )
        .into_any_element();
    div()
        .relative()
        .size_full()
        .child(calendar_layer_mask(days, facts))
        .child(
            HoverHighlight::new(
                "nav-hover",
                navigation,
                colors.hover(),
                radius,
                tokens.motion.fast,
            )
            .initial_opacity(0.),
        )
        .into_any_element()
}
fn calendar_press_animation(pressed: bool, tokens: &ComponentTheme) -> gpui::Animation {
    if pressed {
        tokens.motion.animations.press_enter.animation()
    } else {
        tokens.motion.animations.press_exit.animation()
    }
}
fn calendar_press_surface(
    pressed: bool,
    color: gpui::Hsla,
    radius: Pixels,
    tokens: &ComponentTheme,
) -> impl IntoElement {
    div()
        .id("press-spread")
        .absolute()
        .inset(px(1.))
        .rounded(radius)
        .shadow(vec![
            gpui::BoxShadow::new(px(0.), px(0.), color).spread_radius(px(if pressed {
                0.
            } else {
                1.
            })),
        ])
        .transition(
            gpui::StyleTransition::new(
                calendar_press_animation(pressed, tokens),
            )
            .properties([gpui::StyleTransitionProperty::BoxShadow]),
        )
        .child(
            div()
                .id("press-color")
                .absolute()
                .inset_0()
                .rounded(radius)
                .bg(color)
                .transition(gpui::StyleTransition::colors(
                    tokens.motion.animations.color.animation()
                    .with_easing(tokens.motion.curves.surface.curve()),
                )),
        )
}
fn calendar_overlay(
    facts: &CalendarVisualFacts,
    tokens: ComponentTheme,
    scheme: ThemeScheme,
    radius: Pixels,
    focus_style: StyleRefinement,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyElement {
    let layers = calendar_snapshots(facts, tokens.clone(), window, cx);
    let mut days = layers.days;
    if !filled_hover(facts) {
        days.active = None;
    }
    days.bounds = days.bounds.map(|bounds| bounds.dilate(px(-1.)));
    let pressed = facts.pressed;
    let ring = HoverHighlight::new(
        "day-hover-ring",
        days,
        gpui::transparent_black(),
        (radius - px(1.)).max(px(0.)),
        tokens.motion.fast,
    )
    .surface({
        let tokens = tokens.clone();
        move |surface| {
            surface.child(
                div()
                    .id("filled-press-ring")
                    .absolute()
                    .inset_0()
                    .rounded((radius - px(1.)).max(px(0.)))
                    .border(px(1.))
                    .border_color(gpui::Hsla::from((tokens.extras(scheme)).background))
                    .opacity(if pressed { 1. } else { 0.4 })
                    .transition(gpui::StyleTransition::opacity(
                        tokens.motion.animations.color.animation()
                        .with_easing(tokens.motion.curves.surface.curve()),
                    )),
            )
        }
    })
    .initial_opacity(0.)
    .into_any_element();
    let focus = HoverHighlight::new(
        "day-keyboard-focus",
        layers.focus,
        gpui::transparent_black(),
        radius,
        tokens.motion.fast,
    )
    .surface(move |mut surface| {
        surface.style().refine(&focus_style);
        surface
    })
    .initial_opacity(0.)
    .into_any_element();
    calendar_layer_mask(
        div()
            .relative()
            .size_full()
            .child(ring)
            .child(focus)
            .into_any_element(),
        facts,
    )
}

fn range_bands(
    facts: &CalendarVisualFacts,
    range: kinu_ui::CalendarRange,
    color: gpui::Hsla,
) -> gpui::AnyElement {
    let mut layer = div().absolute().inset_0();
    let Some(end) = range.end() else {
        return layer.into_any_element();
    };
    if range.start() == end {
        return layer.into_any_element();
    }
    for day in facts
        .days
        .iter()
        .filter(|day| day.date >= range.start() && day.date <= end)
    {
        let neighbor = |row: usize, column: usize| {
            facts.days.iter().find(|other| {
                other.month == day.month && other.row == row && other.column == column
            })
        };
        let above = day
            .row
            .checked_sub(1)
            .and_then(|row| neighbor(row, day.column));
        let below = neighbor(day.row + 1, day.column);
        let at_left =
            |other: &kinu_ui::CalendarDayVisual| other.date > range.start() && other.date <= end;
        let at_right =
            |other: &kinu_ui::CalendarDayVisual| other.date >= range.start() && other.date < end;
        let edge_left = day.date > range.start()
            && day
                .column
                .checked_sub(1)
                .and_then(|column| neighbor(day.row, column))
                .is_none();
        let edge_right = day.date < end && neighbor(day.row, day.column + 1).is_none();
        let mut bounds = day.bounds;
        if day.date == range.start() {
            bounds.origin.x += bounds.size.width / 2.;
            bounds.size.width /= 2.;
        }
        if day.date == end {
            bounds.size.width /= 2.;
        }
        layer = layer.child(
            div()
                .absolute()
                .left(bounds.origin.x - facts.bounds.origin.x)
                .top(bounds.origin.y - facts.bounds.origin.y)
                .w(bounds.size.width)
                .h(bounds.size.height)
                .bg(color)
                .rounded_tl(px(if edge_left && !above.is_some_and(at_left) {
                    2.
                } else {
                    0.
                }))
                .rounded_bl(px(if edge_left && !below.is_some_and(at_left) {
                    2.
                } else {
                    0.
                }))
                .rounded_tr(px(if edge_right && !above.is_some_and(at_right) {
                    2.
                } else {
                    0.
                }))
                .rounded_br(px(if edge_right && !below.is_some_and(at_right) {
                    2.
                } else {
                    0.
                })),
        );
    }
    layer.into_any_element()
}
fn range_ends(
    facts: &CalendarVisualFacts,
    range: kinu_ui::CalendarRange,
    color: gpui::Hsla,
    radius: Pixels,
) -> gpui::AnyElement {
    let mut layer = div().absolute().inset_0();
    for day in facts
        .days
        .iter()
        .filter(|day| day.date == range.start() || range.end() == Some(day.date))
    {
        let bounds = day
            .button_bounds
            .expect("Flow Calendar endpoint requires the measured native button");
        layer = layer.child(
            div()
                .absolute()
                .left(bounds.origin.x - facts.bounds.origin.x)
                .top(bounds.origin.y - facts.bounds.origin.y)
                .w(bounds.size.width)
                .h(bounds.size.height)
                .rounded(radius)
                .bg(color),
        );
    }
    layer.into_any_element()
}

#[derive(Clone, Copy)]
enum MonthOpacity {
    Solid,
    Crossfade,
}
#[derive(Clone, Copy)]
enum MonthAlignment {
    Start,
    Center,
}
struct MonthSlide {
    id: ElementId,
    owner: gpui::Entity<CalendarWorldMotion>,
    part: MonthPart,
    slot: usize,
    month: CalendarDate,
    previous_month: CalendarDate,
    current: gpui::AnyElement,
    previous: Option<gpui::AnyElement>,
    axis: gpui::Axis,
    direction: i32,
    travel: Pixels,
    geometry: Option<MonthGeometry>,
    opacity: MonthOpacity,
    alignment: MonthAlignment,
}
struct MonthSlideOutput {
    element: gpui::AnyElement,
    settled: Vec<Rc<std::cell::Cell<bool>>>,
}
fn month_slide(frame: MonthSlide, tokens: ComponentTheme) -> MonthSlideOutput {
    let current_settled = Rc::new(std::cell::Cell::new(false));
    let previous_settled = Rc::new(std::cell::Cell::new(frame.previous.is_none()));
    let spec = MonthWorldSpec {
        month: frame.month,
        part: frame.part,
        axis: MonthAxis::from_axis(frame.axis),
        slot: frame.slot,
        presence: MonthPresence::Entering,
        travel: f32::from(frame.travel),
        direction: frame.direction as f32,
        opacity: frame.opacity,
    };
    let current = moving_month(
        frame.current,
        frame.owner.clone(),
        spec,
        frame.alignment,
        frame.geometry.clone(),
        tokens.clone(),
        current_settled.clone(),
    );
    let mut layer = div().id(frame.id).relative().size_full().child(current);
    if let Some(previous) = frame.previous {
        let spec = MonthWorldSpec {
            month: frame.previous_month,
            presence: MonthPresence::Exiting,
            ..spec
        };
        layer = layer.child(moving_month(
            previous,
            frame.owner,
            spec,
            frame.alignment,
            frame.geometry,
            tokens.clone(),
            previous_settled.clone(),
        ));
    }
    MonthSlideOutput {
        element: layer.into_any_element(),
        settled: vec![current_settled, previous_settled],
    }
}
fn resting_month(
    id: ElementId,
    owner: gpui::Entity<CalendarWorldMotion>,
    month: CalendarDate,
    part: MonthPart,
    axis: gpui::Axis,
    slot: usize,
    current: AnyElement,
    alignment: MonthAlignment,
    tokens: ComponentTheme,
) -> MonthSlideOutput {
    let settled = Rc::new(std::cell::Cell::new(false));
    let spec = MonthWorldSpec {
        month,
        part,
        axis: MonthAxis::from_axis(axis),
        slot,
        presence: MonthPresence::Resting,
        travel: 0.,
        direction: 0.,
        opacity: MonthOpacity::Solid,
    };
    let element = moving_month(
        current,
        owner,
        spec,
        alignment,
        None,
        tokens.clone(),
        settled.clone(),
    );
    MonthSlideOutput {
        element: div()
            .id(id)
            .relative()
            .size_full()
            .child(element)
            .into_any_element(),
        settled: vec![settled],
    }
}
fn report_month_completion(
    completion: &Option<CalendarMonthCompletion>,
    id: &ElementId,
    settled: &[Rc<std::cell::Cell<bool>>],
) {
    if let Some(completion) = completion {
        let segment = format!("{id:?}");
        if settled.iter().all(|value| value.get()) {
            completion.mark_finished(segment);
        } else {
            completion.mark_pending(segment);
        }
    }
}
fn month_caption(
    mut frame: CalendarCaptionFrame,
    cell: Pixels,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyElement {
    let weight = tokens.typography.semibold;
    let caption = |month: CalendarDate, content: AnyElement| {
        div()
            .flex_1()
            .min_w(px(0.))
            .font_weight(weight.weight)
            .font_variations(weight.variations())
            .child(CapTrimmed::new(month.format("%B %Y").to_string(), content))
            .into_any_element()
    };
    frame.current = caption(frame.month, frame.current);
    if let (Some(month), Some(previous)) = (frame.previous_month, frame.previous.take()) {
        frame.previous = Some(caption(month, previous));
    }
    if frame.fill {
        return fill_month_caption(frame, cell, tokens.clone(), window, cx);
    }
    let owner = calendar_world_motion(&frame.owner, window, cx);
    let previous_month = frame.previous_month.filter(|_| !cx.reduce_motion());
    let travel = match frame.axis {
        gpui::Axis::Horizontal => cell * frame.columns + px(24.),
        gpui::Axis::Vertical => cell * frame.stride_rows as f32 + cell + px(20.),
    };
    let travel = if frame.single { travel / 3. } else { travel };
    let id = frame.id.clone();
    let completion = frame.completion;
    let slide = if let Some(previous_month) = previous_month {
        month_slide(
            MonthSlide {
                id: frame.id.clone(),
                owner: owner.clone(),
                part: MonthPart::Caption,
                slot: frame.index,
                month: frame.month,
                previous_month,
                current: frame.current,
                previous: frame.previous,
                axis: frame.axis,
                direction: frame.direction,
                travel,
                geometry: None,
                opacity: if frame.single {
                    MonthOpacity::Crossfade
                } else {
                    MonthOpacity::Solid
                },
                alignment: MonthAlignment::Center,
            },
            tokens.clone(),
        )
    } else {
        resting_month(
            frame.id.clone(),
            owner,
            frame.month,
            MonthPart::Caption,
            frame.axis,
            frame.index,
            frame.current,
            MonthAlignment::Center,
            tokens.clone(),
        )
    };
    let stride = cell * frame.columns + px(24.);
    let first = frame.index == 0;
    let last = frame.index + 1 == frame.count.get();
    let (left, right, inner_left, inner_right) = if frame.single {
        (-stride, -stride - cell * 2., stride, stride + cell * 2.)
    } else {
        let left = if first { -cell } else { -stride - cell };
        let right = if last { -cell } else { -stride - cell };
        (left, right, -left, -right)
    };
    let content = div()
        .id(format!("{id:?}-viewport"))
        .flex_1()
        .h(cell)
        .relative()
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(left)
                .right(right)
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(inner_left)
                        .right(inner_right)
                        .child(slide.element),
                ),
        )
        .on_prepainted(move |_, _, _| report_month_completion(&completion, &id, &slide.settled));
    if frame.axis == gpui::Axis::Vertical {
        return content.into_any_element();
    }
    let clear = if frame.single {
        stride + cell * 2.
    } else if first {
        cell * (frame.columns - 6.)
    } else {
        cell
    };
    calendar_mask(content, move |bounds, window| {
        let extended = Bounds::from_corners(
            point(bounds.left() + left, bounds.top()),
            point(bounds.right() - right, bounds.bottom()),
        );
        if !frame.single && first {
            paint_calendar_caption_fade_right(extended, clear, window);
        } else {
            paint_calendar_caption_fade_left(extended, clear, window);
        }
    })
}
fn month_grid(
    frame: CalendarGridFrame,
    cell: Pixels,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyElement {
    if frame.fill {
        return fill_month_grid(frame, cell, tokens.clone(), window, cx);
    }
    let owner = calendar_world_motion(&frame.owner, window, cx);
    let weekday = if frame.axis == gpui::Axis::Horizontal {
        px((f32::from(cell) * 0.8).floor())
    } else {
        px(0.)
    };
    let target = cell * frame.rows as f32 + weekday;
    let previous_height = cell * frame.previous_rows as f32 + weekday;
    let width = cell * frame.columns;
    let Some(previous_month) = frame.previous_month.filter(|_| !cx.reduce_motion()) else {
        let current = resting_month(
            frame.id,
            owner,
            frame.month,
            MonthPart::Grid,
            frame.axis,
            frame.index,
            frame.current,
            MonthAlignment::Start,
            tokens.clone(),
        );
        return div()
            .relative()
            .w(width)
            .h(target)
            .child(current.element)
            .into_any_element();
    };
    let travel = match frame.axis {
        gpui::Axis::Horizontal => width + px(24.),
        gpui::Axis::Vertical => cell * frame.stride_rows as f32 + cell + px(20.),
    };
    let travel = if frame.single { travel / 3. } else { travel };
    let id = frame.id.clone();
    let completion = frame.completion;
    let viewport = div()
        .id(format!("{id:?}-viewport"))
        .relative()
        .w(width + px(16.))
        .mx(px(-8.))
        .mt(px(-4.))
        .mb(px(-8.))
        .pt(px(4.))
        .px(px(8.))
        .pb(px(8.));
    let mut slide = month_slide(
        MonthSlide {
            id: frame.id,
            owner,
            part: MonthPart::Grid,
            slot: frame.index,
            month: frame.month,
            previous_month,
            current: frame.current,
            previous: frame.previous,
            axis: frame.axis,
            direction: frame.direction,
            travel,
            geometry: None,
            opacity: if frame.single {
                MonthOpacity::Crossfade
            } else {
                MonthOpacity::Solid
            },
            alignment: MonthAlignment::Start,
        },
        tokens.clone(),
    );
    let height_settled = Rc::new(std::cell::Cell::new(false));
    slide.settled.push(height_settled.clone());
    let final_height = target + px(12.);
    let viewport = viewport
        .child(slide.element)
        .on_prepainted(move |_, _, _| report_month_completion(&completion, &id, &slide.settled))
        .with_spring(
            "month-height",
            gpui::SpringAnimation::new(tokens.motion.moderate.spring)
                .to(final_height)
                .from(previous_height + px(12.)),
            move |element, height| {
                height_settled.set(height == final_height);
                element.h(height)
            },
        )
        .into_any_element();
    if frame.axis == gpui::Axis::Horizontal {
        let stride = width + px(24.);
        let index = frame.index as f32;
        let remaining = (frame.count.get() - frame.index - 1) as f32;
        calendar_mask(viewport, move |bounds, window| {
            let clip = Bounds::from_corners(
                point(bounds.left() - stride * index, bounds.top()),
                point(bounds.right() + stride * remaining, bounds.bottom()),
            );
            window.paint_quad(fill(clip, gpui::black()));
        })
    } else {
        viewport
    }
}

#[derive(Clone)]
struct MonthGeometry {
    month: CalendarMonthSize,
    first: CalendarMonthSize,
    axis: gpui::Axis,
    single: bool,
}
impl MonthGeometry {
    fn travel(&self) -> Pixels {
        let stride = match self.axis {
            gpui::Axis::Horizontal => {
                self.month
                    .size()
                    .expect("Flow Calendar month width must be measured before motion")
                    .width
                    + px(24.)
            }
            gpui::Axis::Vertical => {
                self.first
                    .size()
                    .expect("Flow Calendar first month height must be measured before motion")
                    .height
                    + px(16.)
            }
        };
        if self.single { stride / 3. } else { stride }
    }
}
fn fill_month_caption(
    frame: CalendarCaptionFrame,
    cell: Pixels,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let owner = calendar_world_motion(&frame.owner, window, cx);
    let id = frame.id.clone();
    let completion = frame.completion;
    let previous_month = frame.previous_month.filter(|_| !cx.reduce_motion());
    let slide = if let Some(previous_month) = previous_month {
        month_slide(
            MonthSlide {
                id: frame.id,
                owner,
                part: MonthPart::Caption,
                slot: frame.index,
                month: frame.month,
                previous_month,
                current: frame.current,
                previous: frame.previous,
                axis: frame.axis,
                direction: frame.direction,
                travel: px(0.),
                geometry: Some(MonthGeometry {
                    month: frame.month_size.clone(),
                    first: frame.first_month_size,
                    axis: frame.axis,
                    single: frame.single,
                }),
                opacity: if frame.single {
                    MonthOpacity::Crossfade
                } else {
                    MonthOpacity::Solid
                },
                alignment: MonthAlignment::Center,
            },
            tokens.clone(),
        )
    } else {
        resting_month(
            frame.id,
            owner,
            frame.month,
            MonthPart::Caption,
            frame.axis,
            frame.index,
            frame.current,
            MonthAlignment::Center,
            tokens.clone(),
        )
    };
    let content = div()
        .id(format!("{id:?}-viewport"))
        .flex_1()
        .min_w(px(0.))
        .h(cell)
        .relative()
        .child(slide.element)
        .on_prepainted(move |_, _, _| report_month_completion(&completion, &id, &slide.settled));
    if frame.axis == gpui::Axis::Vertical {
        return content.into_any_element();
    }
    calendar_mask(content, move |bounds, window| {
        let width = frame
            .month_size
            .size()
            .expect("Flow Calendar caption requires measured month width")
            .width;
        let week = cell * (frame.columns - 7.);
        let column = (width - week) / 7.;
        let stride = width + px(24.);
        let first = frame.index == 0;
        let last = frame.index + 1 == frame.count.get();
        let origin = bounds.left() - week - if frame.single { px(0.) } else { column };
        let extended = Bounds::from_corners(
            point(
                origin
                    - if frame.single || !first {
                        stride
                    } else {
                        px(0.)
                    },
                bounds.top(),
            ),
            point(
                origin
                    + width
                    + if frame.single || !last {
                        stride
                    } else {
                        px(0.)
                    },
                bounds.bottom(),
            ),
        );
        if !frame.single && first {
            paint_calendar_caption_fade_right(extended, week + column, window);
        } else {
            paint_calendar_caption_fade_left(
                extended,
                if frame.single {
                    stride + column * 2.
                } else {
                    column
                },
                window,
            );
        }
    })
}
fn fill_grid_sizer(cell: Pixels, columns: f32, rows: f32, weekday: Pixels) -> AnyElement {
    let square_area = div()
        .flex_1()
        .min_w(px(0.))
        .max_h(cell * rows)
        .child(div().w_full().aspect_ratio(7. / rows));
    div()
        .w_full()
        .pt(weekday)
        .child(
            div()
                .flex()
                .w_full()
                .child(div().w(cell * (columns - 7.)).flex_shrink_0())
                .child(square_area),
        )
        .into_any_element()
}
fn fill_month_grid(
    frame: CalendarGridFrame,
    cell: Pixels,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let owner = calendar_world_motion(&frame.owner, window, cx);
    let weekday = if frame.axis == gpui::Axis::Horizontal {
        px((f32::from(cell) * 0.8).floor())
    } else {
        px(0.)
    };
    let previous_month = frame.previous_month.filter(|_| !cx.reduce_motion());
    let Some(previous_month) = previous_month else {
        let current = resting_month(
            frame.id,
            owner,
            frame.month,
            MonthPart::Grid,
            frame.axis,
            frame.index,
            frame.current,
            MonthAlignment::Start,
            tokens.clone(),
        );
        return div()
            .relative()
            .w_full()
            .min_w(px(0.))
            .child(fill_grid_sizer(
                cell,
                frame.columns,
                frame.rows as f32,
                weekday,
            ))
            .child(div().absolute().inset_0().child(current.element))
            .into_any_element();
    };
    let id = frame.id.clone();
    let completion = frame.completion;
    let mut slide = month_slide(
        MonthSlide {
            id: frame.id,
            owner,
            part: MonthPart::Grid,
            slot: frame.index,
            month: frame.month,
            previous_month,
            current: frame.current,
            previous: frame.previous,
            axis: frame.axis,
            direction: frame.direction,
            travel: px(0.),
            geometry: Some(MonthGeometry {
                month: frame.month_size.clone(),
                first: frame.first_month_size,
                axis: frame.axis,
                single: frame.single,
            }),
            opacity: if frame.single {
                MonthOpacity::Crossfade
            } else {
                MonthOpacity::Solid
            },
            alignment: MonthAlignment::Start,
        },
        tokens.clone(),
    );
    let settled = Rc::new(std::cell::Cell::new(false));
    slide.settled.push(settled.clone());
    let rows = frame.rows as f32;
    let columns = frame.columns;
    let sizer = div().w_full().with_spring(
        "month-row-count",
        gpui::SpringAnimation::new(tokens.motion.moderate.spring)
            .to(rows)
            .from(frame.previous_rows as f32),
        move |element, value| {
            settled.set(value == rows);
            element.child(fill_grid_sizer(cell, columns, value, weekday))
        },
    );
    let viewport = div()
        .id(format!("{id:?}-viewport"))
        .relative()
        .w_auto()
        .min_w(px(0.))
        .self_stretch()
        .mx(px(-8.))
        .mt(px(-4.))
        .mb(px(-8.))
        .pt(px(4.))
        .px(px(8.))
        .pb(px(8.))
        .child(sizer)
        .child(
            div()
                .absolute()
                .top(px(4.))
                .left(px(8.))
                .right(px(8.))
                .bottom(px(8.))
                .child(slide.element),
        )
        .on_prepainted(move |_, _, _| report_month_completion(&completion, &id, &slide.settled));
    if frame.axis != gpui::Axis::Horizontal {
        return viewport.into_any_element();
    }
    calendar_mask(viewport, move |bounds, window| {
        let stride = frame
            .month_size
            .size()
            .expect("Flow Calendar grid requires measured month width")
            .width
            + px(24.);
        let clip = Bounds::from_corners(
            point(bounds.left() - stride * frame.index as f32, bounds.top()),
            point(
                bounds.right() + stride * (frame.count.get() - frame.index - 1) as f32,
                bounds.bottom(),
            ),
        );
        window.paint_quad(fill(clip, gpui::black()));
    })
}

fn navigation_icon(
    direction: CalendarNavigation,
    orientation: kinu_ui::CalendarOrientation,
) -> gpui::AnyElement {
    let angle = match (orientation, direction) {
        (kinu_ui::CalendarOrientation::Vertical, CalendarNavigation::Previous) => {
            -std::f32::consts::FRAC_PI_2
        }
        (kinu_ui::CalendarOrientation::Vertical, CalendarNavigation::Next) => {
            std::f32::consts::FRAC_PI_2
        }
        (_, CalendarNavigation::Previous) => std::f32::consts::PI,
        (_, CalendarNavigation::Next) => 0.,
    };
    Icon::new(IconName::ChevronRight)
        .size(16.)
        .rotate(gpui::radians(angle))
        .into_any_element()
}

fn calendar_focus_style(color: gpui::Hsla) -> StyleRefinement {
    StyleRefinement::default()
        .outline_width(px(1.))
        .outline_offset(px(1.))
        .outline_color(color)
}
struct CalendarMask {
    child: AnyElement,
    paint: Rc<dyn Fn(Bounds<Pixels>, &mut Window)>,
}
fn calendar_mask(
    child: impl IntoElement,
    paint: impl Fn(Bounds<Pixels>, &mut Window) + 'static,
) -> AnyElement {
    CalendarMask {
        child: child.into_any_element(),
        paint: Rc::new(paint),
    }
    .into_any_element()
}
impl IntoElement for CalendarMask {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for CalendarMask {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let paint = self.paint.clone();
        window
            .paint_alpha_mask(
                |window| self.child.paint(window, cx),
                |window| paint(bounds, window),
            )
            .expect("Calendar visual mask requires alpha-mask rendering");
    }
}
fn month_strip(
    frame: CalendarStripFrame,
    cell: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let owner = calendar_world_motion(&frame.owner, window, cx);
    match frame.orientation {
        kinu_ui::CalendarOrientation::Vertical => {
            let content = div()
                .relative()
                .mx(px(-4.))
                .mt(px(-16.))
                .mb(px(-24.))
                .px(px(4.))
                .pt(px(16.))
                .pb(px(24.))
                .child(frame.content);
            let content = CalendarWorldStrip {
                child: content.into_any_element(),
                owner,
                axis: MonthAxis::Vertical,
            };
            calendar_mask(content, move |bounds, window| {
                let weekdays = frame
                    .weekday_bounds
                    .get()
                    .expect("Calendar stacked weekday bounds must be measured before strip paint");
                let column = if frame.fill {
                    (bounds.size.width - px(8.) - cell * (frame.columns - 7.)) / 7.
                } else {
                    cell
                };
                paint_calendar_stacked_strip_mask(
                    bounds,
                    cell,
                    column,
                    weekdays.bottom() - bounds.top(),
                    window,
                );
            })
        }
        _ => calendar_mask(
            CalendarWorldStrip {
                child: div()
                    .relative()
                    .mx(px(-8.))
                    .mb(px(-8.))
                    .px(px(8.))
                    .pb(px(8.))
                    .child(frame.content)
                    .into_any_element(),
                owner,
                axis: MonthAxis::Horizontal,
            },
            paint_calendar_side_strip_mask,
        ),
    }
}
fn calendar_layer_mask(content: AnyElement, facts: &CalendarVisualFacts) -> AnyElement {
    let Some(strip) = facts.strip else {
        return content;
    };
    calendar_mask(content, move |_, window| match strip.orientation {
        kinu_ui::CalendarOrientation::Vertical => {
            let weekdays = strip
                .weekday_bounds
                .expect("Calendar stacked layer mask requires measured weekday bounds");
            let column = if strip.fill {
                (strip.bounds.size.width - px(8.) - strip.cell_size * (strip.columns - 7.)) / 7.
            } else {
                strip.cell_size
            };
            paint_calendar_stacked_strip_mask(
                strip.bounds,
                strip.cell_size,
                column,
                weekdays.bottom() - strip.bounds.top(),
                window,
            );
        }
        _ => paint_calendar_side_strip_mask(strip.bounds, window),
    })
}

fn calendar_mask_rect(bounds: Bounds<Pixels>, alpha: f32, window: &mut Window) {
    if !bounds.is_empty() {
        window.paint_quad(fill(bounds, gpui::black().opacity(alpha)));
    }
}

fn calendar_mask_ramp(bounds: Bounds<Pixels>, angle: f32, from: f32, to: f32, window: &mut Window) {
    if !bounds.is_empty() {
        window.paint_quad(fill(
            bounds,
            linear_gradient(
                angle,
                linear_color_stop(gpui::black().opacity(from), 0.),
                linear_color_stop(gpui::black().opacity(to), 1.),
            ),
        ));
    }
}

/// Paints an eight-pixel alpha fade at each horizontal edge.
fn paint_calendar_side_strip_mask(bounds: Bounds<Pixels>, window: &mut Window) {
    let left_end = bounds.left() + px(8.);
    let right_start = bounds.right() - px(8.);
    calendar_mask_ramp(
        Bounds::from_corners(bounds.origin, point(left_end, bounds.bottom())),
        90.,
        0.,
        1.,
        window,
    );
    calendar_mask_rect(
        Bounds::from_corners(
            point(left_end, bounds.top()),
            point(right_start, bounds.bottom()),
        ),
        1.,
        window,
    );
    calendar_mask_ramp(
        Bounds::from_corners(point(right_start, bounds.top()), bounds.bottom_right()),
        90.,
        1.,
        0.,
        window,
    );
}

/// Caption content becomes opaque after the chevron column plus the 24px ramp.
fn paint_calendar_caption_fade_right(bounds: Bounds<Pixels>, clear: Pixels, window: &mut Window) {
    window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
        let start = bounds.left() + clear;
        let end = start + px(24.);
        calendar_mask_ramp(
            Bounds::from_corners(point(start, bounds.top()), point(end, bounds.bottom())),
            90.,
            0.,
            1.,
            window,
        );
        calendar_mask_rect(
            Bounds::from_corners(point(end, bounds.top()), bounds.bottom_right()),
            1.,
            window,
        );
    });
}

/// `clear` includes the current stride for the single-month caption viewport.
fn paint_calendar_caption_fade_left(bounds: Bounds<Pixels>, clear: Pixels, window: &mut Window) {
    window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
        let end = bounds.right() - clear;
        let start = end - px(24.);
        calendar_mask_rect(
            Bounds::from_corners(bounds.origin, point(start, bounds.bottom())),
            1.,
            window,
        );
        calendar_mask_ramp(
            Bounds::from_corners(point(start, bounds.top()), point(end, bounds.bottom())),
            90.,
            1.,
            0.,
            window,
        );
    });
}

fn paint_calendar_stacked_base(
    bounds: Bounds<Pixels>,
    cell: Pixels,
    clip_top: Pixels,
    window: &mut Window,
) {
    let start = bounds.top() + clip_top + px(16.);
    let end = start + cell / 4.;
    let bottom = bounds.bottom() - px(24.);
    calendar_mask_ramp(
        Bounds::from_corners(point(bounds.left(), start), point(bounds.right(), end)),
        180.,
        0.,
        1.,
        window,
    );
    calendar_mask_rect(
        Bounds::from_corners(point(bounds.left(), end), point(bounds.right(), bottom)),
        1.,
        window,
    );
    calendar_mask_ramp(
        Bounds::from_corners(point(bounds.left(), bottom), bounds.bottom_right()),
        180.,
        1.,
        0.,
        window,
    );
}

/// Source-over of the two inverse gradients is exactly 1 - (left * bottom).
fn paint_calendar_nav_hole_complement(
    bounds: Bounds<Pixels>,
    cell: Pixels,
    column: Pixels,
    window: &mut Window,
) {
    let right = bounds.right() - px(4.);
    let left = right - column * 2. - px(16.);
    let top = bounds.top() + px(16.);
    let bottom = top + cell + px(4.);
    calendar_mask_rect(
        Bounds::from_corners(bounds.origin, point(bounds.right(), top)),
        1.,
        window,
    );
    calendar_mask_rect(
        Bounds::from_corners(point(bounds.left(), bottom), bounds.bottom_right()),
        1.,
        window,
    );
    calendar_mask_rect(
        Bounds::from_corners(point(bounds.left(), top), point(left, bottom)),
        1.,
        window,
    );
    calendar_mask_rect(
        Bounds::from_corners(point(right, top), point(bounds.right(), bottom)),
        1.,
        window,
    );
    calendar_mask_ramp(
        Bounds::from_corners(point(left, top), point(left + px(16.), bottom)),
        90.,
        1.,
        0.,
        window,
    );
    calendar_mask_ramp(
        Bounds::from_corners(point(left, bottom - px(4.)), point(right, bottom)),
        180.,
        0.,
        1.,
        window,
    );
}

/// Paint this in the mask closure of the outer content alpha mask.
/// Expects bounds extended 16px above, 4px at each side and 24px below.
fn paint_calendar_stacked_strip_mask(
    bounds: Bounds<Pixels>,
    cell: Pixels,
    column: Pixels,
    clip_top: Pixels,
    window: &mut Window,
) {
    window
        .paint_alpha_mask(
            |window| paint_calendar_stacked_base(bounds, cell, clip_top, window),
            |window| paint_calendar_nav_hole_complement(bounds, cell, column, window),
        )
        .expect("Calendar stacked strip mask requires alpha-mask rendering");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum MonthPart {
    Caption,
    Grid,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum MonthAxis {
    Horizontal,
    Vertical,
}
impl MonthAxis {
    fn from_axis(axis: gpui::Axis) -> Self {
        match axis {
            gpui::Axis::Horizontal => Self::Horizontal,
            gpui::Axis::Vertical => Self::Vertical,
        }
    }
    fn coordinate(self, point: gpui::Point<Pixels>) -> f32 {
        match self {
            Self::Horizontal => f32::from(point.x),
            Self::Vertical => f32::from(point.y),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum MonthPresence {
    Resting,
    Entering,
    Exiting,
}
#[derive(Clone, Copy)]
struct MonthWorldSpec {
    month: CalendarDate,
    part: MonthPart,
    axis: MonthAxis,
    slot: usize,
    presence: MonthPresence,
    travel: f32,
    direction: f32,
    opacity: MonthOpacity,
}
struct MonthWorldTrack {
    motion: gpui::SpringState,
    opacity: gpui::SpringState,
    target: f32,
    opacity_target: f32,
    config: gpui::SpringConfig,
    updated: std::time::Instant,
    parent_origin: f32,
    parent_velocity: f32,
    slot: usize,
    seen: u64,
}
struct MonthParentTrack {
    position: f32,
    velocity: f32,
    updated: std::time::Instant,
    seen: u64,
}
#[derive(Default)]
struct CalendarWorldMotion {
    tracks: std::collections::BTreeMap<(MonthPart, MonthAxis, CalendarDate), MonthWorldTrack>,
    parents: std::collections::BTreeMap<(MonthPart, MonthAxis, usize), MonthParentTrack>,
    anchor: Option<gpui::Point<Pixels>>,
    axis: Option<MonthAxis>,
    scale: Option<gpui::Point<f32>>,
    generation: u64,
    snap_layout: bool,
}
struct MonthWorldSample {
    position: f32,
    opacity: f32,
    settled: bool,
}
impl CalendarWorldMotion {
    fn begin(&mut self, axis: MonthAxis, anchor: gpui::Point<Pixels>, scale: gpui::Point<f32>) {
        self.generation = self
            .generation
            .checked_add(1)
            .expect("Calendar motion generation overflow");
        self.snap_layout = self.axis.is_some_and(|previous| previous != axis)
            || self.scale.is_some_and(|previous| previous != scale);
        if let Some(previous) = self.anchor {
            let delta = anchor - previous;
            for ((_, axis, _), track) in &mut self.tracks {
                let offset = axis.coordinate(delta);
                track.motion.position += offset;
                track.target += offset;
                track.parent_origin += offset;
            }
            for ((_, axis, _), parent) in &mut self.parents {
                parent.position += axis.coordinate(delta);
            }
        }
        self.anchor = Some(anchor);
        self.axis = Some(axis);
        self.scale = Some(scale);
    }
    fn sample(
        &mut self,
        spec: MonthWorldSpec,
        parent: f32,
        config: gpui::SpringConfig,
        now: std::time::Instant,
        reduced: bool,
    ) -> MonthWorldSample {
        let parent_track = self
            .parents
            .entry((spec.part, spec.axis, spec.slot))
            .or_insert(MonthParentTrack {
                position: parent,
                velocity: 0.,
                updated: now,
                seen: self.generation,
            });
        let parent_elapsed = now.duration_since(parent_track.updated).as_secs_f32();
        if parent_elapsed > 0. {
            parent_track.velocity = (parent - parent_track.position) / parent_elapsed;
            parent_track.position = parent;
            parent_track.updated = now;
        }
        parent_track.seen = self.generation;
        let parent_velocity = parent_track.velocity;
        let target = match spec.presence {
            MonthPresence::Resting | MonthPresence::Entering => parent,
            MonthPresence::Exiting => parent - spec.travel * spec.direction,
        };
        let opacity_target = match (spec.opacity, spec.presence) {
            (MonthOpacity::Crossfade, MonthPresence::Exiting) => 0.,
            _ => 1.,
        };
        let snap = spec.presence == MonthPresence::Resting || self.snap_layout || reduced;
        let initial = if snap {
            target
        } else {
            match spec.presence {
                MonthPresence::Entering => parent + spec.travel * spec.direction,
                _ => parent,
            }
        };
        let initial_opacity = if snap {
            opacity_target
        } else {
            match (spec.opacity, spec.presence) {
                (MonthOpacity::Crossfade, MonthPresence::Entering) => 0.,
                _ => 1.,
            }
        };
        let track = self
            .tracks
            .entry((spec.part, spec.axis, spec.month))
            .or_insert(MonthWorldTrack {
                motion: gpui::SpringState {
                    position: initial,
                    velocity: 0.,
                },
                opacity: gpui::SpringState {
                    position: initial_opacity,
                    velocity: 0.,
                },
                target,
                opacity_target,
                config,
                updated: now,
                parent_origin: parent,
                parent_velocity,
                slot: spec.slot,
                seen: self.generation,
            });
        let elapsed = now.duration_since(track.updated).as_secs_f32();
        let moved_slot = track.slot != spec.slot;
        let parent_shift = if moved_slot {
            track.parent_velocity * elapsed
        } else {
            parent - track.parent_origin
        };
        if !snap {
            track.motion.position += parent_shift;
            track.target += parent_shift;
            track.motion = track.config.step(track.motion, track.target, elapsed);
            track.opacity = track
                .config
                .step(track.opacity, track.opacity_target, elapsed);
            if moved_slot {
                track.motion.velocity += track.parent_velocity - parent_velocity;
            }
        }
        track.target = target;
        track.opacity_target = opacity_target;
        track.config = config;
        track.updated = now;
        track.parent_origin = parent;
        track.parent_velocity = parent_velocity;
        track.slot = spec.slot;
        track.seen = self.generation;
        if snap {
            track.motion = gpui::SpringState {
                position: target,
                velocity: 0.,
            };
            track.opacity = gpui::SpringState {
                position: opacity_target,
                velocity: 0.,
            };
        }
        let settled = config.is_settled(track.motion, target, 0.001)
            && config.is_settled(track.opacity, opacity_target, 0.001);
        if settled {
            track.motion = gpui::SpringState {
                position: target,
                velocity: 0.,
            };
            track.opacity = gpui::SpringState {
                position: opacity_target,
                velocity: 0.,
            };
        }
        MonthWorldSample {
            position: track.motion.position,
            opacity: track.opacity.position.clamp(0., 1.),
            settled,
        }
    }
    fn finish(&mut self) {
        let generation = self.generation;
        self.tracks.retain(|_, track| track.seen == generation);
        self.parents.retain(|_, parent| parent.seen == generation);
    }
}
fn calendar_world_motion(
    owner: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<CalendarWorldMotion> {
    window.use_keyed_state((owner.clone(), "flow-calendar-world-months"), cx, |_, _| {
        CalendarWorldMotion::default()
    })
}
struct CalendarMovingMonth {
    child: AnyElement,
    owner: gpui::Entity<CalendarWorldMotion>,
    spec: MonthWorldSpec,
    geometry: Option<MonthGeometry>,
    config: gpui::SpringConfig,
    settled: Rc<std::cell::Cell<bool>>,
}
impl IntoElement for CalendarMovingMonth {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for CalendarMovingMonth {
    type RequestLayoutState = ();
    type PrepaintState = f32;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> f32 {
        let world = window.element_to_window(bounds);
        let scale = match self.spec.axis {
            MonthAxis::Horizontal => f32::from(world.size.width) / f32::from(bounds.size.width),
            MonthAxis::Vertical => f32::from(world.size.height) / f32::from(bounds.size.height),
        };
        let mut spec = self.spec;
        if let Some(geometry) = &self.geometry {
            spec.travel = f32::from(geometry.travel());
        }
        spec.travel *= scale;
        let now = cx.background_executor().now();
        let reduced = cx.reduce_motion();
        let sample = self.owner.update(cx, |motion, _| {
            motion.sample(
                spec,
                spec.axis.coordinate(world.origin),
                self.config,
                now,
                reduced,
            )
        });
        self.settled.set(sample.settled);
        if !sample.settled {
            window.request_animation_frame();
        }
        let mut desired = world;
        match spec.axis {
            MonthAxis::Horizontal => desired.origin.x = px(sample.position),
            MonthAxis::Vertical => desired.origin.y = px(sample.position),
        }
        let local = window.window_to_element(desired).unwrap_or_else(|| {
            panic!(
                "Calendar month {} {:?} requires an invertible visual transform",
                spec.month, spec.axis
            )
        });
        window.with_element_offset(local.origin - bounds.origin, |window| {
            self.child.prepaint(window, cx)
        });
        sample.opacity
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        opacity: &mut f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_group_opacity(Some(*opacity), |window| self.child.paint(window, cx));
    }
}
struct CalendarWorldStrip {
    child: AnyElement,
    owner: gpui::Entity<CalendarWorldMotion>,
    axis: MonthAxis,
}
impl IntoElement for CalendarWorldStrip {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for CalendarWorldStrip {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let world = window.element_to_window(bounds);
        let scale = gpui::point(
            f32::from(world.size.width) / f32::from(bounds.size.width),
            f32::from(world.size.height) / f32::from(bounds.size.height),
        );
        self.owner
            .update(cx, |motion, _| motion.begin(self.axis, world.origin, scale));
        self.child.prepaint(window, cx);
        self.owner.update(cx, |motion, _| motion.finish());
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
fn moving_month(
    child: AnyElement,
    owner: gpui::Entity<CalendarWorldMotion>,
    spec: MonthWorldSpec,
    alignment: MonthAlignment,
    geometry: Option<MonthGeometry>,
    tokens: ComponentTheme,
    settled: Rc<std::cell::Cell<bool>>,
) -> AnyElement {
    let mut content = div()
        .id(format!("month-frame-{}", spec.month))
        .absolute()
        .inset_0()
        .flex()
        .child(child);
    content = match alignment {
        MonthAlignment::Start => content.items_start(),
        MonthAlignment::Center => content.items_center(),
    };
    CalendarMovingMonth {
        child: content.into_any_element(),
        owner,
        spec,
        geometry,
        config: tokens.motion.moderate.spring,
        settled,
    }
    .into_any_element()
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn calendar(
    id: impl Into<ElementId>,
    value: CalendarValue,
    month: CalendarDate,
    today: CalendarDate,
    window: &Window,
    cx: &App,
) -> Calendar {
    calendar_with_tokens(id, value, month, today, ComponentTheme::current(cx), window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn calendar_with_cell_size(
    id: impl Into<ElementId>,
    value: CalendarValue,
    month: CalendarDate,
    today: CalendarDate,
    cell_size: Pixels,
    window: &Window,
    cx: &App,
) -> Calendar {
    calendar_with_cell_size_with_tokens(id, value, month, today, cell_size, ComponentTheme::current(cx), window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn day_detail(
    description: impl Into<gpui::SharedString>,
    content: impl IntoElement,
    cx: &App,
) -> CalendarDayDetail {
    day_detail_with_tokens(description, content, ComponentTheme::current(cx))
}
