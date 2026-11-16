use crate::theme::Theme;
use std::{cell::Cell, rc::Rc};

use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, ElementId, FocusHandle, Hsla, IntoElement,
    Orientation, Pixels, Refineable, RenderOnce, SharedString, SpringAnimation, StyleRefinement,
    StyleTransition, Styled, Window, div, prelude::*, px,
};
use kinu_ui::{ColorScheme, PanelRetention, TabActivation};

use crate::ui::utils::{
    hover::{HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverSnapshot, HoverTarget},
    motion::TimedValue,
    presentation::{ThemeScheme, ControlSize, ComponentTheme},
};

type Icon = Rc<dyn Fn(Pixels, f32, Hsla) -> AnyElement>;

/// An application-owned value, label, optional icon, and associated panel.
pub struct Tab<T> {
    id: ElementId,
    value: T,
    label: SharedString,
    panel: gpui::Div,
    icon: Option<Icon>,
    disabled: bool,
    retention: PanelRetention,
    style: StyleRefinement,
}
impl<T> Tab<T> {
    pub fn new(
        id: impl Into<ElementId>,
        value: T,
        label: impl Into<SharedString>,
        panel: gpui::Div,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            label: label.into(),
            panel,
            icon: None,
            disabled: false,
            retention: PanelRetention::Unmount,
            style: StyleRefinement::default(),
        }
    }
    /// Receives the current icon size, animated stroke width, and foreground color.
    pub fn icon(mut self, icon: impl Fn(Pixels, f32, Hsla) -> AnyElement + 'static) -> Self {
        self.icon = Some(Rc::new(icon));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn retention(mut self, retention: PanelRetention) -> Self {
        self.retention = retention;
        self
    }
}
impl<T> Styled for Tab<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Controlled Flow tabs. Selection, content, and presentation overrides belong to the caller.
#[derive(IntoElement)]
pub struct Tabs<T: Clone + Eq + 'static> {
    id: ElementId,
    primitive: kinu_ui::Tabs<T>,
    selected: Option<T>,
    items: Vec<Tab<T>>,
    tokens: Option<ComponentTheme>,
    disabled: bool,
    active_label: bool,
    orientation: Orientation,
    style: StyleRefinement,
}
impl<T: Clone + Eq + 'static> Tabs<T> {
    pub fn new(id: impl Into<ElementId>, selected: Option<T>) -> Self {
        let id = id.into();
        Self {
            primitive: kinu_ui::Tabs::new((id.clone(), "control"), selected.clone()),
            id,
            selected,
            items: Vec::new(),
            tokens: None,
            disabled: false,
            active_label: false,
            orientation: Orientation::Horizontal,
            style: StyleRefinement::default(),
        }
    }
    pub fn item(mut self, item: Tab<T>) -> Self {
        assert!(
            !self
                .items
                .iter()
                .any(|other| other.id == item.id || other.value == item.value),
            "Flow Tabs {} requires unique item IDs and values",
            self.id
        );
        self.items.push(item);
        self
    }
    pub fn tokens(mut self, tokens: ComponentTheme) -> Self {
        self.tokens = Some(tokens.clone());
        self
    }
    pub fn active_label(mut self, active: bool) -> Self {
        self.active_label = active;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.primitive = self.primitive.disabled(disabled);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.primitive = self.primitive.accessibility_label(label);
        self
    }
    /// Uses the primitive's native orientation and keyboard navigation policy.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self.primitive = self.primitive.orientation(orientation);
        self
    }
    pub fn activation(mut self, activation: TabActivation) -> Self {
        self.primitive = self.primitive.activation(activation);
        self
    }
    pub fn on_change(mut self, change: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.primitive = self.primitive.on_change(change);
        self
    }
}
impl<T: Clone + Eq + 'static> Styled for Tabs<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone)]
struct Row {
    id: ElementId,
    focus: FocusHandle,
    measured: Rc<Cell<(Bounds<Pixels>, Bounds<Pixels>)>>,
    local: Bounds<Pixels>,
    visual: Bounds<Pixels>,
    explicit_disabled: bool,
    inherited_disabled: bool,
    stroke: TimedValue,
}
impl Row {
    fn enabled(&self) -> bool {
        !self.explicit_disabled && !self.inherited_disabled
    }
}
struct Presentation {
    rows: Vec<Row>,
    origin: Rc<Cell<Bounds<Pixels>>>,
    viewport: Bounds<Pixels>,
    hover: HoverMotion,
    mouse_inside: bool,
    last_hover: Option<ElementId>,
    last_focus: Option<Bounds<Pixels>>,
}
impl Presentation {
    fn new() -> Self {
        Self {
            rows: Vec::new(),
            origin: Rc::new(Cell::new(Bounds::default())),
            viewport: Bounds::default(),
            hover: HoverMotion::new(),
            mouse_inside: false,
            last_hover: None,
            last_focus: None,
        }
    }
    fn pointer(&mut self, position: gpui::Point<Pixels>, orientation: Orientation) -> bool {
        let inside = self.viewport.contains(&position);
        let mut changed = self.mouse_inside != inside;
        self.mouse_inside = inside;
        if inside {
            let items = self.rows.iter().map(|row| HoverItem {
                id: row.id.clone(),
                bounds: row.visual,
                enabled: row.enabled(),
            });
            changed |= self.hover.update(
                position,
                items,
                if orientation == Orientation::Horizontal {
                    HoverAxis::Horizontal
                } else {
                    HoverAxis::Vertical
                },
                HoverTarget::Containing,
            );
        } else {
            changed |= self.hover.clear();
        }
        changed
    }
}

