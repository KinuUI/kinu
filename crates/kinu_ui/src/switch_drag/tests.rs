use super::*;
use crate::{Field, FieldLabel, FieldState, Fieldset, Switch};
use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext, div, point};
use std::{cell::RefCell, rc::Rc};
struct Harness {
    checked: bool,
    disabled: bool,
    read_only: bool,
    fieldset_disabled: bool,
    reject: bool,
    visible: bool,
    requests: Vec<bool>,
    events: Rc<RefCell<Vec<SwitchDragEvent>>>,
    field: Rc<RefCell<Option<FieldState>>>,
    focus: FocusHandle,
}
impl Harness {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            checked: false,
            disabled: false,
            read_only: false,
            fieldset_disabled: false,
            reject: false,
            visible: true,
            requests: Vec::new(),
            events: Rc::new(RefCell::new(Vec::new())),
            field: Rc::new(RefCell::new(None)),
            focus: cx.focus_handle(),
        }
    }
}
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let events = self.events.clone();
        let field = self.field.clone();
        let control = Switch::new("drag-switch", self.checked)
            .disabled(self.disabled)
            .read_only(self.read_only)
            .track_focus(&self.focus)
            .w(px(160.))
            .h(px(36.))
            .drag(SwitchDrag::new(
                px(if self.checked { 16. } else { 2. }),
                px(2.)..=px(12.),
                px(2.),
            ))
            .on_drag_change(move |event, _, _| events.borrow_mut().push(*event))
            .on_change(cx.listener(|this, next: &bool, _, cx| {
                this.requests.push(*next);
                if !this.reject {
                    this.checked = *next;
                }
                cx.notify();
            }))
            .child("Switch");
        div().when(self.visible, |root| {
            root.child(
                Fieldset::new("disabled-scope")
                    .disabled(self.fieldset_disabled)
                    .child(
                        Field::new("notifications", control)
                            .label(FieldLabel::new("Notifications"))
                            .on_state_change(move |value, _, _| {
                                *field.borrow_mut() = Some(value.clone())
                            }),
                    ),
            )
        })
    }
}
fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.activate_window();
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}
fn pointer() -> Point<Pixels> {
    point(px(20.), px(38.))
}
fn moved(cx: &mut VisualTestContext, x: f32) {
    cx.simulate_mouse_move(
        point(px(x), px(38.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
}
#[gpui::test]
fn dead_zone_keeps_taps_clickable_and_a_drag_releases_exactly_once(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    draw(cx);
    cx.simulate_mouse_down(pointer(), MouseButton::Left, Modifiers::default());
    moved(cx, 21.);
    assert!(!view.read_with(cx, |v, _| {
        v.events
            .borrow()
            .iter()
            .any(|event| event.phase == SwitchDragPhase::Moved)
    }));
    cx.simulate_mouse_up(
        point(px(21.), px(38.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(view.read_with(cx, |v, _| v.requests.clone()), vec![true]);
    draw(cx);
    cx.simulate_mouse_down(pointer(), MouseButton::Left, Modifiers::default());
    moved(cx, -80.);
    cx.simulate_mouse_up(
        point(px(-80.), px(38.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(
        view.read_with(cx, |v, _| v.requests.clone()),
        vec![true, false]
    );
    assert_eq!(
        view.read_with(cx, |v, _| v
            .events
            .borrow()
            .iter()
            .rev()
            .find(|e| e.phase == SwitchDragPhase::Moved)
            .unwrap()
            .position),
        px(2.)
    );
}
#[gpui::test]
fn drag_inside_does_not_double_toggle_and_rejected_controlled_values_remain_owned(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    draw(cx);
    view.update(cx, |v, cx| {
        v.reject = true;
        cx.notify();
    });
    draw(cx);
    cx.simulate_mouse_down(pointer(), MouseButton::Left, Modifiers::default());
    moved(cx, 60.);
    cx.simulate_mouse_up(
        point(px(60.), px(38.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(view.read_with(cx, |v, _| v.requests.clone()), vec![true]);
    assert!(!view.read_with(cx, |v, _| v.checked));
    draw(cx);
    cx.simulate_key_press("space");
    assert_eq!(
        view.read_with(cx, |v, _| v.requests.clone()),
        vec![true, true]
    );
}
#[gpui::test]
fn disabled_readonly_and_fieldset_changes_cancel_a_held_drag(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    draw(cx);
    for mode in 0..3 {
        cx.simulate_mouse_down(pointer(), MouseButton::Left, Modifiers::default());
        moved(cx, 60.);
        view.update(cx, |v, cx| {
            match mode {
                0 => v.disabled = true,
                1 => v.read_only = true,
                _ => v.fieldset_disabled = true,
            };
            cx.notify();
        });
        draw(cx);
        cx.simulate_mouse_up(
            point(px(60.), px(38.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        assert!(view.read_with(cx, |v, _| v.requests.is_empty()));
        assert!(view.read_with(cx, |v, _| {
            v.events
                .borrow()
                .iter()
                .any(|e| e.phase == SwitchDragPhase::Cancelled)
        }));
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
        view.update(cx, |v, cx| {
            v.disabled = false;
            v.read_only = false;
            v.fieldset_disabled = false;
            cx.notify();
        });
        draw(cx);
    }
    cx.simulate_click(pointer(), Modifiers::default());
    assert!(view.read_with(cx, |v, _| v.checked));
}
#[gpui::test]
fn outside_drag_updates_field_dirty_and_the_next_field_label_click_works(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    draw(cx);
    cx.simulate_mouse_down(pointer(), MouseButton::Left, Modifiers::default());
    moved(cx, 200.);
    cx.simulate_mouse_up(
        point(px(200.), px(38.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.field.borrow().as_ref().unwrap().dirty));
    cx.simulate_click(point(px(20.), px(10.)), Modifiers::default());
    assert_eq!(
        view.read_with(cx, |v, _| v.requests.clone()),
        vec![true, false]
    );
}
#[gpui::test]
fn touch_tap_drag_and_cancel_have_distinct_commit_rules(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    draw(cx);
    let touch = |cx: &mut VisualTestContext, phase, position| {
        cx.simulate_event(TouchDragEvent {
            phase,
            start_position: pointer(),
            position,
        })
    };
    touch(cx, TouchPhase::Started, pointer());
    touch(cx, TouchPhase::Ended, pointer());
    assert_eq!(view.read_with(cx, |v, _| v.requests.clone()), vec![true]);
    draw(cx);
    touch(cx, TouchPhase::Started, pointer());
    touch(cx, TouchPhase::Moved, point(px(-100.), px(38.)));
    touch(cx, TouchPhase::Cancelled, point(px(-100.), px(38.)));
    assert_eq!(view.read_with(cx, |v, _| v.requests.clone()), vec![true]);
    draw(cx);
    touch(cx, TouchPhase::Started, pointer());
    touch(cx, TouchPhase::Moved, point(px(-100.), px(38.)));
    touch(cx, TouchPhase::Ended, point(px(-100.), px(38.)));
    assert_eq!(
        view.read_with(cx, |v, _| v.requests.clone()),
        vec![true, false]
    );
}
#[gpui::test]
fn window_blur_and_root_removal_cancel_without_a_change(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    draw(cx);
    cx.simulate_mouse_down(pointer(), MouseButton::Left, Modifiers::default());
    moved(cx, 60.);
    cx.deactivate_window();
    assert!(view.read_with(cx, |v, _| v.requests.is_empty()));
    cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
    draw(cx);
    cx.simulate_mouse_down(pointer(), MouseButton::Left, Modifiers::default());
    moved(cx, 60.);
    view.update(cx, |v, cx| {
        v.visible = false;
        cx.notify();
    });
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.requests.is_empty()));
    cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
}
#[gpui::test]
fn exact_dead_zone_is_a_drag_and_does_not_turn_into_a_click(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    draw(cx);
    cx.simulate_mouse_down(pointer(), MouseButton::Left, Modifiers::default());
    moved(cx, 22.);
    cx.simulate_mouse_up(
        point(px(22.), px(38.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert!(view.read_with(cx, |view, _| view.requests.is_empty()));
    assert!(view.read_with(cx, |view, _| {
        view.events
            .borrow()
            .iter()
            .any(|event| event.phase == SwitchDragPhase::Moved)
    }));
}
