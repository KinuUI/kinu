use super::*;
use crate::test_support::{draw, key};
use gpui::{AppContext, Render, TestAppContext, point, size};
use std::cell::{Cell, RefCell};

struct Fixture {
    value: SidebarState,
    accept: bool,
    changes: usize,
    side: SidebarSide,
    peek: SidebarPeek,
    actions: Rc<RefCell<Option<SidebarActions>>>,
    facts: Rc<Cell<Option<SidebarFacts>>>,
    nav_focus: FocusHandle,
    toggle_focus: FocusHandle,
    search_focus: FocusHandle,
    motion: bool,
    resizable: bool,
    mobile_focus: SidebarMobileFocus,
    decorated_trigger: bool,
    presented_rail: bool,
    presented_panel: bool,
    rail_width: Pixels,
    rail_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let saved = self.actions.clone();
        let decorated_trigger = self.decorated_trigger;
        let presented_rail = self.presented_rail;
        let presented_panel = self.presented_panel;
        let rail_bounds = self.rail_bounds.clone();
        let facts = self.facts.clone();
        let nav_focus = self.nav_focus.clone();
        let toggle_focus = self.toggle_focus.clone();
        let search_focus = self.search_focus.clone();
        let appearance = SidebarAppearance {
            desktop_motion: self.motion.then(|| SidebarMotion {
                enter: gpui::Animation::new(Duration::from_millis(200)),
                exit: gpui::Animation::new(Duration::from_millis(200)),
            }),
            ..Default::default()
        };
        Sidebar::new("sidebar", self.value)
            .side(self.side)
            .resizable(self.resizable)
            .panel_presentation(move |_, _, content, _, _| {
                if presented_panel {
                    div()
                        .size_full()
                        .p(px(8.))
                        .child(content)
                        .into_any_element()
                } else {
                    content
                }
            })
            .rail_width(self.rail_width)
            .mobile_focus(self.mobile_focus)
            .appearance(appearance)
            .peek(self.peek)
            .shortcut(SidebarShortcut::Bracket)
            .rail_presentation(move |_, rail, _, _| {
                if presented_rail {
                    crate::Tooltip::new("rail-help", false)
                        .description("Rail help")
                        .passive_trigger(
                            div()
                                .id("rail-help-anchor")
                                .size_full()
                                .on_prepainted(move |bounds, window, _| {
                                    rail_bounds.set(Some(window.element_to_window(bounds)))
                                })
                                .child(rail),
                        )
                        .content(div().child("Rail help"))
                        .size_full()
                        .into_any_element()
                } else {
                    rail
                }
            })
            .on_change(cx.listener(|this, change: &SidebarChange, _, cx| {
                this.changes += 1;
                if this.accept {
                    this.value = change.state;
                }
                cx.notify();
            }))
            .sidebar(move |current, actions, _, _| {
                let mut nav = crate::Button::new("nav")
                    .track_focus(&nav_focus)
                    .accessibility_label("Navigation")
                    .bg(gpui::rgb(0xff0000))
                    .w_full()
                    .h(px(32.))
                    .expanded(if current.mobile {
                        current.state.mobile_open
                    } else {
                        current.state.open
                    })
                    .child("Navigation");
                nav.control.element = nav.control.element.aria_controls(actions.controls_id());
                nav.on_click(move |_, window, cx| actions.close(window, cx))
            })
            .main(move |current, actions, _, _| {
                facts.set(Some(*current));
                *saved.borrow_mut() = Some(actions.clone());
                let mut trigger = crate::Button::new("toggle")
                    .track_focus(&toggle_focus)
                    .accessibility_label("Toggle sidebar from main")
                    .w_full()
                    .h(px(32.))
                    .child("Toggle sidebar");
                trigger.control.element =
                    trigger.control.element.aria_controls(actions.controls_id());
                let activate = actions.clone();
                trigger = trigger.on_click(move |_, window, cx| activate.toggle(window, cx));
                let trigger = if decorated_trigger {
                    crate::Tooltip::new("toggle-help", false)
                        .description("Toggle help")
                        .trigger(actions.decorate_trigger(trigger))
                        .content(div().child("Toggle help"))
                        .into_any_element()
                } else {
                    trigger.into_any_element()
                };
                div().flex().flex_col().size_full().child(trigger).child(
                    crate::Input::new("search", "")
                        .track_focus(&search_focus)
                        .w_full()
                        .h(px(32.)),
                )
            })
    }
}
impl Fixture {
    fn new(cx: &mut Context<Self>) -> Self {
        Fixture {
            value: SidebarState {
                open: true,
                mobile_open: false,
                width: px(200.),
            },
            accept: true,
            changes: 0,
            side: SidebarSide::Left,
            peek: SidebarPeek::None,
            actions: Rc::new(RefCell::new(None)),
            facts: Rc::new(Cell::new(None)),
            nav_focus: cx.focus_handle(),
            toggle_focus: cx.focus_handle(),
            search_focus: cx.focus_handle(),
            motion: false,
            resizable: true,
            mobile_focus: SidebarMobileFocus::FirstControl,
            decorated_trigger: false,
            presented_rail: false,
            presented_panel: false,
            rail_width: px(8.),
            rail_bounds: Rc::new(Cell::new(None)),
        }
    }
}
fn fixture(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut gpui::VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(cx));
    cx.simulate_resize(size(px(1000.), px(240.)));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (view, cx)
}
fn invoke(
    view: &Entity<Fixture>,
    cx: &mut gpui::VisualTestContext,
    action: impl FnOnce(SidebarActions, &mut Window, &mut App),
) {
    let actions = view.read_with(cx, |v, _| {
        v.actions.borrow().clone().expect("Rendered main slot")
    });
    cx.update(|window, cx| action(actions, window, cx));
    draw(cx);
}
#[gpui::test]
fn rejected_sidebar_changes_never_replace_controlled_values(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |v, cx| {
        v.accept = false;
        cx.notify();
    });
    draw(cx);
    invoke(&view, cx, |actions, window, cx| actions.toggle(window, cx));
    assert!(view.read_with(cx, |v, _| v.value.open));
    assert_eq!(view.read_with(cx, |v, _| v.changes), 1);
    view.update(cx, |v, cx| {
        v.accept = true;
        cx.notify();
    });
    draw(cx);
    invoke(&view, cx, |actions, window, cx| actions.close(window, cx));
    assert!(!view.read_with(cx, |v, _| v.value.open));
}
#[gpui::test]
fn narrow_toggle_only_changes_mobile_visibility(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    cx.simulate_resize(size(px(600.), px(240.)));
    draw(cx);
    invoke(&view, cx, |actions, window, cx| actions.toggle(window, cx));
    assert_eq!(
        view.read_with(cx, |v, _| (v.value.open, v.value.mobile_open)),
        (true, true)
    );
    invoke(&view, cx, |actions, window, cx| actions.close(window, cx));
    assert_eq!(
        view.read_with(cx, |v, _| (v.value.open, v.value.mobile_open)),
        (true, false)
    );
}
#[gpui::test]
fn pixel_resize_actions_clamp_without_changing_visibility(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    invoke(&view, cx, |actions, window, cx| {
        actions.set_width(px(900.), window, cx)
    });
    assert_eq!(view.read_with(cx, |v, _| v.value.width), px(360.));
    invoke(&view, cx, |actions, window, cx| {
        actions.set_width(px(1.), window, cx)
    });
    assert_eq!(view.read_with(cx, |v, _| v.value.width), px(160.));
    assert!(view.read_with(cx, |v, _| v.value.open));
}
#[gpui::test]
fn rail_keyboard_resizing_and_toggle_share_the_controlled_owner(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    cx.simulate_event(gpui::MouseDownEvent {
        position: point(px(200.), px(100.)),
        button: MouseButton::Left,
        ..Default::default()
    });
    cx.simulate_event(gpui::MouseUpEvent {
        position: point(px(200.), px(100.)),
        button: MouseButton::Left,
        ..Default::default()
    });
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.value.open));
    invoke(&view, cx, |actions, window, cx| actions.open(window, cx));
    cx.simulate_event(gpui::MouseDownEvent {
        position: point(px(200.), px(100.)),
        button: MouseButton::Left,
        ..Default::default()
    });
    cx.simulate_event(gpui::MouseMoveEvent {
        position: point(px(210.), px(100.)),
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    });
    cx.simulate_event(gpui::MouseUpEvent {
        position: point(px(210.), px(100.)),
        button: MouseButton::Left,
        ..Default::default()
    });
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value.width), px(210.));
    key(cx, "right");
    assert_eq!(view.read_with(cx, |v, _| v.value.width), px(218.));
}