impl<T: Clone + Eq + 'static> RenderOnce for Tabs<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = ComponentTheme::resolve(self.tokens.clone(), cx);

        let metrics = tokens.size.metrics(&tokens);
        let compact = matches!(tokens.size, ControlSize::Compact);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let now = cx.background_executor().now();
        let state =
            window.use_keyed_state((self.id.clone(), "flow-tabs-presentation"), cx, |_, _| {
                Presentation::new()
            });
        let rows = state.update(cx, |state, cx| {
            state
                .rows
                .retain(|row| self.items.iter().any(|item| row.id == item.id));
            self.items
                .iter()
                .map(|item| {
                    if let Some(row) = state.rows.iter_mut().find(|row| row.id == item.id) {
                        row.explicit_disabled = self.disabled || item.disabled;
                        row.clone()
                    } else {
                        let row = Row {
                            id: item.id.clone(),
                            focus: cx.focus_handle(),
                            measured: Rc::new(Cell::new((Bounds::default(), Bounds::default()))),
                            local: Bounds::default(),
                            visual: Bounds::default(),
                            explicit_disabled: self.disabled || item.disabled,
                            inherited_disabled: false,
                            stroke: TimedValue::new(
                                if self.selected.as_ref() == Some(&item.value) {
                                    2.
                                } else {
                                    1.5
                                },
                                now,
                            ),
                        };
                        state.rows.push(row.clone());
                        row
                    }
                })
                .collect::<Vec<_>>()
        });
        let selected_id = self
            .items
            .iter()
            .find(|item| Some(&item.value) == self.selected.as_ref())
            .map(|item| item.id.clone());
        let (mut list, hovered) = strip_list(
            state.clone(),
            &rows,
            selected_id,
            self.orientation,
            &tokens,
            colors,
            window,
            cx,
        );
        // Keep the native list's margin box inside the caller's width, with four pixels for the focus ring.
        list.style().flex_shrink = Some(0.);
        list.style().overflow.x = Some(gpui::Overflow::Scroll);
        let mut primitive = self
            .primitive
            .scroll_padding(gpui::Edges::all(px(4.)))
            .flex()
            .flex_col()
            .items_stretch()
            .min_w_0()
            .mx(px(-4.))
            .gap(px(16.))
            .list(list);
        for (index, item) in self.items.into_iter().enumerate() {
            let row = &rows[index];
            let selected = Some(&item.value) == self.selected.as_ref();
            let emphasized = selected || hovered.as_ref() == Some(&item.id);
            let color = if emphasized {
                gpui::Hsla::from(colors.foreground)
            } else {
                gpui::Hsla::from(colors.muted_foreground)
            };
            let stroke = state.update(cx, |state, _| {
                let row = state
                    .rows
                    .iter_mut()
                    .find(|row| row.id == item.id)
                    .expect("Reconciled tab row");
                row.stroke.retarget(
                    if emphasized { 2. } else { 1.5 },
                    now,
                    tokens.motion.fast.enter,
                    tokens.motion.curves.surface.curve(),
                );
                row.stroke
                    .sample(now, tokens.motion.curves.surface.curve())
            });
            if !stroke.1 {
                window.request_animation_frame();
            }
            let collapsed = self.active_label && item.icon.is_some();
            let show_label = !collapsed || selected;
            let label = TabLabel {
                text: item.label.clone(),
                selected,
                color,
                tokens: tokens.clone(),
            };
            let measured = row.measured.clone();
            let disabled_state = state.clone();
            let disabled_id = item.id.clone();
            let mut trigger = kinu_ui::Button::new((item.id.clone(), "trigger"))
                .track_focus(&row.focus)
                .accessibility_label(item.label)
                .disabled(item.disabled)
                .relative()
                .flex()
                .items_center()
                .flex_none()
                .h(px(metrics.control_height))
                .px(px(metrics.horizontal_padding))
                .rounded(px(tokens.shape.radii(&tokens).item))
                .font_family(tokens.typography.family.clone())
                .text_size(px(metrics.text_size))
                .line_height(px(metrics.line_height))
                .on_press_change(move |press, _, cx| {
                    disabled_state.update(cx, |state, cx| {
                        if let Some(row) = state.rows.iter_mut().find(|row| row.id == disabled_id)
                            && row.inherited_disabled != press.disabled
                        {
                            row.inherited_disabled = press.disabled;
                            if press.disabled
                                && state.hover.snapshot().active.as_ref() == Some(&disabled_id)
                            {
                                state.hover.clear();
                            }
                            cx.notify();
                        }
                    });
                })
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .on_prepainted(move |raw, window, _| {
                            measured.set((raw, window.element_to_window(raw)));
                        }),
                );
            if let Some(icon) = item.icon {
                trigger = trigger.child(
                    div()
                        .id("icon-color")
                        .flex_none()
                        .text_color(color)
                        .transition(StyleTransition::colors(
                            tokens
                                .motion
                                .fast
                                .entering()
                                .with_easing(tokens.motion.curves.surface.curve()),
                        ))
                        .child(TabIcon {
                            render: icon,
                            size: px(if compact { 14. } else { 16. }),
                            stroke: stroke.0,
                        }),
                );
            }
            if collapsed {
                let width = label_width(&label.text, tokens.clone(), window);
                trigger = trigger.child(
                    div()
                        .id("label-clip")
                        .flex()
                        .items_center()
                        .h(window.pixel_snap(px(metrics.line_height)))
                        .overflow_hidden()
                        .flex_none()
                        .opacity(if show_label { 1. } else { 0. })
                        .transition(StyleTransition::opacity(Animation::new(
                            std::time::Duration::from_millis(
                                tokens.motion.animations.tab_label.duration_ms,
                            ),
                        )))
                        .child(label)
                        .with_spring(
                            "label-width",
                            SpringAnimation::new(tokens.motion.fast.spring).to(if show_label {
                                width
                            } else {
                                px(0.)
                            }),
                            |el, value| el.w(value),
                        )
                        .with_spring(
                            "label-spacing",
                            SpringAnimation::new(tokens.motion.fast.spring).to(px(if show_label {
                                if compact { 6. } else { 8. }
                            } else {
                                0.
                            })),
                            |el, value| el.map_element(|inner| inner.ml(value)),
                        ),
                );
            } else {
                trigger = trigger.gap(px(metrics.gap)).child(label);
            }
            trigger.style().refine(&item.style);
            primitive = primitive.item(
                kinu_ui::TabItem::new(item.id, item.value, trigger, item.panel.mx(px(4.)))
                    .retention(item.retention),
            );
        }
        let mut outer = strip_outer(self.id, state, self.orientation).child(primitive);
        outer.style().refine(&self.style);
        outer
    }
}

