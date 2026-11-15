use crate::theme::Theme;
use crate::ui::utils::{
    motion::TimedValue,
    presentation::{ThemeScheme, Shape, ControlSize, ComponentTheme},
};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, BoxShadow, ElementId, Entity, FocusHandle,
    Hsla, IntoElement, Pixels, Point, Refineable, RenderOnce, SharedString, SpringConfig,
    SpringState, StyleRefinement, StyleTransition, Styled, Window, canvas, div, fill,
    linear_color_stop, linear_gradient, point, prelude::*, px, size,
};
use kinu_ui::{
    ColorScheme, FieldControl, FieldControlBinding, FieldLabelBehavior, NumberField,
    NumberFieldInput, Slider as Primitive, SliderCollision, SliderPresentationFacts, SliderThumb,
    SliderThumbAlignment, SliderTrack,
};
pub use kinu_ui::{SliderChange, SliderChangeReason, SliderScale, SliderValue};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SliderVariant {
    Pips,
    Scrubber,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ValuePosition {
    Left,
    Right,
    Top,
    Bottom,
    Tooltip,
}
type Change = Rc<dyn Fn(&SliderChange, &mut Window, &mut App)>;
type Format = Rc<dyn Fn(f64) -> SharedString>;

/// Controlled Flow slider. Numeric and input rules remain in kinu_ui.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: SliderValue,
    scale: SliderScale,
    tokens: Option<ComponentTheme>,
    size_override: Option<ControlSize>,
    variant: SliderVariant,
    show_steps: Option<bool>,
    show_value: Option<bool>,
    position: Option<ValuePosition>,
    label: SharedString,
    format: Format,
    disabled: bool,
    read_only: bool,
    hide_fill: Option<bool>,
    change: Option<Change>,
    field: Option<FieldControlBinding>,
    style: StyleRefinement,
    track_style: Option<StyleRefinement>,
    fill_style: Option<StyleRefinement>,
    thumb_style: Option<StyleRefinement>,
}
impl Slider {
    pub fn new(id: impl Into<ElementId>, value: SliderValue, scale: SliderScale) -> Self {
        Self {
            id: id.into(),
            value: scale.normalized(value),
            scale,
            tokens: None,
            size_override: None,
            variant: SliderVariant::Pips,
            show_steps: None,
            show_value: None,
            position: None,
            label: "".into(),
            format: Rc::new(|v| v.to_string().into()),
            disabled: false,
            read_only: false,
            hide_fill: None,
            change: None,
            field: None,
            style: StyleRefinement::default(),
            track_style: None,
            fill_style: None,
            thumb_style: None,
        }
    }
    pub fn tokens(mut self, tokens: ComponentTheme) -> Self {
        self.tokens = Some(tokens.clone());
        self.size_override = None;
        self
    }
    pub fn compact(mut self) -> Self {
        self.size_override = Some(ControlSize::Compact);
        self
    }
    pub fn variant(mut self, value: SliderVariant) -> Self {
        self.variant = value;
        self
    }
    pub fn show_steps(mut self, value: bool) -> Self {
        self.show_steps = Some(value);
        self
    }
    pub fn show_value(mut self, value: bool) -> Self {
        self.show_value = Some(value);
        self
    }
    pub fn value_position(mut self, value: ValuePosition) -> Self {
        self.position = Some(value);
        self
    }
    pub fn label(mut self, value: impl Into<SharedString>) -> Self {
        self.label = value.into();
        self
    }
    pub fn format_value(mut self, format: impl Fn(f64) -> SharedString + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    pub fn read_only(mut self, value: bool) -> Self {
        self.read_only = value;
        self
    }
    pub fn hide_fill(mut self, value: bool) -> Self {
        self.hide_fill = Some(value);
        self
    }
    pub fn track_style(mut self, value: StyleRefinement) -> Self {
        self.track_style = Some(value);
        self
    }
    pub fn fill_style(mut self, value: StyleRefinement) -> Self {
        self.fill_style = Some(value);
        self
    }
    pub fn thumb_style(mut self, value: StyleRefinement) -> Self {
        self.thumb_style = Some(value);
        self
    }
    pub fn on_change(
        mut self,
        handler: impl Fn(&SliderChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(handler));
        self
    }
    fn compact_engine(&self, tokens: &ComponentTheme) -> bool {
        matches!(tokens.size, ControlSize::Compact)
            || matches!(self.value, SliderValue::Range(_))
            || self.scale.step_values().is_some()
            || self.show_steps.is_some()
            || self.show_value.is_some()
            || self.position.is_some()
            || self.hide_fill.is_some()
            || self.track_style.is_some()
            || self.fill_style.is_some()
            || self.thumb_style.is_some()
    }
}
impl Styled for Slider {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl FieldControl for Slider {
    type Value = SliderValue;
    fn field_value(&self) -> SliderValue {
        self.value.clone()
    }
    fn field_filled(&self) -> bool {
        true
    }
    fn field_disabled(&self) -> bool {
        self.disabled
    }
    fn field_requires_value(&self) -> bool {
        !self.read_only
    }
    fn field_label_behavior(&self) -> FieldLabelBehavior {
        FieldLabelBehavior::Focus
    }
    fn with_field(mut self, binding: FieldControlBinding) -> Self {
        self.disabled |= binding.disabled();
        self.field = Some(binding);
        self
    }
}

/// Compact appearance for a prepared native slider. Value, scale and focus stay native.
#[derive(Clone)]
pub struct CompactSliderPresentation {
    tokens: ComponentTheme,
    variant: SliderVariant,
    show_steps: bool,
    hide_fill: bool,
    track_style: StyleRefinement,
    fill_style: StyleRefinement,
    thumb_style: StyleRefinement,
    label: SharedString,
    format: Format,
    value_tooltips: bool,
    track_height: f32,
    track_inset: f32,
    track: Option<Rc<dyn Fn(gpui::Div) -> gpui::Div>>,
    thumb: Option<Rc<dyn Fn(gpui::Div) -> gpui::Div>>,
}
impl CompactSliderPresentation {
    /// Reads presentation settings from the application's shared theme.
    pub fn current(cx: &gpui::App) -> Self {
        Self::new(ComponentTheme::current(cx))
    }
    pub fn new(tokens: ComponentTheme) -> Self {
        Self {
            tokens,
            variant: SliderVariant::Pips,
            show_steps: false,
            hide_fill: true,
            track_style: StyleRefinement::default(),
            fill_style: StyleRefinement::default(),
            thumb_style: StyleRefinement::default(),
            label: "".into(),
            format: Rc::new(|value| value.to_string().into()),
            value_tooltips: false,
            track_height: 36.,
            track_inset: 0.,
            track: None,
            thumb: None,
        }
    }
    pub fn track(mut self, present: impl Fn(gpui::Div) -> gpui::Div + 'static) -> Self {
        self.track = Some(Rc::new(present));
        self
    }
    pub fn thumb(mut self, present: impl Fn(gpui::Div) -> gpui::Div + 'static) -> Self {
        self.thumb = Some(Rc::new(present));
        self
    }
    pub fn track_style(mut self, style: StyleRefinement) -> Self {
        self.track_style = style;
        self
    }
    pub fn thumb_style(mut self, style: StyleRefinement) -> Self {
        self.thumb_style = style;
        self
    }
    pub fn format_value(mut self, format: impl Fn(f64) -> SharedString + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }
}

/// Decorates a prepared native slider using the shared compact scene and motion engine.
/// Observers are additive; input callbacks, scale, semantics and native focus handles survive.
pub fn present_compact_slider(
    prepared: Primitive,
    decoration_id: impl Into<ElementId>,
    appearance: CompactSliderPresentation,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let decoration_id = decoration_id.into();
    let state = window.use_keyed_state((decoration_id, "flow-slider"), cx, |_, cx| {
        Visuals::new(0, cx)
    });
    let interactive = !prepared.effective_disabled(window);
    let prepared = prepared
        .w_full()
        .h(px(36.))
        .opacity(0.)
        .thumb_style(div().size(px(20.)).style().clone())
        .observe_interaction_changed({
            let state = state.clone();
            move |operation, _, cx| {
                state.update(cx, |s, cx| {
                    s.operation = operation;
                    if operation.is_none() {
                        s.grip_press = false;
                    }
                    cx.notify();
                });
            }
        })
        .observe_presentation({
            let state = state.clone();
            move |facts, window, cx| {
                let visual = window.element_to_window(facts.bounds);
                state.update(cx, |s, _| {
                    s.geometry = facts.bounds;
                    s.visual_geometry = visual;
                    s.measured_positions = facts
                        .thumbs
                        .iter()
                        .map(|thumb| f32::from(thumb.bounds.left() - facts.bounds.left()))
                        .collect();
                    s.native_focus_visible = Some(
                        facts
                            .thumbs
                            .iter()
                            .map(|thumb| thumb.focus_visible)
                            .collect(),
                    );
                    s.accepted = Some(facts.clone());
                });
            }
        })
        .observe_hover({
            let state = state.clone();
            move |hovered, _, cx| {
                if !interactive {
                    return;
                }
                let now = cx.background_executor().now();
                state.update(cx, |s, cx| {
                    s.hover = *hovered;
                    s.hover_since = hovered.then_some(now);
                    if !hovered {
                        s.cursor = None;
                    }
                    cx.notify();
                });
            }
        })
        .on_mouse_move({
            let state = state.clone();
            move |event, _, cx| {
                if !interactive {
                    return;
                }
                state.update(cx, |s, cx| {
                    s.cursor = Some(event.position);
                    cx.notify();
                });
            }
        });
    if !interactive {
        state.update(cx, |s, _| {
            s.hover = false;
            s.cursor = None;
            s.operation = None;
            s.editing = None;
        });
    }
    let track_height = appearance.track_height;
    let inset = appearance.track_inset;
    let scene = canvas(
        move |bounds, window, cx| {
            let facts = state
                .read(cx)
                .accepted
                .clone()
                .expect("native slider presentation must precede its compact projection");
            let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
            let scene = SliderScene {
                state,
                values: facts.value.values().into(),
                scale: facts.scale,
                tokens: appearance.tokens,
                compact: true,
                variant: appearance.variant,
                show_steps: appearance.show_steps,
                hide_fill: appearance.hide_fill,
                dark,
                track_style: appearance.track_style,
                fill_style: appearance.fill_style,
                thumb_style: appearance.thumb_style,
                label: appearance.label,
                format: appearance.format,
                value_tooltips: appearance.value_tooltips,
                track_presentation: appearance.track,
                thumb_presentation: appearance.thumb,
            };
            let mut element = scene.element(0.);
            element.layout_as_root(
                size(
                    AvailableSpace::Definite(bounds.size.width),
                    AvailableSpace::Definite(bounds.size.height),
                ),
                window,
                cx,
            );
            window.with_inert_content(|window| element.prepaint_at(bounds.origin, window, cx));
            element
        },
        |_, mut element, window, cx| window.with_inert_content(|window| element.paint(window, cx)),
    )
    .absolute()
    .left_0()
    .right_0()
    .top(px(inset))
    .h(px(36.));
    div()
        .relative()
        .flex_1()
        .min_w(px(20.))
        .h(px(track_height))
        .pt(px(inset))
        .child(prepared)
        .child(scene)
        .into_any_element()
}

struct Visuals {
    hover: bool,
    hover_since: Option<Instant>,
    cursor: Option<Point<Pixels>>,
    operation: Option<(usize, SliderChangeReason)>,
    geometry: Bounds<Pixels>,
    visual_geometry: Bounds<Pixels>,
    grip_press: bool,
    measured_positions: Vec<f32>,
    focus: Vec<FocusHandle>,
    springs: Vec<SpringState>,
    rings: Vec<SpringState>,
    zero: SpringState,
    active: SpringState,
    dot: SpringState,
    sampled: Option<Instant>,
    editing: Option<usize>,
    draft: Option<f64>,
    edit_focus: FocusHandle,
    preview: Option<(f32, f32, f64, f32)>,
    preview_opacity: TimedValue,
    bubble: SpringState,
    bubble_exit: TimedValue,
    bubble_visible: bool,
    accepted: Option<SliderPresentationFacts>,
    native_focus_visible: Option<Vec<bool>>,
}
impl Visuals {
    fn new(count: usize, cx: &mut App) -> Self {
        let now = cx.background_executor().now();
        Self {
            hover: false,
            hover_since: None,
            cursor: None,
            operation: None,
            geometry: Bounds::default(),
            visual_geometry: Bounds::default(),
            grip_press: false,
            measured_positions: Vec::new(),
            focus: (0..count).map(|_| cx.focus_handle()).collect(),
            springs: Vec::new(),
            rings: Vec::new(),
            zero: SpringState {
                position: 0.,
                velocity: 0.,
            },
            active: SpringState {
                position: 0.,
                velocity: 0.,
            },
            dot: SpringState {
                position: 0.,
                velocity: 0.,
            },
            sampled: None,
            editing: None,
            draft: None,
            edit_focus: cx.focus_handle(),
            preview: None,
            preview_opacity: TimedValue::new(0., now),
            bubble: SpringState {
                position: 0.,
                velocity: 0.,
            },
            bubble_exit: TimedValue::new(0., now),
            bubble_visible: false,
            accepted: None,
            native_focus_visible: None,
        }
    }
}
fn spring(
    state: &mut SpringState,
    target: f32,
    config: SpringConfig,
    elapsed: f32,
    instant: bool,
) -> bool {
    if instant {
        *state = SpringState {
            position: target,
            velocity: 0.,
        };
        return false;
    }
    *state = config.step(*state, target, elapsed);
    if (state.position - target).abs() < 0.001 && state.velocity.abs() < 0.001 {
        *state = SpringState {
            position: target,
            velocity: 0.,
        };
        false
    } else {
        true
    }
}
fn on_scrubber_grip(local: f32, fill: f32, zero: f32) -> bool {
    let left = fill - 8. + zero;
    local >= left && local <= left + 8.
}

fn positioned(element: gpui::Div, x: f32, y: f32, w: f32, h: f32) -> gpui::Div {
    element
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w.max(0.)))
        .h(px(h.max(0.)))
}
fn steps(scale: &SliderScale) -> impl ExactSizeIterator<Item = f64> + '_ {
    let count = scale.step_values().map_or_else(
        || ((scale.maximum() - scale.minimum()) / scale.step()).round() as usize + 1,
        |values| values.len(),
    );
    (0..count).map(move |index| match scale.step_values() {
        Some(values) => values[index],
        None => scale.minimum() + index as f64 * scale.step(),
    })
}
fn value_label(label: &SharedString, range: bool, index: usize) -> SharedString {
    match (label.is_empty(), range, index) {
        (true, false, _) => "Value".into(),
        (false, false, _) => label.clone(),
        (true, true, 0) => "Minimum".into(),
        (true, true, _) => "Maximum".into(),
        (false, true, 0) => format!("{label} minimum").into(),
        _ => format!("{label} maximum").into(),
    }
}
fn ghost_text(value: f64, format: &Format, label: &SharedString, range: bool) -> SharedString {
    let text = format(value);
    let prefix = if label.is_empty() {
        String::new()
    } else {
        format!("{label}: ")
    };
    if range {
        format!("{prefix}{text} – {text}").into()
    } else {
        format!("{prefix}{text}").into()
    }
}
fn five_character_width(tokens: ComponentTheme, window: &Window) -> Pixels {
    let mut font = gpui::font(tokens.typography.family.clone());
    font.weight = tokens.typography.normal.weight;
    font.variations = tokens.typography.normal.variations();
    window
        .text_system()
        .shape_line(
            "0".into(),
            px(13.),
            &[gpui::TextRun {
                len: 1,
                font,
                ..Default::default()
            }],
            None,
        )
        .width
        * 5.
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut tokens = ComponentTheme::resolve(self.tokens.clone(), cx);
        if let Some(size) = self.size_override {
            tokens.size = size;
        }
        let compact = self.compact_engine(&tokens);

        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let colors = tokens.extras(if dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let values: Rc<[f64]> = self.value.values().into();
        let range = values.len() > 1;
        let state = window.use_keyed_state((self.id.clone(), "flow-slider"), cx, |_, cx| {
            Visuals::new(values.len(), cx)
        });
        state.update(cx, |s, cx| {
            while s.focus.len() < values.len() {
                s.focus.push(cx.focus_handle());
            }
            s.focus.truncate(values.len());
            if self.disabled || self.read_only {
                s.editing = None;
            }
            if !compact {
                s.native_focus_visible = None;
                s.accepted = None;
            }
        });
        let position = self.position.unwrap_or(ValuePosition::Left);
        let horizontal = matches!(position, ValuePosition::Left | ValuePosition::Right);
        let height = if compact { 36. } else { 32. };
        let track_height =
            if compact && matches!(position, ValuePosition::Top | ValuePosition::Bottom) {
                20.
            } else {
                height
            };
        let track_inset = if compact && position == ValuePosition::Tooltip {
            16.
        } else {
            0.
        };
        let native_track = SliderTrack::new(div().opacity(0.)).w_full().h(px(height));
        let mut native = Primitive::new(
            (self.id.clone(), "input"),
            self.value.clone(),
            self.scale.clone(),
            native_track,
        )
        .w_full()
        .h(px(height))
        .opacity(0.)
        .disabled(self.disabled)
        .read_only(self.read_only)
        .hit_slop(gpui::Edges {
            left: px(8.),
            right: px(8.),
            top: px(0.),
            bottom: px(0.),
        })
        .center_on_press()
        .collision(SliderCollision::None)
        .pixel_min_gap(px(if compact && range { 10. } else { 0. }))
        .thumb_alignment(if compact {
            SliderThumbAlignment::Edge
        } else {
            SliderThumbAlignment::Center
        });
        for (index, value) in values.iter().enumerate() {
            let focus = state.read(cx).focus[index].clone();
            native = native.thumb(
                SliderThumb::new(
                    (self.id.clone(), format!("thumb-{index}")),
                    value_label(&self.label, range, index),
                )
                .size(px(if compact { 20. } else { 0. }))
                .track_focus(&focus)
                .value_text((self.format)(*value)),
            );
        }
        if let Some(field) = self.field.clone() {
            native = native.with_field(field);
        }
        let interactive = !native.effective_disabled(window);
        native = native
            .on_change({
                let change = self.change.clone();
                move |value, window, cx| {
                    if let Some(change) = &change {
                        change(value, window, cx);
                    }
                }
            })
            .on_interaction_changed({
                let state = state.clone();
                move |operation, _, cx| {
                    if compact {
                        return;
                    }
                    state.update(cx, |s, cx| {
                        s.operation = operation;
                        if operation.is_none() {
                            s.grip_press = false;
                        }
                        cx.notify();
                    });
                }
            })
            .on_pointer_pressed({
                let state = state.clone();
                let variant = self.variant;
                move |_, position, _, cx| {
                    if compact || variant != SliderVariant::Scrubber {
                        return;
                    }
                    state.update(cx, |s, cx| {
                        let local = (position.x - s.visual_geometry.left())
                            / s.visual_geometry.size.width
                            * f32::from(s.geometry.size.width);
                        s.grip_press =
                            on_scrubber_grip(local, s.springs[0].position, s.zero.position);
                        cx.notify();
                    });
                }
            })
            .on_geometry({
                let state = state.clone();
                move |bounds, thumbs, window, cx| {
                    if compact {
                        return;
                    }
                    let visual = window.element_to_window(bounds);
                    state.update(cx, |s, _| {
                        s.geometry = bounds;
                        s.visual_geometry = visual;
                        s.measured_positions.clear();
                        s.measured_positions.extend(
                            thumbs
                                .iter()
                                .map(|thumb| f32::from(thumb.left() - bounds.left())),
                        );
                    });
                }
            })
            .on_hover({
                let state = state.clone();
                move |entered, _, cx| {
                    if compact {
                        return;
                    }
                    if !interactive {
                        return;
                    }
                    let now = cx.background_executor().now();
                    state.update(cx, |s, cx| {
                        s.hover = *entered;
                        s.hover_since = entered.then_some(now);
                        if !entered {
                            s.cursor = None;
                        }
                        cx.notify();
                    });
                }
            })
            .on_mouse_move({
                let state = state.clone();
                move |event, _, cx| {
                    if compact {
                        return;
                    }
                    if !interactive {
                        return;
                    }
                    state.update(cx, |s, cx| {
                        s.cursor = Some(event.position);
                        cx.notify();
                    });
                }
            });
        let disabled = native.effective_disabled(window);
        if disabled {
            state.update(cx, |s, _| {
                s.hover = false;
                s.cursor = None;
                s.operation = None;
                s.editing = None;
            });
        }
        let track = if compact {
            present_compact_slider(
                native,
                self.id.clone(),
                CompactSliderPresentation {
                    tokens: tokens.clone(),
                    variant: self.variant,
                    show_steps: self.show_steps.unwrap_or(false),
                    hide_fill: self.hide_fill.unwrap_or(false),
                    track_style: self.track_style.clone().unwrap_or_default(),
                    fill_style: self.fill_style.clone().unwrap_or_default(),
                    thumb_style: self.thumb_style.clone().unwrap_or_default(),
                    label: self.label.clone(),
                    format: self.format.clone(),
                    value_tooltips: self.show_value.unwrap_or(true)
                        && position == ValuePosition::Tooltip,
                    track_height,
                    track_inset,
                    track: None,
                    thumb: None,
                },
                window,
                cx,
            )
        } else {
            let scene = SliderScene {
                state: state.clone(),
                values: values.clone(),
                scale: self.scale.clone(),
                tokens: tokens.clone(),
                compact,
                variant: self.variant,
                show_steps: self.show_steps.unwrap_or(false),
                hide_fill: self.hide_fill.unwrap_or(false),
                dark,
                track_style: self.track_style.clone().unwrap_or_default(),
                fill_style: self.fill_style.clone().unwrap_or_default(),
                thumb_style: self.thumb_style.clone().unwrap_or_default(),
                label: self.label.clone(),
                format: self.format.clone(),
                value_tooltips: self.show_value.unwrap_or(true)
                    && position == ValuePosition::Tooltip,
                track_presentation: None,
                thumb_presentation: None,
            };
            div()
                .relative()
                .flex_1()
                .min_w(px(20.))
                .h(px(track_height))
                .pt(px(track_inset))
                .child(native)
                .child(scene.element(track_inset))
                .into_any_element()
        };
        let mut root = div()
            .id(self.id.clone())
            .opacity(if disabled { 0.5 } else { 1. })
            .composite_opacity()
            .flex()
            .w_full()
            .font_family(tokens.typography.family.clone())
            .font_features(gpui::FontFeatures(std::sync::Arc::new(vec![(
                "tnum".into(),
                1,
            )])))
            .text_size(px(13.))
            .line_height(px(20.))
            .font_variations(tokens.typography.normal.variations())
            .text_color(gpui::Hsla::from(colors.muted_foreground));
        if compact && horizontal {
            root = root.flex_row().items_center().gap(px(8.)).mb(px(8.));
        } else {
            root = root.flex_col();
        }
        let show = compact && self.show_value.unwrap_or(true) && position != ValuePosition::Tooltip;
        if show && matches!(position, ValuePosition::Left | ValuePosition::Top) {
            root = root.child(editable_value(
                &self,
                tokens.clone(),
                state.clone(),
                window,
                cx,
            ));
        }
        root = root.child(track);
        if show && matches!(position, ValuePosition::Right | ValuePosition::Bottom) {
            root = root.child(editable_value(
                &self,
                tokens.clone(),
                state.clone(),
                window,
                cx,
            ));
        }
        root.map(|mut element| {
            element.style().refine(&self.style);
            element
        })
    }
}