fn press_rail(cx: &mut gpui::VisualTestContext, x: f32) {
    cx.simulate_event(gpui::MouseDownEvent {
        position: point(px(x), px(100.)),
        button: MouseButton::Left,
        ..Default::default()
    });
}
fn move_rail(cx: &mut gpui::VisualTestContext, x: f32) {
    cx.simulate_event(gpui::MouseMoveEvent {
        position: point(px(x), px(100.)),
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    });
    draw(cx);
}
fn release_rail(cx: &mut gpui::VisualTestContext, x: f32) {
    cx.simulate_event(gpui::MouseUpEvent {
        position: point(px(x), px(100.)),
        button: MouseButton::Left,
        ..Default::default()
    });
    draw(cx);
}
#[gpui::test]
fn rail_separates_three_pixel_click_from_four_pixel_resize(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    press_rail(cx, 200.);
    move_rail(cx, 203.);
    release_rail(cx, 203.);
    assert!(!view.read_with(cx, |v, _| v.value.open));
    invoke(&view, cx, |actions, window, cx| actions.open(window, cx));
    press_rail(cx, 200.);
    move_rail(cx, 204.);
    release_rail(cx, 204.);
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        SidebarState {
            open: true,
            mobile_open: false,
            width: px(204.)
        }
    );
}
#[gpui::test]
fn collapse_preview_keeps_capture_and_dragging_back_recovers_the_panel(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    press_rail(cx, 200.);
    move_rail(cx, 103.);
    assert!(view.read_with(cx, |v, _| v.facts.get().expect("Facts").collapsed));
    assert!(
        view.read_with(cx, |v, _| v.value.open),
        "Preview must not commit collapsed state before release"
    );
    cx.update(|window, _| {
        assert!(
            window.captured_hitbox().is_some(),
            "Collapsed preview must keep the same gesture alive"
        )
    });
    move_rail(cx, 180.);
    assert!(!view.read_with(cx, |v, _| v.facts.get().expect("Facts").collapsed));
    release_rail(cx, 180.);
    assert_eq!(view.read_with(cx, |v, _| v.value.width), px(180.));
    assert!(view.read_with(cx, |v, _| v.value.open));
    cx.update(|window, _| assert_eq!(window.captured_hitbox(), None));
}
#[gpui::test]
fn lost_capture_is_not_a_collapse_click(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    press_rail(cx, 200.);
    cx.update(|window, _| window.release_pointer());
    release_rail(cx, 200.);
    assert!(view.read_with(cx, |v, _| v.value.open));
    assert_eq!(view.read_with(cx, |v, _| v.changes), 0);
}
#[gpui::test]
fn right_rail_mirrors_pointer_delta(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |v, cx| {
        v.side = SidebarSide::Right;
        cx.notify();
    });
    draw(cx);
    press_rail(cx, 800.);
    move_rail(cx, 760.);
    release_rail(cx, 760.);
    assert_eq!(view.read_with(cx, |v, _| v.value.width), px(240.));
    assert!(view.read_with(cx, |v, _| v.value.open));
}
#[gpui::test]
fn bare_brackets_do_not_toggle_a_sidebar_while_its_input_is_focused(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    let focus = view.read_with(cx, |v, _| v.search_focus.clone());
    cx.update(|window, cx| focus.focus(window, cx));
    draw(cx);
    key(cx, "[");
    assert!(view.read_with(cx, |v, _| v.value.open));
    assert_eq!(view.read_with(cx, |v, _| v.changes), 0);
}
#[gpui::test]
fn desktop_hiding_restores_focus_to_the_control_that_opened_it(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    invoke(&view, cx, |actions, window, cx| actions.close(window, cx));
    let toggle = view.read_with(cx, |v, _| v.toggle_focus.clone());
    cx.update(|window, cx| toggle.focus(window, cx));
    draw(cx);
    invoke(&view, cx, |actions, window, cx| actions.open(window, cx));
    let nav = view.read_with(cx, |v, _| v.nav_focus.clone());
    cx.update(|window, cx| nav.focus(window, cx));
    draw(cx);
    invoke(&view, cx, |actions, window, cx| actions.close(window, cx));
    cx.update(|window, _| assert!(toggle.is_focused(window)));
}
#[gpui::test]
fn mobile_escape_restores_focus_without_collapsing_the_desktop_preference(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    cx.simulate_resize(size(px(600.), px(240.)));
    draw(cx);
    let toggle = view.read_with(cx, |v, _| v.toggle_focus.clone());
    cx.update(|window, cx| toggle.focus(window, cx));
    draw(cx);
    invoke(&view, cx, |actions, window, cx| actions.open(window, cx));
    cx.run_until_parked();
    draw(cx);
    key(cx, "escape");
    cx.run_until_parked();
    draw(cx);
    assert_eq!(
        view.read_with(cx, |v, _| (v.value.open, v.value.mobile_open)),
        (true, false)
    );
    cx.update(|window, _| assert!(toggle.is_focused(window)));
}
fn ax_has_label(window: &Window, label: &str) -> bool {
    let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
        &window.debug_a11y_tree_json().expect("Active AX tree"),
    )
    .expect("Valid AX tree JSON");
    tree["nodes"]
        .as_object()
        .expect("AX nodes")
        .values()
        .any(|node| node["aria"]["label"].as_str() == Some(label))
}
#[gpui::test]
fn exiting_panel_retains_drawing_but_drops_accessibility_and_reopening_interrupts_exit(
    cx: &mut TestAppContext,
) {
    let (view, cx) = fixture(cx);
    view.update(cx, |v, cx| {
        v.motion = true;
        cx.notify();
    });
    cx.update(|window, _| window.simulate_a11y_activation().expect("Activate AX"));
    draw(cx);
    cx.update(|window, _| assert!(ax_has_label(window, "Navigation")));
    invoke(&view, cx, |actions, window, cx| actions.close(window, cx));
    cx.update(|window, _| {
        assert!(
            !ax_has_label(window, "Navigation"),
            "Draw-only closing content must not publish live AX nodes"
        );
        assert!(
            !ax_has_label(window, "Sidebar"),
            "The closing navigation landmark itself must also be AX-inert"
        );
        assert!(
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.background.as_solid() == Some(gpui::rgb(0xff0000).into())),
            "The closing panel must still be drawn while its native presentation is in flight"
        );
    });
    let closing_width = view.read_with(cx, |v, _| v.facts.get().unwrap().visible_width);
    assert!(closing_width > px(0.) && closing_width <= px(200.));
    invoke(&view, cx, |actions, window, cx| actions.open(window, cx));
    cx.update(|window, _| assert!(ax_has_label(window, "Navigation")));
    let reopened = view.read_with(cx, |v, _| v.facts.get().unwrap().visible_width);
    assert!(
        reopened > px(0.),
        "A rapid reopen must retarget from visible width instead of restarting offscreen"
    );
}