fn label_width(text: &SharedString, tokens: ComponentTheme, window: &Window) -> Pixels {
    let metrics = tokens.size.metrics(&tokens);
    let mut font = gpui::font(tokens.typography.family.clone());
    font.variations = tokens.typography.semibold.variations();
    window
        .text_system()
        .layout_line(
            text,
            px(metrics.text_size),
            &[gpui::TextRun {
                len: text.len(),
                font,
                letter_spacing: px(0.),
                text_transform: gpui::TextTransform::None,
                color: gpui::black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            }],
            None,
        )
        .width
}

#[derive(IntoElement)]
struct TabLabel {
    text: SharedString,
    selected: bool,
    color: Hsla,
    tokens: ComponentTheme,
}
impl RenderOnce for TabLabel {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let metrics = self.tokens.size.metrics(&self.tokens);
        let mut style = window.text_style();
        style.font_family = self.tokens.typography.family.clone().into();
        style.font_variations = self.tokens.typography.semibold.variations();
        let system = window.text_system();
        let layout = system.layout_line(
            &self.text,
            px(metrics.text_size),
            &[style.to_run(self.text.len())],
            None,
        );
        let baseline =
            (px(metrics.line_height) - layout.ascent - layout.descent) / 2. + layout.ascent;
        let cap = system.cap_height(system.resolve_font(&style.font()), px(metrics.text_size));
        div()
            .relative()
            .whitespace_nowrap()
            .mt(-(baseline - cap))
            .mb(-(px(metrics.line_height) - baseline))
            .child(
                div()
                    .font_variations(self.tokens.typography.semibold.variations())
                    .invisible()
                    .child(self.text.clone()),
            )
            .child(
                div()
                    .id("label")
                    .absolute()
                    .inset_0()
                    .font_variations(
                        if self.selected {
                            self.tokens.typography.semibold
                        } else {
                            self.tokens.typography.normal
                        }
                        .variations(),
                    )
                    .text_color(self.color)
                    .transition(StyleTransition::typography(
                        self.tokens.motion.fast.entering(),
                    ))
                    .child(self.text),
            )
    }
}

