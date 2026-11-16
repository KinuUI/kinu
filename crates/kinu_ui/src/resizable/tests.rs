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
    view.update(cx, |view, cx| {
        view.width = px(340.);
        cx.notify();
    });
    draw(cx);
    cx.simulate_event(gpui::MouseDownEvent {
        position: point(px(6.), px(16.)),
        button: MouseButton::Left,
        ..Default::default()
    });
    cx.simulate_event(gpui::MouseMoveEvent {
        position: point(px(46.), px(16.)),
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    });
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.width), px(420.));
    cx.simulate_event(gpui::MouseUpEvent {
        position: point(px(46.), px(16.)),
        button: MouseButton::Left,
        ..Default::default()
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
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().expect("AX tree"))
                .expect("valid AX tree");
        let node = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["label"] == "Resize breadcrumb")
            .expect("resize separator");
        assert_eq!(node["aria"]["numeric_value"], 340.);
        assert_eq!(node["aria"]["min_numeric_value"], 200.);
        assert_eq!(node["aria"]["max_numeric_value"], 560.);
    });
}

#[test]
#[should_panic(expected = "Resize limits must satisfy")]
fn standalone_handle_revalidates_public_limits() {
    let _ = ResizeHandle::new(
        "invalid",
        px(340.),
        ResizeLimits {
            min: px(560.),
            max: px(200.),
        },
    );
}
#[test]
#[should_panic(expected = "Resize value")]
fn standalone_handle_rejects_nonfinite_values() {
    let _ = ResizeHandle::new(
        "invalid",
        px(f32::NAN),
        ResizeLimits::new(px(200.), px(560.)),
    );
}

#[gpui::test]
fn separator_can_be_grabbed_three_pixels_outside_the_visible_line(cx: &mut TestAppContext) {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let (view, cx) = cx.add_window_view(|_, _| Fixture {
            sizes: vec![50., 50.],
            changes: 0,
            accept: true,
            axis,
            disabled: false,
        });
        cx.simulate_resize(size(px(400.), px(400.)));
        draw(cx);
        let (start, end) = match axis {
            Axis::Horizontal => (point(px(196.5), px(100.)), point(px(236.5), px(100.))),
            Axis::Vertical => (point(px(100.), px(196.5)), point(px(100.), px(236.5))),
        };
        cx.simulate_event(gpui::MouseDownEvent {
            position: start,
            button: MouseButton::Left,
            ..Default::default()
        });
        cx.simulate_event(gpui::MouseMoveEvent {
            position: end,
            pressed_button: Some(MouseButton::Left),
            ..Default::default()
        });
        draw(cx);
        assert!(
            view.read_with(cx, |v, _| v.sizes[0]) > 59.,
            "The full resize hit area must accept the drag on {axis:?}"
        );
        cx.simulate_event(gpui::MouseUpEvent {
            position: end,
            button: MouseButton::Left,
            ..Default::default()
        });
        draw(cx);
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
    }
}

struct InteractiveNeighborFixture {
    sizes: Vec<f32>,
    content_presses: usize,
}
impl Render for InteractiveNeighborFixture {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        Resizable::new("interactive-neighbor", self.sizes.clone())
            .panel(ResizablePanel::new(div().size_full()))
            .panel(ResizablePanel::new(
                div()
                    .id("interactive-content")
                    .size_full()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.content_presses += 1;
                            cx.stop_propagation();
                        }),
                    ),
            ))
            .on_change(cx.listener(|this, change: &ResizeChange, _, cx| {
                this.sizes = change.sizes.clone();
                cx.notify();
            }))
    }
}
#[gpui::test]
fn resize_band_takes_priority_over_interactive_panel_content(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| InteractiveNeighborFixture {
        sizes: vec![50., 50.],
        content_presses: 0,
    });
    cx.simulate_resize(size(px(400.), px(200.)));
    draw(cx);
    cx.simulate_event(gpui::MouseDownEvent {
        position: point(px(202.5), px(100.)),
        button: MouseButton::Left,
        ..Default::default()
    });
    cx.simulate_event(gpui::MouseMoveEvent {
        position: point(px(242.5), px(100.)),
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    });
    cx.simulate_event(gpui::MouseUpEvent {
        position: point(px(242.5), px(100.)),
        button: MouseButton::Left,
        ..Default::default()
    });
    draw(cx);
    view.read_with(cx, |view, _| {
        assert!(
            view.sizes[0] > 59.,
            "Interactive panel content must not steal a resize drag"
        );
        assert_eq!(
            view.content_presses, 0,
            "The resize band must occlude panel content"
        );
    });
}

