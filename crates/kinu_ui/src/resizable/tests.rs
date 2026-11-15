use super::*;
use crate::test_support::{draw, key};
use gpui::{Render, TestAppContext, point, size};

#[test]
fn resizing_preserves_unaffected_panels_and_clamps_adjacent_limits() {
    let limits = [
        PanelLimits::new(10., 70.),
        PanelLimits::new(15., 65.),
        PanelLimits::new(20., 60.),
    ];
    assert_eq!(
        resize_panels(&[30., 30., 40.], &limits, 0, 100.),
        [45., 15., 40.]
    );
    assert_eq!(
        resize_panels(&[30., 30., 40.], &limits, 1, 0.),
        [30., 15., 55.]
    );
    assert_eq!(
        resize_panels(&[30., 30., 40.], &limits, 1, 100.),
        [30., 50., 20.]
    );
}
struct Fixture {
    sizes: Vec<f32>,
    changes: usize,
    accept: bool,
    axis: Axis,
    disabled: bool,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        Resizable::new("panels", self.sizes.clone())
            .axis(self.axis)
            .disabled(self.disabled)
            .panel(
                ResizablePanel::new(div().size_full().child("One"))
                    .limits(PanelLimits::new(10., 90.)),
            )
            .panel(
                ResizablePanel::new(div().size_full().child("Two"))
                    .limits(PanelLimits::new(10., 90.)),
            )
            .on_change(cx.listener(|this, change: &ResizeChange, _, cx| {
                this.changes += 1;
                if this.accept {
                    this.sizes = change.sizes.clone();
                }
                cx.notify();
            }))
    }
}
#[gpui::test]
fn native_separator_keyboard_drag_and_rejection_remain_controlled(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        sizes: vec![50., 50.],
        changes: 0,
        accept: true,
        axis: Axis::Horizontal,
        disabled: false,
    });
    cx.simulate_resize(size(px(400.), px(200.)));
    draw(cx);
    cx.simulate_click(point(px(200.), px(100.)), gpui::Modifiers::default());
    key(cx, "right");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.sizes.clone()), vec![51., 49.]);
    key(cx, "end");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.sizes.clone()), vec![90., 10.]);
    view.update(cx, |v, cx| {
        v.accept = false;
        cx.notify();
    });
    key(cx, "home");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.sizes.clone()), vec![90., 10.]);
    view.update(cx, |v, cx| {
        v.accept = true;
        v.sizes = vec![50., 50.];
        cx.notify();
    });
    draw(cx);
    cx.simulate_event(gpui::MouseDownEvent {
        position: point(px(200.), px(100.)),
        button: MouseButton::Left,
        ..Default::default()
    });
    cx.simulate_event(gpui::MouseMoveEvent {
        position: point(px(240.), px(100.)),
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    });
    cx.simulate_event(gpui::MouseUpEvent {
        position: point(px(240.), px(100.)),
        button: MouseButton::Left,
        ..Default::default()
    });
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.sizes[0]) > 59.);
    cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
    view.update(cx, |v, cx| {
        v.disabled = true;
        cx.notify();
    });
    draw(cx);
    let before = view.read_with(cx, |v, _| v.changes);
    key(cx, "home");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.changes), before);
}

#[test]
fn effective_limits_include_the_neighbor_and_match_resize_clamping() {
    let limits = [PanelLimits::new(5., 95.), PanelLimits::new(30., 60.)];
    assert_eq!(
        effective_panel_limits(&[50., 50.], &limits, 0),
        PanelLimits::new(40., 70.)
    );
    assert_eq!(resize_panels(&[50., 50.], &limits, 0, 0.), [40., 60.]);
    assert_eq!(resize_panels(&[50., 50.], &limits, 0, 100.), [70., 30.]);
}

