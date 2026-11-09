use super::*;
use crate::{
    Input,
    test_support::{draw, key},
};
use gpui::{
    Context, FocusHandle, InteractiveElement, Modifiers, ParentElement, PlatformWindow as _,
    Render, TestAppContext, VisualTestContext, div, point,
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, time::Duration};

struct Harness {
    open: bool,
    accept: bool,
    shown: bool,
    edge: DrawerEdge,
    scale: f32,
    requests: Vec<(bool, DrawerOpenChangeReason)>,
    trigger_focus: FocusHandle,
    input_focus: FocusHandle,
    outside_clicks: usize,
    observed: Rc<RefCell<BTreeMap<&'static str, Bounds<Pixels>>>>,
}
impl Harness {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            accept: true,
            shown: true,
            edge: DrawerEdge::Bottom,
            scale: 1.,
            requests: Vec::new(),
            trigger_focus: cx.focus_handle(),
            input_focus: cx.focus_handle(),
            outside_clicks: 0,
            observed: Rc::new(RefCell::new(BTreeMap::new())),
        }
    }
}
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut trigger = Button::new("trigger")
            .track_focus(&self.trigger_focus)
            .w(px(120.))
            .h(px(32.))
            .accessibility_label("Settings")
            .child("Settings");
        trigger.control.element = trigger.control.element.debug_selector(|| "trigger".into());
        let input = Input::new("name", "Name")
            .track_focus(&self.input_focus)
            .w(px(160.))
            .h(px(28.))
            .accessibility_label("Name");
        let input_observed = self.observed.clone();
        let input = div()
            .on_prepainted(move |bounds, window, _| {
                input_observed
                    .borrow_mut()
                    .insert("input", window.element_to_window(bounds));
            })
            .debug_selector(|| "input".into())
            .w(px(160.))
            .h(px(28.))
            .mt(px(28.))
            .child(input);
        let pane_observed = self.observed.clone();
        let pane_probe = gpui::canvas(
            move |bounds, window, _| {
                pane_observed
                    .borrow_mut()
                    .insert("pane", window.element_to_window(bounds));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        let content = div()
            .debug_selector(|| "pane".into())
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .w(px(240.))
            .h(px(180.))
            .child(pane_probe)
            .child(input)
            .child(Button::new("inside").w(px(160.)).h(px(28.)).child("Apply"));
        let handle_observed = self.observed.clone();
        let handle = div()
            .on_prepainted(move |bounds, window, _| {
                handle_observed
                    .borrow_mut()
                    .insert("handle", window.element_to_window(bounds));
            })
            .debug_selector(|| "handle".into())
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(24.));
        let change = cx.listener(|view, &(open, reason), _, cx| {
            view.requests.push((open, reason));
            if view.accept {
                view.open = open;
            }
            cx.notify();
        });
        let mut outside = Button::new("outside")
            .w(px(120.))
            .h(px(32.))
            .child("Background")
            .on_click(cx.listener(|view, _, _, cx| {
                view.outside_clicks += 1;
                cx.notify();
            }));
        outside.control.element = outside.control.element.debug_selector(|| "outside".into());
        let observed = self.observed.clone();
        let mut root = div()
            .on_children_prepainted(move |bounds, window, _| {
                for (label, bounds) in ["trigger", "outside"].into_iter().zip(bounds) {
                    observed
                        .borrow_mut()
                        .insert(label, window.element_to_window(bounds));
                }
            })
            .id("root")
            .scale(self.scale)
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .w(px(400.))
            .h(px(300.))
            .p(px(80.));
        if self.shown {
            root = root.child(
                Drawer::new("settings", self.open)
                    .edge(self.edge)
                    .trigger(trigger)
                    .content(content)
                    .drag_handle(handle)
                    .title("Settings")
                    .description("Edit your preferences.")
                    .on_open_change(move |open, reason, window, cx| {
                        change(&(open, reason), window, cx)
                    }),
            );
        }
        root.child(outside)
    }
}
fn setup(
    cx: &mut TestAppContext,
    edge: DrawerEdge,
    scale: f32,
) -> (Entity<Harness>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.edge = edge;
        view.scale = scale;
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (view, cx)
}
fn observed(
    view: &Entity<Harness>,
    cx: &mut VisualTestContext,
    name: &'static str,
) -> Option<Bounds<Pixels>> {
    view.read_with(cx, |view, _| view.observed.borrow().get(name).copied())
}
fn click(view: &Entity<Harness>, cx: &mut VisualTestContext, name: &'static str) {
    let center = observed(view, cx, name).expect("visible control").center();
    cx.simulate_click(center, Modifiers::default());
    draw(cx);
}
fn begin(view: &Entity<Harness>, cx: &mut VisualTestContext) -> Point<Pixels> {
    let start = observed(view, cx, "handle")
        .expect("handle bounds")
        .center();
    cx.simulate_mouse_move(start, None, Modifiers::default());
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    draw(cx);
    start
}
fn move_pointer(cx: &mut VisualTestContext, end: Point<Pixels>) {
    cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
    draw(cx);
}
fn release(cx: &mut VisualTestContext, end: Point<Pixels>) {
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    draw(cx);
}
fn native_bounds(cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let handle = cx.update(|window, _| window.window_handle());
    let mut test_window = cx.cx.test_window(handle);
    let mut handler = test_window
        .take_input_handler()
        .expect("the content Input owns native text services");
    let bounds = handler
        .bounds_for_range(0..1)
        .expect("native first glyph bounds");
    test_window.set_input_handler(handler);
    bounds
}
#[gpui::test]
fn four_edges_use_viewport_coordinates_at_each_parent_scale(cx: &mut TestAppContext) {
    for scale in [1., 1.25] {
        for edge in [
            DrawerEdge::Top,
            DrawerEdge::Right,
            DrawerEdge::Bottom,
            DrawerEdge::Left,
        ] {
            let (view, cx) = setup(cx, edge, scale);
            click(&view, cx, "trigger");

            let pane = observed(&view, cx, "pane").expect("pane bounds");
            let viewport = cx.update(|window, _| window.fully_visible_bounds());
            let distance = match edge {
                DrawerEdge::Top => pane.top() - viewport.top(),
                DrawerEdge::Right => pane.right() - viewport.right(),
                DrawerEdge::Bottom => pane.bottom() - viewport.bottom(),
                DrawerEdge::Left => pane.left() - viewport.left(),
            };
            assert!(
                distance.abs() < px(0.1),
                "{edge:?} at scale {scale}: {pane:?} vs {viewport:?}"
            );
            assert!((pane.size.width - px(240.) * scale).abs() < px(0.1));
        }
    }
}
#[gpui::test]
fn dragging_moves_surface_hit_bounds_and_native_input_together_then_returns(
    cx: &mut TestAppContext,
) {
    for scale in [1., 1.25] {
        let (view, cx) = setup(cx, DrawerEdge::Bottom, scale);
        click(&view, cx, "trigger");
        cx.run_until_parked();
        draw(cx);
        let original = observed(&view, cx, "pane").unwrap();
        let input = observed(&view, cx, "input").unwrap();
        let native = native_bounds(cx);
        let start = begin(&view, cx);
        cx.executor().advance_clock(Duration::from_millis(300));
        let end = start + point(px(0.), px(30.));
        move_pointer(cx, end);
        let moved = observed(&view, cx, "pane").unwrap();
        let moved_input = observed(&view, cx, "input").unwrap();
        assert!((moved.top() - original.top() - px(30.)).abs() < px(0.1));
        assert!((moved_input.top() - input.top() - px(30.)).abs() < px(0.1));
        let moved_native = native_bounds(cx);

        assert!((moved_native.top() - native.top() - px(30.)).abs() < px(0.1));
        release(cx, end);
        assert!(view.read_with(cx, |view, _| view.open));
        assert!((observed(&view, cx, "pane").unwrap().top() - original.top()).abs() < px(0.1));
        assert_eq!(
            view.read_with(cx, |view, _| view.requests.len()),
            1,
            "short drag does not request closure"
        );
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
    }
}
#[gpui::test]
fn distance_velocity_and_controlled_rejection_use_the_same_open_value(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, DrawerEdge::Bottom, 1.);
    click(&view, cx, "trigger");
    let original = observed(&view, cx, "pane").unwrap();
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    let start = begin(&view, cx);
    cx.executor().advance_clock(Duration::from_millis(500));
    move_pointer(cx, start + point(px(0.), px(40.)));
    let end = start + point(px(300.), px(120.));
    move_pointer(cx, end);
    release(cx, end);
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.last().copied()),
        Some((false, DrawerOpenChangeReason::Drag))
    );
    assert!((observed(&view, cx, "pane").unwrap().top() - original.top()).abs() < px(0.1));
    cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    let start = begin(&view, cx);
    cx.executor().advance_clock(Duration::from_millis(50));
    let end = start + point(px(0.), px(35.));
    move_pointer(cx, end);
    release(cx, end);
    assert!(
        !view.read_with(cx, |view, _| view.open),
        "fast release closes below the distance threshold"
    );
    let trigger = view.read_with(cx, |view, _| view.trigger_focus.clone());
    cx.update(|window, _| assert!(trigger.is_focused(window)));
}
#[derive(gpui::private::serde::Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct AccessibilityTree {
    nodes: BTreeMap<String, AccessibilityNode>,
}
#[derive(gpui::private::serde::Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct AccessibilityNode {
    aria: Semantics,
}
#[derive(gpui::private::serde::Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct Semantics {
    role: String,
    label: Option<String>,
    description: Option<String>,
}
#[gpui::test]
fn shared_dialog_focus_ax_escape_and_modal_outside_behavior_are_preserved(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, DrawerEdge::Right, 1.);
    cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
    draw(cx);
    click(&view, cx, "trigger");
    let input = view.read_with(cx, |view, _| view.input_focus.clone());
    cx.update(|window, _| assert!(input.is_focused(window)));
    let json = cx.update(|window, _| window.debug_a11y_tree_json().expect("AX tree"));
    let tree: AccessibilityTree = gpui::private::serde_json::from_str(&json).unwrap();
    let pane = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "Dialog")
        .expect("native modal dialog");
    assert_eq!(pane.aria.label.as_deref(), Some("Settings"));
    assert_eq!(
        pane.aria.description.as_deref(),
        Some("Edit your preferences.")
    );
    key(cx, "tab");
    key(cx, "tab");
    cx.update(|window, _| assert!(input.is_focused(window), "modal Tab remains inside"));
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
    let trigger = view.read_with(cx, |view, _| view.trigger_focus.clone());
    cx.update(|window, _| assert!(trigger.is_focused(window)));
    click(&view, cx, "trigger");
    click(&view, cx, "outside");
    view.read_with(cx, |view, _| {
        assert!(!view.open);
        assert_eq!(view.outside_clicks, 0);
    });
}
#[gpui::test]
fn dropping_a_dragging_drawer_releases_its_pointer_capture(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, DrawerEdge::Bottom, 1.);
    click(&view, cx, "trigger");
    let start = begin(&view, cx);
    move_pointer(cx, start + point(px(0.), px(20.)));
    cx.update(|window, _| assert!(window.captured_hitbox().is_some()));
    view.update(cx, |view, cx| {
        view.shown = false;
        cx.notify();
    });
    draw(cx);
    cx.run_until_parked();
    draw(cx);
    cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
}
