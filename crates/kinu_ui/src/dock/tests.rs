use super::*;
use crate::test_support::{draw, key};
use gpui::{TestAppContext, point, size};
use std::{cell::Cell, rc::Rc};

fn tabs(id: u64, names: &[&str]) -> DockNode {
    DockNode::tabs(
        DockNodeId(id),
        names.iter().map(|name| (*name).into()).collect(),
        names.first().map(|name| (*name).into()),
    )
}
fn fixture() -> DockSnapshot {
    DockSnapshot::new(tabs(1, &["a", "b", "c"])).unwrap()
}

#[test]
fn layout_roundtrip_preserves_order_selection_and_sizes() {
    let initial = fixture()
        .place(
            &"b".into(),
            &DockPlacement::Split {
                group: DockNodeId(1),
                side: DockSide::Right,
            },
        )
        .unwrap();
    let initial = initial.resize(initial.root.id(), vec![35., 65.]).unwrap();
    let json = serde_json::to_string(&initial).unwrap();
    assert_eq!(
        serde_json::from_str::<DockSnapshot>(&json).unwrap(),
        initial
    );
}
#[test]
fn reorder_and_cross_group_move_normalize_without_losing_panels() {
    let original = fixture();
    let reordered = original
        .place(
            &"a".into(),
            &DockPlacement::Tab {
                group: DockNodeId(1),
                index: 3,
            },
        )
        .unwrap();
    assert_eq!(
        reordered.root.panels(),
        vec!["b".into(), "c".into(), "a".into()]
    );
    let split = original
        .place(
            &"c".into(),
            &DockPlacement::Split {
                group: DockNodeId(1),
                side: DockSide::Bottom,
            },
        )
        .unwrap();
    let c_group = split.root.panel_group(&"c".into()).unwrap();
    let moved = split
        .place(
            &"a".into(),
            &DockPlacement::Tab {
                group: c_group,
                index: 0,
            },
        )
        .unwrap();
    let moved = moved
        .place(
            &"b".into(),
            &DockPlacement::Tab {
                group: c_group,
                index: 2,
            },
        )
        .unwrap();
    assert_eq!(moved.root.id(), c_group);
    assert_eq!(
        moved.root.panels(),
        vec!["a".into(), "c".into(), "b".into()]
    );
    assert_eq!(original, fixture());
}
#[test]
fn each_split_edge_preserves_target_identity_and_axis() {
    for side in [
        DockSide::Left,
        DockSide::Right,
        DockSide::Top,
        DockSide::Bottom,
    ] {
        let next = fixture()
            .place(
                &"b".into(),
                &DockPlacement::Split {
                    group: DockNodeId(1),
                    side,
                },
            )
            .unwrap();
        let DockNode::Split { axis, children, .. } = &next.root else {
            panic!("Expected split")
        };
        assert_eq!(
            *axis,
            if matches!(side, DockSide::Left | DockSide::Right) {
                DockAxis::Horizontal
            } else {
                DockAxis::Vertical
            }
        );
        assert!(children.iter().any(|child| child.id() == DockNodeId(1)));
        assert_eq!(next.root.panels().len(), 3);
    }
}
#[test]
fn malformed_snapshots_and_failed_moves_do_not_mutate_source() {
    let initial = fixture();
    assert!(
        initial
            .place(
                &"a".into(),
                &DockPlacement::Tab {
                    group: DockNodeId(1),
                    index: 99
                }
            )
            .is_err()
    );
    assert!(
        initial
            .place(
                &"a".into(),
                &DockPlacement::Tab {
                    group: DockNodeId(99),
                    index: 0
                }
            )
            .is_err()
    );
    assert_eq!(initial, fixture());
    assert!(DockSnapshot::new(tabs(1, &["a", "a"])).is_err());
    assert!(
        DockSnapshot::new(DockNode::Split {
            id: DockNodeId(2),
            axis: DockAxis::Horizontal,
            children: vec![tabs(1, &["a"]), tabs(1, &["b"])],
            sizes: vec![50., 50.]
        })
        .is_err()
    );
    for sizes in [
        vec![f32::NAN, 50.],
        vec![0., 100.],
        vec![20., 20.],
        vec![100.],
    ] {
        assert!(
            DockSnapshot::new(DockNode::Split {
                id: DockNodeId(3),
                axis: DockAxis::Horizontal,
                children: vec![tabs(1, &["a"]), tabs(2, &["b"])],
                sizes
            })
            .is_err()
        );
    }
    let mut future = fixture();
    future.version = 2;
    assert!(future.validate().is_err());
}
#[test]
fn closing_last_panel_leaves_valid_empty_root_and_reopening_works() {
    let mut layout = fixture();
    for panel in ["a", "b", "c"] {
        layout = layout.remove(&panel.into()).unwrap();
    }
    assert!(layout.root.panels().is_empty());
    layout.validate().unwrap();
    let reopened = layout
        .place(
            &"a".into(),
            &DockPlacement::Tab {
                group: layout.root.id(),
                index: 0,
            },
        )
        .unwrap();
    assert_eq!(reopened.root.panels(), vec!["a".into()]);
}
#[test]
fn drop_edges_and_center_have_distinct_targets() {
    let bounds = Bounds::new(point(px(10.), px(20.)), size(px(200.), px(100.)));
    assert_eq!(
        drop_placement(DockNodeId(1), 3, bounds, point(px(110.), px(70.))),
        DockPlacement::Tab {
            group: DockNodeId(1),
            index: 3
        }
    );
    assert_eq!(
        drop_placement(DockNodeId(1), 3, bounds, point(px(210.), px(70.))),
        DockPlacement::Split {
            group: DockNodeId(1),
            side: DockSide::Right
        }
    );
}

