use crate::ui::calendar::presentation as calendar_presentation;
use crate::ui::combobox::{
    ComboboxStyle, ComboboxVariant, appearance as combobox_appearance,
    presentation as combobox_presentation,
};
use crate::ui::utils::{
    hover::{HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverTarget},
    motion::popup_motion,
    selection::choice_label,
    presentation::{ThemeScheme, ControlSize, SurfaceLevel, ComponentTheme},
};
use crate::ui::icon::{Icon, IconName};
use gpui::{
    App, Bounds, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Pixels, Point,
    RenderOnce, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
    point, px,
};
use kinu_ui::{
    CalendarDate, CalendarRange, CalendarValue, ColorScheme, DatePicker, DatePickerPreset,
    DatePickerSelectionBehavior, PopoverPositioner, PopupAlign, PopupSide,
};
use std::{rc::Rc, time::Duration};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DatePickerVariant {
    Outline,
    Ghost,
}

/// Explicit controlled wall-clock values and candidate formatting.
#[derive(Clone, Copy)]
pub struct DatePickerTimeStyle {
    pub value: kinu_ui::DatePickerTimeValue,
    pub options: kinu_ui::TimeFieldOptions,
    pub layout: kinu_ui::DatePickerLayout,
}

/// Editable presentation; calendar selection and popup input remain native.
#[derive(Clone)]
pub struct DatePickerStyle {
    pub tokens: ComponentTheme,
    pub variant: DatePickerVariant,
    pub clearable: bool,
    pub presets: Vec<DatePickerPreset>,
    pub time: Option<DatePickerTimeStyle>,
}

impl DatePickerStyle {
    /// Reads presentation settings from the application's shared theme.
    pub fn current(cx: &gpui::App) -> Self {
        Self::new(ComponentTheme::current(cx))
    }
    pub fn new(tokens: ComponentTheme) -> Self {
        Self {
            tokens,
            variant: DatePickerVariant::Outline,
            clearable: true,
            presets: Vec::new(),
            time: None,
        }
    }
}

/// Formats the visible single-date label without depending on installation paths.
pub fn format_date_label(date: CalendarDate, today: CalendarDate) -> String {
    if date.format("%Y").to_string() == today.format("%Y").to_string() {
        date.format("%a %b %-d").to_string()
    } else {
        date.format("%a %b %-d, %Y").to_string()
    }
}

/// Formats a range with years when either endpoint is outside the current year.
pub fn format_range_label(range: CalendarRange, today: CalendarDate) -> String {
    let with_year = [Some(range.start()), range.end()]
        .into_iter()
        .flatten()
        .any(|date| date.format("%Y").to_string() != today.format("%Y").to_string());
    let pattern = if with_year { "%b %-d, %Y" } else { "%b %-d" };
    match range.end() {
        Some(end) => format!(
            "{} → {}",
            range.start().format(pattern),
            end.format(pattern)
        ),
        None => format!("{} →", range.start().format(pattern)),
    }
}

fn label_font(tokens: &ComponentTheme) -> gpui::Font {
    let mut font = gpui::font(tokens.typography.family.clone());
    font.weight = tokens.typography.normal.weight;
    font.variations = tokens.typography.normal.variations();
    font.features = crate::ui::utils::presentation::tabular_numbers();
    font
}

fn text_width(label: &str, tokens: &ComponentTheme, window: &Window) -> Pixels {
    window
        .text_system()
        .shape_line(
            label.to_owned().into(),
            px(tokens.size.metrics(tokens).text_size),
            &[gpui::TextRun {
                len: label.len(),
                font: label_font(tokens),
                ..Default::default()
            }],
            None,
        )
        .width
}

#[derive(Clone, PartialEq)]
struct LabelWidthKey {
    font: gpui::Font,
    size: Pixels,
    year: Option<SharedString>,
    range: bool,
}