struct NestedFixture {
    inner_side: SidebarSide,
    outer: SidebarState,
    inner: SidebarState,
    outer_changes: usize,
    inner_changes: usize,
    inner_focus: FocusHandle,
    outside_focus: FocusHandle,
}
impl Render for NestedFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let inner = self.inner;
        let inner_side = self.inner_side;
        let inner_focus = self.inner_focus.clone();
        let inner_change = cx.listener(|this, change: &SidebarChange, _, cx| {
            this.inner = change.state;
            this.inner_changes += 1;
            cx.notify();
        });
        let outer_change = cx.listener(|this, change: &SidebarChange, _, cx| {
            this.outer = change.state;
            this.outer_changes += 1;
            cx.notify();
        });
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                crate::Button::new("outside")
                    .track_focus(&self.outside_focus)
                    .w_full()
                    .h(px(32.))
                    .child("Outside both scopes"),
            )
            .child(
                Sidebar::new("outer", self.outer)
                    .h(px(200.))
                    .shortcut(SidebarShortcut::Bracket)
                    .on_change(outer_change)
                    .sidebar(|_, _, _, _| div().child("Outer navigation"))
                    .main(move |_, _, _, _| {
                        Sidebar::new("inner", inner)
                            .side(inner_side)
                            .shortcut(SidebarShortcut::Bracket)
                            .on_change(inner_change)
                            .sidebar(|_, _, _, _| div().child("Inner navigation"))
                            .main(move |_, _, _, _| {
                                crate::Button::new("inner-button")
                                    .track_focus(&inner_focus)
                                    .w_full()
                                    .h(px(32.))
                                    .child("Inner focus")
                            })
                    }),
            )
    }
}
fn nested_fixture(
    cx: &mut TestAppContext,
    inner_side: SidebarSide,
) -> (Entity<NestedFixture>, &mut gpui::VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| NestedFixture {
        inner_side,
        outer: SidebarState {
            open: true,
            mobile_open: false,
            width: px(200.),
        },
        inner: SidebarState {
            open: true,
            mobile_open: false,
            width: px(180.),
        },
        outer_changes: 0,
        inner_changes: 0,
        inner_focus: cx.focus_handle(),
        outside_focus: cx.focus_handle(),
    });
    cx.simulate_resize(size(px(1000.), px(320.)));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (view, cx)
}
#[gpui::test]
fn innermost_focused_sidebar_wins_and_outermost_answers_from_outside(cx: &mut TestAppContext) {
    let (view, cx) = nested_fixture(cx, SidebarSide::Left);
    let inner = view.read_with(cx, |v, _| v.inner_focus.clone());
    cx.update(|window, cx| inner.focus(window, cx));
    draw(cx);
    key(cx, "[");
    assert_eq!(
        view.read_with(cx, |v, _| (v.outer_changes, v.inner_changes)),
        (0, 1)
    );
    assert!(view.read_with(cx, |v, _| v.outer.open));
    assert!(!view.read_with(cx, |v, _| v.inner.open));
    let outside = view.read_with(cx, |v, _| v.outside_focus.clone());
    cx.update(|window, cx| outside.focus(window, cx));
    draw(cx);
    key(cx, "[");
    assert_eq!(
        view.read_with(cx, |v, _| (v.outer_changes, v.inner_changes)),
        (1, 1)
    );
    assert!(!view.read_with(cx, |v, _| v.outer.open));
}