#[test]
fn closing_a_side_preserves_the_opposite_side_width() {
    let saved = [25., 50., 25.];
    assert_eq!(
        expanded_layout(&saved, &[true, false, false]),
        vec![0., 75., 25.]
    );
    assert_eq!(
        expanded_layout(&saved, &[false, false, true]),
        vec![25., 75., 0.]
    );
    assert_eq!(
        expanded_layout(&saved, &[true, false, true]),
        vec![0., 100., 0.]
    );
}

#[test]
fn collapsed_layout_preserves_saved_percentages_and_skips_hidden_neighbors() {
    let sizes = vec![20., 30., 50.];
    assert_eq!(expanded_layout(&sizes, &[false, false, false]), sizes);
    assert_eq!(
        expanded_layout(&sizes, &[true, false, false]),
        vec![0., 50., 50.]
    );
    assert_eq!(
        expanded_layout(&sizes, &[false, true, false]),
        vec![20., 0., 80.]
    );
    assert_eq!(next_open(&[false, true, false], 0), Some(2));
    assert_eq!(next_open(&[true, false, false], 0), None);
    assert_eq!(
        expanded_layout(&sizes, &[true, true, true]),
        vec![0., 0., 0.]
    );
    assert_eq!(
        sizes,
        vec![20., 30., 50.],
        "Visibility never overwrites saved expanded sizes"
    );
}

#[gpui::test]
fn collapse_retains_widths_removes_ax_and_restores_without_resize_events(cx: &mut TestAppContext) {
    struct CollapsibleFixture {
        sizes: Vec<f32>,
        collapsed: bool,
        changes: usize,
        axis: Axis,
    }
    impl Render for CollapsibleFixture {
        fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            Resizable::new("collapse", self.sizes.clone())
                .axis(self.axis)
                .panel(
                    ResizablePanel::new(
                        crate::Button::new("left")
                            .accessibility_label("Left child")
                            .child("Left"),
                    )
                    .collapsed(self.collapsed),
                )
                .panel(ResizablePanel::new(
                    crate::Button::new("right")
                        .accessibility_label("Right child")
                        .child("Right"),
                ))
                .w(px(600.))
                .h(px(300.))
                .on_change(cx.listener(|this, change: &ResizeChange, _, cx| {
                    this.sizes = change.sizes.clone();
                    this.changes += 1;
                    cx.notify();
                }))
        }
    }
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let (view, cx) = cx.add_window_view(|_, _| CollapsibleFixture {
            sizes: vec![35., 65.],
            collapsed: false,
            changes: 0,
            axis,
        });
        cx.simulate_resize(size(px(600.), px(300.)));
        draw(cx);
        cx.update(|w, _| w.simulate_a11y_activation().unwrap());
        view.update(cx, |view, cx| {
            view.collapsed = true;
            cx.notify();
        });
        draw(cx);
        let hidden = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        assert!(!hidden.contains("Left child"));
        assert!(hidden.contains("Right child"));
        view.update(cx, |view, cx| {
            view.collapsed = false;
            cx.notify();
        });
        draw(cx);
        let shown = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        assert!(shown.contains("Left child"));
        view.read_with(cx, |view, _| {
            assert_eq!(view.sizes, vec![35., 65.]);
            assert_eq!(view.changes, 0);
        });
    }
}

