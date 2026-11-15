use super::ColorPickerValue;
use gpui::{
    App, Bounds, Div, ElementId, Entity, FocusHandle, HitboxBehavior, HitboxId, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    Point, RenderOnce, Role, StatefulInteractiveElement, Styled, Subscription, Window, canvas, div,
    point, px,
};
use std::rc::Rc;

/// Accepted color and transient interaction facts for the saturation/value plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorPlaneFacts {
    /// Caller-accepted color; pending proposals never overwrite it.
    pub value: ColorPickerValue,
    /// Pointer position normalized to the plane's width and height, in 0..=1.
    pub hover_position: Option<Point<f32>>,
    /// Whether the primary pointer currently owns an active drag.
    pub dragging: bool,
    /// Whether keyboard-visible focus is on the plane.
    pub focused: bool,
}

/// Styles the plane without taking ownership of its focus, input or AX wiring.
/// The supplied Div has the default 256 by 156 logical-pixel extent. Native
/// behavior is attached to the returned Div after this callback completes.
pub type ColorPlanePresentation = Rc<dyn Fn(Div, &ColorPlaneFacts, &mut Window, &mut App) -> Div>;

type Change = Rc<dyn Fn(ColorPickerValue, &mut Window, &mut App)>;

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Nudge {
    saturation: f64,
    brightness: f64,
}
struct Bindings;
impl gpui::Global for Bindings {}
fn install_bindings(cx: &mut App) {
    if cx.has_global::<Bindings>() {
        return;
    }
    for (key, saturation, brightness) in [
        ("left", -1., 0.),
        ("right", 1., 0.),
        ("up", 0., 1.),
        ("down", 0., -1.),
    ] {
        for (prefix, step) in [("", 0.01), ("shift-", 0.1)] {
            cx.bind_keys([gpui::KeyBinding::new(
                &format!("{prefix}{key}"),
                Nudge {
                    saturation: saturation * step,
                    brightness: brightness * step,
                },
                Some("KinuColorPlane"),
            )]);
        }
    }
    cx.set_global(Bindings);
}

struct Runtime {
    focus: FocusHandle,
    value: ColorPickerValue,
    disabled: bool,
    hover_position: Option<Point<f32>>,
    dragging: bool,
    capture: Option<HitboxId>,
    change: Change,
    _subscriptions: Vec<Subscription>,
}

fn pointer_position(position: Point<Pixels>, bounds: Bounds<Pixels>) -> Point<f32> {
    point(
        ((position.x - bounds.left()) / bounds.size.width).clamp(0., 1.),
        ((position.y - bounds.top()) / bounds.size.height).clamp(0., 1.),
    )
}

fn finish_pointer(runtime: &Entity<Runtime>, window: &mut Window, cx: &mut App) {
    let capture = runtime.update(cx, |runtime, cx| {
        if runtime.dragging {
            runtime.dragging = false;
            cx.notify();
        }
        runtime.capture.take()
    });
    if capture.is_some() && window.captured_hitbox() == capture {
        window.release_pointer();
    }
    window.refresh();
}

fn propose_pointer(
    runtime: &Entity<Runtime>,
    position: Point<Pixels>,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let (value, change, disabled) = {
        let state = runtime.read(cx);
        (state.value, state.change.clone(), state.disabled)
    };
    if disabled {
        return;
    }
    let position = pointer_position(position, bounds);
    let next = value
        .with_hsv(
            value.hue(),
            f64::from(position.x),
            1. - f64::from(position.y),
        )
        .expect("A bounded pointer position produces valid HSV components");
    if next != value {
        change(next, window, cx);
    }
}