fn advance(cx: &mut gpui::VisualTestContext, duration: Duration) {
    cx.run_until_parked();
    cx.executor().advance_clock(duration);
    cx.run_until_parked();
    draw(cx);
}
#[gpui::test]
fn hover_peek_obeys_intent_and_geometric_leave_delays_without_pinning(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |v, cx| {
        v.peek = SidebarPeek::Hover;
        cx.notify();
    });
    draw(cx);
    invoke(&view, cx, |actions, window, cx| actions.close(window, cx));
    let changes = view.read_with(cx, |v, _| v.changes);
    cx.simulate_mouse_move(point(px(6.), px(100.)), None, gpui::Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(149));
    assert!(!view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    advance(cx, Duration::from_millis(1));
    assert!(view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    cx.simulate_mouse_move(point(px(100.), px(100.)), None, gpui::Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(300));
    assert!(
        view.read_with(cx, |v, _| v.facts.get().unwrap().peeking),
        "Moving from strip into the real card must cancel dismissal"
    );
    cx.simulate_mouse_move(point(px(500.), px(100.)), None, gpui::Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(249));
    assert!(view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    advance(cx, Duration::from_millis(1));
    assert!(!view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    assert!(!view.read_with(cx, |v, _| v.value.open));
    assert_eq!(
        view.read_with(cx, |v, _| v.changes),
        changes,
        "Transient peek must not emit a pinned-state change"
    );
}
#[gpui::test]
fn click_peek_escape_and_outside_press_never_commit_open(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |v, cx| {
        v.peek = SidebarPeek::Click;
        cx.notify();
    });
    draw(cx);
    invoke(&view, cx, |actions, window, cx| actions.close(window, cx));
    let changes = view.read_with(cx, |v, _| v.changes);
    cx.simulate_click(point(px(6.), px(100.)), gpui::Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    key(cx, "escape");
    assert!(!view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    cx.simulate_click(point(px(6.), px(100.)), gpui::Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    cx.simulate_click(point(px(500.), px(100.)), gpui::Modifiers::default());
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    assert!(!view.read_with(cx, |v, _| v.value.open));
    assert_eq!(view.read_with(cx, |v, _| v.changes), changes);
}

#[gpui::test]
fn responsive_hide_does_not_leave_focus_on_an_unmounted_desktop_control(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    let nav = view.read_with(cx, |v, _| v.nav_focus.clone());
    cx.update(|window, cx| nav.focus(window, cx));
    draw(cx);
    cx.simulate_resize(size(px(600.), px(240.)));
    draw(cx);
    cx.update(|window, cx| {
        assert!(
            !nav.is_focused(window),
            "Viewport collapse must remove focus from the omitted desktop panel"
        );
        assert!(
            window.focused(cx).is_some(),
            "The containing native scope retains keyboard ownership"
        );
    });
    assert_eq!(
        view.read_with(cx, |v, _| (v.value.open, v.value.mobile_open)),
        (true, false)
    );
}
fn assert_controls_navigation(window: &Window, trigger_label: &str) {
    let json = window.debug_a11y_tree_json().expect("Active AX tree");
    let tree: gpui::private::serde_json::Value =
        gpui::private::serde_json::from_str(&json).expect("Valid AX JSON");
    let nodes = tree["nodes"].as_object().expect("AX nodes");
    let trigger = nodes
        .values()
        .find(|node| {
            node["aria"]["label"].as_str() == Some(trigger_label)
                && node["aria"]["role"].as_str() == Some("Button")
        })
        .expect("Caller-owned trigger");
    let panel = nodes
        .values()
        .find(|node| {
            node["aria"]["label"].as_str() == Some("Sidebar")
                && node["aria"]["role"].as_str() == Some("Navigation")
        })
        .expect("Named navigation landmark");
    assert_eq!(
        trigger["aria"]["controls"]
            .as_array()
            .expect("Resolved controls relation"),
        &vec![panel["accesskit_id"].clone()],
        "Trigger controls must resolve to the real current navigation node: {json}"
    );
}
#[gpui::test]
fn desktop_and_narrow_triggers_control_the_real_navigation_landmark(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    cx.update(|window, _| window.simulate_a11y_activation().expect("Activate AX"));
    draw(cx);
    cx.update(|window, _| assert_controls_navigation(window, "Toggle sidebar from main"));
    cx.simulate_resize(size(px(600.), px(240.)));
    draw(cx);
    invoke(&view, cx, |actions, window, cx| actions.open(window, cx));
    cx.update(|window, _| assert_controls_navigation(window, "Navigation"));
}

#[gpui::test]
fn nested_opposite_edges_keep_their_distinct_bracket_shortcuts(cx: &mut TestAppContext) {
    let (view, cx) = nested_fixture(cx, SidebarSide::Right);
    let inner = view.read_with(cx, |v, _| v.inner_focus.clone());
    cx.update(|window, cx| inner.focus(window, cx));
    draw(cx);
    key(cx, "[");
    assert_eq!(
        view.read_with(cx, |v, _| (v.outer_changes, v.inner_changes)),
        (1, 0),
        "The left ancestor's binding must not toggle a nested right sidebar"
    );
    key(cx, "]");
    assert_eq!(
        view.read_with(cx, |v, _| (v.outer_changes, v.inner_changes)),
        (1, 1)
    );
}

#[gpui::test]
fn fixed_width_rail_is_a_toggle_button_with_one_ax_and_pointer_activation(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    view.update(cx, |v, cx| {
        v.resizable = false;
        cx.notify();
    });
    cx.update(|window, _| window.simulate_a11y_activation().expect("Activate AX"));
    draw(cx);
    let json = cx.update(|window, _| window.debug_a11y_tree_json().expect("AX tree"));
    let tree: gpui::private::serde_json::Value =
        gpui::private::serde_json::from_str(&json).expect("Valid AX JSON");
    let rail = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|node| node["aria"]["label"].as_str() == Some("Toggle sidebar"))
        .expect("Fixed-width rail button");
    assert_eq!(rail["aria"]["role"].as_str(), Some("Button"));
    assert!(
        !tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .any(|node| node["aria"]["role"].as_str() == Some("Splitter")),
        "A fixed-width sidebar must not advertise resize semantics"
    );
    let id = gpui::accesskit::NodeId(rail["accesskit_id"].as_str().unwrap().parse().unwrap());
    cx.update(|window, cx| {
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action: gpui::accesskit::Action::Click,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node: id,
                data: None,
            },
            cx,
        )
    });
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.value.open));
    assert_eq!(view.read_with(cx, |v, _| v.changes), 1);
    invoke(&view, cx, |actions, window, cx| actions.open(window, cx));
    cx.simulate_click(point(px(200.), px(100.)), gpui::Modifiers::default());
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.value.open));
    assert_eq!(
        view.read_with(cx, |v, _| v.changes),
        3,
        "One AX click, one explicit reopen and one physical click must produce exactly three changes"
    );
}

fn mobile_initial_focus_contract(cx: &mut TestAppContext, policy: SidebarMobileFocus) {
    let (view, cx) = fixture(cx);
    view.update(cx, |v, cx| {
        v.mobile_focus = policy;
        cx.notify();
    });
    cx.simulate_resize(size(px(600.), px(240.)));
    draw(cx);
    let toggle = view.read_with(cx, |v, _| v.toggle_focus.clone());
    let nav = view.read_with(cx, |v, _| v.nav_focus.clone());
    cx.update(|window, cx| toggle.focus(window, cx));
    draw(cx);
    invoke(&view, cx, |actions, window, cx| actions.open(window, cx));
    cx.run_until_parked();
    draw(cx);
    let panel = view.read_with(cx, |v, cx| {
        v.actions
            .borrow()
            .as_ref()
            .unwrap()
            .state
            .upgrade()
            .unwrap()
            .read(cx)
            .panel_focus
            .clone()
    });
    cx.update(|window, _| match policy {
        SidebarMobileFocus::Panel => assert!(
            panel.is_focused(window),
            "Flow modal must focus its panel without selecting its first navigation item"
        ),
        SidebarMobileFocus::FirstControl => assert!(
            nav.is_focused(window),
            "Standard modal must preserve the existing first-control initial focus"
        ),
    });
    key(cx, "tab");
    cx.update(|window, _| {
        assert!(
            nav.is_focused(window),
            "Tab must remain inside the modal's only eligible navigation control"
        )
    });
    key(cx, "shift-tab");
    cx.update(|window, _| {
        assert!(
            nav.is_focused(window),
            "Reverse Tab must remain trapped; the panel itself is not a tab stop"
        )
    });
    key(cx, "escape");
    cx.run_until_parked();
    draw(cx);
    cx.update(|window, _| {
        assert!(
            toggle.is_focused(window),
            "Dismissal must restore the caller's trigger focus"
        )
    });
}
#[gpui::test]
fn flow_mobile_panel_focus_retains_tab_trap_and_trigger_restore(cx: &mut TestAppContext) {
    mobile_initial_focus_contract(cx, SidebarMobileFocus::Panel);
}
#[gpui::test]
fn standard_mobile_first_control_focus_retains_tab_trap_and_trigger_restore(
    cx: &mut TestAppContext,
) {
    mobile_initial_focus_contract(cx, SidebarMobileFocus::FirstControl);
}