#[derive(IntoElement)]
struct TabIcon {
    render: Icon,
    size: Pixels,
    stroke: f32,
}
impl RenderOnce for TabIcon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        (self.render)(self.size, self.stroke, window.text_style().color)
    }
}

fn strip_list(
    state: gpui::Entity<Presentation>,
    rows: &[Row],
    selected_id: Option<ElementId>,
    orientation: Orientation,
    tokens: &ComponentTheme,
    colors: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> (gpui::Div, Option<ElementId>) {
    let keyboard = window.last_input_was_keyboard();
    let focused = rows
        .iter()
        .find(|row| row.enabled() && row.focus.is_focused(window));
    let hovered = if keyboard {
        focused.map(|row| row.id.clone())
    } else {
        state.read(cx).hover.snapshot().active
    };
    let selected_bounds = selected_id
        .as_ref()
        .and_then(|id| rows.iter().find(|row| &row.id == id))
        .map(|row| row.local)
        .filter(|bounds| bounds.size.width > px(0.));
    let hovering_other = hovered.is_some() && hovered != selected_id;
    let selection = HoverSnapshot {
        active: selected_id.clone(),
        bounds: selected_bounds,
        session: 0,
    };
    let hover = state.update(cx, |state, _| {
        let active = hovered
            .as_ref()
            .filter(|id| Some(*id) != selected_id.as_ref() && selected_bounds.is_some());
        if let Some(id) = active {
            state.last_hover = Some(id.clone());
        }
        let last = state
            .last_hover
            .as_ref()
            .and_then(|id| rows.iter().find(|row| &row.id == id));
        let target = if !state.mouse_inside && active.is_none() {
            selected_bounds
        } else {
            last.map(|row| row.local)
        };
        HoverSnapshot {
            active: active.cloned(),
            bounds: target,
            session: state.hover.snapshot().session,
        }
    });
    let mut hover_motion = tokens.motion.fast;
    if !state.read(cx).mouse_inside && hover.active.is_none() {
        hover_motion.spring = tokens.motion.moderate.spring;
    }
    let focus = focused
        .filter(|_| keyboard)
        .map(|row| row.local.dilate(px(2.)));
    let focus_snapshot = state.update(cx, |state, _| {
        if let Some(bounds) = focus {
            state.last_focus = Some(bounds);
        }
        HoverSnapshot {
            active: focused.filter(|_| keyboard).map(|row| row.id.clone()),
            bounds: state.last_focus,
            session: 0,
        }
    });
    let origin = state.read(cx).origin.clone();
    let list_state = state.clone();
    let list = div()
        .relative()
        .flex()
        .items_center()
        .p(px(4.))
        .my(px(-4.))
        .min_w_0()
        .overflow_y_hidden()
        .when(orientation == Orientation::Vertical, |list| list.flex_col())
        .child(
            div()
                .absolute()
                .inset_0()
                .on_prepainted(move |bounds, _, _| {
                    origin.set(bounds);
                }),
        )
        .child(
            div()
                .id("selected-opacity")
                .absolute()
                .inset_0()
                .opacity(if hovering_other { 0.8 } else { 1. })
                .transition(StyleTransition::opacity(tokens.motion.fast.entering()))
                .child(HoverHighlight::new(
                    "selected",
                    selection,
                    colors.active(),
                    px(tokens.shape.radii(tokens).item),
                    tokens.motion.moderate,
                )),
        )
        .child(
            HoverHighlight::new(
                "hover",
                hover,
                colors.active().opacity(0.4),
                px(tokens.shape.radii(tokens).item),
                hover_motion,
            )
            .initial_bounds(selected_bounds.unwrap_or_default()),
        )
        .child(
            HoverHighlight::new(
                "focus",
                focus_snapshot,
                gpui::transparent_black(),
                px(tokens.shape.radii(tokens).focus),
                tokens.motion.fast,
            )
            .outline(px(1.), gpui::Hsla::from(colors.brand)),
        )
        .on_prepainted(move |bounds, window, cx| {
            let visual = window.element_to_window(bounds);
            list_state.update(cx, |state, cx| {
                let origin = state.origin.get().origin;
                let mut changed = state.viewport != visual;
                state.viewport = visual;
                for row in &mut state.rows {
                    let (raw, visual) = row.measured.get();
                    let local = Bounds::new(raw.origin - origin, raw.size);
                    changed |= row.local != local || row.visual != visual;
                    row.local = local;
                    row.visual = visual;
                }
                if changed {
                    cx.notify();
                }
            });
        });
    (list, hovered)
}

fn strip_outer(
    id: ElementId,
    state: gpui::Entity<Presentation>,
    orientation: Orientation,
) -> gpui::Stateful<gpui::Div> {
    let pointer_state = state.clone();
    let exit_state = state.clone();
    let outer = div()
        .id(id)
        .flex()
        .flex_col()
        .items_stretch()
        .min_w_0()
        .on_mouse_move(move |event, _, cx| {
            pointer_state.update(cx, |state, cx| {
                if state.pointer(event.position, orientation) {
                    cx.notify();
                }
            });
        })
        .on_hover(move |inside, _, cx| {
            if !inside {
                exit_state.update(cx, |state, cx| {
                    let hovered = state.hover.clear();
                    let changed = state.mouse_inside || hovered;
                    state.mouse_inside = false;
                    if changed {
                        cx.notify();
                    }
                });
            }
        });
    outer
}

/// The native tab owner supplies identity, accepted selection and focus.
#[derive(Clone)]
pub struct TabStripItem {
    pub id: ElementId,
    pub label: SharedString,
    pub selected: bool,
    pub disabled: bool,
    pub focus: FocusHandle,
}

/// Renders a label without adding another input or accessibility owner.
pub fn tab_strip_label_with_tokens(
    id: &ElementId,
    item: &TabStripItem,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state((id.clone(), "flow-tabs-presentation"), cx, |_, _| {
        Presentation::new()
    });
    let now = cx.background_executor().now();
    let row = state.update(cx, |state, _| {
        if let Some(row) = state.rows.iter_mut().find(|row| row.id == item.id) {
            row.focus = item.focus.clone();
            row.explicit_disabled = item.disabled;
            row.clone()
        } else {
            let row = Row {
                id: item.id.clone(),
                focus: item.focus.clone(),
                measured: Rc::new(Cell::new((Bounds::default(), Bounds::default()))),
                local: Bounds::default(),
                visual: Bounds::default(),
                explicit_disabled: item.disabled,
                inherited_disabled: false,
                stroke: TimedValue::new(1.5, now),
            };
            state.rows.push(row.clone());
            row
        }
    });
    let keyboard = window.last_input_was_keyboard();
    let emphasized = item.selected
        || if keyboard {
            row.focus.is_focused(window)
        } else {
            state.read(cx).hover.snapshot().active.as_ref() == Some(&item.id)
        };
    let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    });
    let metrics = tokens.size.metrics(&tokens);
    let measured = row.measured;
    div()
        .relative()
        .flex()
        .items_center()
        .flex_none()
        .h(px(metrics.control_height))
        .px(px(metrics.horizontal_padding))
        .rounded(px(tokens.shape.radii(&tokens).item))
        .font_family(tokens.typography.family.clone())
        .text_size(px(metrics.text_size))
        .line_height(px(metrics.line_height))
        .opacity(if item.disabled { 0.5 } else { 1. })
        .child(
            div()
                .absolute()
                .inset_0()
                .on_prepainted(move |raw, window, _| {
                    measured.set((raw, window.element_to_window(raw)));
                }),
        )
        .child(TabLabel {
            text: item.label.clone(),
            selected: item.selected,
            color: if emphasized {
                gpui::Hsla::from(colors.foreground)
            } else {
                gpui::Hsla::from(colors.muted_foreground)
            },
            tokens,
        })
        .into_any_element()
}