#[gpui::test]
fn collapse_animation_reverses_from_current_geometry_and_reduced_motion_snaps(
    cx: &mut TestAppContext,
) {
    struct MotionFixture {
        collapsed: bool,
    }
    impl Render for MotionFixture {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            let timing = gpui::Animation::new(std::time::Duration::from_millis(200));
            Resizable::new("motion", vec![30., 70.])
                .collapse_motion(ResizeMotion {
                    enter: timing.clone(),
                    exit: timing,
                })
                .panel(
                    ResizablePanel::new(div().size_full().bg(gpui::rgb(0xff0000)))
                        .collapsed(self.collapsed),
                )
                .panel(ResizablePanel::new(div().size_full()))
                .w(px(600.))
                .h(px(300.))
        }
    }
    let (view, cx) = cx.add_window_view(|_, _| MotionFixture { collapsed: false });
    cx.simulate_resize(size(px(600.), px(300.)));
    draw(cx);
    let width = |cx: &mut gpui::VisualTestContext| {
        cx.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .filter(|quad| quad.background == gpui::rgb(0xff0000).into())
                .map(|quad| {
                    quad.bounds
                        .intersect(&quad.content_mask.bounds)
                        .size
                        .width
                        .0
                        / window.scale_factor()
                })
                .fold(0., f32::max)
        })
    };
    let expanded = width(cx);
    assert!(expanded > 170.);
    view.update(cx, |view, cx| {
        view.collapsed = true;
        cx.notify();
    });
    draw(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(80));
    draw(cx);
    let partial = width(cx);
    assert!(
        partial > 60. && partial < expanded - 30.,
        "Closing must have intermediate geometry: {partial}/{expanded}"
    );
    view.update(cx, |view, cx| {
        view.collapsed = false;
        cx.notify();
    });
    draw(cx);
    assert!(
        (width(cx) - partial).abs() < 1.,
        "Reversing must start from the visible width"
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    draw(cx);
    assert!((width(cx) - expanded).abs() < 1.);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |view, cx| {
        view.collapsed = true;
        cx.notify();
    });
    draw(cx);
    assert_eq!(width(cx), 0.);
    view.update(cx, |view, cx| {
        view.collapsed = false;
        cx.notify();
    });
    draw(cx);
    assert!((width(cx) - expanded).abs() < 1.);
}

#[gpui::test]
fn resizing_across_a_hidden_middle_region_preserves_its_saved_width(cx: &mut TestAppContext) {
    struct HiddenMiddle {
        sizes: Vec<f32>,
    }
    impl Render for HiddenMiddle {
        fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            Resizable::new("hidden-middle", self.sizes.clone())
                .panel(ResizablePanel::new(div()))
                .panel(ResizablePanel::new(div()).collapsed(true))
                .panel(ResizablePanel::new(div()))
                .w(px(600.))
                .h(px(300.))
                .on_change(cx.listener(|this, change: &ResizeChange, _, cx| {
                    this.sizes = change.sizes.clone();
                    cx.notify();
                }))
        }
    }
    let (view, cx) = cx.add_window_view(|_, _| HiddenMiddle {
        sizes: vec![25., 50., 25.],
    });
    cx.simulate_resize(size(px(600.), px(300.)));
    draw(cx);
    cx.simulate_click(point(px(150.), px(50.)), gpui::Modifiers::default());
    key(cx, "right");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.sizes.clone()),
        vec![26., 50., 24.]
    );
}