struct Panel {
    focus: FocusHandle,
    label: &'static str,
    renders: Rc<Cell<usize>>,
}
impl Focusable for Panel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div()
            .id("panel")
            .debug_selector(|| "dock-test-panel".into())
            .track_focus(&self.focus)
            .size_full()
            .child(self.label)
    }
}
struct Fixture {
    state: Entity<DockState>,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Dock::new(&self.state).w(px(600.)).h(px(300.))
    }
}
fn make_state(
    cx: &mut App,
) -> (
    Entity<DockState>,
    Entity<Panel>,
    Rc<Cell<usize>>,
    Rc<Cell<usize>>,
) {
    let a_count = Rc::new(Cell::new(0));
    let b_count = Rc::new(Cell::new(0));
    let a = cx.new(|cx| Panel {
        focus: cx.focus_handle(),
        label: "A",
        renders: a_count.clone(),
    });
    let b = cx.new(|cx| Panel {
        focus: cx.focus_handle(),
        label: "B",
        renders: b_count.clone(),
    });
    let panels = vec![
        DockPanel::new("a", "Alpha", a.clone(), cx),
        DockPanel::new("b", "Beta", b, cx),
    ];
    (
        cx.new(|_| DockState::new(tabs(1, &["a", "b"]), panels).unwrap()),
        a,
        a_count,
        b_count,
    )
}
#[gpui::test]
fn identity_close_request_restore_and_invalid_restore_are_transactional(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        state: make_state(cx).0,
    });
    draw(cx);
    let state = view.read_with(cx, |v, _| v.state.clone());
    let before = state.read_with(cx, |s, _| s.snapshot());
    let entity = state.read_with(cx, |s, _| s.panel(&"a".into()).unwrap().entity_id());
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.request_close(&"a".into(), cx).unwrap();
            assert_eq!(state.snapshot(), before);
            state.close_panel(&"a".into(), window, cx).unwrap();
            assert_eq!(state.panel(&"a".into()).unwrap().entity_id(), entity);
            state.restore(before.clone(), cx).unwrap();
            let bad = DockSnapshot::new(tabs(2, &["unknown"])).unwrap();
            assert!(state.restore(bad, cx).is_err());
            assert_eq!(state.snapshot(), before);
            state
                .place(
                    &"a".into(),
                    DockPlacement::Split {
                        group: DockNodeId(1),
                        side: DockSide::Right,
                    },
                    window,
                    cx,
                )
                .unwrap();
            assert_eq!(state.panel(&"a".into()).unwrap().entity_id(), entity);
        })
    });
    draw(cx);
}
#[gpui::test]
fn shared_tabs_keyboard_and_hidden_view_retention(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        state: make_state(cx).0,
    });
    cx.simulate_resize(size(px(600.), px(300.)));
    draw(cx);
    cx.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
    key(cx, "right");
    draw(cx);
    let state = view.read_with(cx, |v, _| v.state.clone());
    assert_eq!(
        state.read_with(cx, |s, _| s.layout.root.clone()),
        tabs_selected(1, &["a", "b"], "b")
    );
}
fn tabs_selected(id: u64, names: &[&str], selected: &str) -> DockNode {
    let mut node = tabs(id, names);
    if let DockNode::Tabs {
        selected: value, ..
    } = &mut node
    {
        *value = Some(selected.into());
    }
    node
}