struct TwinFixture {
    first: Entity<Fixture>,
    second: Entity<Fixture>,
}
impl Render for TwinFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .child(div().w(px(500.)).h_full().child(self.first.clone()))
            .child(div().w(px(500.)).h_full().child(self.second.clone()))
    }
}
#[gpui::test]
fn identical_local_ids_in_independent_views_have_distinct_resolved_ax_targets(
    cx: &mut TestAppContext,
) {
    let first = cx.new(Fixture::new);
    let second = cx.new(Fixture::new);
    let (_, cx) = cx.add_window_view(|_, _| TwinFixture {
        first: first.clone(),
        second: second.clone(),
    });
    cx.simulate_resize(size(px(1000.), px(240.)));
    cx.update(|window, _| {
        window.activate_window();
        window.simulate_a11y_activation().expect("Activate AX");
    });
    draw(cx);
    let first_id = first.read_with(cx, |v, _| {
        v.actions.borrow().as_ref().unwrap().controls_id()
    });
    let second_id = second.read_with(cx, |v, _| {
        v.actions.borrow().as_ref().unwrap().controls_id()
    });
    assert_ne!(
        first_id, second_id,
        "View-local ElementIds must not collide in the window-wide AX author-id namespace"
    );
    let json = cx.update(|window, _| window.debug_a11y_tree_json().expect("AX tree"));
    let tree: gpui::private::serde_json::Value =
        gpui::private::serde_json::from_str(&json).expect("Valid AX JSON");
    let nodes = tree["nodes"].as_object().unwrap();
    let mut panels = nodes
        .values()
        .filter(|node| {
            node["aria"]["role"].as_str() == Some("Navigation")
                && node["aria"]["label"].as_str() == Some("Sidebar")
        })
        .map(|node| node["accesskit_id"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    let mut controlled = nodes
        .values()
        .filter(|node| {
            node["aria"]["role"].as_str() == Some("Button")
                && node["aria"]["label"].as_str() == Some("Toggle sidebar from main")
        })
        .map(|node| {
            node["aria"]["controls"].as_array().unwrap()[0]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>();
    panels.sort();
    controlled.sort();
    assert_eq!(panels.len(), 2);
    assert_ne!(panels[0], panels[1]);
    assert_eq!(
        controlled, panels,
        "Each caller-owned trigger must control its own view's real navigation node"
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TestSurface {
    Outer,
    Panel,
    Main,
    Peek,
    Mobile,
}
type SurfaceLog = Rc<RefCell<Vec<(&'static str, &'static str, Option<TestSurface>)>>>;

#[derive(gpui::IntoElement)]
struct SurfaceProbe {
    area: &'static str,
    log: SurfaceLog,
}
impl gpui::RenderOnce for SurfaceProbe {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        self.log.borrow_mut().push((
            self.area,
            "layout",
            window.element_context::<TestSurface>().copied(),
        ));
        let area = self.area;
        let prepaint = self.log.clone();
        let paint = self.log;
        gpui::canvas(
            move |_, window, _| {
                prepaint.borrow_mut().push((
                    area,
                    "prepaint",
                    window.element_context::<TestSurface>().copied(),
                ));
            },
            move |_, _, window, _| {
                paint.borrow_mut().push((
                    area,
                    "paint",
                    window.element_context::<TestSurface>().copied(),
                ));
            },
        )
        .w_full()
        .h(px(32.))
    }
}
struct SurfaceFixture {
    value: SidebarState,
    presented: bool,
    cached_panel: Option<Entity<CachedPresentationBody>>,
    panel_kinds: Rc<RefCell<Vec<(SidebarPanelKind, bool, bool)>>>,
    presentation_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    content_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    main_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    log: SurfaceLog,
    actions: Rc<RefCell<Option<SidebarActions>>>,
}
impl Render for SurfaceFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cached_panel = self.cached_panel.clone();
        let panel = self.log.clone();
        let main = self.log.clone();
        let presented = self.presented;
        let presentation_log = self.log.clone();
        let panel_kinds = self.panel_kinds.clone();
        let presentation_bounds = self.presentation_bounds.clone();
        let content_bounds = self.content_bounds.clone();
        let main_bounds = self.main_bounds.clone();
        let actions = self.actions.clone();
        let sidebar =
            Sidebar::new("surface-owner", self.value)
                .peek(SidebarPeek::Click)
                .appearance(SidebarAppearance {
                    motion: Some(PopupMotion {
                        enter: gpui::Animation::new(Duration::from_secs(60)),
                        exit: gpui::Animation::new(Duration::from_secs(60)),
                        initial_opacity: 1.,
                        initial_scale: 1.,
                        enter_offset: px(0.),
                        exit_offset: px(0.),
                        origin: crate::popup::PopupTransformOrigin::Aligned,
                    }),
                    desktop_motion: Some(SidebarMotion {
                        enter: gpui::Animation::new(Duration::from_millis(200)),
                        exit: gpui::Animation::new(Duration::from_millis(200)),
                    }),
                    ..Default::default()
                })
                .on_change(cx.listener(|this, change: &SidebarChange, _, cx| {
                    this.value = change.state;
                    cx.notify();
                }))
                .main_context(TestSurface::Main)
                .sidebar(move |_, _, window, _| {
                    panel.borrow_mut().push((
                        "panel",
                        "slot",
                        window.element_context::<TestSurface>().copied(),
                    ));
                    div()
                        .w_full()
                        .child(SurfaceProbe {
                            area: "panel",
                            log: panel,
                        })
                        .children(cached_panel.map(|view| {
                            view.cached(StyleRefinement::default().w_full().h(px(32.)))
                        }))
                })
                .panel_context(TestSurface::Panel)
                .peek_context(TestSurface::Peek)
                .panel_presentation(move |kind, facts, content, window, _| {
                    if !presented {
                        return content;
                    }
                    panel_kinds
                        .borrow_mut()
                        .push((kind, facts.mobile, facts.peeking));
                    presentation_log.borrow_mut().push((
                        "presentation",
                        "slot",
                        window.element_context::<TestSurface>().copied(),
                    ));
                    div()
                        .size_full()
                        .p(px(if kind == SidebarPanelKind::Docked {
                            8.
                        } else {
                            0.
                        }))
                        .on_prepainted(move |bounds, window, _| {
                            presentation_bounds.set(Some(window.element_to_window(bounds)))
                        })
                        .child(
                            div()
                                .size_full()
                                .on_prepainted(move |bounds, window, _| {
                                    content_bounds.set(Some(window.element_to_window(bounds)))
                                })
                                .child(content)
                                .child(SurfaceProbe {
                                    area: "presentation",
                                    log: presentation_log,
                                }),
                        )
                        .into_any_element()
                })
                .main(move |_, current, window, _| {
                    *actions.borrow_mut() = Some(current);
                    main.borrow_mut().push((
                        "main",
                        "slot",
                        window.element_context::<TestSurface>().copied(),
                    ));
                    div()
                        .size_full()
                        .on_prepainted(move |bounds, window, _| {
                            main_bounds.set(Some(window.element_to_window(bounds)))
                        })
                        .child(SurfaceProbe {
                            area: "main",
                            log: main,
                        })
                })
                .w_full()
                .h(px(200.));
        let sidebar = if presented {
            sidebar.mobile_context(TestSurface::Mobile)
        } else {
            sidebar
        };
        gpui::ElementContextScope::new(
            TestSurface::Outer,
            div()
                .flex()
                .flex_col()
                .size_full()
                .child(sidebar)
                .child(SurfaceProbe {
                    area: "sibling",
                    log: self.log.clone(),
                }),
        )
    }
}
fn surface_fixture(
    cx: &mut TestAppContext,
) -> (Entity<SurfaceFixture>, &mut gpui::VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, _| SurfaceFixture {
        presented: false,
        cached_panel: None,
        panel_kinds: Rc::new(RefCell::new(Vec::new())),
        presentation_bounds: Rc::new(Cell::new(None)),
        content_bounds: Rc::new(Cell::new(None)),
        main_bounds: Rc::new(Cell::new(None)),
        value: SidebarState {
            open: true,
            mobile_open: false,
            width: px(200.),
        },
        log: Rc::new(RefCell::new(Vec::new())),
        actions: Rc::new(RefCell::new(None)),
    });
    cx.simulate_resize(size(px(1000.), px(300.)));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (view, cx)
}
fn surface_values(
    view: &Entity<SurfaceFixture>,
    cx: &gpui::VisualTestContext,
    area: &'static str,
) -> Vec<(&'static str, Option<TestSurface>)> {
    view.read_with(cx, |view, _| {
        view.log
            .borrow()
            .iter()
            .filter(|(name, _, _)| *name == area)
            .map(|(_, phase, value)| (*phase, *value))
            .collect()
    })
}
fn assert_surface_phases(
    values: &[(&'static str, Option<TestSurface>)],
    expected: TestSurface,
    slot: bool,
) {
    for phase in ["layout", "prepaint", "paint"] {
        assert!(
            values.contains(&(phase, Some(expected))),
            "Missing {phase} context {expected:?}: {values:?}"
        );
    }
    if slot {
        assert!(values.contains(&("slot", Some(expected))));
    }
    assert!(
        values.iter().all(|(_, value)| *value == Some(expected)),
        "Context leaked or changed: {values:?}"
    );
}
#[gpui::test]
fn sidebar_typed_contexts_cover_slot_layout_prepaint_paint_without_sibling_leaks(
    cx: &mut TestAppContext,
) {
    let (view, cx) = surface_fixture(cx);
    assert_surface_phases(
        &surface_values(&view, cx, "panel"),
        TestSurface::Panel,
        true,
    );
    assert_surface_phases(&surface_values(&view, cx, "main"), TestSurface::Main, true);
    assert_surface_phases(
        &surface_values(&view, cx, "sibling"),
        TestSurface::Outer,
        false,
    );
    cx.update(|window, _| {
        assert!(
            window.element_context::<TestSurface>().is_none(),
            "The owner must restore ambient context"
        )
    });
}
#[gpui::test]
fn sidebar_panel_context_survives_narrow_modal_deferred_drawing(cx: &mut TestAppContext) {
    let (view, cx) = surface_fixture(cx);
    cx.simulate_resize(size(px(600.), px(300.)));
    view.update(cx, |view, cx| {
        view.log.borrow_mut().clear();
        view.value.mobile_open = true;
        cx.notify();
    });
    draw(cx);
    assert_surface_phases(
        &surface_values(&view, cx, "panel"),
        TestSurface::Panel,
        true,
    );
    assert_surface_phases(&surface_values(&view, cx, "main"), TestSurface::Main, true);
    assert_surface_phases(
        &surface_values(&view, cx, "sibling"),
        TestSurface::Outer,
        false,
    );
}
#[gpui::test]
fn sidebar_peek_context_is_retained_during_exit_and_pinning_handoff(cx: &mut TestAppContext) {
    let (view, cx) = surface_fixture(cx);
    // The component uses std::time::Instant. Explicitly settle the closed column
    // rather than treating the executor's virtual timer as the animation clock.
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |view, cx| {
        view.value.open = false;
        cx.notify();
    });
    draw(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    cx.simulate_click(point(px(6.), px(100.)), gpui::Modifiers::default());
    draw(cx);
    let actions = view.read_with(cx, |view, _| view.actions.borrow().clone().unwrap());
    let runtime = actions.state.upgrade().unwrap();
    assert!(
        cx.update(|_, cx| runtime.read(cx).peeking),
        "open-peek phase must actually open the card"
    );
    view.update(cx, |view, cx| {
        view.log.borrow_mut().clear();
        cx.notify();
    });
    draw(cx);
    assert_surface_phases(&surface_values(&view, cx, "panel"), TestSurface::Peek, true);

    key(cx, "escape");
    assert!(
        !cx.update(|_, cx| runtime.read(cx).peeking),
        "exit phase must stop accepting peek input"
    );
    assert!(
        cx.update(|_, cx| runtime.read(cx).peek_presence.is_present()),
        "configured peek exit must retain drawing"
    );
    view.update(cx, |view, cx| {
        view.log.borrow_mut().clear();
        cx.notify();
    });
    draw(cx);
    assert_surface_phases(&surface_values(&view, cx, "panel"), TestSurface::Peek, true);

    runtime.update(cx, |runtime, _| {
        let token = runtime
            .peek_presence
            .exit_token()
            .expect("Closing peek issues a completion token");
        runtime.peek_presence = runtime
            .peek_presence
            .complete_exit(token)
            .expect("Complete the same peek exit");
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    assert!(
        !cx.update(|_, cx| runtime.read(cx).peek_presence.is_present()),
        "explicit settling completes the previous exit"
    );
    cx.update(|_, cx| cx.set_reduce_motion(false));
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    cx.simulate_click(point(px(6.), px(100.)), gpui::Modifiers::default());
    draw(cx);
    assert!(
        cx.update(|_, cx| runtime.read(cx).peeking),
        "pinning phase begins from an open peek card"
    );
    view.update(cx, |view, _| view.log.borrow_mut().clear());
    cx.update(|window, cx| actions.open(window, cx));
    draw(cx);
    assert!(
        cx.update(|_, cx| runtime.read(cx).pinning),
        "opening the column from peek must retain its card during handoff"
    );
    assert_surface_phases(&surface_values(&view, cx, "panel"), TestSurface::Peek, true);

    // Sidebar width motion uses the native monotonic clock, not the executor's test clock.
    std::thread::sleep(Duration::from_millis(250));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |view, cx| {
        view.log.borrow_mut().clear();
        cx.notify();
    });
    draw(cx);
    assert!(
        !cx.update(|_, cx| runtime.read(cx).pinning),
        "settled column has completed the peek handoff"
    );
    assert_surface_phases(
        &surface_values(&view, cx, "panel"),
        TestSurface::Panel,
        true,
    );
}

#[gpui::test]
fn rail_presentation_preserves_both_boundary_hit_regions_and_native_resize_owner(
    cx: &mut TestAppContext,
) {
    let (view, cx) = fixture(cx);
    cx.update(|window, _| window.simulate_a11y_activation().expect("Activate AX"));
    draw(cx);
    for side in [SidebarSide::Left, SidebarSide::Right] {
        view.update(cx, |v, cx| {
            v.side = side;
            v.value.open = true;
            v.value.width = px(200.);
            v.presented_rail = true;
            cx.notify();
        });
        draw(cx);
        let bounds = view.read_with(cx, |v, _| {
            v.rail_bounds.get().expect("Presented rail bounds")
        });
        let edge = if side == SidebarSide::Left {
            200.
        } else {
            800.
        };
        assert_eq!(
            bounds,
            Bounds::new(point(px(edge - 4.), px(0.)), size(px(8.), px(240.))),
            "Decorating a rail must not move or enlarge its hit strip"
        );
        cx.update(|window, _| {
            assert!(
                ax_has_label(window, "Resize or collapse sidebar"),
                "Native splitter label must survive the passive tooltip wrapper"
            )
        });
        press_rail(cx, edge);
        move_rail(cx, edge + 6.);
        release_rail(cx, edge + 6.);
        assert_eq!(
            view.read_with(cx, |v, _| v.value.width),
            px(if side == SidebarSide::Left {
                206.
            } else {
                194.
            })
        );
        assert!(
            view.read_with(cx, |v, _| v.value.open),
            "Resize cannot manufacture a collapse click"
        );
    }
}
#[gpui::test]
fn decorated_trigger_and_tooltip_share_hover_peek_intent_without_competing_listeners(
    cx: &mut TestAppContext,
) {
    let (view, cx) = fixture(cx);
    cx.simulate_mouse_move(point(px(500.), px(100.)), None, gpui::Modifiers::default());
    view.update(cx, |v, cx| {
        v.peek = SidebarPeek::Hover;
        v.value.open = false;
        v.decorated_trigger = true;
        cx.notify();
    });
    draw(cx);
    cx.simulate_mouse_move(point(px(100.), px(16.)), None, gpui::Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(149));
    assert!(!view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    cx.simulate_mouse_move(point(px(500.), px(100.)), None, gpui::Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(1));
    assert!(
        !view.read_with(cx, |v, _| v.facts.get().unwrap().peeking),
        "Leaving the trigger cancels the pending shared intent"
    );
    cx.simulate_mouse_move(point(px(100.), px(16.)), None, gpui::Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(150));
    assert!(view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    assert!(
        !view.read_with(cx, |v, _| v.value.open),
        "Hover peek does not pin the controlled sidebar"
    );
    key(cx, "escape");
    assert!(!view.read_with(cx, |v, _| v.facts.get().unwrap().peeking));
    view.update(cx, |v, cx| {
        v.peek = SidebarPeek::Click;
        cx.notify();
    });
    draw(cx);
    cx.simulate_mouse_move(point(px(500.), px(100.)), None, gpui::Modifiers::default());
    draw(cx);
    cx.simulate_mouse_move(point(px(100.), px(16.)), None, gpui::Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(200));
    assert!(
        !view.read_with(cx, |v, _| v.facts.get().unwrap().peeking),
        "Click-peek mode must not acquire a hover rule"
    );
}

#[gpui::test]
fn configured_rail_width_keeps_both_edge_hit_regions_centered(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    for side in [SidebarSide::Left, SidebarSide::Right] {
        view.update(cx, |view, cx| {
            view.side = side;
            view.value.open = true;
            view.value.width = px(200.);
            view.resizable = false;
            view.presented_rail = true;
            view.rail_width = px(16.);
            cx.notify();
        });
        draw(cx);
        let edge = if side == SidebarSide::Left {
            200.
        } else {
            800.
        };
        let bounds = view.read_with(cx, |view, _| view.rail_bounds.get().expect("rail bounds"));
        assert_eq!(
            bounds,
            Bounds::new(point(px(edge - 8.), px(0.)), size(px(16.), px(240.)))
        );
        let changes = view.read_with(cx, |view, _| view.changes);
        cx.simulate_click(point(px(edge + 7.), px(100.)), gpui::Modifiers::default());
        draw(cx);
        assert!(
            !view.read_with(cx, |view, _| view.value.open),
            "the configured outer edge must remain clickable"
        );
        assert_eq!(view.read_with(cx, |view, _| view.changes), changes + 1);
    }
}

#[gpui::test]
fn panel_presentation_preserves_native_column_width_and_typed_content_scope(
    cx: &mut TestAppContext,
) {
    let (view, cx) = surface_fixture(cx);
    view.update(cx, |view, cx| {
        view.presented = true;
        view.log.borrow_mut().clear();
        cx.notify();
    });
    draw(cx);
    assert_surface_phases(
        &surface_values(&view, cx, "presentation"),
        TestSurface::Panel,
        true,
    );
    assert_surface_phases(
        &surface_values(&view, cx, "panel"),
        TestSurface::Panel,
        true,
    );
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.panel_kinds.borrow().last(),
            Some(&(SidebarPanelKind::Docked, false, false))
        );
        assert_eq!(
            view.presentation_bounds.get().unwrap().size,
            size(px(200.), px(200.))
        );
        assert_eq!(
            view.content_bounds.get().unwrap(),
            Bounds::new(point(px(8.), px(8.)), size(px(184.), px(184.)))
        );
        assert_eq!(
            view.main_bounds.get().unwrap(),
            Bounds::new(point(px(200.), px(0.)), size(px(800.), px(200.)))
        );
    });
    draw(cx);
    cx.update(|window, _| assert!(window.element_context::<TestSurface>().is_none()));
}
#[gpui::test]
fn panel_presentation_uses_mobile_context_from_slot_creation_through_deferred_paint(
    cx: &mut TestAppContext,
) {
    let (view, cx) = surface_fixture(cx);
    cx.simulate_resize(size(px(600.), px(300.)));
    view.update(cx, |view, cx| {
        view.presented = true;
        view.value.mobile_open = true;
        view.log.borrow_mut().clear();
        cx.notify();
    });
    draw(cx);
    assert_surface_phases(
        &surface_values(&view, cx, "panel"),
        TestSurface::Mobile,
        true,
    );
    assert_surface_phases(
        &surface_values(&view, cx, "presentation"),
        TestSurface::Mobile,
        true,
    );
    assert_surface_phases(&surface_values(&view, cx, "main"), TestSurface::Main, true);
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.panel_kinds.borrow().last(),
            Some(&(SidebarPanelKind::Mobile, true, false))
        );
        assert_eq!(view.presentation_bounds.get().unwrap().size.width, px(288.));
        assert_eq!(view.content_bounds.get(), view.presentation_bounds.get());
        assert_eq!(view.main_bounds.get().unwrap().size.width, px(600.));
    });
}
#[gpui::test]
fn panel_presentation_reports_retained_peek_kind_without_changing_target_facts(
    cx: &mut TestAppContext,
) {
    let (view, cx) = surface_fixture(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |view, cx| {
        view.presented = true;
        view.value.open = false;
        cx.notify();
    });
    draw(cx);
    cx.simulate_click(point(px(6.), px(100.)), gpui::Modifiers::default());
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.panel_kinds.borrow().last().copied()),
        Some((SidebarPanelKind::Peek, false, true))
    );
    cx.update(|_, cx| cx.set_reduce_motion(false));
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    view.update(cx, |view, _| view.log.borrow_mut().clear());
    key(cx, "escape");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.panel_kinds.borrow().last().copied()),
        Some((SidebarPanelKind::Peek, false, false))
    );
    assert_surface_phases(
        &surface_values(&view, cx, "presentation"),
        TestSurface::Peek,
        true,
    );
    assert_surface_phases(&surface_values(&view, cx, "panel"), TestSurface::Peek, true);
    view.update(cx, |view, cx| {
        view.value.open = true;
        cx.notify();
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.panel_kinds.borrow().last().unwrap().0),
        SidebarPanelKind::Peek
    );
    std::thread::sleep(Duration::from_millis(250));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    let actions = view.read_with(cx, |view, _| {
        view.actions.borrow().clone().expect("sidebar actions")
    });
    let runtime = actions.state.upgrade().expect("sidebar runtime");
    cx.update(|_, cx| {
        assert!(
            !runtime.read(cx).pinning,
            "the width handoff must have settled"
        );
        assert_eq!(
            runtime.read(cx).peek_presence.phase(),
            crate::popup::PopupPhase::Closing,
            "pinning during an existing timed exit does not shorten that exit"
        );
    });
    assert_eq!(
        view.read_with(cx, |view, _| view.panel_kinds.borrow().last().unwrap().0),
        SidebarPanelKind::Peek,
        "retained content must keep its actual peek presentation until exit completion"
    );
    runtime.update(cx, |runtime, _| {
        let token = runtime
            .peek_presence
            .exit_token()
            .expect("retained peek exit token");
        runtime.peek_presence = runtime
            .peek_presence
            .complete_exit(token)
            .expect("complete the retained exit");
    });
    view.update(cx, |view, cx| {
        view.log.borrow_mut().clear();
        cx.notify();
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.panel_kinds.borrow().last().unwrap().0),
        SidebarPanelKind::Docked
    );
    assert_surface_phases(
        &surface_values(&view, cx, "presentation"),
        TestSurface::Panel,
        true,
    );
}

