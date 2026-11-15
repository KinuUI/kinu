use std::{cell::Cell, rc::Rc, time::Duration};

use crate::ui::utils::{
    hover::{HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverSnapshot, HoverTarget},
    presentation::{ThemeScheme, ControlSize, ComponentTheme},
};
use crate::ui::icon::{Icon, IconName};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, ElementId, FocusHandle, Hsla, IntoElement,
    Pixels, Refineable, RenderOnce, SharedString, SpringAnimation, StyleRefinement,
    StyleTransition, Styled, Window, div, point, prelude::*, px,
};
pub use kinu_ui::AccordionSelection;
use kinu_ui::{Button, CollapsiblePanel, ColorScheme, PanelRetention, PanelState, PanelTransition};

/// The area tinted by an expanded disclosure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccordionHighlight {
    Item,
    Trigger,
}

/// Animated geometry supplied to an application-owned disclosure indicator.
#[derive(Clone, Copy)]
pub struct AccordionIndicatorStyle {
    pub size: Pixels,
    pub rotation: f32,
    pub stroke_width: f32,
}
type Indicator = Rc<dyn Fn(AccordionIndicatorStyle) -> AnyElement>;

/// Caller-owned title, content and editable styles for a disclosure item.
pub struct AccordionItem<T> {
    id: ElementId,
    value: T,
    title: SharedString,
    title_content: Option<AnyElement>,
    content: AnyElement,
    indicator: Option<Indicator>,
    disabled: bool,
    style: StyleRefinement,
    trigger_style: StyleRefinement,
    content_style: StyleRefinement,
}
impl<T> AccordionItem<T> {
    pub fn new(
        id: impl Into<ElementId>,
        value: T,
        title: impl Into<SharedString>,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            title: title.into(),
            title_content: None,
            content: content.into_any_element(),
            indicator: None,
            disabled: false,
            style: StyleRefinement::default(),
            trigger_style: StyleRefinement::default(),
            content_style: StyleRefinement::default(),
        }
    }
    pub fn title_content(mut self, content: impl IntoElement) -> Self {
        self.title_content = Some(content.into_any_element());
        self
    }
    pub fn indicator(
        mut self,
        indicator: impl Fn(AccordionIndicatorStyle) -> AnyElement + 'static,
    ) -> Self {
        self.indicator = Some(Rc::new(indicator));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn trigger_style(mut self, style: StyleRefinement) -> Self {
        self.trigger_style = style;
        self
    }
    pub fn content_style(mut self, style: StyleRefinement) -> Self {
        self.content_style = style;
        self
    }
}
impl<T> Styled for AccordionItem<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

type SelectionChange<T> = Rc<dyn Fn(&AccordionSelection<T>, &mut Window, &mut App)>;