/// Decorates an existing native strip with the same selection, hover and focus motion as Tabs.
pub fn tab_strip_with_tokens<T: Clone + Eq + 'static>(
    id: ElementId,
    primitive: kinu_ui::Tabs<T>,
    items: Vec<TabStripItem>,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state((id.clone(), "flow-tabs-presentation"), cx, |_, _| {
        Presentation::new()
    });
    state.update(cx, |state, _| {
        state
            .rows
            .retain(|row| items.iter().any(|item| item.id == row.id))
    });
    let rows = state.read(cx).rows.clone();
    let selected = items
        .iter()
        .find(|item| item.selected)
        .map(|item| item.id.clone());
    let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    });
    let (mut list, _) = strip_list(
        state.clone(),
        &rows,
        selected,
        Orientation::Horizontal,
        &tokens,
        colors,
        window,
        cx,
    );
    list.style().flex_shrink = Some(0.);
    list.style().overflow.x = Some(gpui::Overflow::Scroll);
    strip_outer(id, state, Orientation::Horizontal)
        .child(
            primitive
                .scroll_padding(gpui::Edges::all(px(4.)))
                .min_w_0()
                .mx(px(-4.))
                .list(list),
        )
        .into_any_element()
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn tab_strip_label(
    id: &ElementId,
    item: &TabStripItem,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    tab_strip_label_with_tokens(id, item, ComponentTheme::current(cx), window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn tab_strip<T: Clone + Eq + 'static>(
    id: ElementId,
    primitive: kinu_ui::Tabs<T>,
    items: Vec<TabStripItem>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    tab_strip_with_tokens(id, primitive, items, ComponentTheme::current(cx), window, cx)
}
