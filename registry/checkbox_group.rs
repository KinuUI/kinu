use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, Pixels, SharedString, StyleRefinement,
    StyleTransition, Window, div, point, prelude::*, px,
};
use kinu_ui::{
    CheckState, CheckboxGroup, CheckboxGroupItem, CheckboxGroupItemParts,
    CheckboxGroupListPresentation, CheckboxGroupPresentation, CheckboxKeyboardPolicy, ColorScheme,
};

use crate::ui::{
    components::{
        hover::{HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverTarget, nearest_enabled},
        motion::StrokeReveal,
        selection::{SelectionBackgrounds, SelectionRow, choice_label},
        tokens::{ThemeScheme, ControlSize, ComponentTheme},
    },
    icon::{Icon, IconName},
};

fn scheme(window: &Window, cx: &App) -> ThemeScheme {
    if ColorScheme::current(window, cx) == ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    }
}

fn local_bounds(
    bounds: Bounds<Pixels>,
    parent: Bounds<Pixels>,
    window: &Window,
) -> Option<Bounds<Pixels>> {
    let bounds = window.window_to_element(bounds)?;
    let parent = window.window_to_element(parent)?;
    Some(Bounds::new(
        point(bounds.left() - parent.left(), bounds.top() - parent.top()),
        bounds.size,
    ))
}

fn nearest(facts: &CheckboxGroupListPresentation) -> Option<ElementId> {
    if facts.focus_visible {
        return facts.focused_id.clone();
    }
    let pointer = facts.pointer_position?;
    let rows = facts.rows.iter().filter_map(|row| row.bounds.map(|bounds| HoverItem {
        id: row.id.clone(), bounds, enabled: row.enabled,
    })).collect::<Vec<_>>();
    nearest_enabled(pointer, &rows, HoverAxis::Vertical)
}

fn highlight(
    id: ElementId,
    target: Option<&ElementId>,
    facts: &CheckboxGroupListPresentation,
    tokens: ComponentTheme,
    focus: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state((id.clone(), "highlight-target"), cx, |_, _| {
        HoverMotion::new()
    });
    let target = target
        .and_then(|target| facts.rows.iter().find(|row| &row.id == target))
        .and_then(|row| {
            row.bounds.and_then(|bounds| {
                local_bounds(bounds, facts.bounds, window).map(|bounds| HoverItem {
                    id: row.id.clone(),
                    bounds,
                    enabled: true,
                })
            })
        });
    let snapshot = state.update(cx, |state, _| {
        if let Some(item) = target {
            let item = if focus {
                HoverItem {
                    bounds: Bounds::new(
                        item.bounds.origin - point(px(2.), px(2.)),
                        item.bounds.size + gpui::size(px(4.), px(4.)),
                    ),
                    ..item
                }
            } else {
                item
            };
            state.update(
                item.bounds.center(),
                [&item],
                HoverAxis::Vertical,
                HoverTarget::Containing,
            );
        } else {
            state.clear();
        }
        state.snapshot()
    });
    let colors = tokens.extras(scheme(window, cx));
    let radii = tokens.shape.radii(&tokens);
    let id = if focus {
        (id, SharedString::from(snapshot.session.to_string())).into()
    } else {
        id
    };
    let highlight = HoverHighlight::new(
        id,
        snapshot,
        if focus {
            gpui::transparent_black()
        } else {
            colors.hover()
        },
        px(if focus { radii.focus } else { radii.item }),
        tokens.motion.fast,
    )
    .initial_opacity(if focus { 1. } else { 0. });
    if focus {
        highlight.outline(px(1.), gpui::Hsla::from(colors.brand)).into_any_element()
    } else {
        highlight.into_any_element()
    }
}

/// Controlled checkbox rows with native keyboard, Field, and accessibility behavior.
pub fn checkbox_group_with_tokens<T: Clone + Eq + 'static>(
    id: impl Into<ElementId>,
    selected: Vec<T>,
    tokens: ComponentTheme,
) -> CheckboxGroup<T> {
    let id = id.into();
    let behind_id = id.clone();
    let above_id = id.clone();
    CheckboxGroup::new(id, selected)
        .keyboard_policy(CheckboxKeyboardPolicy::Extended)
        .w(px(288.))
        .max_w_full()
        .relative()
        .flex()
        .flex_col()
        .presentation(
            CheckboxGroupPresentation::new()
                .decorative_active_row(nearest)
                .behind({
                    let tokens = tokens.clone();
                    move |facts, window, cx| {
                        let colors = tokens.extras(scheme(window, cx));
                        let rows = facts
                            .rows
                            .iter()
                            .map(|row| SelectionRow {
                                bounds: row
                                    .bounds
                                    .and_then(|bounds| local_bounds(bounds, facts.bounds, window)),
                                selected: row.checked,
                            })
                            .collect();
                        div()
                            .absolute()
                            .inset_0()
                            .child(SelectionBackgrounds::new(
                                (behind_id.clone(), "selected"),
                                rows,
                                px(tokens.shape.radii(&tokens).merged),
                                colors.active(),
                                tokens.motion.moderate,
                                tokens.clone(),
                            ))
                            .child(highlight(
                                (behind_id.clone(), "hover").into(),
                                facts.decorative_active_id.as_ref(),
                                facts,
                                tokens.clone(),
                                false,
                                window,
                                cx,
                            ))
                            .into_any_element()
                    }
                })
                .above({
                    let tokens = tokens.clone();
                    move |facts, window, cx| {
                        highlight(
                            (above_id.clone(), "focus").into(),
                            facts.focused_id.as_ref().filter(|_| facts.focus_visible),
                            facts,
                            tokens.clone(),
                            true,
                            window,
                            cx,
                        )
                    }
                }),
        )
}