/// Editable component presentation for primitive-owned disclosure behavior and height motion.
#[derive(IntoElement)]
pub struct Accordion<T: Clone + Eq + 'static> {
    id: ElementId,
    selected: AccordionSelection<T>,
    items: Vec<AccordionItem<T>>,
    disabled: bool,
    grouped: bool,
    highlight: AccordionHighlight,
    heading_level: usize,
    tokens: Option<ComponentTheme>,
    change: Option<SelectionChange<T>>,
    style: StyleRefinement,
}
impl<T: Clone + Eq + 'static> Accordion<T> {
    pub fn new(id: impl Into<ElementId>, selected: AccordionSelection<T>) -> Self {
        Self {
            id: id.into(),
            selected,
            items: Vec::new(),
            disabled: false,
            grouped: false,
            highlight: AccordionHighlight::Item,
            heading_level: 3,
            tokens: None,
            change: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn item(mut self, item: AccordionItem<T>) -> Self {
        assert!(
            !self
                .items
                .iter()
                .any(|other| other.id == item.id || other.value == item.value),
            "Flow Accordion {} requires unique item ids and values",
            self.id
        );
        self.items.push(item);
        self
    }
    /// Shares one moving hover fill and keyboard focus ring across triggers.
    pub fn grouped(mut self) -> Self {
        self.grouped = true;
        self
    }
    pub fn highlight(mut self, highlight: AccordionHighlight) -> Self {
        self.highlight = highlight;
        self
    }
    pub fn tokens(mut self, tokens: ComponentTheme) -> Self {
        self.tokens = Some(tokens.clone());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn heading_level(mut self, level: usize) -> Self {
        assert!(level > 0, "Accordion heading level must be positive");
        self.heading_level = level;
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&AccordionSelection<T>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}
impl<T: Clone + Eq + 'static> Styled for Accordion<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone)]
struct ItemVisual {
    id: ElementId,
    focus: FocusHandle,
    measured_trigger: Rc<Cell<Bounds<Pixels>>>,
    trigger: Bounds<Pixels>,
    visual_trigger: Bounds<Pixels>,
    measured_item: Rc<Cell<Bounds<Pixels>>>,
    full: Bounds<Pixels>,
    last_open: Bounds<Pixels>,
    open: bool,
    disabled: bool,
    panel: Option<PanelState>,
    stroke: Rc<Cell<f32>>,
    stroke_from: f32,
    stroke_target: f32,
    stroke_revision: usize,
}
struct Visuals {
    items: Vec<ItemVisual>,
    hover: HoverMotion,
    focus_rect: Option<Bounds<Pixels>>,
}
impl Visuals {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            hover: HoverMotion::new(),
            focus_rect: None,
        }
    }
    fn hover_snapshot(&self) -> HoverSnapshot {
        let mut snapshot = self.hover.snapshot();
        if let Some(item) = self
            .hover
            .target()
            .and_then(|id| self.items.iter().find(|item| &item.id == id))
        {
            snapshot.bounds = Some(item.trigger);
        }
        snapshot
    }
}

fn motion_tween(duration: Duration, tokens: &ComponentTheme) -> Animation {
    Animation::new(duration).with_easing(tokens.motion.curves.in_out.curve())
}

fn css_transition(duration: Duration, tokens: &ComponentTheme) -> Animation {
    Animation::new(duration).with_easing(tokens.motion.curves.surface.curve())
}

fn chevron(style: AccordionIndicatorStyle) -> AnyElement {
    Icon::new(IconName::ChevronRight)
        .size(f32::from(style.size))
        .stroke_width(style.stroke_width)
        .rotate(gpui::radians(style.rotation))
        .into_any_element()
}

fn indicator(
    item: &ItemVisual,
    active: bool,
    tokens: ComponentTheme,
    color: Hsla,
    custom: Option<Indicator>,
) -> AnyElement {
    let size = px(if matches!(tokens.size, ControlSize::Compact) {
        14.
    } else {
        16.
    });
    let stroke = item.stroke.clone();
    let from = item.stroke_from;
    let target = if item.open || active { 2. } else { 1.5 };
    let revision = item.stroke_revision;
    let paint: Indicator = custom.unwrap_or_else(|| Rc::new(chevron));
    div()
        .id("indicator")
        .flex_none()
        .size(size)
        .text_color(color)
        .transition(StyleTransition::colors(css_transition(
            tokens.motion.fast.enter,
            &tokens,
        )))
        .with_spring(
            "chevron-rotation",
            SpringAnimation::new(tokens.motion.fast.spring).to(if item.open {
                std::f32::consts::FRAC_PI_2
            } else {
                0.
            }),
            {
                let tokens = tokens.clone();
                move |element, rotation| {
                    element.child(div().size_full().with_animation(
                        ("stroke", revision),
                        css_transition(tokens.motion.fast.enter, &tokens),
                        move |glyph, progress| {
                            let stroke_width = from + (target - from) * progress;
                            stroke.set(stroke_width);
                            glyph.child(paint(AccordionIndicatorStyle {
                                size,
                                rotation,
                                stroke_width,
                            }))
                        },
                    ))
                }
            },
        )
        .into_any_element()
}

fn tint(
    id: ElementId,
    rect: Bounds<Pixels>,
    color: Hsla,
    radius: Pixels,
    opacity: f32,
    duration: Duration,
    tokens: &ComponentTheme,
) -> AnyElement {
    div()
        .id(id)
        .absolute()
        .top(rect.origin.y)
        .left(rect.origin.x)
        .w(rect.size.width)
        .h(rect.size.height)
        .bg(color)
        .rounded(radius)
        .opacity(opacity)
        .transition(StyleTransition::opacity(motion_tween(duration, &tokens)))
        .into_any_element()
}

impl<T: Clone + Eq + 'static> RenderOnce for Accordion<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = ComponentTheme::resolve(self.tokens.clone(), cx);

        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let colors = tokens.extras(if dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let metrics = tokens.size.metrics(&tokens);
        let compact = matches!(tokens.size, ControlSize::Compact);
        let trigger_padding = if compact { 4. } else { 8. };
        let content_bottom = if compact { 10. } else { 12. };
        let state = window.use_keyed_state(
            (self.id.clone(), "flow-accordion-presentation"),
            cx,
            |_, _| Visuals::new(),
        );
        let items = state.update(cx, |state, cx| {
            state
                .items
                .retain(|visual| self.items.iter().any(|item| item.id == visual.id));
            self.items
                .iter()
                .map(|item| {
                    let open = self.selected.is_open(&item.value);
                    if let Some(visual) = state.items.iter_mut().find(|visual| visual.id == item.id)
                    {
                        visual.open = open;
                        visual.disabled = self.disabled || item.disabled;
                        visual.clone()
                    } else {
                        let stroke = if open { 2. } else { 1.5 };
                        let visual = ItemVisual {
                            id: item.id.clone(),
                            focus: cx.focus_handle(),
                            measured_trigger: Rc::new(Cell::new(Bounds::default())),
                            trigger: Bounds::default(),
                            visual_trigger: Bounds::default(),
                            measured_item: Rc::new(Cell::new(Bounds::default())),
                            full: Bounds::default(),
                            last_open: Bounds::default(),
                            open,
                            disabled: self.disabled || item.disabled,
                            panel: None,
                            stroke: Rc::new(Cell::new(stroke)),
                            stroke_from: stroke,
                            stroke_target: stroke,
                            stroke_revision: 0,
                        };
                        state.items.push(visual.clone());
                        visual
                    }
                })
                .collect::<Vec<_>>()
        });
        let focused = items
            .iter()
            .find(|item| !item.disabled && item.focus.is_focused(window));
        let keyboard = window.last_input_was_keyboard();
        let active_id = if keyboard {
            focused.map(|item| item.id.clone())
        } else {
            state.read(cx).hover.snapshot().active
        };
        let focused_id = focused.filter(|_| keyboard).map(|item| item.id.clone());
        let focus_rect = state.update(cx, |state, _| {
            if let Some(item) = focused.filter(|_| keyboard) {
                state.focus_rect = Some(Bounds::new(
                    item.trigger.origin - point(px(2.), px(2.)),
                    item.trigger.size + gpui::size(px(4.), px(4.)),
                ));
            }
            state.focus_rect
        });
        let hovered_closed = active_id
            .as_ref()
            .is_some_and(|id| items.iter().any(|item| &item.id == id && !item.open));
        let tint_color = gpui::Hsla::from(colors.accent).opacity(if dark { 0.12 } else { 0.2 });
        let mut backdrop = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .w(px(288.))
            .max_w_full()
            .font_family(tokens.typography.family.clone())
            .font_variations(tokens.typography.normal.variations());
        for visual in &items {
            let active = active_id.as_ref() == Some(&visual.id);
            let rect = if self.highlight == AccordionHighlight::Trigger {
                visual.trigger
            } else if visual.open {
                visual.full
            } else {
                visual.last_open
            };
            let visible = visual.open && (self.highlight == AccordionHighlight::Item || active);
            backdrop = backdrop.child(tint(
                (visual.id.clone(), "expanded-tint").into(),
                rect,
                tint_color,
                px(tokens.shape.radii(&tokens).item),
                if visible {
                    if self.grouped && hovered_closed {
                        0.7
                    } else {
                        1.
                    }
                } else {
                    0.
                },
                tokens.motion.moderate.exit,
                &tokens,
            ));
            if !self.grouped {
                backdrop = backdrop.child(tint(
                    (visual.id.clone(), "hover-tint").into(),
                    visual.trigger,
                    colors.hover(),
                    px(tokens.shape.radii(&tokens).item),
                    if active { 1. } else { 0. },
                    if active {
                        tokens.motion.fast.enter
                    } else {
                        tokens.motion.fast.exit
                    },
                    &tokens,
                ));
            }
        }
        if self.grouped {
            let mut snapshot = state.read(cx).hover_snapshot();
            if keyboard {
                snapshot.active = active_id.clone();
                snapshot.bounds = active_id
                    .as_ref()
                    .and_then(|id| {
                        items
                            .iter()
                            .find(|item| &item.id == id)
                            .map(|item| item.trigger)
                    })
                    .or(snapshot.bounds);
            }
            backdrop = backdrop.child(HoverHighlight::new(
                "shared-hover",
                snapshot,
                colors.hover(),
                px(tokens.shape.radii(&tokens).item),
                tokens.motion.fast,
            ));
        }
        let measurement = items
            .iter()
            .map(|item| item.measured_item.clone())
            .collect::<Vec<_>>();
        let mut accordion =
            kinu_ui::Accordion::new((self.id.clone(), "control"), self.selected.clone())
                .disabled(self.disabled)
                .heading_level(self.heading_level)
                .flex()
                .flex_col()
                .w_full()
                .on_children_prepainted(move |bounds, _, _| {
                    for (cell, bounds) in measurement.iter().zip(bounds) {
                        cell.set(bounds);
                    }
                });
        if let Some(change) = self.change {
            accordion =
                accordion.on_change(move |selection, window, cx| change(selection, window, cx));
        }
        for (item, visual) in self.items.into_iter().zip(items) {
            let active = active_id.as_ref() == Some(&item.id);
            let ink = if visual.open || active {
                gpui::Hsla::from(colors.foreground)
            } else {
                gpui::Hsla::from(colors.muted_foreground)
            };
            let desired_stroke = if visual.open || active { 2. } else { 1.5 };
            state.update(cx, |state, _| {
                if let Some(row) = state.items.iter_mut().find(|row| row.id == item.id) {
                    if row.stroke_target != desired_stroke {
                        row.stroke_from = row.stroke.get();
                        row.stroke_target = desired_stroke;
                        row.stroke_revision = row
                            .stroke_revision
                            .checked_add(1)
                            .expect("Accordion stroke revision overflow");
                    }
                }
            });
            let visual = state
                .read(cx)
                .items
                .iter()
                .find(|row| row.id == item.id)
                .expect("Registered accordion visual")
                .clone();
            let weight = if visual.open {
                tokens.typography.semibold
            } else {
                tokens.typography.normal
            };
            let title = item.title_content.unwrap_or_else(|| {
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(metrics.text_size))
                            .line_height(px(metrics.line_height))
                            .font_variations(tokens.typography.semibold.variations())
                            .invisible()
                            .child(item.title.clone()),
                    )
                    .child(
                        div()
                            .id("visible-title")
                            .absolute()
                            .inset_0()
                            .text_size(px(metrics.text_size))
                            .line_height(px(metrics.line_height))
                            .font_variations(weight.variations())
                            .text_color(ink)
                            .transition(StyleTransition::typography(css_transition(
                                tokens.motion.fast.enter,
                                &tokens,
                            )))
                            .child(item.title.clone()),
                    )
                    .into_any_element()
            });
            let measured_trigger = visual.measured_trigger.clone();
            let mut trigger = Button::new((item.id.clone(), "trigger"))
                .track_focus(&visual.focus)
                .accessibility_label(item.title)
                .relative()
                .flex()
                .items_center()
                .w_full()
                .gap(px(metrics.gap))
                .px(px(metrics.horizontal_padding))
                .py(px(trigger_padding))
                .rounded(px(tokens.shape.radii(&tokens).item))
                .on_prepainted(move |bounds, _, _| measured_trigger.set(bounds))
                .child(title)
                .child(indicator(
                    &visual,
                    active,
                    tokens.clone(),
                    ink,
                    item.indicator,
                ));
            if !self.grouped {
                trigger = trigger.focus_visible({
                    let __theme_colors_brand = colors.brand;
                    move |style| {
                    style
                        .outline_width(px(1.))
                        .outline_offset(px(0.))
                        .outline_color(gpui::Hsla::from(__theme_colors_brand))
                }
                });
            }
            trigger.style().refine(&item.trigger_style);
            let body = div()
                .id("body-opacity")
                .w_full()
                .opacity(if visual.open { 1. } else { 0. })
                .transition(StyleTransition::opacity((if visual.open {
                    tokens.motion.animations.accordion_enter
                } else {
                    tokens.motion.animations.accordion_exit
                }).animation()))
                .child(
                    div()
                        .w_full()
                        .pt(px(4.))
                        .pb(px(content_bottom))
                        .px(px(metrics.horizontal_padding))
                        .text_size(px(metrics.text_size))
                        .line_height(px(metrics.line_height))
                        .text_color(gpui::Hsla::from(colors.muted_foreground))
                        .child(item.content),
                );
            let panel_state = state.clone();
            let panel_id = item.id.clone();
            let mut panel = CollapsiblePanel::new(PanelRetention::KeepMounted)
                .transition(if cx.reduce_motion() {
                    PanelTransition::Instant
                } else if visual.open {
                    PanelTransition::Spring(tokens.motion.fast.spring)
                } else {
                    PanelTransition::CubicBezier(tokens.motion.fast.exit, [0.42, 0., 0.58, 1.])
                })
                .on_state_change(move |snapshot, _, cx| {
                    panel_state.update(cx, |state, cx| {
                        if let Some(item) = state.items.iter_mut().find(|item| item.id == panel_id)
                        {
                            if item.panel != Some(*snapshot) {
                                item.panel = Some(*snapshot);
                                cx.notify();
                            }
                        }
                    });
                })
                .w_full()
                .child(body);
            panel.style().refine(&item.content_style);
            let mut primitive_item =
                kinu_ui::AccordionItem::new(item.id, item.value, trigger, panel)
                    .disabled(item.disabled)
                    .w_full();
            primitive_item.style().refine(&item.style);
            accordion = accordion.item(primitive_item);
        }
        let measured_state = state.clone();
        let pointer_state = state.clone();
        let leave_state = state;
        backdrop = backdrop.child(accordion);
        if self.grouped {
            backdrop = backdrop.child(
                HoverHighlight::new(
                    "shared-focus",
                    HoverSnapshot {
                        active: focused_id,
                        bounds: focus_rect,
                        session: 0,
                    },
                    gpui::transparent_black(),
                    px(tokens.shape.radii(&tokens).focus),
                    tokens.motion.fast,
                )
                .outline(px(1.), gpui::Hsla::from(colors.brand)),
            );
        }
        let mut root = backdrop
            .on_prepainted(move |bounds, window, cx| {
                measured_state.update(cx, |state, cx| {
                    let mut changed = false;
                    for item in &mut state.items {
                        let raw_trigger = item.measured_trigger.get();
                        let trigger =
                            Bounds::new(raw_trigger.origin - bounds.origin, raw_trigger.size);
                        let visual_trigger = window.element_to_window(raw_trigger);
                        let raw_item = item.measured_item.get();
                        let full = Bounds::new(raw_item.origin - bounds.origin, raw_item.size);
                        if item.trigger != trigger
                            || item.visual_trigger != visual_trigger
                            || item.full != full
                        {
                            item.trigger = trigger;
                            item.visual_trigger = visual_trigger;
                            item.full = full;
                            changed = true;
                        }
                        if item.open {
                            item.last_open = full;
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
                        .items
                        .iter()
                        .map(|item| HoverItem {
                            id: item.id.clone(),
                            bounds: item.visual_trigger,
                            enabled: !item.disabled,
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
        root.style().refine(&self.style);
        root
    }
}