fn label_width(
    id: ElementId,
    selected: CalendarValue,
    today: CalendarDate,
    tokens: &ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    let font = label_font(tokens);
    let (range, dates) = match selected {
        CalendarValue::Single(date) => (false, [date, None]),
        CalendarValue::Range(range) => (
            true,
            [
                range.map(CalendarRange::start),
                range.and_then(CalendarRange::end),
            ],
        ),
    };
    let year = dates
        .into_iter()
        .flatten()
        .find(|date| date.format("%Y").to_string() != today.format("%Y").to_string())
        .map(|date| SharedString::from(date.format(", %Y").to_string()));
    let key = LabelWidthKey {
        font,
        size: px(tokens.size.metrics(tokens).text_size),
        year,
        range,
    };
    let cache = window.use_keyed_state((id, "date-label-width"), cx, |_, _| {
        None::<(LabelWidthKey, Pixels)>
    });
    cache.update(cx, |cache, _| {
        if let Some((previous, width)) = cache.as_ref() {
            if previous == &key {
                return *width;
            }
        }
        let measure = |text: SharedString| {
            window
                .text_system()
                .shape_line(
                    text.clone(),
                    key.size,
                    &[gpui::TextRun {
                        len: text.len(),
                        font: key.font.clone(),
                        ..Default::default()
                    }],
                    None,
                )
                .width
        };
        let weekday = (4..=10)
            .map(|day| {
                measure(
                    CalendarDate::from_ymd_opt(2026, 1, day)
                        .expect("Valid weekday sample")
                        .format("%a")
                        .to_string()
                        .into(),
                )
            })
            .fold(px(0.), Pixels::max);
        let month = (1..=12)
            .map(|month| {
                measure(
                    CalendarDate::from_ymd_opt(2026, month, 28)
                        .expect("Valid month sample")
                        .format("%b")
                        .to_string()
                        .into(),
                )
            })
            .fold(px(0.), Pixels::max);
        let day = (1..=31)
            .map(|day| measure(SharedString::from(day.to_string())))
            .fold(px(0.), Pixels::max);
        let year = key
            .year
            .as_ref()
            .map_or(px(0.), |year| measure(year.clone()));
        let (width, placeholder) = if key.range {
            (
                (month + day + measure(" ".into()) + year) * 2. + measure(" → ".into()),
                "Pick dates",
            )
        } else {
            (
                weekday + month + day + measure("  ".into()) + year,
                "Pick a date",
            )
        };
        let width = width.max(measure(placeholder.into()));
        *cache = Some((key, width));
        width
    })
}

struct SegmentVisual {
    id: ElementId,
    bounds: Option<Bounds<Pixels>>,
    disabled: bool,
}

struct TriggerHover {
    origin: Point<Pixels>,
    segments: Vec<SegmentVisual>,
    hover: HoverMotion,
}

impl TriggerHover {
    fn measure(&mut self, index: usize, bounds: Bounds<Pixels>) -> bool {
        let Some(segment) = self.segments.get_mut(index) else {
            return false;
        };
        segment.bounds = Some(bounds);
        if self.hover.target() == Some(&self.segments[index].id)
            && self.hover.snapshot().active.is_some()
        {
            self.point_at(index)
        } else {
            false
        }
    }

    fn point_at(&mut self, index: usize) -> bool {
        let Some(segment) = self.segments.get(index) else {
            return false;
        };
        if segment.disabled {
            return false;
        }
        let Some(bounds) = segment.bounds else {
            return false;
        };
        self.hover.update(
            bounds.center(),
            [HoverItem {
                id: segment.id.clone(),
                bounds,
                enabled: true,
            }],
            HoverAxis::Horizontal,
            HoverTarget::Containing,
        )
    }

    fn leave(&mut self, index: usize) -> bool {
        let Some(segment) = self.segments.get(index) else {
            return false;
        };
        if self.hover.snapshot().active.as_ref() == Some(&segment.id) {
            self.hover.clear()
        } else {
            false
        }
    }
}

fn segment_visual(
    button: kinu_ui::Button,
    index: usize,
    state: Entity<TriggerHover>,
) -> kinu_ui::Button {
    let measured = state.clone();
    let disabled = state.clone();
    let hovered = state.clone();
    button
        .relative()
        .on_prepainted(move |bounds, _, cx| {
            measured.update(cx, |state, cx| {
                if state.measure(index, bounds) {
                    cx.notify();
                }
            });
        })
        .on_press_change(move |press, _, cx| {
            disabled.update(cx, |state, cx| {
                let Some(segment) = state.segments.get_mut(index) else {
                    return;
                };
                segment.disabled = press.disabled;
                if press.disabled && state.leave(index) {
                    cx.notify();
                }
            });
        })
        .child(
            div()
                .id(("date-picker-hover", index))
                .absolute()
                .inset_0()
                .on_hover(move |inside, _, cx| {
                    hovered.update(cx, |state, cx| {
                        let changed = if *inside {
                            state.point_at(index)
                        } else {
                            state.leave(index)
                        };
                        if changed {
                            cx.notify();
                        }
                    });
                }),
        )
}

#[derive(IntoElement)]
struct TriggerLayer {
    state: Entity<TriggerHover>,
    tokens: ComponentTheme,
    scheme: ThemeScheme,
    radius: Pixels,
}