struct CachedPresentationBody {
    log: SurfaceLog,
}
impl Render for CachedPresentationBody {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.log.borrow_mut().push((
            "cached-panel",
            "render",
            window.element_context::<TestSurface>().copied(),
        ));
        SurfaceProbe {
            area: "cached-panel",
            log: self.log.clone(),
        }
    }
}
#[gpui::test]
fn panel_presentation_preserves_context_across_cached_child_reuse(cx: &mut TestAppContext) {
    let (view, cx) = surface_fixture(cx);
    view.update(cx, |view, cx| {
        view.presented = true;
        let log = view.log.clone();
        view.cached_panel = Some(cx.new(|_| CachedPresentationBody { log }));
        cx.notify();
    });
    draw(cx);
    assert_surface_phases(
        &surface_values(&view, cx, "cached-panel"),
        TestSurface::Panel,
        false,
    );
    let renders = view.read_with(cx, |view, _| {
        view.log
            .borrow()
            .iter()
            .filter(|(area, phase, _)| *area == "cached-panel" && *phase == "render")
            .count()
    });
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view
            .log
            .borrow()
            .iter()
            .filter(|(area, phase, _)| *area == "cached-panel" && *phase == "render")
            .count()),
        renders,
        "a stable cached child must not be rebuilt merely to decorate its parent"
    );
    cx.simulate_resize(size(px(600.), px(300.)));
    view.update(cx, |view, cx| {
        view.value.mobile_open = true;
        view.log.borrow_mut().clear();
        cx.notify();
    });
    draw(cx);
    assert_surface_phases(
        &surface_values(&view, cx, "cached-panel"),
        TestSurface::Mobile,
        false,
    );
    cx.update(|window, _| assert!(window.element_context::<TestSurface>().is_none()));
}

#[gpui::test]
fn panel_presentation_keeps_native_navigation_identity_and_close_action(cx: &mut TestAppContext) {
    let (view, cx) = fixture(cx);
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("Activate accessibility")
    });
    view.update(cx, |view, cx| {
        view.presented_panel = true;
        view.resizable = false;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, _| {
        assert!(
            ax_has_label(window, "Navigation"),
            "wrapping contents must retain the native action"
        )
    });
    let changes = view.read_with(cx, |view, _| view.changes);
    cx.simulate_click(point(px(20.), px(20.)), gpui::Modifiers::default());
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.value.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.changes),
        changes + 1,
        "the inner control must close its native owner exactly once"
    );
}
