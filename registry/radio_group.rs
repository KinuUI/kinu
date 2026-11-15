use std::{cell::Cell, rc::Rc};

use gpui::{
    AnimationExt, AnyElement, App, Bounds, ElementId, FocusHandle, Hsla, IntoElement,
    Pixels, Refineable, RenderOnce, SharedString, SpringAnimation, StyleRefinement,
    StyleTransition, Styled, Window, div, point, prelude::*, px,
};
use kinu_ui::{
    ColorScheme, FieldControl, FieldControlBinding, FieldLabelBehavior, RadioKeyboardPolicy,
};

use crate::ui::utils::{
    hover::{HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverSnapshot, HoverTarget},
    selection::choice_label,
    presentation::{ThemeScheme, ControlSize, ComponentTheme},
};

/// One controlled radio option, with an optional replacement for its visible label.
pub struct RadioItem<T> {
    id: ElementId,
    value: T,
    label: SharedString,
    label_content: Option<AnyElement>,
    disabled: bool,
    style: StyleRefinement,
}
impl<T> RadioItem<T> {
    pub fn new(id: impl Into<ElementId>, value: T, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value,
            label: label.into(),
            label_content: None,
            disabled: false,
            style: StyleRefinement::default(),
        }
    }
    pub fn label_content(mut self, content: impl IntoElement) -> Self {
        self.label_content = Some(content.into_any_element());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
impl<T> Styled for RadioItem<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Source-owned Flow radio presentation. The caller owns selection and content.
#[derive(IntoElement)]
pub struct RadioGroup<T: Clone + Eq + 'static> {
    id: ElementId,
    primitive: kinu_ui::RadioGroup<T>,
    selected: Option<T>,
    items: Vec<RadioItem<T>>,
    disabled: bool,
    tokens: Option<ComponentTheme>,
    style: StyleRefinement,
}
impl<T: Clone + Eq + 'static> RadioGroup<T> {
    pub fn new(id: impl Into<ElementId>, selected: Option<T>) -> Self {
        let id = id.into();
        Self {
            primitive: kinu_ui::RadioGroup::new((id.clone(), "control"), selected.clone())
                .keyboard_policy(RadioKeyboardPolicy::Extended),
            id,
            selected,
            items: Vec::new(),
            disabled: false,
            tokens: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn item(mut self, item: RadioItem<T>) -> Self {
        assert!(
            !self
                .items
                .iter()
                .any(|other| other.id == item.id || other.value == item.value),
            "Flow RadioGroup {} requires unique item ids and values",
            self.id
        );
        self.items.push(item);
        self
    }
    pub fn tokens(mut self, tokens: ComponentTheme) -> Self {
        self.tokens = Some(tokens.clone());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.primitive = self.primitive.disabled(disabled);
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.primitive = self.primitive.read_only(read_only);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.primitive = self.primitive.accessibility_label(label);
        self
    }
    pub fn on_change(mut self, change: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.primitive = self.primitive.on_change(change);
        self
    }
}
impl<T: Clone + Eq + 'static> Styled for RadioGroup<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl<T: Clone + Eq + 'static> FieldControl for RadioGroup<T> {
    type Value = Option<T>;
    fn field_value(&self) -> Self::Value {
        self.primitive.field_value()
    }
    fn field_filled(&self) -> bool {
        self.primitive.field_filled()
    }
    fn field_disabled(&self) -> bool {
        self.primitive.field_disabled()
    }
    fn field_label_behavior(&self) -> FieldLabelBehavior {
        self.primitive.field_label_behavior()
    }
    fn with_field(mut self, binding: FieldControlBinding) -> Self {
        self.disabled |= binding.disabled();
        self.primitive = self.primitive.with_field(binding);
        self
    }
}

#[derive(Clone)]
struct RowPresentation {
    id: ElementId,
    focus: FocusHandle,
    measured: Rc<Cell<Bounds<Pixels>>>,
    local: Bounds<Pixels>,
    visual: Bounds<Pixels>,
    disabled: bool,
    selected: bool,
    dot_from: f32,
    dot_progress: Rc<Cell<f32>>,
    revision: usize,
}
struct Presentation {
    rows: Vec<RowPresentation>,
    hover: HoverMotion,
    last_focus_bounds: Option<Bounds<Pixels>>,
}
impl Presentation {
    fn new() -> Self {
        Self {
            rows: Vec::new(),
            hover: HoverMotion::new(),
            last_focus_bounds: None,
        }
    }
    fn snapshot(&self) -> HoverSnapshot {
        local_hover_snapshot(
            &self.hover,
            self.rows.iter().map(|row| (row.id.clone(), row.local)),
        )
    }
}

fn local_hover_snapshot(
    hover: &HoverMotion,
    rectangles: impl IntoIterator<Item = (ElementId, Bounds<Pixels>)>,
) -> HoverSnapshot {
    let mut snapshot = hover.snapshot();
    if let Some(target) = hover.target() {
        if let Some((_, local)) = rectangles.into_iter().find(|(id, _)| id == target) {
            snapshot.bounds = Some(local);
        }
    }
    snapshot
}

fn dot(row: &RowPresentation, size: f32, color: Hsla, tokens: ComponentTheme) -> AnyElement {
    let progress = row.dot_progress.clone();
    let from = row.dot_from;
    let element = div().flex_none().size(px(size)).rounded_full().bg(color);
    if row.selected {
        element
            .with_spring(
                ("dot-enter", row.revision),
                SpringAnimation::new(tokens.motion.fast.spring)
                    .to(1_f32)
                    .from(from),
                move |element, value| {
                    progress.set(value);
                    element.opacity(value).scale(0.3 + value * 0.7)
                },
            )
            .into_any_element()
    } else {
        // The reference's dot exit is deliberately a 40 ms tween, not a spring tier.
        element
            .with_animation(
                ("dot-exit", row.revision),
                tokens.motion.animations.radio_dot_exit.animation(),
                move |element, value| {
                    let value = from * (1. - value);
                    progress.set(value);
                    element.opacity(value).scale(0.3 + value * 0.7)
                },
            )
            .into_any_element()
    }
}

impl<T: Clone + Eq + 'static> RenderOnce for RadioGroup<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = ComponentTheme::resolve(self.tokens.clone(), cx);

        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let metrics = tokens.size.metrics(&tokens);
        let compact = matches!(tokens.size, ControlSize::Compact);
        let circle = if compact { 14. } else { 16. };
        let vertical_padding = if compact { 8. } else { 12. };
        let state =
            window.use_keyed_state((self.id.clone(), "flow-radio-presentation"), cx, |_, _| {
                Presentation::new()
            });
        let rows = state.update(cx, |state, cx| {
            state
                .rows
                .retain(|row| self.items.iter().any(|item| item.id == row.id));
            let rows = self
                .items
                .iter()
                .map(|item| {
                    let selected = self.selected.as_ref() == Some(&item.value);
                    if let Some(row) = state.rows.iter_mut().find(|row| row.id == item.id) {
                        row.disabled = self.disabled || item.disabled;
                        if row.selected != selected {
                            row.dot_from = row.dot_progress.get();
                            row.selected = selected;
                            row.revision = row
                                .revision
                                .checked_add(1)
                                .expect("Radio dot revision overflow");
                        }
                        row.clone()
                    } else {
                        let value = if selected { 1. } else { 0. };
                        let row = RowPresentation {
                            id: item.id.clone(),
                            focus: cx.focus_handle(),
                            measured: Rc::new(Cell::new(Bounds::default())),
                            local: Bounds::default(),
                            visual: Bounds::default(),
                            disabled: self.disabled || item.disabled,
                            selected,
                            dot_from: value,
                            dot_progress: Rc::new(Cell::new(value)),
                            revision: 0,
                        };
                        state.rows.push(row.clone());
                        row
                    }
                })
                .collect::<Vec<_>>();
            if state
                .hover
                .snapshot()
                .active
                .as_ref()
                .is_some_and(|id| !state.rows.iter().any(|row| &row.id == id && !row.disabled))
            {
                state.hover.clear();
            }
            rows
        });
        let focused = rows
            .iter()
            .find(|row| !row.disabled && row.focus.is_focused(window));
        let keyboard = window.last_input_was_keyboard();
        let hovered = state.read(cx).hover.snapshot().active;
        let active_id = if keyboard {
            focused.map(|row| row.id.clone())
        } else {
            hovered
        };
        let mut hover = state.read(cx).snapshot();
        if keyboard {
            hover.active = None;
        }
        if let Some(id) = &active_id {
            if let Some(row) = rows.iter().find(|row| &row.id == id) {
                hover.active = Some(id.clone());
                hover.bounds = Some(row.local);
            }
        }
        let selected = rows.iter().find(|row| row.selected);
        let selection = HoverSnapshot {
            active: selected.map(|row| row.id.clone()),
            bounds: selected
                .filter(|row| row.local.size.width > px(0.))
                .map(|row| row.local),
            session: 0,
        };
        let focus_active = focused.filter(|_| keyboard);
        let focus_bounds = state.update(cx, |state, _| {
            if let Some(row) = focus_active {
                state.last_focus_bounds = Some(Bounds::new(
                    row.local.origin - point(px(2.), px(2.)),
                    row.local.size + gpui::size(px(4.), px(4.)),
                ));
            }
            state.last_focus_bounds
        });
        let focus = HoverSnapshot {
            active: focus_active.map(|row| row.id.clone()),
            bounds: focus_bounds,
            session: 0,
        };
        let mut primitive = self.primitive.flex().flex_col().w_full();
        for (item, row) in self.items.into_iter().zip(rows) {
            let active = active_id.as_ref() == Some(&item.id);
            let border = if row.selected {
                gpui::transparent_black()
            } else if active {
                gpui::Hsla::from(colors.radio_border)
            } else {
                gpui::Hsla::from(colors.border)
            };
            let content = item.label_content.unwrap_or_else(|| {
                choice_label(
                    item.label.clone(),
                    row.selected,
                    active,
                    tokens.clone(),
                    window,
                    cx,
                )
            });
            let measured = row.measured.clone();
            let contents = div()
                .flex()
                .items_center()
                .w_full()
                .min_w_0()
                .gap(px(metrics.gap))
                .child(
                    div()
                        .id("circle")
                        .flex_none()
                        .size(px(circle))
                        .border(px(1.5))
                        .border_color(border)
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .transition(StyleTransition::colors(tokens.motion.fast.entering()))
                        .child(dot(&row, circle / 2., gpui::Hsla::from(colors.foreground), tokens.clone())),
                )
                .child(content);
            let mut control = kinu_ui::RadioItem::new(item.id, item.value)
                .on_prepainted(move |bounds, _, _| measured.set(bounds))
                .track_focus(&row.focus)
                .disabled(row.disabled)
                .accessibility_label(item.label)
                .relative()
                .flex()
                .items_center()
                .w_full()
                .min_h(px(metrics.control_height))
                .px(px(metrics.horizontal_padding))
                .py(px(vertical_padding))
                .rounded(px(tokens.shape.radii(&tokens).item))
                .child(contents);
            control.style().refine(&item.style);
            primitive = primitive.item(control);
        }
        let measured_state = state.clone();
        let pointer_state = state.clone();
        let leave_state = state;
        let mut group = div()
            .id(self.id)
            .relative()
            .w(px(288.))
            .max_w_full()
            .font_family(tokens.typography.family.clone())
            .font_variations(tokens.typography.normal.variations())
            .child(HoverHighlight::new(
                "selected-row",
                selection,
                colors.active(),
                px(tokens.shape.radii(&tokens).item),
                tokens.motion.moderate,
            ))
            .child(HoverHighlight::new(
                "hover-row",
                hover,
                colors.hover(),
                px(tokens.shape.radii(&tokens).item),
                tokens.motion.fast,
            ))
            .child(primitive)
            .child(
                HoverHighlight::new(
                    "focus-row",
                    focus,
                    gpui::transparent_black(),
                    px(tokens.shape.radii(&tokens).focus),
                    tokens.motion.fast,
                )
                .outline(px(1.), gpui::Hsla::from(colors.brand)),
            )
            .on_prepainted(move |bounds, window, cx| {
                measured_state.update(cx, |state, cx| {
                    let mut changed = false;
                    for row in &mut state.rows {
                        let raw = row.measured.get();
                        let local = Bounds::new(raw.origin - bounds.origin, raw.size);
                        let visual = window.element_to_window(raw);
                        if row.local != local || row.visual != visual {
                            row.local = local;
                            row.visual = visual;
                            changed = true;
                        }
                    }
                    if changed {
                        cx.notify();
                    }
                });
            })
            .on_mouse_move(move |event, _, cx| {
                pointer_state.update(cx, |state, cx| {
                    let items = state
                        .rows
                        .iter()
                        .map(|row| HoverItem {
                            id: row.id.clone(),
                            bounds: row.visual,
                            enabled: !row.disabled,
                        })
                        .collect::<Vec<_>>();
                    if state.hover.update(
                        event.position,
                        &items,
                        HoverAxis::Vertical,
                        HoverTarget::Containing,
                    ) {
                        cx.notify();
                    }
                });
            })
            .on_hover(move |hovered, _, cx| {
                if !hovered {
                    leave_state.update(cx, |state, cx| {
                        if state.hover.clear() {
                            cx.notify();
                        }
                    });
                }
            });
        group.style().refine(&self.style);
        group
    }
}