#[gpui::test]
fn only_selected_panels_render_and_retained_entities_keep_their_state(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(move |_, cx| {
        let (state, _, first, second) = make_state(cx);
        // Capture actual panel counters without replacing the retained entities.
        state.update(cx, |state, _| {
            let ids = state.layout.root.panels();
            assert_eq!(ids.len(), 2);
        });
        FixtureWithCounters {
            state,
            a: first,
            b: second,
        }
    });
    cx.simulate_resize(size(px(600.), px(300.)));
    draw(cx);
    let (state, a, b) = view.read_with(cx, |v, _| (v.state.clone(), v.a.clone(), v.b.clone()));
    assert!(a.get() > 0);
    assert_eq!(b.get(), 0);
    let before = a.get();
    cx.update(|_, cx| state.update(cx, |_, cx| cx.notify()));
    draw(cx);
    assert_eq!(
        a.get(),
        before,
        "Placement notifications must not rerender unchanged retained content"
    );
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.select(&"b".into(), window, cx).unwrap()
        })
    });
    draw(cx);
    assert!(b.get() > 0);
    assert_eq!(a.get(), before);
}
struct FixtureWithCounters {
    state: Entity<DockState>,
    a: Rc<Cell<usize>>,
    b: Rc<Cell<usize>>,
}
impl Render for FixtureWithCounters {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Dock::new(&self.state).w(px(600.)).h(px(300.))
    }
}

#[gpui::test]
fn native_tab_drag_creates_split_and_can_return_to_group(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        state: make_state(cx).0,
    });
    cx.simulate_resize(size(px(600.), px(300.)));
    draw(cx);
    cx.simulate_event(gpui::MouseDownEvent {
        position: point(px(12.), px(8.)),
        button: gpui::MouseButton::Left,
        ..Default::default()
    });
    cx.simulate_event(gpui::MouseMoveEvent {
        position: point(px(30.), px(12.)),
        pressed_button: Some(gpui::MouseButton::Left),
        ..Default::default()
    });
    draw(cx);
    cx.simulate_event(gpui::MouseMoveEvent {
        position: point(px(590.), px(150.)),
        pressed_button: Some(gpui::MouseButton::Left),
        ..Default::default()
    });
    draw(cx);
    cx.simulate_event(gpui::MouseUpEvent {
        position: point(px(590.), px(150.)),
        button: gpui::MouseButton::Left,
        ..Default::default()
    });
    draw(cx);
    let state = view.read_with(cx, |v, _| v.state.clone());
    assert!(
        state.read_with(cx, |s, _| matches!(s.layout.root, DockNode::Split { .. })),
        "Dragging a tab to the right edge must create a split"
    );
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state
                .place(
                    &"a".into(),
                    DockPlacement::Tab {
                        group: DockNodeId(1),
                        index: 1,
                    },
                    window,
                    cx,
                )
                .unwrap()
        })
    });
    draw(cx);
    assert!(state.read_with(cx, |s, _| matches!(s.layout.root, DockNode::Tabs { .. })));
}