impl RenderOnce for TriggerLayer {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state.read(cx);
        let mut snapshot = state.hover.snapshot();
        snapshot.bounds = snapshot
            .bounds
            .map(|bounds| Bounds::new(bounds.origin - state.origin, bounds.size));
        let measured = self.state.clone();
        div()
            .absolute()
            .inset_0()
            .pointer_events(false)
            .on_prepainted(move |bounds, _, cx| {
                measured.update(cx, |state, _| state.origin = bounds.origin);
            })
            .child(
                HoverHighlight::new(
                    "date-segment-hover",
                    snapshot,
                    (self.tokens.extras(self.scheme)).hover(),
                    self.radius,
                    self.tokens.motion.fast,
                )
                .initial_opacity(0.),
            )
    }
}

#[derive(Clone, PartialEq)]
struct TimeWidthKey {
    font: gpui::Font,
    size: Pixels,
    cycle: kinu_ui::HourCycle,
}

fn time_label_width(
    id: ElementId,
    options: kinu_ui::TimeFieldOptions,
    tokens: &ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    let font = label_font(tokens);
    let key = TimeWidthKey {
        font,
        size: px(tokens.size.metrics(tokens).text_size),
        cycle: options.hour_cycle,
    };
    let cache = window.use_keyed_state((id, "time-label-width"), cx, |_, _| {
        None::<(TimeWidthKey, Pixels)>
    });
    cache.update(cx, |cache, _| {
        if let Some((previous, width)) = cache.as_ref() {
            if previous == &key {
                return *width;
            }
        }
        let labels = (0..24)
            .map(|hour| {
                kinu_ui::TimeOfDay::new(hour, 59)
                    .expect("Valid hour sample")
                    .format(key.cycle)
            })
            .chain(["Time", "Start", "End"].into_iter().map(str::to_owned));
        let width = labels
            .map(|label| {
                window
                    .text_system()
                    .shape_line(
                        label.clone().into(),
                        key.size,
                        &[gpui::TextRun {
                            len: label.len(),
                            font: key.font.clone(),
                            ..Default::default()
                        }],
                        None,
                    )
                    .width
            })
            .fold(px(0.), Pixels::max);
        *cache = Some((key, width));
        width
    })
}

#[derive(IntoElement)]
struct TimeSlotContents {
    slot: kinu_ui::TimeSlot,
    facts: kinu_ui::ComboboxItemState,
    options: kinu_ui::TimeFieldOptions,
    tokens: ComponentTheme,
    layout: Rc<std::cell::Cell<Option<(Pixels, ThemeScheme)>>>,
}

impl RenderOnce for TimeSlotContents {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (width, scheme) = self
            .layout
            .get()
            .expect("Time field presentation measures slot labels before rendering candidates");
        let muted_foreground = gpui::Hsla::from(self.tokens.extras(scheme).muted_foreground);
        let label = self.slot.time.format(self.options.hour_cycle);
        let mut row = div()
            .flex()
            .items_center()
            .whitespace_nowrap()
            .font_features(crate::ui::utils::presentation::tabular_numbers())
            .gap(px(6.))
            .child(div().w(width).flex_none().child(choice_label(
                label.into(),
                self.facts.selected,
                self.facts.highlighted,
                self.tokens,
                window,
                cx,
            )));
        if let Some(minutes) = self.slot.duration_minutes {
            row = row.child(
                div()
                    .text_color(muted_foreground)
                    .opacity(0.6)
                    .child(kinu_ui::format_time_duration(minutes)),
            );
        }
        row
    }
}