/// One whole-row checkbox; the square and check mark are decorative native-owned slots.
pub fn checkbox_item_with_tokens<T: Clone + Eq + 'static>(
    id: impl Into<ElementId>,
    value: T,
    label: impl Into<SharedString>,
    tokens: ComponentTheme,
) -> CheckboxGroupItem<T> {
    let label = label.into();
    CheckboxGroupItem::new(id, value)
        .accessibility_label(label.clone())
        .presentation({
            let tokens = tokens.clone();
            move |facts, window, cx| {
                let selected = facts.state == CheckState::Checked;
                let colors = tokens.extras(scheme(window, cx));
                let metrics = tokens.size.metrics(&tokens);
                let compact = tokens.size == ControlSize::Compact;
                let square = if compact { 14. } else { 16. };
                let radius = tokens.shape.checkbox_radius(tokens.size);
                let now = cx.background_executor().now();
                let reveal = window.use_keyed_state(
                    (facts.id.clone(), "checkbox-group-check"),
                    cx,
                    |_, _| StrokeReveal::new(0, selected, now, tokens.motion.curves),
                );
                let (progress, settled) = reveal.update(cx, |reveal, _| {
                    reveal.update_animations(
                        0,
                        selected,
                        false,
                        now,
            tokens.motion.animations.check_draw,
            tokens.motion.animations.check_retract,
        );
                    reveal.sample(now)
                });
                if !settled {
                    window.request_animation_frame();
                }
                let active_border = gpui::Hsla::from(colors.radio_border);
                let square = div()
                    .id("square")
                    .relative()
                    .flex_shrink_0()
                    .size(px(square))
                    .border(px(1.5))
                    .rounded(px(radius))
                    .border_color(if selected {
                        gpui::transparent_black()
                    } else if facts.decorative_active {
                        active_border
                    } else {
                        gpui::Hsla::from(colors.border)
                    })
                    .transition(StyleTransition::colors(tokens.motion.fast.entering()))
                    .child(
                        div()
                            .absolute()
                            .top(px(-2.5))
                            .left(px(-2.5))
                            .size(px(square + 2.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(IconName::CheckboxGroupCheck)
                                    .size(square + 2.)
                                    .text_color(gpui::Hsla::from(colors.foreground))
                                    .stroke_progress(progress),
                            ),
                    );
                let style = StyleRefinement::default()
                    .relative()
                    .flex()
                    .items_center()
                    .min_h(px(metrics.control_height))
                    .py(px(if compact { 8. } else { 12. }))
                    .px(px(metrics.horizontal_padding))
                    .gap(px(metrics.gap))
                    .rounded(px(tokens.shape.radii(&tokens).item))
                    .font_family(tokens.typography.family.clone());
                let style = if facts.disabled {
                    style.opacity(0.5)
                } else {
                    style
                };
                CheckboxGroupItemParts {
                    style,
                    content: div()
                        .flex()
                        .items_center()
                        .gap(px(metrics.gap))
                        .w_full()
                        .min_w_0()
                        .child(square)
                        .child(choice_label(
                            label.clone(),
                            selected,
                            facts.decorative_active,
                            tokens.clone(),
                            window,
                            cx,
                        ))
                        .into_any_element(),
                }
            }
        })
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn checkbox_group<T: Clone + Eq + 'static>(
    id: impl Into<ElementId>,
    selected: Vec<T>,
    cx: &App,
) -> CheckboxGroup<T> {
    checkbox_group_with_tokens(id, selected, ComponentTheme::current(cx))
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn checkbox_item<T: Clone + Eq + 'static>(
    id: impl Into<ElementId>,
    value: T,
    label: impl Into<SharedString>,
    cx: &App,
) -> CheckboxGroupItem<T> {
    checkbox_item_with_tokens(id, value, label, ComponentTheme::current(cx))
}