#[gpui::test]
fn cached_panel_layout_is_inside_the_group_at_nonzero_window_origin(cx: &mut TestAppContext) {
    struct OffsetFixture {
        state: Entity<DockState>,
    }
    impl Render for OffsetFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .p(px(40.))
                .child(Dock::new(&self.state).w(px(500.)).h(px(200.)))
        }
    }
    let (_, cx) = cx.add_window_view(|_, cx| OffsetFixture {
        state: make_state(cx).0,
    });
    cx.simulate_resize(size(px(600.), px(300.)));
    draw(cx);
    let bounds = cx
        .debug_bounds("dock-test-panel")
        .expect("Active panel was prepainted");
    assert!(
        bounds.size.width > px(450.) && bounds.size.height > px(100.),
        "Panel must have usable size: {bounds:?}"
    );
    assert!(
        bounds.origin.x >= px(40.) && bounds.origin.y >= px(40.),
        "Cached panel must use its assigned group coordinates: {bounds:?}"
    );
}

#[gpui::test]
fn closed_panels_can_be_released_and_entity_aliases_are_rejected(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, cx| Fixture {
        state: make_state(cx).0,
    });
    cx.update(|window, cx| {
        let (state, a, _, _) = make_state(cx);
        let alias = DockPanel::new("alias", "Alias", a.clone(), cx);
        state.update(cx, |state, cx| {
            assert!(state.register_panel(alias).is_err());
            assert!(state.unregister_panel(&"a".into(), cx).is_err());
            state.close_panel(&"a".into(), window, cx).unwrap();
            let panel = state.unregister_panel(&"a".into(), cx).unwrap();
            assert_eq!(panel.entity_id(), a.entity_id());
            assert!(state.panel(&"a".into()).is_none());
            state.register_panel(panel).unwrap();
            state
                .place(
                    &"a".into(),
                    DockPlacement::Tab {
                        group: state.layout.root.id(),
                        index: 1,
                    },
                    window,
                    cx,
                )
                .unwrap();
        });
    });
}

#[gpui::test]
fn resizing_keeps_both_panel_backgrounds_and_header_in_every_frame(cx: &mut TestAppContext) {
    struct ColoredPanel {
        focus: FocusHandle,
        label: &'static str,
        color: gpui::Hsla,
    }
    impl Focusable for ColoredPanel {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus.clone()
        }
    }
    impl Render for ColoredPanel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().bg(self.color).child(self.label)
        }
    }
    struct ResizeFixture {
        state: Entity<DockState>,
    }
    impl Render for ResizeFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(30.))
                        .bg(gpui::rgb(0x0000ff))
                        .child("Outside dock"),
                )
                .child(Dock::new(&self.state).w(px(600.)).h(px(270.)))
        }
    }
    let (view, cx) = cx.add_window_view(|_, cx| {
        let a = cx.new(|cx| ColoredPanel {
            focus: cx.focus_handle(),
            label: "Left content",
            color: gpui::rgb(0xff0000).into(),
        });
        let b = cx.new(|cx| ColoredPanel {
            focus: cx.focus_handle(),
            label: "Right content",
            color: gpui::rgb(0x00ff00).into(),
        });
        let panels = vec![
            DockPanel::new("a", "Alpha", a, cx),
            DockPanel::new("b", "Beta", b, cx),
        ];
        ResizeFixture {
            state: cx.new(|_| {
                DockState::new(
                    DockNode::Split {
                        id: DockNodeId(3),
                        axis: DockAxis::Horizontal,
                        sizes: vec![50., 50.],
                        children: vec![tabs(1, &["a"]), tabs(2, &["b"])],
                    },
                    panels,
                )
                .unwrap()
            }),
        }
    });
    cx.simulate_resize(size(px(600.), px(300.)));
    draw(cx);
    let counts = |window: &Window| {
        (
            window.painted_quads().len(),
            window.painted_monochrome_sprites().len() + window.painted_subpixel_sprites().len(),
        )
    };
    let expected = cx.update(|window, _| counts(window));
    assert!(
        expected.0 >= 3,
        "Both panels and the surrounding header must be painted"
    );
    let state = view.read_with(cx, |v, _| v.state.clone());
    for frame in 0..40 {
        if frame % 3 == 0 {
            let left = 35. + (frame % 20) as f32;
            cx.update(|_, cx| {
                state.update(cx, |state, cx| {
                    state
                        .resize(DockNodeId(3), vec![left, 100. - left], cx)
                        .unwrap()
                })
            });
        }
        draw(cx);
        let actual = cx.update(|window, _| counts(window));
        assert_eq!(
            actual, expected,
            "Frame {frame} lost or duplicated panel/header drawing"
        );
    }
}