fn time_presentation(
    id: ElementId,
    part: kinu_ui::DatePickerTimePart,
    field: kinu_ui::TimeField,
    options: kinu_ui::TimeFieldOptions,
    tokens: ComponentTheme,
    field_variant: bool,
    hover: Entity<TriggerHover>,
) -> kinu_ui::TimeField {
    let row_layout = Rc::new(std::cell::Cell::new(None::<(Pixels, ThemeScheme)>));
    let row_layout_reader = row_layout.clone();
    let row_tokens = tokens.clone();
    field
        .slot_presentation(move |slot, facts| {
            div().child(TimeSlotContents {
                slot,
                facts,
                options,
                tokens: row_tokens.clone(),
                layout: row_layout_reader.clone(),
            })
        })
        .presentation(move |control, window, cx| {
            let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
                ThemeScheme::Dark
            } else {
                ThemeScheme::Light
            };
            let colors = tokens.extras(scheme);
            let two_rows = window
                .element_context::<kinu_ui::DatePickerLayoutFacts>()
                .expect("DatePicker time fields render inside their resolved layout scope")
                .layout
                == kinu_ui::DatePickerLayout::Stacked;
            let metrics = tokens.size.metrics(&tokens);
            let compact = tokens.size == ControlSize::Compact;
            let index = match part {
                kinu_ui::DatePickerTimePart::Single => 2,
                kinu_ui::DatePickerTimePart::Start => 3,
                kinu_ui::DatePickerTimePart::End => 4,
            };
            let icon = if part == kinu_ui::DatePickerTimePart::End {
                IconName::ArrowRight
            } else {
                IconName::Clock
            };
            let radius = if field_variant {
                (tokens.shape.radii(&tokens).item - 3.).max(0.)
            } else {
                tokens.shape.radii(&tokens).item
            };
            let width = time_label_width(id.clone(), options, &tokens, window, cx);
            let mut list_tokens = tokens.clone();
            list_tokens.typography.normal = tokens.typography.semibold;
            let row_width = time_label_width(
                (id.clone(), "slot-width").into(),
                options,
                &list_tokens,
                window,
                cx,
            );
            row_layout.set(Some((row_width, scheme)));
            let mut style = ComboboxStyle::new(tokens.clone());
            style.variant = ComboboxVariant::Borderless;
            style.selected_background = false;
            style.surface = SurfaceLevel::current(window).elevated(2);
            let mut appearance = combobox_appearance(style.clone(), scheme);
            let base = StyleRefinement::default()
                .relative()
                .flex()
                .items_center()
                .h(px(
                    metrics.control_height - if field_variant { 6. } else { 0. }
                ))
                .min_w_0()
                .px(px(if compact || two_rows { 6. } else { 8. }))
                .gap(px(if compact { 4. } else { 6. }))
                .border_0()
                .rounded(px(radius))
                .font_family(tokens.typography.family.clone())
                .font_weight(tokens.typography.normal.weight)
                .font_variations(tokens.typography.normal.variations())
                .font_features(crate::ui::utils::presentation::tabular_numbers())
                .text_size(px(metrics.text_size))
                .line_height(px(metrics.line_height))
                .text_color(gpui::Hsla::from(colors.foreground))
                .bg(gpui::transparent_black());
            let control_style = base.clone();
            let time_control = Rc::new(move |facts: kinu_ui::ComboboxControlState| {
                kinu_ui::ComboboxControlAppearance {
                    base: if facts.disabled {
                        control_style.clone().opacity(0.5)
                    } else {
                        control_style.clone()
                    },
                    focus: StyleRefinement::default(),
                    transition: None,
                }
            });
            appearance.control = time_control.clone();
            appearance.input = appearance
                .input
                .w(width)
                .flex_none()
                .line_height(px(metrics.line_height));
            appearance.input_placeholder_color = Some(gpui::Hsla::from(colors.muted_foreground));
            appearance.popup = appearance.popup.max_h(px(240.)).w_auto().min_w(px(
                if part == kinu_ui::DatePickerTimePart::End {
                    180.
                } else {
                    112.
                },
            ));
            appearance.indicator = StyleRefinement::default().size(px(0.));
            appearance.glyph = Rc::new(|_| div().size(px(0.)).into_any_element());
            appearance.item = appearance.item.gap(px(6.));
            let measured = hover.clone();
            let hovered = hover.clone();
            combobox_presentation(id, control, style, window, cx)
                .appearance(appearance)
                .map_parts_presentation({
                    let __theme_colors_foreground = colors.foreground;
                    move |parts| {
                    parts
                        .control(move |facts| time_control(facts.control))
                        .indicator_keep_mounted(false)
                        .indicator(|_, _, _, _| div().into_any_element())
                        .item_selected(StyleRefinement::default().text_color(gpui::Hsla::from(__theme_colors_foreground)))
                }
                })
                .show_clear(false)
                .show_trigger(false)
                .motion_axes(kinu_ui::PopupMotionAxes::Vertical)
                .control_prefix(
                    Icon::new(icon)
                        .size(if compact { 14. } else { 16. })
                        .stroke_width(1.5)
                        .text_color(gpui::Hsla::from(colors.muted_foreground)),
                )
                .control_frame({
                    let __theme_colors_brand = colors.brand;
                    move |shell, facts, _, cx| {
                    measured.update(cx, |state, _| {
                        state.segments[index].disabled = facts.control.disabled
                    });
                    let bounds_owner = measured.clone();
                    let shell = shell.relative().child(
                        div()
                            .id(("time-segment-hover", index))
                            .absolute()
                            .inset_0()
                            .cursor_text()
                            .on_prepainted(move |bounds, _, cx| {
                                bounds_owner.update(cx, |state, cx| {
                                    if state.measure(index, bounds) {
                                        cx.notify();
                                    }
                                });
                            })
                            .on_hover(move |inside, _, cx| {
                                hovered.update(cx, |state, cx| {
                                    let changed = if *inside {
                                        state.point_at(index)
                                    } else {
                                        state.leave(index)
                                    };
                                    if changed {
                                        cx.notify();
                                    }
                                });
                            }),
                    );
                    if facts.focused {
                        shell.shadow(vec![
                            gpui::BoxShadow::new(px(0.), px(0.), gpui::Hsla::from(__theme_colors_brand))
                                .spread_radius(px(1.)),
                        ])
                    } else {
                        shell
                    }
                }
                })
        })
}

