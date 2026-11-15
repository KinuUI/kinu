use crate::ui::components::{
    tooltip::{tooltip_with_tokens as tooltip},
};
use crate::ui::utils::{
    hover::{HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverTarget},
    motion::TimedValue,
    presentation::{ThemeScheme, ControlSize, TextRole, ComponentTheme},
};
use crate::ui::icon::{Icon, IconName};
use gpui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement, IntoElement, Link,
    ParentElement, Pixels, Refineable, RenderOnce, Role, SharedString, StatefulInteractiveElement,
    StyleRefinement, StyleTransition, Styled, Window, div, prelude::FluentBuilder, px,
};
use kinu_ui::ColorScheme;
use std::{cell::Cell, rc::Rc, time::Duration};

enum Destination {
    Link(Link),
    Current,
    Action(kinu_ui::Button),
    Menu { open: bool, render: MenuSlot },
}
type TriggerSlot = Box<dyn FnOnce(kinu_ui::Button, &mut Window, &mut App) -> AnyElement>;
type MenuSlot = Box<dyn FnOnce(kinu_ui::Button, TriggerSlot, &mut Window, &mut App) -> AnyElement>;
type HiddenSlot = Box<dyn FnOnce(Vec<Step>, &mut Window, &mut App) -> CollapsedStep>;
enum Collapse {
    Overflow(HiddenSlot),
    Middle(HiddenSlot),
}