#[gpui::test]
fn presentation_slots_keep_native_tab_selection_close_and_retention(cx: &mut TestAppContext) {
    struct StyledFixture {
        state: Entity<DockState>,
    }
    impl Render for StyledFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Dock::new(&self.state)
                .tab_label(|_, item, _, _| {
                    div()
                        .h(px(32.))
                        .w(px(80.))
                        .child(item.label.clone())
                        .into_any_element()
                })
                .tab_strip(|_, tabs, items, _, _| {
                    assert_eq!(items.len(), 2);
                    tabs.into_any_element()
                })
                .close_button(|id, _, _| Button::new(id).w(px(32.)).h(px(32.)).child("Close"))
                .w(px(600.))
                .h(px(300.))
        }
    }
    let (view, cx) = cx.add_window_view(|_, cx| StyledFixture {
        state: make_state(cx).0,
    });
    cx.simulate_resize(size(px(600.), px(300.)));
    draw(cx);
    let state = view.read_with(cx, |view, _| view.state.clone());
    let original = state.read_with(cx, |state, _| state.panel(&"a".into()).unwrap().entity_id());
    cx.simulate_click(point(px(20.), px(16.)), gpui::Modifiers::default());
    key(cx, "right");
    draw(cx);
    assert_eq!(
        state.read_with(cx, |state, _| state.snapshot().root),
        tabs_selected(1, &["a", "b"], "b")
    );
    assert_eq!(
        state.read_with(cx, |state, _| state.panel(&"a".into()).unwrap().entity_id()),
        original
    );
    let requests = Rc::new(Cell::new(0));
    let observed = requests.clone();
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event, _| {
            if matches!(event, DockEvent::CloseRequested(panel) if panel == &DockPanelId::from("b"))
            {
                observed.set(observed.get() + 1);
            }
        })
    });
    cx.simulate_click(point(px(584.), px(16.)), gpui::Modifiers::default());
    draw(cx);
    assert_eq!(requests.get(), 1);
    assert_eq!(
        state.read_with(cx, |state, _| state.snapshot().root),
        tabs_selected(1, &["a", "b"], "b"),
        "Host retains close confirmation ownership"
    );
}

#[test]
fn collapsed_regions_roundtrip_and_selection_reopens_without_changing_layout() {
    let split = fixture()
        .place(
            &"c".into(),
            &DockPlacement::Split {
                group: DockNodeId(1),
                side: DockSide::Right,
            },
        )
        .unwrap();
    let group = split.root.panel_group(&"c".into()).unwrap();
    let hidden = split.set_collapsed(group, true).unwrap();
    assert!(hidden.is_collapsed(group));
    assert_eq!(hidden.root, split.root);
    assert!(!hidden.visible_selected_panels().contains(&"c".into()));
    let encoded = serde_json::to_string(&hidden).unwrap();
    assert_eq!(
        serde_json::from_str::<DockSnapshot>(&encoded).unwrap(),
        hidden
    );
    let shown = hidden.select(&"c".into()).unwrap();
    assert!(!shown.is_collapsed(group));
    assert_eq!(shown.root, split.root);
    let removed = hidden.remove(&"c".into()).unwrap();
    assert!(removed.collapsed.is_empty());
    removed.validate().unwrap();
    let legacy = serde_json::to_value(&split).unwrap();
    assert!(legacy.get("collapsed").is_none());
    assert_eq!(
        serde_json::from_value::<DockSnapshot>(legacy).unwrap(),
        split
    );
    assert!(split.set_collapsed(split.root.id(), true).is_err());
    assert!(split.set_collapsed(DockNodeId(999), true).is_err());
}