#[derive(IntoElement)]
pub(super) struct ColorPlane {
    id: ElementId,
    value: ColorPickerValue,
    disabled: bool,
    change: Change,
    presentation: Option<ColorPlanePresentation>,
}
impl ColorPlane {
    pub(super) fn new(
        id: ElementId,
        value: ColorPickerValue,
        disabled: bool,
        change: Change,
    ) -> Self {
        Self {
            id,
            value,
            disabled,
            change,
            presentation: None,
        }
    }
    pub(super) fn presentation(mut self, presentation: ColorPlanePresentation) -> Self {
        self.presentation = Some(presentation);
        self
    }
}
impl RenderOnce for ColorPlane {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        install_bindings(cx);
        let disabled = self.disabled || crate::fieldset::controls_disabled(window);
        let runtime = window.use_keyed_state(
            (self.id.clone(), "color-plane-runtime"),
            cx,
            |window, cx| {
                let focus = cx.focus_handle().tab_stop(true);
                let entered = cx.on_focus(&focus, window, |_: &mut Runtime, window, cx| {
                    window.refresh();
                    cx.notify();
                });
                let blurred = cx.on_blur(&focus, window, |state: &mut Runtime, window, cx| {
                    state.dragging = false;
                    if let Some(capture) = state.capture.take()
                        && window.captured_hitbox() == Some(capture)
                    {
                        window.release_pointer();
                    }
                    window.refresh();
                    cx.notify();
                });
                let released = cx.on_release_in(window, |state: &mut Runtime, window, _| {
                    if let Some(capture) = state.capture.take()
                        && window.captured_hitbox() == Some(capture)
                    {
                        window.release_pointer();
                    }
                });
                Runtime {
                    focus,
                    value: self.value,
                    disabled,
                    hover_position: None,
                    dragging: false,
                    capture: None,
                    change: self.change.clone(),
                    _subscriptions: vec![entered, blurred, released],
                }
            },
        );
        runtime.update(cx, |state, _| {
            state.value = self.value;
            state.change = self.change;
            state.disabled = disabled;
            if disabled {
                state.dragging = false;
                state.hover_position = None;
                if let Some(capture) = state.capture.take()
                    && window.captured_hitbox() == Some(capture)
                {
                    window.release_pointer();
                }
            }
        });
        let focus = runtime.read(cx).focus.clone();
        let facts = {
            let state = runtime.read(cx);
            ColorPlaneFacts {
                value: state.value,
                hover_position: state.hover_position,
                dragging: state.dragging,
                focused: !disabled && focus.is_focused(window) && window.last_input_was_keyboard(),
            }
        };
        let mut element = div().relative().w(px(256.)).h(px(156.));
        if let Some(presentation) = self.presentation {
            element = presentation(element, &facts, window, cx);
        }
        let mut element = element
            .id(self.id)
            .role(Role::Application)
            .aria_label("Saturation and brightness")
            .aria_description(format!(
                "Saturation {:.0}%, brightness {:.0}%",
                self.value.saturation() * 100.,
                self.value.value() * 100.,
            ))
            .aria_disabled(disabled);
        if !disabled {
            let key_runtime = runtime.clone();
            let key_focus = focus.clone();
            element = element
                .track_focus(&focus)
                .key_context("KinuColorPlane")
                .on_action(move |action: &Nudge, window, cx| {
                    if !key_focus.is_focused(window) || key_runtime.read(cx).disabled {
                        cx.propagate();
                        return;
                    }
                    let (value, change) = {
                        let state = key_runtime.read(cx);
                        (state.value, state.change.clone())
                    };
                    let next = value
                        .with_hsv(
                            value.hue(),
                            (value.saturation() + action.saturation).clamp(0., 1.),
                            (value.value() + action.brightness).clamp(0., 1.),
                        )
                        .expect("Bounded keyboard nudges produce valid HSV components");
                    window.prevent_default();
                    cx.stop_propagation();
                    if next != value {
                        change(next, window, cx);
                    }
                });
        }
        element.child(
            canvas(
                move |bounds, window, _| {
                    let visual = window.element_to_window(bounds);
                    let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                    (visual, hitbox.id)
                },
                move |_, (bounds, hitbox_id), window, _| {
                    if disabled
                        || !f32::from(bounds.size.width).is_finite()
                        || !f32::from(bounds.size.height).is_finite()
                        || bounds.size.width <= px(0.)
                        || bounds.size.height <= px(0.)
                    {
                        return;
                    }
                    let down = runtime.clone();
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                        if !phase.bubble()
                            || event.button != MouseButton::Left
                            || !hitbox_id.is_hovered(window)
                            || down.read(cx).disabled
                        {
                            return;
                        }
                        let focus = down.read(cx).focus.clone();
                        window.focus(&focus, cx);
                        down.update(cx, |state, cx| {
                            state.dragging = true;
                            state.capture = Some(hitbox_id);
                            state.hover_position = Some(pointer_position(event.position, bounds));
                            cx.notify();
                        });
                        window.capture_pointer(hitbox_id);
                        window.prevent_default();
                        cx.stop_propagation();
                        propose_pointer(&down, event.position, bounds, window, cx);
                        window.refresh();
                    });
                    let moving = runtime.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if !phase.capture() || moving.read(cx).disabled {
                            return;
                        }
                        let dragging = moving.read(cx).dragging;
                        if dragging && event.pressed_button != Some(MouseButton::Left) {
                            finish_pointer(&moving, window, cx);
                            return;
                        }
                        let hover = (hitbox_id.is_hovered(window)
                            && bounds.contains(&event.position))
                        .then(|| pointer_position(event.position, bounds));
                        let changed = moving.update(cx, |state, cx| {
                            if state.hover_position == hover {
                                return false;
                            }
                            state.hover_position = hover;
                            cx.notify();
                            true
                        });
                        if dragging {
                            propose_pointer(&moving, event.position, bounds, window, cx);
                            cx.stop_propagation();
                        }
                        if changed {
                            window.refresh();
                        }
                    });
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase.capture()
                            && event.button == MouseButton::Left
                            && runtime.read(cx).dragging
                        {
                            finish_pointer(&runtime, window, cx);
                            cx.stop_propagation();
                        }
                    });
                },
            )
            .size_full(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{draw, key};
    use gpui::{Context, Modifiers, PlatformInput, Render, TestAppContext, size};
    use std::cell::Cell;

    struct Fixture {
        value: ColorPickerValue,
        requests: Vec<ColorPickerValue>,
        accept: bool,
        disabled: bool,
        fieldset_disabled: bool,
        factor: Point<f32>,
        bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
        facts: Rc<Cell<Option<ColorPlaneFacts>>>,
    }
    fn fixture() -> Fixture {
        Fixture {
            value: ColorPickerValue::try_new(210., 0.25, 0.75, 0.6).unwrap(),
            requests: Vec::new(),
            accept: true,
            disabled: false,
            fieldset_disabled: false,
            factor: point(1., 1.),
            bounds: Rc::new(Cell::new(None)),
            facts: Rc::new(Cell::new(None)),
        }
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let changed = cx.listener(|this, value: &ColorPickerValue, _, cx| {
                this.requests.push(*value);
                if this.accept {
                    this.value = *value;
                }
                cx.notify();
            });
            let bounds = self.bounds.clone();
            let facts = self.facts.clone();
            let plane = ColorPlane::new(
                "plane".into(),
                self.value,
                self.disabled,
                Rc::new(move |value, window, cx| changed(&value, window, cx)),
            )
            .presentation(Rc::new(move |root, state, _, _| {
                facts.set(Some(*state));
                let measured = bounds.clone();
                root.w(px(200.))
                    .h(px(100.))
                    .on_prepainted(move |bounds, window, _| {
                        measured.set(Some(window.element_to_window(bounds)));
                    })
            }));
            div().w(px(500.)).h(px(300.)).p(px(60.)).child(
                crate::Fieldset::new("plane-fieldset")
                    .disabled(self.fieldset_disabled)
                    .child(
                        div()
                            .w(px(200.))
                            .h(px(100.))
                            .scale_x(self.factor.x)
                            .scale_y(self.factor.y)
                            .child(plane),
                    ),
            )
        }
    }
    fn plane_bounds(view: &Entity<Fixture>, cx: &mut gpui::VisualTestContext) -> Bounds<Pixels> {
        cx.update(|_, cx| view.read(cx).bounds.get().expect("Plane prepaint bounds"))
    }
    fn assert_sv(value: ColorPickerValue, saturation: f64, brightness: f64) {
        assert!((value.saturation() - saturation).abs() < 0.00001);
        assert!((value.value() - brightness).abs() < 0.00001);
        assert_eq!(value.hue(), 210.);
        assert_eq!(value.alpha(), 0.6);
    }

    #[gpui::test]
    fn pointer_press_clamps_captured_drag_and_releases_before_redraw(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| fixture());
        draw(cx);
        let bounds = plane_bounds(&view, cx);
        let start = point(bounds.left() + bounds.size.width * 0.25, bounds.center().y);
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| {
            assert_sv(view.read(cx).value, 0.25, 0.5);
            assert!(window.captured_hitbox().is_some());
            let outside = point(bounds.right() + px(80.), bounds.top() - px(50.));
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position: outside,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::default(),
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    position: outside,
                    button: MouseButton::Left,
                    click_count: 1,
                    modifiers: Modifiers::default(),
                }),
                cx,
            );
        });
        draw(cx);
        cx.update(|window, cx| {
            assert_sv(view.read(cx).value, 1., 1.);
            assert!(window.captured_hitbox().is_none());
            assert!(!view.read(cx).facts.get().unwrap().dragging);
        });
        let requests = cx.update(|_, cx| view.read(cx).requests.len());
        cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).requests.len(), requests));
    }

    #[gpui::test]
    fn keyboard_nudges_are_owned_by_the_focused_plane_and_remain_controlled(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| fixture());
        draw(cx);
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        key(cx, "right");
        key(cx, "shift-up");
        draw(cx);
        cx.update(|_, cx| {
            assert_sv(view.read(cx).value, 0.26, 0.85);
            assert!(view.read(cx).facts.get().unwrap().focused);
        });
        view.update(cx, |this, cx| {
            this.accept = false;
            cx.notify();
        });
        draw(cx);
        key(cx, "shift-left");
        draw(cx);
        cx.update(|_, cx| {
            assert_sv(view.read(cx).value, 0.26, 0.85);
            assert_sv(*view.read(cx).requests.last().unwrap(), 0.16, 0.85);
        });
    }

    #[gpui::test]
    fn disabled_fieldset_and_mid_drag_disable_stop_proposals(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| fixture());
        draw(cx);
        let bounds = plane_bounds(&view, cx);
        cx.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::default());
        view.update(cx, |this, cx| {
            this.fieldset_disabled = true;
            cx.notify();
        });
        draw(cx);
        let requests = cx.update(|window, cx| {
            assert!(window.captured_hitbox().is_none());
            view.read(cx).requests.len()
        });
        cx.simulate_mouse_move(
            point(bounds.right(), bounds.top()),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.simulate_mouse_up(bounds.center(), MouseButton::Left, Modifiers::default());
        key(cx, "right");
        draw(cx);
        cx.update(|_, cx| assert_eq!(view.read(cx).requests.len(), requests));
        view.update(cx, |this, cx| {
            this.fieldset_disabled = false;
            this.disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).requests.len(), requests));
    }

    #[gpui::test]
    fn scaled_plane_uses_visual_window_coordinates(cx: &mut TestAppContext) {
        for factor in [point(1., 1.), point(1.25, 0.75)] {
            let (view, cx) = cx.add_window_view(|_, _| Fixture {
                factor,
                ..fixture()
            });
            draw(cx);
            let bounds = plane_bounds(&view, cx);
            assert_eq!(bounds.size, size(px(200. * factor.x), px(100. * factor.y)));
            let target = point(
                bounds.left() + bounds.size.width * 0.75,
                bounds.top() + bounds.size.height * 0.25,
            );
            cx.simulate_click(target, Modifiers::default());
            draw(cx);
            cx.update(|_, cx| assert_sv(view.read(cx).value, 0.75, 0.75));
        }
    }

    #[gpui::test]
    fn hovering_changes_cursor_facts_without_proposing_a_color(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| fixture());
        draw(cx);
        let bounds = plane_bounds(&view, cx);
        cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
        draw(cx);
        cx.update(|_, cx| {
            let this = view.read(cx);
            let facts = this.facts.get().unwrap();
            assert_eq!(facts.hover_position, Some(point(0.5, 0.5)));
            assert!(!facts.dragging);
            assert!(this.requests.is_empty());
        });
        cx.simulate_mouse_move(
            point(bounds.right() + px(10.), bounds.bottom() + px(10.)),
            None,
            Modifiers::default(),
        );
        draw(cx);
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).facts.get().unwrap().hover_position, None);
            assert!(view.read(cx).requests.is_empty());
        });
    }
    #[gpui::test]
    fn non_primary_press_is_ignored_and_rejected_pointer_value_is_not_painted(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| Fixture {
            accept: false,
            ..fixture()
        });
        draw(cx);
        let bounds = plane_bounds(&view, cx);
        cx.simulate_click(bounds.center(), Modifiers::default());
        draw(cx);
        cx.update(|_, cx| {
            let this = view.read(cx);
            assert_sv(this.value, 0.25, 0.75);
            assert_sv(this.facts.get().unwrap().value, 0.25, 0.75);
            assert_sv(*this.requests.last().unwrap(), 0.5, 0.5);
        });
        let requests = cx.update(|_, cx| view.read(cx).requests.len());
        cx.simulate_mouse_down(bounds.center(), MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(bounds.center(), MouseButton::Right, Modifiers::default());
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).requests.len(), requests);
            assert!(window.captured_hitbox().is_none());
        });
    }
}