/// Adds source-owned chrome to the shared controlled date picker.
pub fn date_picker(
    id: impl Into<ElementId>,
    selected: Option<CalendarDate>,
    month: CalendarDate,
    today: CalendarDate,
    open: bool,
    style: DatePickerStyle,
    window: &mut Window,
    cx: &mut App,
) -> DatePicker {
    date_picker_value(
        id,
        CalendarValue::Single(selected),
        month,
        today,
        open,
        style,
        window,
        cx,
    )
}

/// Styles a controlled single date or range using the same native calendar rules.
pub fn date_picker_value(
    id: impl Into<ElementId>,
    selected: CalendarValue,
    month: CalendarDate,
    today: CalendarDate,
    open: bool,
    style: DatePickerStyle,
    window: &mut Window,
    cx: &mut App,
) -> DatePicker {
    let id = id.into();
    let time_style = style.time;
    let timed = time_style.is_some_and(|style| style.value != kinu_ui::DatePickerTimeValue::None);
    let clearable = style.clearable;
    let presets = style.presets;
    assert!(
        matches!(selected, CalendarValue::Range(_)) || presets.is_empty(),
        "Flow DatePicker presets require range selection"
    );
    let tokens = style.tokens;
    let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    };
    let colors = tokens.extras(scheme);
    let visual_id = id.clone();
    let hover = window.use_keyed_state((id.clone(), "date-trigger-hover"), cx, |_, _| {
        TriggerHover {
            origin: point(px(0.), px(0.)),
            segments: vec![
                SegmentVisual {
                    id: (visual_id.clone(), "date").into(),
                    bounds: None,
                    disabled: false,
                },
                SegmentVisual {
                    id: (visual_id.clone(), "clear").into(),
                    bounds: None,
                    disabled: false,
                },
                SegmentVisual {
                    id: (visual_id.clone(), "time").into(),
                    bounds: None,
                    disabled: false,
                },
                SegmentVisual {
                    id: (visual_id.clone(), "start").into(),
                    bounds: None,
                    disabled: false,
                },
                SegmentVisual {
                    id: (visual_id, "end").into(),
                    bounds: None,
                    disabled: false,
                },
            ],
            hover: HoverMotion::new(),
        }
    });
    let compact = tokens.size == ControlSize::Compact;
    let metrics = tokens.size.metrics(&tokens);
    let field = style.variant == DatePickerVariant::Outline;
    let shape = tokens.shape.radii(&tokens);
    let popup_shape = tokens.shape.popup().radii(&tokens);
    let has_value = match selected {
        CalendarValue::Single(date) => date.is_some(),
        CalendarValue::Range(range) => range.is_some(),
    };
    let label = match selected {
        CalendarValue::Single(date) => date
            .map(|date| format_date_label(date, today))
            .unwrap_or_else(|| "Pick a date".into()),
        CalendarValue::Range(range) => range
            .map(|range| format_range_label(range, today))
            .unwrap_or_else(|| "Pick dates".into()),
    };
    let foreground = if has_value || open {
        gpui::Hsla::from(colors.foreground)
    } else {
        gpui::Hsla::from(colors.muted_foreground)
    };
    let mut trigger = kinu_ui::Button::new((id.clone(), "trigger"))
        .accessibility_label(label.clone())
        .flex()
        .items_center()
        .justify_start()
        .h(px(metrics.control_height - if field { 6. } else { 0. }))
        .px(px(if compact { 6. } else { 8. }))
        .gap(px(if compact { 4. } else { 6. }))
        .rounded(px(if field {
            (shape.item - 3.).max(0.)
        } else {
            shape.item
        }))
        .font_family(tokens.typography.family.clone())
        .font_weight(tokens.typography.normal.weight)
        .font_variations(tokens.typography.normal.variations())
        .font_features(crate::ui::utils::presentation::tabular_numbers())
        .text_size(px(metrics.text_size))
        .line_height(px(metrics.line_height))
        .text_color(foreground)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover({
            let __theme_colors_foreground = colors.foreground;
            move |style| style.text_color(gpui::Hsla::from(__theme_colors_foreground))
        })
        .focus_visible({
            let __theme_colors_brand = colors.brand;
            move |style| {
            style.shadow(vec![
                gpui::BoxShadow::new(px(0.), px(0.), gpui::Hsla::from(__theme_colors_brand)).spread_radius(px(1.)),
            ])
        }
        })
        .disabled_style(|style| style.opacity(0.5))
        .transition(
            gpui::StyleTransition::new(
                tokens.motion.animations.color.animation(),
            )
            .properties([gpui::StyleTransitionProperty::TextColor]),
        );
    if field {
        if !timed {
            trigger = trigger.flex_1();
        }
        trigger = trigger.child(
            Icon::new(IconName::Calendar)
                .size(if compact { 14. } else { 16. })
                .stroke_width(1.5)
                .text_color(gpui::Hsla::from(colors.muted_foreground)),
        );
    }
    let date_label_width = label_width(id.clone(), selected, today, &tokens, window, cx);
    trigger = trigger.child(
        gpui::div()
            .w(date_label_width)
            .child(label),
    );
    let trigger = segment_visual(trigger, 0, hover.clone());
    let layer = TriggerLayer {
        state: hover.clone(),
        tokens: tokens.clone(),
        scheme,
        radius: px(if field {
            (shape.item - 3.).max(0.)
        } else {
            shape.item
        }),
    };
    let calendar_tokens = tokens.clone();
    let show_presets = matches!(selected, CalendarValue::Range(_)) && !presets.is_empty();
    let cell_size = if compact { 32. } else { 36. };
    let needed_width = 7. * cell_size * 2. + 24. + 24. + if show_presets { 152. } else { 0. };
    let stacked = matches!(selected, CalendarValue::Range(_))
        && f32::from(window.viewport_size().width) - 16. < needed_width;
    let preset_visual_id = id.clone();
    let preset_hover =
        window.use_keyed_state((id.clone(), "date-preset-hover"), cx, |_, _| TriggerHover {
            origin: point(px(0.), px(0.)),
            segments: Vec::new(),
            hover: HoverMotion::new(),
        });
    preset_hover.update(cx, |state, _| {
        let ids: Vec<ElementId> = presets
            .iter()
            .enumerate()
            .map(|(index, _)| {
                ElementId::NamedChild(
                    std::sync::Arc::new(preset_visual_id.clone()),
                    format!("preset-{index}").into(),
                )
            })
            .collect();
        if state.segments.iter().map(|item| &item.id).ne(ids.iter()) {
            state.segments = ids
                .into_iter()
                .map(|id| SegmentVisual {
                    id,
                    bounds: None,
                    disabled: false,
                })
                .collect();
            state.hover.clear();
        }
        if !open {
            state.hover.clear();
        }
    });
    let content_tokens = tokens.clone();
    let content_hover = preset_hover.clone();
    let months = std::num::NonZeroUsize::new(if matches!(selected, CalendarValue::Range(_)) {
        2
    } else {
        1
    })
    .expect("Date picker always displays at least one month");
    let mut popup = StyleRefinement::default()
        .w_auto()
        .p(px(0.))
        .rounded(px(popup_shape.container));
    if stacked && months.get() > 1 {
        popup = popup.max_h(px(560.));
        popup.overflow.y = Some(gpui::Overflow::Scroll);
    }
    let required = matches!(selected, CalendarValue::Single(_));
    let clear_id = id.clone();
    let mut picker = DatePicker::new_value(id, selected, month, today, open, trigger)
        .selection_behavior(DatePickerSelectionBehavior::Close)
        .selection_acknowledgement(Duration::from_millis(
            tokens.settings.timings.date_picker_selection_ack_ms,
        ))
        .trigger_layer(layer)
        .calendar_presentation(move |calendar, window, cx| {
            let surface = SurfaceLevel::current(window).elevated(2);
            window.with_element_context(surface, |window| {
                calendar_presentation(
                    calendar
                        .required(required)
                        .number_of_months(months)
                        .orientation(if stacked {
                            kinu_ui::CalendarOrientation::Vertical
                        } else {
                            kinu_ui::CalendarOrientation::Horizontal
                        }),
                    calendar_tokens,
                    window,
                    cx,
                )
            })
        })
        .positioner(
            PopoverPositioner::new()
                .side(PopupSide::Bottom)
                .side_collision(kinu_ui::PopupAxisCollision::Flip)
                .align(PopupAlign::Start)
                .side_offset(px(6.))
                .collision_padding(gpui::Edges::all(px(8.))),
        )
        .presets_presentation(move |calendar, rows, window, cx| {
            let surface = SurfaceLevel::current(window).elevated(2);
            let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
                ThemeScheme::Dark
            } else {
                ThemeScheme::Light
            };
            let colors = content_tokens.extras(scheme);
            let mut root = div()
                .flex()
                .p(px(4.))
                .rounded(px(popup_shape.container))
                .bg(surface.color(scheme, &content_tokens))
                .shadow(SurfaceLevel::Three.shadows(scheme, &content_tokens));
            if stacked {
                root = root.flex_col();
            }
            if rows.is_empty() {
                return surface.scope(root.child(calendar)).into_any_element();
            }
            let list = div()
                .relative()
                .flex()
                .flex_col()
                .p(px(4.))
                .child(TriggerLayer {
                    state: content_hover,
                    tokens: content_tokens.clone(),
                    scheme,
                    radius: px(popup_shape.item),
                })
                .children(rows);
            let rail = if stacked {
                div()
                    .mt(px(4.))
                    .border_t_1()
                    .border_color(gpui::Hsla::from(colors.border))
                    .pt(px(4.))
                    .child(list)
            } else {
                div()
                    .w(px(152.))
                    .flex_none()
                    .border_r_1()
                    .border_color(gpui::Hsla::from(colors.border))
                    .pr(px(4.))
                    .child(list)
            };
            let content = if stacked {
                root.child(calendar).child(rail)
            } else {
                root.child(rail).child(calendar)
            };
            surface.scope(content).into_any_element()
        })
        .popup_style(popup)
        .motion(popup_motion(tokens.motion.fast, px(4.)))
        .motion_axes(kinu_ui::PopupMotionAxes::Vertical)
        .flex()
        .items_center()
        .h(px(metrics.control_height));
    if let Some(time) = time_style {
        if time.layout == kinu_ui::DatePickerLayout::Auto {
            picker = picker.h_auto();
        }
        assert!(
            time.value != kinu_ui::DatePickerTimeValue::None,
            "Flow DatePicker time style requires Single or Range mode"
        );
        let time_id = clear_id.clone();
        let field_variant = field;
        let row_height = metrics.control_height - if field { 6. } else { 0. };
        let stacked_height = row_height * 2. + 9. + if field { 10. } else { 0. };
        let horizontal_padding = if compact { 6. } else { 8. };
        let icon_size = if compact { 14. } else { 16. };
        let icon_gap = if compact { 4. } else { 6. };
        let time_width = time_label_width(
            (time_id.clone(), "natural-time-width").into(),
            time.options,
            &tokens,
            window,
            cx,
        );
        let field_count = if matches!(time.value, kinu_ui::DatePickerTimeValue::Range(_)) {
            2.
        } else {
            1.
        };
        let duration_width = match time.value {
            kinu_ui::DatePickerTimeValue::Range(Some(range)) => {
                px(icon_gap)
                    + text_width(
                        &kinu_ui::format_time_duration(
                            range.end().minutes() - range.start().minutes(),
                        ),
                        &tokens,
                        window,
                    )
            }
            _ => px(0.),
        };
        let inline_width = date_label_width
            + px(horizontal_padding * 2. + if field { icon_size + icon_gap } else { 0. })
            + (time_width + px(icon_size + icon_gap + horizontal_padding * 2.)) * field_count
            + duration_width
            + px(5. + if field { 6. } else { 0. });
        let auto = kinu_ui::DatePickerAutoMetrics {
            inline_width,
            clear_width: px(if field && clearable {
                if compact { 24. } else { 28. }
            } else {
                0.
            }),
            inline_height: px(metrics.control_height),
            stacked_height: px(stacked_height),
            min_width: px(if field {
                if compact { 128. } else { 160. }
            } else {
                0.
            }),
        };
        let time_tokens = tokens.clone();
        let time_hover = hover.clone();
        picker = picker
            .time_value(time.value, time.options)
            .layout(time.layout)
            .auto_layout(auto)
            .layout_presentation({
                let __theme_colors_border = colors.border;
                move |facts, _, _| {
                let stacked = facts.layout == kinu_ui::DatePickerLayout::Stacked;
                let clear = StyleRefinement::default().h(px(row_height)).ml(px(0.));
                kinu_ui::DatePickerLayoutChrome {
                    root: StyleRefinement::default()
                        .p(px(if field {
                            if stacked { 4. } else { 2. }
                        } else {
                            0.
                        }))
                        .h(px(if stacked {
                            stacked_height
                        } else {
                            metrics.control_height
                        })),
                    trigger: StyleRefinement::default()
                        .h(px(row_height))
                        .px(px(if compact || stacked { 6. } else { 8. })),
                    clear: if stacked { clear } else { clear.ml_auto() },
                    time: StyleRefinement::default().h(px(row_height)),
                    separator: if stacked {
                        StyleRefinement::default()
                            .my(px(4.))
                            .h(px(1.))
                            .w_full()
                            .bg(gpui::Hsla::from(__theme_colors_border))
                    } else {
                        StyleRefinement::default()
                            .mx(px(2.))
                            .w(px(1.))
                            .h(px(16.))
                            .flex_none()
                            .bg(gpui::Hsla::from(__theme_colors_border))
                    },
                }
            }
            })
            .time_content_style(StyleRefinement::default().flex().items_center())
            .time_presentation(move |part, field, _, _| {
                let key = match part {
                    kinu_ui::DatePickerTimePart::Single => "single",
                    kinu_ui::DatePickerTimePart::Start => "start",
                    kinu_ui::DatePickerTimePart::End => "end",
                };
                time_presentation(
                    (time_id.clone(), key).into(),
                    part,
                    field,
                    time.options,
                    time_tokens.clone(),
                    field_variant,
                    time_hover.clone(),
                )
            })
            .duration_presentation({
                let __theme_colors_muted_foreground = colors.muted_foreground;
                move |label, _, _| {
                div()
                    .text_size(px(metrics.text_size))
                    .line_height(px(metrics.line_height))
                    .text_color(gpui::Hsla::from(__theme_colors_muted_foreground))
                    .opacity(0.6)
                    .child(label)
                    .into_any_element()
            }
            });
    }
    if field && clearable {
        let clear = kinu_ui::Button::new((clear_id, "clear"))
            .accessibility_label("Clear")
            .flex()
            .items_center()
            .justify_center()
            .h(px(metrics.control_height - 6.))
            .w(px(if compact { 24. } else { 28. }))
            .rounded(px((shape.item - 3.).max(0.)))
            .text_color(gpui::Hsla::from(colors.muted_foreground))
            .cursor_pointer()
            .hover({
                let __theme_colors_foreground = colors.foreground;
                move |style| style.text_color(gpui::Hsla::from(__theme_colors_foreground))
            })
            .focus_visible({
                let __theme_colors_brand = colors.brand;
                move |style| {
                style.shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(0.), gpui::Hsla::from(__theme_colors_brand)).spread_radius(px(1.)),
                ])
            }
            })
            .child(
                Icon::new(IconName::X)
                    .size(if compact { 14. } else { 16. })
                    .stroke_width(1.5),
            );
        picker = picker
            .clear_button(segment_visual(clear, 1, hover))
            .clear_motion(kinu_ui::PopupFade {
                enter: tokens.motion.fast.entering(),
                exit: tokens.motion.fast.exiting(),
                initial_opacity: 0.,
            });
    }
    if matches!(selected, CalendarValue::Range(_)) {
        for (index, preset) in presets.into_iter().enumerate() {
            let selected = selected == CalendarValue::Range(Some(preset.range));
            let active = preset_hover.read(cx).hover.snapshot().active.as_ref()
                == Some(&preset_hover.read(cx).segments[index].id);
            let button = kinu_ui::Button::new(("date-preset", index))
                .accessibility_label(preset.label.clone())
                .flex()
                .items_center()
                .justify_start()
                .h(px(metrics.control_height))
                .px(px(if compact { 6. } else { 8. }))
                .rounded(px(popup_shape.item))
                .font_family(tokens.typography.family.clone())
                .font_weight(tokens.typography.normal.weight)
                .font_variations(tokens.typography.normal.variations())
                .text_size(px(metrics.text_size))
                .line_height(px(metrics.line_height))
                .text_color(if selected || active {
                    gpui::Hsla::from(colors.foreground)
                } else {
                    gpui::Hsla::from(colors.muted_foreground)
                })
                .whitespace_nowrap()
                .cursor_pointer()
                .transition(
                    gpui::StyleTransition::new(
                        tokens.motion.animations.color.animation(),
                    )
                    .properties([gpui::StyleTransitionProperty::TextColor]),
                )
                .focus_visible({
                    let __theme_colors_brand = colors.brand;
                    move |style| {
                    style.shadow(vec![
                        gpui::BoxShadow::new(px(0.), px(0.), gpui::Hsla::from(__theme_colors_brand)).spread_radius(px(1.)),
                    ])
                }
                })
                .child(choice_label(
                    preset.label.clone(),
                    selected,
                    active,
                    tokens.clone(),
                    window,
                    cx,
                ));
            picker = picker.preset(preset, segment_visual(button, index, preset_hover.clone()));
        }
    }
    if field {
        picker = picker
            .p(px(2.))
            .border_1()
            .border_color(gpui::Hsla::from(colors.border))
            .rounded(px(shape.item))
            .min_w(px(if compact { 128. } else { 160. }));
    }
    picker
}