struct GeometryFixture {
    sizes: Vec<f32>,
    axis: Axis,
    disabled: bool,
    mounted: bool,
    scroll: gpui::ScrollHandle,
    bounds: Rc<std::cell::RefCell<Vec<Bounds<Pixels>>>>,
}
impl Render for GeometryFixture {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let mut root = div()
            .id("scroll-container")
            .flex()
            .flex_col()
            .size_full()
            .p(px(40.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(div().h(px(80.)).flex_none());
        if self.mounted {
            let mut appearance = ResizableAppearance::default();
            appearance.handle = match self.axis {
                Axis::Horizontal => StyleRefinement::default().w(px(20.)),
                Axis::Vertical => StyleRefinement::default().h(px(20.)),
            };
            let mut group = Resizable::new("geometry", self.sizes.clone())
                .axis(self.axis)
                .disabled(self.disabled)
                .appearance(appearance)
                .on_change(cx.listener(|this, change: &ResizeChange, _, cx| {
                    this.sizes = change.sizes.clone();
                    cx.notify();
                }));
            for index in 0..2 {
                let bounds = self.bounds.clone();
                group = group.panel(
                    ResizablePanel::new(div().size_full().on_prepainted(move |rect, window, _| {
                        bounds.borrow_mut()[index] = window.element_to_window(rect);
                    }))
                    .limits(if index == 0 {
                        PanelLimits::new(5., 95.)
                    } else {
                        PanelLimits::new(30., 60.)
                    }),
                );
            }
            root = root.child(
                div()
                    .w(px(400.))
                    .h(px(200.))
                    .flex_none()
                    .scale(1.25)
                    .child(group),
            );
        }
        root.child(div().h(px(800.)).flex_none())
    }
}
fn geometry_handle(bounds: &[Bounds<Pixels>], axis: Axis) -> Point<Pixels> {
    match axis {
        Axis::Horizontal => point(
            (bounds[0].right() + bounds[1].left()) / 2.,
            bounds[0].center().y,
        ),
        Axis::Vertical => point(
            bounds[0].center().x,
            (bounds[0].bottom() + bounds[1].top()) / 2.,
        ),
    }
}
#[gpui::test]
fn transformed_panel_space_drag_capture_and_lifecycle(cx: &mut TestAppContext) {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let bounds = Rc::new(std::cell::RefCell::new(vec![Bounds::default(); 2]));
        let measured = bounds.clone();
        let (view, cx) = cx.add_window_view(|_, _| GeometryFixture {
            sizes: vec![50., 50.],
            axis,
            disabled: false,
            mounted: true,
            scroll: gpui::ScrollHandle::new(),
            bounds: measured,
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        draw(cx);
        view.update(cx, |v, cx| {
            v.scroll.set_offset(point(px(0.), px(-40.)));
            cx.notify();
        });
        draw(cx);
        let origin = geometry_handle(&bounds.borrow(), axis);
        let extent = bounds
            .borrow()
            .iter()
            .map(|rect| axis_extent(*rect, axis))
            .fold(px(0.), |a, b| a + b);
        cx.simulate_event(gpui::MouseDownEvent {
            position: origin,
            button: MouseButton::Left,
            ..Default::default()
        });
        cx.update(|window, _| assert!(window.captured_hitbox().is_some()));
        let mut target = origin;
        match axis {
            Axis::Horizontal => target.x += extent * 0.1,
            Axis::Vertical => target.y += extent * 0.1,
        }
        cx.simulate_event(gpui::MouseMoveEvent {
            position: target,
            pressed_button: Some(MouseButton::Left),
            ..Default::default()
        });
        draw(cx);
        assert!((view.read_with(cx, |v, _| v.sizes[0]) - 60.).abs() < 0.01);
        cx.update(|window, _| assert!(window.captured_hitbox().is_some()));
        cx.simulate_event(gpui::MouseMoveEvent {
            position: point(px(799.), px(599.)),
            pressed_button: Some(MouseButton::Left),
            ..Default::default()
        });
        draw(cx);
        assert_eq!(view.read_with(cx, |v, _| v.sizes.clone()), vec![70., 30.]);
        view.update(cx, |v, cx| {
            v.disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
        view.update(cx, |v, cx| {
            v.disabled = false;
            cx.notify();
        });
        draw(cx);
        let origin = geometry_handle(&bounds.borrow(), axis);
        cx.simulate_event(gpui::MouseDownEvent {
            position: origin,
            button: MouseButton::Left,
            ..Default::default()
        });
        cx.update(|window, _| assert!(window.captured_hitbox().is_some()));
        view.update(cx, |v, cx| {
            v.mounted = false;
            cx.notify();
        });
        draw(cx);
        cx.run_until_parked();
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
    }
}

#[gpui::test]
fn separator_accessibility_publishes_effective_adjacent_limits(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| GeometryFixture {
        sizes: vec![50., 50.],
        axis: Axis::Horizontal,
        disabled: false,
        mounted: true,
        scroll: gpui::ScrollHandle::new(),
        bounds: Rc::new(std::cell::RefCell::new(vec![Bounds::default(); 2])),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let separator = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["label"] == "Resize panel 1")
            .expect("Native separator must be exposed");
        assert_eq!(separator["aria"]["min_numeric_value"], 40.);
        assert_eq!(separator["aria"]["max_numeric_value"], 70.);
        assert_eq!(separator["aria"]["numeric_value"], 50.);
    });
}

struct EdgeFixture {
    width: Pixels,
}
impl Render for EdgeFixture {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, width: &Pixels, _, cx| {
            this.width = *width;
            cx.notify();
        });
        ResizeHandle::new("edge", self.width, ResizeLimits::new(px(200.), px(560.)))
            .accessibility_label("Resize breadcrumb")
            .step(px(20.))
            .pointer_multiplier(2.)
            .w(px(12.))
            .h(px(32.))
            .on_change(move |width, _, window, cx| change(&width, window, cx))
    }
}
#[gpui::test]
fn standalone_edge_uses_pixels_keyboard_steps_and_captured_pointer_delta(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| EdgeFixture { width: px(340.) });
    draw(cx);
    cx.simulate_click(point(px(6.), px(16.)), gpui::Modifiers::default());
    key(cx, "right");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.width), px(360.));
    key(cx, "shift-left");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.width), px(340.));
    key(cx, "home");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.width), px(200.));
    key(cx, "end");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.width), px(560.));
    view.update(cx, |view, cx| { view.width = px(340.); cx.notify(); });
    draw(cx);
    cx.simulate_event(gpui::MouseDownEvent {
        position: point(px(6.), px(16.)), button: MouseButton::Left, ..Default::default()
    });
    cx.simulate_event(gpui::MouseMoveEvent {
        position: point(px(46.), px(16.)), pressed_button: Some(MouseButton::Left), ..Default::default()
    });
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.width), px(420.));
    cx.simulate_event(gpui::MouseUpEvent {
        position: point(px(46.), px(16.)), button: MouseButton::Left, ..Default::default()
    });
    draw(cx);
    cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
}

#[gpui::test]
fn standalone_edge_exposes_pixel_limits_and_value_in_accessibility(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| EdgeFixture { width: px(340.) });
    cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().expect("AX tree")).expect("valid AX tree");
        let node = tree["nodes"].as_object().unwrap().values().find(|node| node["aria"]["label"] == "Resize breadcrumb").expect("resize separator");
        assert_eq!(node["aria"]["numeric_value"], 340.);
        assert_eq!(node["aria"]["min_numeric_value"], 200.);
        assert_eq!(node["aria"]["max_numeric_value"], 560.);
    });
}

#[test]
#[should_panic(expected = "Resize limits must satisfy")]
fn standalone_handle_revalidates_public_limits() {
    let _ = ResizeHandle::new("invalid", px(340.), ResizeLimits { min: px(560.), max: px(200.) });
}
#[test]
#[should_panic(expected = "Resize value")]
fn standalone_handle_rejects_nonfinite_values() {
    let _ = ResizeHandle::new("invalid", px(f32::NAN), ResizeLimits::new(px(200.), px(560.)));
}