/// A breadcrumb step retains the native link's URL and activation callbacks.
pub struct Step {
    id: ElementId,
    label: SharedString,
    destination: Destination,
    icon: Option<IconName>,
    last: bool,
    label_visible: bool,
    description: Option<SharedString>,
    style: StyleRefinement,
}
impl Step {
    pub fn link(
        id: impl Into<ElementId>,
        url: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        let id = id.into();
        let label = label.into();
        Self::link_element(
            id.clone(),
            label.clone(),
            Link::new(id, url).aria_label(label),
        )
    }
    pub fn link_element(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        link: Link,
    ) -> Self {
        let mut link = link;
        let style = std::mem::take(link.style());
        Self {
            id: id.into(),
            label: label.into(),
            destination: Destination::Link(link),
            icon: None,
            last: false,
            label_visible: true,
            description: None,
            style,
        }
    }
    pub fn current(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            destination: Destination::Current,
            icon: None,
            last: false,
            label_visible: true,
            description: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn icon_only(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self.label_visible = false;
        self
    }
    pub fn tooltip(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
    pub fn id(&self) -> &ElementId {
        &self.id
    }
    pub fn label(&self) -> &SharedString {
        &self.label
    }
    pub fn action(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        activate: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let id = id.into();
        let label = label.into();
        Self {
            destination: Destination::Action(
                kinu_ui::Button::new(id.clone())
                    .accessibility_label(label.clone())
                    .on_click(activate),
            ),
            id,
            label,
            icon: None,
            last: false,
            label_visible: true,
            description: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn menu<T: Clone + 'static>(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        open: bool,
        render: impl FnOnce(kinu_ui::Button, &mut Window, &mut App) -> kinu_ui::Menu<T> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            last: false,
            label_visible: true,
            description: None,
            style: StyleRefinement::default(),
            destination: Destination::Menu {
                open,
                render: Box::new(move |trigger, presentation, window, cx| {
                    render(trigger, window, cx)
                        .trigger_presentation(presentation)
                        .into_any_element()
                }),
            },
        }
    }
}
impl Styled for Step {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A fixed-size ellipsis control; application-owned actions or native menus expose the hidden values.
pub struct CollapsedStep(Step);
impl CollapsedStep {
    pub fn action(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        activate: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self(Step::action(id, label, activate).icon_only(IconName::MoreHorizontal))
    }
    pub fn menu<T: Clone + 'static>(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        open: bool,
        render: impl FnOnce(kinu_ui::Button, &mut Window, &mut App) -> kinu_ui::Menu<T> + 'static,
    ) -> Self {
        Self(Step::menu(id, label, open, render).icon_only(IconName::MoreHorizontal))
    }
    pub fn tooltip(mut self, description: impl Into<SharedString>) -> Self {
        self.0 = self.0.tooltip(description);
        self
    }
}

struct MeasuredStep {
    id: ElementId,
    local: Bounds<Pixels>,
    visual: Bounds<Pixels>,
    enabled: bool,
    focus: gpui::FocusHandle,
    tooltip_open: bool,
}
struct Presentation {
    hover: HoverMotion,
    steps: Vec<MeasuredStep>,
}

/// A native-link navigation trail with a shared, presentation-only hover highlight.
#[derive(IntoElement)]
pub struct Breadcrumb {
    id: ElementId,
    label: SharedString,
    steps: Vec<Step>,
    separator: Option<Rc<dyn Fn() -> AnyElement>>,
    tokens: Option<ComponentTheme>,
    style: StyleRefinement,
    collapse: Option<Collapse>,
}
impl Breadcrumb {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: "Breadcrumb".into(),
            steps: Vec::new(),
            separator: None,
            tokens: None,
            style: StyleRefinement::default(),
            collapse: None,
        }
    }
    pub fn step(mut self, step: Step) -> Self {
        assert!(
            !self.steps.iter().any(|other| other.id == step.id),
            "Breadcrumb step IDs must be unique"
        );
        self.steps.push(step);
        self
    }
    pub fn tokens(mut self, tokens: ComponentTheme) -> Self {
        self.tokens = Some(tokens.clone());
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
    pub fn separator(mut self, separator: impl Fn() -> AnyElement + 'static) -> Self {
        self.separator = Some(Rc::new(separator));
        self
    }
    /// Hides the middle only when the measured trail exceeds its assigned width.
    pub fn collapse(
        mut self,
        render_hidden: impl FnOnce(Vec<Step>, &mut Window, &mut App) -> CollapsedStep + 'static,
    ) -> Self {
        self.collapse = Some(Collapse::Overflow(Box::new(render_hidden)));
        self
    }
    /// Presents the middle through a caller-owned reveal action or menu.
    pub fn collapsed(
        mut self,
        render_hidden: impl FnOnce(Vec<Step>, &mut Window, &mut App) -> CollapsedStep + 'static,
    ) -> Self {
        self.collapse = Some(Collapse::Middle(Box::new(render_hidden)));
        self
    }
}
impl Styled for Breadcrumb {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn step_style(tokens: ComponentTheme, step: &Step) -> StyleRefinement {
    let compact = tokens.size == ControlSize::Compact;
    let metrics = TextRole::Body.metrics(tokens.size, &tokens);
    let mut style = StyleRefinement::default()
        .flex()
        .items_center()
        .h(px(if compact { 24. } else { 28. }))
        .px(px(if compact { 6. } else { 8. }))
        .gap(px(if compact { 4. } else { 6. }))
        .min_w_0()
        .rounded(px(tokens.shape.radii(&tokens).item))
        .font_family(tokens.typography.family.clone())
        .font_weight(tokens.typography.normal.weight)
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(metrics.size))
        .line_height(px(metrics.line_height));
    if !step.last {
        style = style.pr(px(if compact { 4. } else { 6. }));
    }
    if !matches!(&step.destination, Destination::Current) {
        style = style
            .max_w(px(if compact { 160. } else { 192. }))
            .cursor_pointer();
    } else {
        style = style.cursor_default();
    }
    style
}
fn step_content(
    tokens: ComponentTheme,
    icon: Option<IconName>,
    label: Option<AnyElement>,
) -> gpui::Div {
    let compact = tokens.size == ControlSize::Compact;
    let mut content = div()
        .flex()
        .items_center()
        .min_w_0()
        .gap(px(if compact { 4. } else { 6. }));
    if let Some(icon) = icon {
        content = content.child(
            Icon::new(icon)
                .size(if compact { 14. } else { 16. })
                .stroke_width(1.5),
        );
    }
    content.children(label)
}
fn step_separator(
    tokens: ComponentTheme,
    separator: &Option<Rc<dyn Fn() -> AnyElement>>,
    rotation: gpui::Radians,
) -> AnyElement {
    div()
        .flex_none()
        .child(match separator {
            Some(separator) => separator(),
            None => Icon::new(IconName::ChevronRight)
                .size(if tokens.size == ControlSize::Compact {
                    12.
                } else {
                    14.
                })
                .stroke_width(1.5)
                .rotate(rotation)
                .into_any_element(),
        })
        .into_any_element()
}
fn measure_step(
    step: &Step,
    tokens: ComponentTheme,
    separator: &Option<Rc<dyn Fn() -> AnyElement>>,
) -> gpui::Div {
    let mut element = div().child(step_content(
        tokens.clone(),
        step.icon,
        step.label_visible.then(|| {
            div()
                .min_w_0()
                .truncate()
                .child(step.label.clone())
                .into_any_element()
        }),
    ));
    element.style().refine(&step_style(tokens.clone(), step));
    element.style().refine(&step.style);
    if !step.last {
        element = element.child(step_separator(tokens.clone(), separator, gpui::radians(0.)));
    }
    element
}
impl RenderOnce for Breadcrumb {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        if let Some(last) = self.steps.last_mut() {
            last.last = true;
        }
        let items = std::mem::take(&mut self.steps);
        let tokens = ComponentTheme::resolve(self.tokens.clone(), cx);
        self.tokens = Some(tokens.clone());
        let separator = self.separator.clone();
        let ellipsis_separator = separator.clone();
        let id = self.id.clone();
        let label = self.label.clone();
        let style = std::mem::take(&mut self.style);
        let collapse = self.collapse.take();
        let (middle, hidden_slot) = match collapse {
            Some(Collapse::Overflow(slot)) => (false, Some(slot)),
            Some(Collapse::Middle(slot)) => (true, Some(slot)),
            None => (false, None),
        };
        let collapse_enabled = hidden_slot.is_some();
        let mut primitive = kinu_ui::Breadcrumb::new(
            id,
            items,
            {
                let tokens = tokens.clone();
                move |step, _, _| measure_step(step, tokens.clone(), &separator)
            },
            move |parts, window, cx| {
                self.steps = parts.leading.into_iter().collect();
                if !parts.hidden.is_empty() {
                    let slot = hidden_slot
                        .expect("collapsed breadcrumb requires a hidden-step presentation");
                    self.steps.push(slot(parts.hidden, window, cx).0);
                }
                self.steps.extend(parts.trailing);
                self.render_rows(window, cx)
            },
        )
        .accessibility_label(label)
        .w_auto();
        if collapse_enabled {
            let measure = {
                let tokens = tokens.clone();
                move |_: &mut Window, _: &mut App| {
                    let step =
                        CollapsedStep::action("collapsed-measure", "Hidden steps", |_, _, _| {}).0;
                    measure_step(&step, tokens.clone(), &ellipsis_separator)
                }
            };
            primitive = if middle {
                primitive.collapse_middle(measure)
            } else {
                primitive.collapse(measure)
            };
        }
        primitive.style().refine(&style);
        primitive
    }
}
impl Breadcrumb {
    fn render_rows(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let tokens = ComponentTheme::resolve(self.tokens, cx);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let metrics = TextRole::Body.metrics(tokens.size, &tokens);
        let state =
            window.use_keyed_state((self.id.clone(), "presentation"), cx, |_, _| Presentation {
                hover: HoverMotion::new(),
                steps: Vec::new(),
            });
        state.update(cx, |state, cx| {
            state
                .steps
                .retain(|row| self.steps.iter().any(|step| step.id == row.id));
            for step in &self.steps {
                let enabled = match &step.destination {
                    Destination::Link(link) => !link.is_disabled(),
                    Destination::Current => true,
                    Destination::Action(_) | Destination::Menu { .. } => true,
                };
                if let Some(row) = state.steps.iter_mut().find(|row| row.id == step.id) {
                    row.enabled = enabled;
                } else {
                    state.steps.push(MeasuredStep {
                        id: step.id.clone(),
                        local: Bounds::default(),
                        visual: Bounds::default(),
                        enabled,
                        focus: cx.focus_handle(),
                        tooltip_open: false,
                    });
                }
            }
        });
        let mut snapshot = state.read(cx).hover.snapshot();
        snapshot.bounds = snapshot.active.as_ref().and_then(|id| {
            state
                .read(cx)
                .steps
                .iter()
                .find(|row| &row.id == id)
                .map(|row| row.local)
        });
        let origin = Rc::new(Cell::new(gpui::Point::default()));
        let measured_origin = origin.clone();
        let mut list = div()
            .id("breadcrumb-list")
            .relative()
            .flex()
            .items_center()
            .min_w_0()
            .whitespace_nowrap()
            .role(Role::List)
            .font_family(tokens.typography.family.clone())
            .font_weight(tokens.typography.normal.weight)
            .font_variations(tokens.typography.normal.variations())
            .text_size(px(metrics.size))
            .line_height(px(metrics.line_height))
            .text_color(gpui::Hsla::from(colors.muted_foreground))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .on_prepainted(move |bounds, _, _| measured_origin.set(bounds.origin)),
            )
            .child(HoverHighlight::new(
                "hover",
                snapshot,
                colors.hover(),
                px(tokens.shape.radii(&tokens).item),
                tokens.motion.moderate,
            ));
        let count = self.steps.len();
        for (index, step) in self.steps.into_iter().enumerate() {
            let current = matches!(&step.destination, Destination::Current);
            let menu_open = matches!(&step.destination, Destination::Menu { open: true, .. });
            let menu = matches!(&step.destination, Destination::Menu { .. });
            let disabled =
                matches!(&step.destination, Destination::Link(link) if link.is_disabled());
            let label = kinu_ui::BreadcrumbLabel::new(
                (step.id.clone(), "label"),
                step.label.clone(),
                window,
                cx,
            );
            let label_handle = label.handle();
            let content = step_content(
                tokens.clone(),
                step.icon,
                step.label_visible.then(|| label.into_any_element()),
            );
            let mut item_style = step_style(tokens.clone(), &step);
            let focus = state
                .read(cx)
                .steps
                .iter()
                .find(|row| row.id == step.id)
                .expect("registered breadcrumb focus")
                .focus
                .clone();
            let hovered = state.read(cx).hover.snapshot().active.as_ref() == Some(&step.id);
            let keyboard_focus = window.last_input_was_keyboard() && focus.is_focused(window);
            let now = cx.background_executor().now();
            let target = if menu && (menu_open || hovered || keyboard_focus) {
                std::f32::consts::FRAC_PI_2
            } else {
                0.
            };
            let rotation =
                window.use_keyed_state((step.id.clone(), "separator-angle"), cx, |_, _| {
                    TimedValue::new(target, now)
                });
            let (angle, done) = rotation.update(cx, |rotation, cx| {
                if cx.reduce_motion() {
                    *rotation = TimedValue::new(target, now);
                    return (target, true);
                }
                let ease = tokens.motion.animations.arrow_rotation.curve();
                rotation.retarget(
                    target,
                    now,
                    Duration::from_millis(tokens.motion.animations.arrow_rotation.duration_ms),
                    ease,
                );
                rotation.sample(now, tokens.motion.animations.arrow_rotation.curve())
            });
            if !done {
                window.request_animation_frame();
            }
            let separator = if index + 1 < count {
                Some(step_separator(
                    tokens.clone(),
                    &self.separator,
                    gpui::radians(angle),
                ))
            } else {
                None
            };
            if disabled {
                item_style = item_style.opacity(0.5);
            }
            item_style = item_style.text_color(if current || hovered || menu_open {
                gpui::Hsla::from(colors.foreground)
            } else {
                gpui::Hsla::from(colors.muted_foreground)
            });
            item_style.refine(&step.style);
            let tooltip_open = state
                .read(cx)
                .steps
                .iter()
                .find(|row| row.id == step.id)
                .expect("registered breadcrumb step")
                .tooltip_open;
            let tooltip_state = state.clone();
            let tooltip_id = step.id.clone();
            let describe_always = step.description.is_some();
            let tooltip = tooltip(
                (step.id.clone(), "full-name"),
                tooltip_open,
                step.description
                    .clone()
                    .unwrap_or_else(|| step.label.clone()),
                tokens.clone(),
                window,
                cx,
            )
            .min_w_0()
            .side(kinu_ui::PopupSide::Bottom)
            .open_when(move |_, cx| {
                !menu_open && (describe_always || label_handle.is_truncated(cx))
            })
            .on_open_change(move |open, _, _, cx| {
                tooltip_state.update(cx, |state, cx| {
                    if let Some(row) = state.steps.iter_mut().find(|row| row.id == tooltip_id) {
                        if row.tooltip_open != open {
                            row.tooltip_open = open;
                            cx.notify();
                        }
                    }
                });
            });
            let element = match step.destination {
                Destination::Link(mut link) => {
                    let focus = link.tracked_focus_handle().cloned().unwrap_or_else(|| {
                        state
                            .read(cx)
                            .steps
                            .iter()
                            .find(|row| row.id == step.id)
                            .expect("registered breadcrumb focus")
                            .focus
                            .clone()
                    });
                    *link.style() = item_style;
                    let link = link
                        .focus_visible({
                            let __theme_colors_brand = colors.brand;
                            let __theme_colors_foreground = colors.foreground;
                            move |style| {
                            style
                                .text_color(gpui::Hsla::from(__theme_colors_foreground))
                                .outline_width(px(1.))
                                .outline_color(gpui::Hsla::from(__theme_colors_brand))
                        }
                        })
                        .transition(StyleTransition::colors(
                            tokens.motion.animations.color.animation(),
                        ))
                        .child(content)
                        .children(separator);
                    tooltip.trigger_link(link, &focus).into_any_element()
                }
                Destination::Current => {
                    let mut page = div()
                        .id((step.id.clone(), "page"))
                        .role(Role::Link)
                        .aria_label(step.label)
                        .aria_disabled(true)
                        .aria_current(gpui::accesskit::AriaCurrent::Page)
                        .child(content)
                        .children(separator);
                    page.style().refine(&item_style);
                    tooltip.passive_trigger(page).into_any_element()
                }
                Destination::Action(mut button) => {
                    *button.style() = item_style;
                    let button = button
                        .track_focus(&focus)
                        .focus_visible({
                            let __theme_colors_brand = colors.brand;
                            let __theme_colors_foreground = colors.foreground;
                            move |style| {
                            style
                                .text_color(gpui::Hsla::from(__theme_colors_foreground))
                                .outline_width(px(1.))
                                .outline_color(gpui::Hsla::from(__theme_colors_brand))
                        }
                        })
                        .transition(StyleTransition::colors(
                            tokens.motion.animations.color.animation(),
                        ))
                        .child(content)
                        .children(separator);
                    tooltip.trigger(button).into_any_element()
                }
                Destination::Menu { render, .. } => {
                    let mut button = kinu_ui::Button::new(step.id.clone())
                        .accessibility_label(step.label)
                        .track_focus(&focus)
                        .focus_visible({
                            let __theme_colors_brand = colors.brand;
                            let __theme_colors_foreground = colors.foreground;
                            move |style| {
                            style
                                .text_color(gpui::Hsla::from(__theme_colors_foreground))
                                .outline_width(px(1.))
                                .outline_color(gpui::Hsla::from(__theme_colors_brand))
                        }
                        })
                        .transition(StyleTransition::colors(
                            tokens.motion.animations.color.animation(),
                        ))
                        .child(content)
                        .children(separator);
                    *button.style() = item_style;
                    render(
                        button,
                        Box::new(move |button, _, _| tooltip.trigger(button).into_any_element()),
                        window,
                        cx,
                    )
                }
            };
            let measured = state.clone();
            let origin = origin.clone();
            let id = step.id;
            let row = div()
                .id((id.clone(), "item"))
                .role(Role::ListItem)
                .flex()
                .items_center()
                .min_w_0()
                .when(!current, |row| row.flex_none())
                .child(element);
            list = list.child(row.on_prepainted(move |bounds, window, cx| {
                measured.update(cx, |state, _| {
                    if let Some(row) = state.steps.iter_mut().find(|row| row.id == id) {
                        row.local = Bounds::new(bounds.origin - origin.get(), bounds.size);
                        row.visual = window.element_to_window(bounds);
                    }
                });
            }));
        }
        let pointer = state.clone();
        let exit = state.clone();
        let mut nav = div()
            .id(self.id)
            .relative()
            .min_w_0()
            .on_mouse_move(move |event, _, cx| {
                pointer.update(cx, |state, cx| {
                    let items = state.steps.iter().map(|row| HoverItem {
                        id: row.id.clone(),
                        bounds: row.visual,
                        enabled: row.enabled,
                    });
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
                    exit.update(cx, |state, cx| {
                        if state.hover.clear() {
                            cx.notify();
                        }
                    });
                }
            })
            .child(list);
        nav.style().refine(&self.style);
        nav.into_any_element()
    }
}