fn editable_value(
    slider: &Slider,
    tokens: ComponentTheme,
    state: Entity<Visuals>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    });
    let range = slider.value.values().len() > 1;
    let editing = state.read(cx).editing;
    let mut visible = div().col_start(1).row_start(1).flex().items_center();
    if !slider.label.is_empty() && editing.is_none() {
        visible = visible.child(format!("{}: ", slider.label));
    }
    for (index, value) in slider.value.values().iter().enumerate() {
        if index > 0 {
            visible = visible.child(" – ");
        }
        if editing == Some(index) {
            if !slider.label.is_empty() {
                visible = visible.child(format!("{}: ", slider.label));
            }
            let focus = state.read(cx).edit_focus.clone();
            let draft = state.read(cx).draft;
            let changed = state.clone();
            let finished = state.clone();
            let canceled = state.clone();
            let scale = slider.scale.clone();
            let accepted = slider.value.clone();
            let change = slider.change.clone();
            let field = slider.field.clone();
            visible = visible.child(
                NumberField::new((slider.id.clone(), "value-editor"), draft)
                    .min(scale.minimum())
                    .max(scale.maximum())
                    .step(scale.step())
                    .track_focus(&focus)
                    .select_all_on_focus(true)
                    .accessibility_label(if range {
                        format!(
                            "Edit slider value ({})",
                            if index == 0 { "start" } else { "end" }
                        )
                    } else {
                        "Edit slider value".into()
                    })
                    .input(
                        NumberFieldInput::new()
                            .w(five_character_width(tokens.clone(), window))
                            .border_b_1()
                            .border_color(gpui::Hsla::from(colors.border))
                            .text_color(gpui::Hsla::from(colors.foreground))
                            .text_center()
                            .rounded(px(tokens.shape.radii(&tokens).item))
                            .font_variations(tokens.typography.normal.variations()),
                    )
                    .on_change(move |event, _, cx| {
                        changed.update(cx, |s, cx| {
                            s.draft = event.value;
                            cx.notify();
                        })
                    })
                    .on_edit_finished(move |event, window, cx| {
                        if finished.read(cx).editing != Some(index) {
                            return;
                        }
                        if let Some(value) = event.value {
                            let result = scale.edit_value(&accepted, index, value);
                            if result != accepted {
                                if let Some(field) = &field {
                                    field.interacted(window, cx);
                                }
                                if let Some(change) = &change {
                                    change(
                                        &SliderChange {
                                            value: result,
                                            active_thumb: index,
                                            reason: SliderChangeReason::Keyboard,
                                        },
                                        window,
                                        cx,
                                    );
                                }
                            }
                        }
                        let restore = event.reason != kinu_ui::NumberFieldChangeReason::Blur;
                        finished.update(cx, |s, cx| {
                            s.editing = None;
                            if restore {
                                s.focus[index].focus(window, cx);
                            }
                            cx.notify();
                        });
                    })
                    .on_cancel(move |window, cx| {
                        canceled.update(cx, |s, cx| {
                            s.editing = None;
                            s.focus[index].focus(window, cx);
                            cx.notify();
                        });
                    }),
            );
        } else {
            let state = state.clone();
            let value = *value;
            let enabled = !slider.disabled && !slider.read_only;
            visible = visible.child(
                kinu_ui::Button::new((slider.id.clone(), format!("value-{index}")))
                    .tab_stop(false)
                    .disabled(!enabled)
                    .child((slider.format)(value))
                    .cursor_text()
                    .on_click(move |_, window, cx| {
                        let focus = state.read(cx).edit_focus.clone();
                        state.update(cx, |s, cx| {
                            s.editing = Some(index);
                            s.draft = Some(value);
                            cx.notify();
                        });
                        window.defer(cx, move |window, cx| focus.focus(window, cx));
                    }),
            );
        }
    }
    let active = state.read(cx).hover || state.read(cx).operation.is_some();
    div()
        .id((slider.id.clone(), "value-label"))
        .transition(StyleTransition::typography(
            tokens.motion.animations.label_weight.animation(),
        ))
        .relative()
        .line_height(px(13.))
        .whitespace_nowrap()
        .flex_none()
        .font_variations(
            if active {
                tokens.typography.semibold
            } else {
                tokens.typography.normal
            }
            .variations(),
        )
        .grid()
        .grid_cols_max_content(1)
        .children(
            [slider.scale.minimum(), slider.scale.maximum()].map(|value| {
                div()
                    .col_start(1)
                    .row_start(1)
                    .opacity(0.)
                    .font_variations(tokens.typography.semibold.variations())
                    .child(ghost_text(value, &slider.format, &slider.label, range))
            }),
        )
        .child(visible)
        .into_any_element()
}