#[gpui::test]
fn pointer_resize_interrupts_collapse_at_current_geometry_and_resumes_on_release(
    cx: &mut TestAppContext,
) {
    struct InterruptFixture {
        sizes: Vec<f32>,
        closed: bool,
    }
    impl Render for InterruptFixture {
        fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            let timing = gpui::Animation::new(std::time::Duration::from_millis(200));
            Resizable::new("interrupt", self.sizes.clone())
                .collapse_motion(ResizeMotion {
                    enter: timing.clone(),
                    exit: timing,
                })
                .appearance(ResizableAppearance {
                    handle: gpui::StyleRefinement::default().bg(gpui::rgb(0x00ff00)),
                    ..Default::default()
                })
                .panel(ResizablePanel::new(div()))
                .panel(ResizablePanel::new(div()))
                .panel(ResizablePanel::new(div()).collapsed(self.closed))
                .w(px(600.))
                .h(px(300.))
                .on_change(cx.listener(|this, change: &ResizeChange, _, cx| {
                    this.sizes = change.sizes.clone();
                    cx.notify();
                }))
        }
    }
    let (view, cx) = cx.add_window_view(|_, _| InterruptFixture {
        sizes: vec![30., 40., 30.],
        closed: false,
    });
    cx.simulate_resize(size(px(600.), px(300.)));
    draw(cx);
    view.update(cx, |view, cx| {
        view.closed = true;
        cx.notify();
    });
    draw(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(80));
    draw(cx);
    let separator = |cx: &mut gpui::VisualTestContext| {
        cx.update(|window, _| {
            let quad = window
                .painted_quads()
                .into_iter()
                .find(|quad| quad.background == gpui::rgb(0x00ff00).into())
                .expect("Visible remaining separator");
            point(
                px(quad.bounds.center().x.0 / window.scale_factor()),
                px(quad.bounds.center().y.0 / window.scale_factor()),
            )
        })
    };
    let origin = separator(cx);
    cx.simulate_event(gpui::MouseDownEvent {
        position: origin,
        button: MouseButton::Left,
        ..Default::default()
    });
    draw(cx);
    assert!(
        (separator(cx).x - origin.x).abs() < px(1.),
        "Starting a drag must not finish the animation or jump"
    );
    let target = point(origin.x + px(40.), origin.y);
    cx.simulate_event(gpui::MouseMoveEvent {
        position: target,
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    });
    draw(cx);
    assert!(
        (separator(cx).x - target.x).abs() < px(1.),
        "Dragging tracks the pointer without spring lag"
    );
    let saved = view.read_with(cx, |view, _| view.sizes.clone());
    assert_eq!(saved[2], 30.);
    cx.simulate_event(gpui::MouseUpEvent {
        position: target,
        button: MouseButton::Left,
        ..Default::default()
    });
    draw(cx);
    assert!(
        (separator(cx).x - target.x).abs() < px(1.),
        "Release resumes from the current layout"
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.sizes.clone()),
        saved,
        "Animation frames never emit controlled resize changes"
    );
    cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
}

#[test]
fn collapse_motion_honors_spring_overshoot_without_negative_layout_weights() {
    let now = Instant::now();
    let animation = gpui::Animation::new(std::time::Duration::from_millis(100))
        .with_easing(|value| value * 1.2);
    let tween = CollapseTween::new(vec![0., 100.], vec![25., 75.], animation, now);
    let sample = tween.sample(now + std::time::Duration::from_millis(90), false);
    assert!(
        sample[0] > 25.,
        "The shared spring curve must retain its overshoot"
    );
    assert!((sample.iter().sum::<f32>() - 100.).abs() < 0.001);
    assert!(sample.iter().all(|value| *value >= 0.));
}

#[gpui::test]
fn expanding_neighbor_keeps_its_trailing_action_at_the_live_edge(cx: &mut TestAppContext) {
    struct EdgeFixture {
        closed: bool,
        axis: Axis,
    }
    impl Render for EdgeFixture {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            let animation = gpui::Animation::new(std::time::Duration::from_millis(200));
            let mut content = div().size_full().flex();
            if self.axis == Axis::Vertical {
                content = content.flex_col();
            }
            Resizable::new("trailing-action", vec![30., 70.])
                .axis(self.axis)
                .collapse_motion(ResizeMotion {
                    enter: animation.clone(),
                    exit: animation,
                })
                .panel(ResizablePanel::new(div().size_full()).collapsed(self.closed))
                .panel(ResizablePanel::new(
                    content.child(div().flex_1()).child(
                        div()
                            .flex_none()
                            .w(px(10.))
                            .h(px(10.))
                            .bg(gpui::rgb(0x00ff00)),
                    ),
                ))
                .w(px(600.))
                .h(px(300.))
        }
    }
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let (view, cx) = cx.add_window_view(|_, _| EdgeFixture {
            closed: false,
            axis,
        });
        cx.simulate_resize(size(px(600.), px(300.)));
        draw(cx);
        let trailing = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, _| {
                let quad = window
                    .painted_quads()
                    .into_iter()
                    .find(|q| q.background == gpui::rgb(0x00ff00).into())
                    .expect("Trailing action");
                let coordinate = match axis {
                    Axis::Horizontal => quad.bounds.right().0,
                    Axis::Vertical => quad.bounds.bottom().0,
                };
                coordinate / window.scale_factor()
            })
        };
        let edge = trailing(cx);
        view.update(cx, |v, cx| {
            v.closed = true;
            cx.notify();
        });
        draw(cx);
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(80));
        draw(cx);
        assert!(
            (trailing(cx) - edge).abs() < 1.,
            "The expanding neighbor must keep its action at its current trailing edge"
        );
    }
}