struct SliderScene {
    state: Entity<Visuals>,
    values: Rc<[f64]>,
    scale: SliderScale,
    tokens: ComponentTheme,
    compact: bool,
    variant: SliderVariant,
    show_steps: bool,
    hide_fill: bool,
    dark: bool,
    track_style: StyleRefinement,
    fill_style: StyleRefinement,
    thumb_style: StyleRefinement,
    label: SharedString,
    format: Format,
    value_tooltips: bool,
    track_presentation: Option<Rc<dyn Fn(gpui::Div) -> gpui::Div>>,
    thumb_presentation: Option<Rc<dyn Fn(gpui::Div) -> gpui::Div>>,
}
impl SliderScene {
    fn element(self, top: f32) -> AnyElement {
        let height = if self.compact { 36. } else { 32. };
        canvas(
            move |bounds, window, cx| {
                let now = cx.background_executor().now();
                let width = f32::from(bounds.size.width);
                let height = f32::from(bounds.size.height);
                let tokens = self.tokens;
                let colors = tokens.extras(if self.dark {
                    ThemeScheme::Dark
                } else {
                    ThemeScheme::Light
                });
                let instant = cx.reduce_motion();
                let elapsed = self
                    .state
                    .read(cx)
                    .sampled
                    .map_or(0., |last| now.duration_since(last).as_secs_f32().min(0.1));
                let (positions, rings, zero, active, dot, hover, cursor, show_tip, focused) =
                    self.state.update(cx, |s, _| {
                        let initial = s.sampled.is_none();
                        s.sampled = Some(now);
                        assert_eq!(
                            s.measured_positions.len(),
                            self.values.len(),
                            "native Slider geometry must be prepainted before its visual projection"
                        );
                        if s.springs.len() != s.measured_positions.len() {
                            s.springs = s
                                .measured_positions
                                .iter()
                                .map(|p| SpringState {
                                    position: *p,
                                    velocity: 0.,
                                })
                                .collect();
                        }
                        let direct = s
                            .operation
                            .is_some_and(|(_, reason)| reason == SliderChangeReason::Drag)
                            && (self.compact || self.variant == SliderVariant::Scrubber)
                            || s.grip_press;
                        if s.rings.len() != s.measured_positions.len() {
                            s.rings = s
                                .measured_positions
                                .iter()
                                .map(|_| SpringState {
                                    position: 0.,
                                    velocity: 0.,
                                })
                                .collect();
                        }
                        let mut running = false;
                        for i in 0..s.measured_positions.len() {
                            let target = s.measured_positions[i];
                            running |= spring(
                                &mut s.springs[i],
                                target,
                                if self.compact {
                                    tokens.motion.moderate.spring
                                } else {
                                    tokens.motion.fast.spring
                                },
                                elapsed,
                                instant || initial || direct,
                            );
                        }
                        let zero_target = if self.values[0] == self.scale.minimum() {
                            if self.variant == SliderVariant::Pips {
                                8.
                            } else {
                                17.
                            }
                        } else {
                            0.
                        };
                        running |= spring(
                            &mut s.zero,
                            zero_target,
                            tokens.motion.fast.spring,
                            elapsed,
                            instant || initial,
                        );
                        let focused = if let Some(visible) = &s.native_focus_visible {
                            visible.iter().position(|visible| *visible)
                        } else {
                            s.focus.iter().position(|focus| {
                                focus.is_focused(window) && window.last_input_was_keyboard()
                            })
                        };
                        for (index, ring) in s.rings.iter_mut().enumerate() {
                            running |= spring(
                                ring,
                                if focused == Some(index) { 1. } else { 0. },
                                tokens.motion.fast.spring,
                                elapsed,
                                instant || initial,
                            );
                        }
                        running |= spring(
                            &mut s.active,
                            if s.hover || focused.is_some() { 1. } else { 0. },
                            tokens.motion.fast.spring,
                            elapsed,
                            instant || initial,
                        );
                        running |= spring(
                            &mut s.dot,
                            if s.hover { 1. } else { 0. },
                            tokens.motion.moderate.spring,
                            elapsed,
                            instant || initial,
                        );
                        if running
                            || s.hover_since.is_some_and(|time| {
                                now.duration_since(time)
                                    < Duration::from_millis(
                                        tokens.settings.timings.slider_preview_ms,
                                    )
                            })
                        {
                            window.request_animation_frame();
                        }
                        let cursor = if s.operation.is_none() {
                            s.cursor
                        } else {
                            None
                        };
                        (
                            s.springs.iter().map(|s| s.position).collect::<Vec<_>>(),
                            s.rings.iter().map(|ring| ring.position).collect::<Vec<_>>(),
                            s.zero.position,
                            s.active.position,
                            s.dot.position,
                            s.hover,
                            cursor,
                            s.hover_since.is_some_and(|time| {
                                now.duration_since(time)
                                    >= Duration::from_millis(
                                        tokens.settings.timings.slider_preview_ms,
                                    )
                            }),
                            focused,
                        )
                    });
                let sharp = matches!(tokens.shape, Shape::Sharp);
                let radius = if self.compact {
                    if sharp { 0. } else { 9999. }
                } else {
                    tokens.shape.radii(&tokens).item
                };
                let range = positions.len() > 1;
                let proposed_preview = if let Some(cursor) = cursor.filter(|_| hover) {
                    let visual = window.element_to_window(bounds);
                    let local =
                        ((cursor.x - visual.left()) / visual.size.width).clamp(0., 1.) * width;
                    let usable = if self.compact { width - 20. } else { width };
                    let offset = if self.compact { 10. } else { 0. };
                    let fraction = ((local - offset) / usable.max(1.)).clamp(0., 1.);
                    let target = self.scale.snap(
                        self.scale.minimum()
                            + fraction as f64 * (self.scale.maximum() - self.scale.minimum()),
                    );
                    let target_x = offset + self.scale.fraction(target) * usable;
                    let nearest = positions
                        .iter()
                        .map(|x| x + offset)
                        .min_by(|a, b| (a - target_x).abs().total_cmp(&(b - target_x).abs()))
                        .unwrap();
                    let edge = if target == self.scale.minimum() {
                        0.
                    } else if target == self.scale.maximum() {
                        width
                    } else {
                        target_x
                    };
                    Some((nearest.min(edge), (nearest - edge).abs(), target, target_x))
                } else {
                    None
                };
                let (preview, preview_opacity) = self.state.update(cx, |s, _| {
                    s.preview = proposed_preview;
                    let ease = tokens.motion.animations.slider_label.curve();
                    s.preview_opacity.retarget(
                        if proposed_preview.is_some() { 1. } else { 0. },
                        now,
                        Duration::from_millis(tokens.motion.animations.slider_label.duration_ms),
                        &ease,
                    );
                    let (opacity, done) = s.preview_opacity.sample(now, &ease);
                    if !done {
                        window.request_animation_frame();
                    }
                    (s.preview, opacity)
                });
                let bubble_progress = self.state.update(cx, |s, _| {
                    let visible = if self.value_tooltips {
                        s.hover || s.operation.is_some()
                    } else {
                        proposed_preview.is_some() && show_tip
                    };
                    let easing = tokens.motion.curves.in_out.curve();
                    if visible {
                        if !s.bubble_visible {
                            s.bubble.position = s.bubble_exit.sample(now, &easing).0;
                        }
                        if spring(
                            &mut s.bubble,
                            1.,
                            tokens.motion.fast.spring,
                            elapsed,
                            instant,
                        ) {
                            window.request_animation_frame();
                        }
                    } else {
                        if s.bubble_visible {
                            s.bubble_exit = TimedValue::new(s.bubble.position, now);
                            s.bubble_exit
                                .retarget(0., now, tokens.motion.fast.exit, &easing);
                        }
                        let (progress, done) = s.bubble_exit.sample(now, &easing);
                        s.bubble.position = if instant { 0. } else { progress };
                        if !done && !instant {
                            window.request_animation_frame();
                        }
                    }
                    s.bubble_visible = visible;
                    s.bubble.position
                });
                let mut root = div().relative().w(px(width)).h(px(height));
                if self.compact {
                    let start = if range { positions[0] + 9. } else { 0. };
                    let end = positions[positions.len() - 1] + 9.;
                    let mut track = positioned(div(), 1., 9., width - 2., 18.)
                        .rounded(px(radius))
                        .border_1()
                        .border_color(gpui::Hsla::from(colors.border))
                        .overflow_hidden()
                        .map(|mut element| {
                            element.style().refine(&self.track_style);
                            element
                        });
                    if let Some(present) = &self.track_presentation {
                        track = present(track);
                    }
                    if !self.hide_fill {
                        track = track.child(
                            positioned(div(), start, 0., end - start, 18.)
                                .bg(if self.dark {
                                    gpui::Hsla::from(colors.accent).opacity(0.4)
                                } else {
                                    gpui::Hsla::from(colors.selected).opacity(0.5)
                                })
                                .map(|mut element| {
                                    element.style().refine(&self.fill_style);
                                    element
                                }),
                        );
                    }
                    if let Some((left, width, _, _)) = preview.filter(|_| preview_opacity > 0.001) {
                        track = track.child(
                            positioned(div(), left - 1., 0., width, 18.)
                                .rounded(px(radius))
                                .bg(gpui::Hsla::from(colors.accent).opacity(0.4 * preview_opacity)),
                        );
                    }
                    root = root.child(track);
                    if self.show_steps {
                        root = root.child(dot_layer(
                            width,
                            height,
                            &self.scale,
                            &positions,
                            true,
                            4. + dot,
                            gpui::Hsla::from(colors.muted_foreground).opacity(0.3),
                            None,
                        ));
                    }
                    for (index, x) in positions.iter().enumerate() {
                        let mut knob = positioned(div(), *x + 2., 10., 16., 16.)
                            .rounded(px(if sharp { 0. } else { 9999. }))
                            .bg(gpui::Hsla::from(colors.thumb))
                            .shadow(vec![BoxShadow {
                                color: gpui::black().opacity(0.1),
                                offset: point(px(0.), px(1.)),
                                blur_radius: px(2.),
                                spread_radius: px(0.),
                                inset: false,
                            }])
                            .map(|mut element| {
                                element.style().refine(&self.thumb_style);
                                element
                            });
                        if let Some(present) = &self.thumb_presentation {
                            knob = present(knob);
                        }
                        root = root.child(knob);
                        if rings[index] > 0.001 {
                            root = root.child(
                                positioned(div(), *x - 2., 6., 24., 24.)
                                    .rounded(px(if sharp { 0. } else { 9999. }))
                                    .border_1()
                                    .border_color(gpui::Hsla::from(colors.brand))
                                    .opacity(rings[index]),
                            );
                        }
                    }
                } else {
                    let percent = if width > 0. { positions[0] / width } else { 0. };
                    let fill_width = if self.variant == SliderVariant::Pips {
                        positions[0] + 20. - 20. * percent - zero * 2.5
                    } else {
                        positions[0]
                    };
                    let mut row = div()
                        .relative()
                        .size_full()
                        .rounded(px(radius))
                        .border_1()
                        .border_color(gpui::Hsla::from(colors.border))
                        .overflow_hidden();
                    if self.variant == SliderVariant::Pips {
                        row = row.child(dot_layer(
                            width,
                            height,
                            &self.scale,
                            &[fill_width],
                            false,
                            5.,
                            gpui::Hsla::from(colors.muted_foreground).opacity(0.3),
                            Some((self.values[0], gpui::Hsla::from(colors.foreground))),
                        ));
                    }
                    if self.variant == SliderVariant::Pips {
                        row = row.child(
                            div()
                                .absolute()
                                .inset_0()
                                .flex()
                                .items_center()
                                .justify_between()
                                .px(px(8.))
                                .child(
                                    div()
                                        .px(px(8.))
                                        .bg(gpui::Hsla::from(colors.background))
                                        .text_color(gpui::transparent_black())
                                        .child(self.label.clone()),
                                )
                                .child(
                                    div()
                                        .px(px(8.))
                                        .bg(gpui::Hsla::from(colors.background))
                                        .text_color(gpui::transparent_black())
                                        .child((self.format)(self.values[0])),
                                ),
                        );
                    }
                    row = row.child(
                        positioned(div(), 0., 0., fill_width, height)
                            .bg(colors.active())
                            .map(|mut element| {
                                element.style().refine(&self.fill_style);
                                element
                            }),
                    );
                    if let Some((left, width, _, _)) = preview.filter(|_| preview_opacity > 0.001) {
                        row = row.child(
                            positioned(div(), left, 0., width, height)
                                .bg(gpui::Hsla::from(colors.accent).opacity(0.4 * preview_opacity)),
                        );
                    }
                    let x = if self.variant == SliderVariant::Pips {
                        positions[0] + 11. - 24. * percent
                    } else {
                        positions[0] - 9. + zero
                    };
                    row = row.child(
                        positioned(div(), x, 8. - active, 2., height - 16. + active * 2.)
                            .rounded_full()
                            .bg(gpui::Hsla::from(colors.foreground).opacity(if focused.is_some() {
                                1.
                            } else {
                                0.25 + 0.25 * active
                            })),
                    );
                    let text_color = gpui::Hsla::from(colors.muted_foreground).blend(gpui::Hsla::from(colors.foreground).opacity(active));
                    row = row.child(
                        div()
                            .absolute()
                            .inset_0()
                            .px(px(16.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_color(text_color)
                            .child(self.label.clone())
                            .child((self.format)(self.values[0])),
                    );
                    root = root.child(row);
                    if rings[0] > 0.001 {
                        root = root.child(
                            positioned(div(), -3., -3., width + 6., height + 6.)
                                .rounded(px(radius + 3.))
                                .border_1()
                                .border_color(gpui::Hsla::from(colors.brand))
                                .opacity(rings[0]),
                        );
                    }
                }
                if self.compact && self.value_tooltips && bubble_progress > 0.001 {
                    for (index, x) in positions.iter().enumerate() {
                        root = root.child(bubble(
                            (self.format)(self.values[index]),
                            *x + 10.,
                            -16. - top,
                            colors,
                            tokens.clone(),
                            bubble_progress,
                        ));
                    }
                }
                if let Some((_, _, target, target_x)) =
                    preview.filter(|_| bubble_progress > 0.001 && !self.value_tooltips)
                {
                    root = root.child(bubble(
                        (self.format)(target),
                        target_x,
                        if self.compact { -20. } else { -30. },
                        colors,
                        tokens.clone(),
                        bubble_progress,
                    ));
                }
                let mut element = root.into_any_element();
                element.layout_as_root(
                    size(
                        AvailableSpace::Definite(bounds.size.width),
                        AvailableSpace::Definite(bounds.size.height),
                    ),
                    window,
                    cx,
                );
                element.prepaint_at(bounds.origin, window, cx);
                element
            },
            |_, mut element, window, cx| element.paint(window, cx),
        )
        .absolute()
        .left(px(0.))
        .right(px(0.))
        .top(px(top))
        .h(px(height))
        .into_any_element()
    }
}

fn bubble(
    text: SharedString,
    x: f32,
    y: f32,
    colors: &Theme,
    tokens: ComponentTheme,
    progress: f32,
) -> AnyElement {
    div()
        .opacity(progress)
        .translate_y(px(4. * (1. - progress)))
        .absolute()
        .left(px(x))
        .top(px(y))
        .translate_x(gpui::relative(-0.5))
        .px(px(8.))
        .py(px(4.))
        .whitespace_nowrap()
        .rounded(px(tokens.shape.radii(&tokens).item))
        .bg(gpui::Hsla::from(colors.foreground))
        .text_color(gpui::Hsla::from(colors.background))
        .text_size(px(12.))
        .line_height(px(16.))
        .child(text)
        .into_any_element()
}

fn dot_layer(
    width: f32,
    height: f32,
    scale: &SliderScale,
    positions: &[f32],
    compact: bool,
    dot: f32,
    color: Hsla,
    active: Option<(f64, Hsla)>,
) -> AnyElement {
    let values = steps(scale);
    let intervals = values.len().saturating_sub(1).max(1) as f32;
    let scale = scale.clone();
    let left = (positions.len() > 1).then(|| positions[0] + 10.);
    let right = positions[positions.len() - 1] + if compact { 10. } else { 0. };
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            window
                .paint_alpha_mask(
                    |window| {
                        for (index, value) in steps(&scale).enumerate() {
                            let fraction = if compact {
                                scale.fraction(value)
                            } else {
                                index as f32 / intervals
                            };
                            let x = if compact {
                                10. + fraction * (width - 20.)
                            } else {
                                14.5 + fraction * (width - 29.)
                            };
                            let color = active
                                .filter(|(active, _)| *active == value)
                                .map_or(color, |(_, color)| color);
                            let mut quad = fill(
                                Bounds::new(
                                    bounds.origin
                                        + point(px(x - dot / 2.), px(height / 2. - dot / 2.)),
                                    size(px(dot), px(dot)),
                                ),
                                color,
                            );
                            quad.corner_radii = px(9999.).into();
                            window.paint_quad(quad);
                        }
                    },
                    |window| {
                        if let Some(left) = left {
                            let rect =
                                Bounds::new(bounds.origin, size(px(left), bounds.size.height));
                            window.paint_quad(fill(
                                rect,
                                linear_gradient(
                                    90.,
                                    linear_color_stop(gpui::white(), ((left - 2.) / left).max(0.)),
                                    linear_color_stop(gpui::transparent_black(), 1.),
                                ),
                            ));
                        }
                        let rect = Bounds::new(
                            bounds.origin + point(px(right), px(0.)),
                            size(px((width - right).max(0.)), bounds.size.height),
                        );
                        window.paint_quad(fill(
                            rect,
                            linear_gradient(
                                90.,
                                linear_color_stop(gpui::transparent_black(), 0.),
                                linear_color_stop(
                                    gpui::white(),
                                    (2. / (width - right).max(2.)).min(1.),
                                ),
                            ),
                        ));
                    },
                )
                .expect("Flow Slider requires alpha-mask rendering");
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}
