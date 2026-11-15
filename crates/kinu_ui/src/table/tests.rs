use super::*;
use crate::test_support::{draw, key};
use gpui::{Context, Render, TestAppContext};
use std::cell::RefCell;
gpui::actions!(table_fixture, [FocusNext]);

#[test]
fn default_columns_are_intrinsic_and_selection_is_caller_owned() {
    let table = Table::new("members")
        .columns([TableColumn::new("name", "Name")])
        .rows([TableRow::new("alice", ["Alice"])])
        .selected(["alice"]);
    table.validate();
    assert_eq!(table.columns[0].sizing, TableColumnWidth::Auto);
    assert_eq!(table.selected, [ElementId::from("alice")]);
}
#[test]
#[should_panic(expected = "one cell per column")]
fn mismatched_cell_count_is_rejected() {
    Table::new("members")
        .columns([TableColumn::new("name", "Name")])
        .rows([TableRow::new("alice", ["Alice", "Engineer"])])
        .validate();
}
#[test]
#[should_panic(expected = "row IDs must be unique")]
fn duplicate_row_ids_are_rejected() {
    Table::new("members")
        .columns([TableColumn::new("name", "Name")])
        .rows([
            TableRow::new("alice", ["Alice"]),
            TableRow::new("alice", ["Other"]),
        ])
        .validate();
}
#[test]
fn stationary_synthetic_pointer_motion_does_not_take_keyboard_ownership() {
    let mut state = Runtime {
        rows: vec![],
        bounds: Bounds::default(),
        header_bounds: Rc::new(Cell::new(None)),
        body_bounds: Rc::new(Cell::new(None)),
        visible_range: None,
        pointer: Some(gpui::point(px(10.), px(20.))),
        keyboard_owner: true,
    };
    assert!(!state.move_pointer(gpui::point(px(10.), px(20.))));
    assert!(state.keyboard_owner);
    assert!(state.move_pointer(gpui::point(px(11.), px(20.))));
    assert!(!state.keyboard_owner);
}
struct Fixture {
    facts: Rc<RefCell<Option<TableFacts>>>,
    empty: bool,
    focus: FocusHandle,
    root_focus: FocusHandle,
    cells: Rc<RefCell<Vec<(usize, usize, Bounds<Pixels>)>>>,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let saved = self.facts.clone();
        let mut table = Table::new("members")
            .accessibility_label("Members")
            .columns([
                TableColumn::new(
                    "name",
                    div()
                        .id("name-head-content")
                        .debug_selector(|| "name-head-content".into())
                        .w_full()
                        .child("Name"),
                ),
                TableColumn::new(
                    "role",
                    div()
                        .id("role-head-content")
                        .debug_selector(|| "role-head-content".into())
                        .w_full()
                        .child("A substantially wider heading"),
                ),
            ])
            .appearance(TableAppearance {
                row_height: px(37.),
                ..Default::default()
            })
            .selected(["alice"])
            .presentation(TablePresentation::new().above(move |facts, _, _| {
                *saved.borrow_mut() = Some(facts.clone());
                div().into_any_element()
            }));
        if self.empty {
            table = table.empty(TableEmpty::new("No members yet"));
        } else {
            let cells = self.cells.clone();
            let other = self.cells.clone();
            table = table.rows([
                TableRow::new(
                    "alice",
                    [
                        crate::Button::new("focus-cell")
                            .track_focus(&self.focus)
                            .child("Alice")
                            .into_any_element(),
                        div().child("Engineer").into_any_element(),
                    ],
                ),
                TableRow::new(
                    "bob",
                    [
                        div()
                            .on_prepainted(move |bounds, window, _| {
                                cells
                                    .borrow_mut()
                                    .push((1, 0, window.element_to_window(bounds)))
                            })
                            .child("Bob")
                            .into_any_element(),
                        div()
                            .on_prepainted(move |bounds, window, _| {
                                other
                                    .borrow_mut()
                                    .push((1, 1, window.element_to_window(bounds)))
                            })
                            .child("Designer")
                            .into_any_element(),
                    ],
                ),
            ]);
        }
        div()
            .track_focus(&self.root_focus)
            .tab_group()
            .key_context("TableFixture")
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .w(px(600.))
            .child(table)
    }
}
#[gpui::test]
fn intrinsic_columns_and_controlled_selected_facts_are_registered(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            "tab",
            FocusNext,
            Some("TableFixture"),
        )])
    });
    let facts = Rc::new(RefCell::new(None));
    let cells = Rc::new(RefCell::new(vec![]));
    let (fixture, cx) = cx.add_window_view(|_, cx| Fixture {
        facts: facts.clone(),
        empty: false,
        focus: cx.focus_handle(),
        root_focus: cx.focus_handle(),
        cells: cells.clone(),
    });
    draw(cx);
    let recorded = facts.borrow();
    let current = recorded
        .as_ref()
        .expect("Table presentation must receive measured facts");
    assert_eq!(current.rows.len(), 2);
    assert!(current.rows[0].selected);
    assert!(!current.rows[1].selected);
    assert!(current.header_bounds.is_some());
    assert!(current.rows.iter().all(|row| row.bounds.is_some()));
    let first = current.rows[0].bounds.unwrap();
    let second = current.rows[1].bounds.unwrap();
    assert_eq!(first.size.width, second.size.width);
    assert!(first.size.height >= px(37.));
    drop(recorded);
    let name = cx
        .debug_bounds("name-head-content")
        .expect("Measured name header");
    let role = cx
        .debug_bounds("role-head-content")
        .expect("Measured role header");
    assert!(
        role.size.width > name.size.width,
        "Auto columns must aggregate content widths instead of dividing equally"
    );
    let cells = cells.borrow();
    let body_name = cells.iter().rev().find(|entry| entry.1 == 0).unwrap().2;
    let body_role = cells.iter().rev().find(|entry| entry.1 == 1).unwrap().2;
    assert_eq!(name.origin.x, body_name.origin.x);
    assert_eq!(role.origin.x, body_role.origin.x);
    drop(cells);
    let root_focus = fixture.read_with(cx, |fixture, _| fixture.root_focus.clone());
    let cell_focus = fixture.read_with(cx, |fixture, _| fixture.focus.clone());
    cx.update(|window, cx| {
        window.activate_window();
        root_focus.focus(window, cx);
    });
    draw(cx);
    cx.update(|window, _| {
        assert!(
            root_focus.is_focused(window),
            "Test keyboard dispatch begins at the fixture root"
        )
    });
    key(cx, "tab");
    cx.update(|window, _| {
        assert!(
            cell_focus.is_focused(window),
            "Tab must focus the actual nested cell control before table focus facts are checked"
        )
    });
    cx.run_until_parked();
    draw(cx);
    assert_eq!(
        facts.borrow().as_ref().unwrap().focused_id,
        Some(ElementId::from("alice"))
    );
    assert!(facts.borrow().as_ref().unwrap().focus_visible);
    assert_eq!(
        facts.borrow().as_ref().unwrap().decorative_active_id,
        Some(ElementId::from("alice"))
    );
}

#[gpui::test]
fn empty_retains_three_rows_of_height_and_no_hoverable_body_rows(cx: &mut TestAppContext) {
    let facts = Rc::new(RefCell::new(None));
    let (_, cx) = cx.add_window_view(|_, cx| Fixture {
        facts: facts.clone(),
        empty: true,
        focus: cx.focus_handle(),
        root_focus: cx.focus_handle(),
        cells: Rc::new(RefCell::new(vec![])),
    });
    draw(cx);
    let recorded = facts.borrow();
    let current = recorded.as_ref().unwrap();
    assert!(current.rows.is_empty());
    assert!(current.decorative_active_id.is_none());
    assert!(current.bounds.size.height - current.header_bounds.unwrap().size.height >= px(111.));
}
#[gpui::test]
fn accessibility_preserves_table_rows_headers_cells_and_selection(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, cx| Fixture {
        facts: Rc::new(RefCell::new(None)),
        empty: false,
        focus: cx.focus_handle(),
        root_focus: cx.focus_handle(),
        cells: Rc::new(RefCell::new(vec![])),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        for role in ["Table", "Row", "ColumnHeader", "Cell"] {
            assert!(
                nodes.values().any(|node| node["aria"]["role"] == role),
                "Missing table semantic role {role}"
            );
        }
    });
}

#[gpui::test]
fn pointer_motion_within_one_row_updates_position_without_requesting_redraw(
    cx: &mut TestAppContext,
) {
    let focus = cx.update(|cx| cx.focus_handle());
    let bounds = |y| {
        Rc::new(Cell::new(Some(Bounds::new(
            gpui::point(px(0.), px(y)),
            gpui::size(px(200.), px(37.)),
        ))))
    };
    let mut state = Runtime {
        rows: vec![
            Registration {
                id: "alice".into(),
                index: 0,
                focus: focus.clone(),
                bounds: bounds(0.),
                selected: false,
                _subscriptions: vec![],
            },
            Registration {
                id: "bob".into(),
                index: 1,
                focus,
                bounds: bounds(37.),
                selected: false,
                _subscriptions: vec![],
            },
        ],
        bounds: Bounds::default(),
        header_bounds: Rc::new(Cell::new(None)),
        body_bounds: Rc::new(Cell::new(None)),
        visible_range: None,
        pointer: Some(gpui::point(px(10.), px(10.))),
        keyboard_owner: false,
    };
    let same_row = gpui::point(px(50.), px(20.));
    assert!(!state.move_pointer(same_row));
    assert_eq!(state.pointer, Some(same_row));
    assert!(state.move_pointer(gpui::point(px(50.), px(45.))));
    state.keyboard_owner = true;
    assert!(state.move_pointer(gpui::point(px(51.), px(45.))));
    assert!(!state.keyboard_owner);
}

struct VirtualFixture {
    count: usize,
    fade: Option<crate::ScrollFade>,
    scroll: gpui::UniformListScrollHandle,
    other_scroll: gpui::UniformListScrollHandle,
    calls: Rc<RefCell<Vec<usize>>>,
    facts: Rc<RefCell<Option<TableFacts>>>,
    other_facts: Rc<RefCell<Option<TableFacts>>>,
    show_other: bool,
}
fn virtual_appearance() -> TableAppearance {
    TableAppearance {
        root: StyleRefinement::default()
            .text_size(px(12.))
            .line_height(px(20.)),
        header: StyleRefinement::default().h(px(20.)),
        row_height: px(20.),
        ..Default::default()
    }
}
impl Render for VirtualFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let calls = self.calls.clone();
        let facts = self.facts.clone();
        let mut table = DataTable::new("virtual-members", self.count, move |index, _, _| {
            calls.borrow_mut().push(index);
            TableRow::new(
                format!("row-{index}"),
                [format!("Member {index}"), format!("Role {index}")],
            )
        })
        .columns([
            TableColumn::new("name", "Name").width(px(160.)),
            TableColumn::new("role", "Role").flex(1.),
        ])
        .appearance(virtual_appearance())
        .viewport_height(px(100.))
        .track_scroll(&self.scroll)
        .accessibility_label("Virtual members")
        .selected(["row-5000", "row-5001"])
        .empty(TableEmpty::new("No members yet"))
        .presentation(TablePresentation::new().above(move |current, _, _| {
            *facts.borrow_mut() = Some(current.clone());
            gpui::Empty.into_any_element()
        }));
        if let Some(fade) = self.fade {
            table = table.scroll_fade(fade);
        }
        let mut root = div().w(px(500.)).flex().flex_col().child(table);
        if self.show_other {
            let facts = self.other_facts.clone();
            root = root.child(
                DataTable::new("other-members", 20, |index, _, _| {
                    TableRow::new(format!("row-{index}"), [format!("Other {index}")])
                })
                .columns([TableColumn::new("name", "Name").flex(1.)])
                .appearance(virtual_appearance())
                .viewport_height(px(60.))
                .track_scroll(&self.other_scroll)
                .presentation(TablePresentation::new().above(move |current, _, _| {
                    *facts.borrow_mut() = Some(current.clone());
                    gpui::Empty.into_any_element()
                })),
            );
        }
        root
    }
}
fn virtual_fixture(
    cx: &mut TestAppContext,
) -> (gpui::Entity<VirtualFixture>, &mut gpui::VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, _| VirtualFixture {
        count: 10_000,
        fade: None,
        scroll: gpui::UniformListScrollHandle::new(),
        other_scroll: gpui::UniformListScrollHandle::new(),
        calls: Rc::new(RefCell::new(Vec::new())),
        facts: Rc::new(RefCell::new(None)),
        other_facts: Rc::new(RefCell::new(None)),
        show_other: false,
    });
    draw(cx);
    (view, cx)
}
#[gpui::test]
fn ten_thousand_rows_generate_only_visible_rows_and_the_native_probe(cx: &mut TestAppContext) {
    let (view, cx) = virtual_fixture(cx);
    let (calls, facts) = view.read_with(cx, |view, _| {
        (
            view.calls.borrow().clone(),
            view.facts.borrow().clone().unwrap(),
        )
    });
    assert!(
        calls.len() < 40,
        "Initial draw must not generate all rows: {}",
        calls.len()
    );
    assert_eq!(facts.rows.len(), 5);
    assert_eq!(
        facts.rows.iter().map(|row| row.index).collect::<Vec<_>>(),
        (0..5).collect::<Vec<_>>()
    );
    assert!(calls.iter().all(|index| *index < 5));
    assert!(facts.rows.iter().all(|row| row.bounds.is_some()));
    assert!(facts.body_bounds.is_some());
}
#[gpui::test]
fn virtual_scroll_preserves_logical_indices_selection_and_total_ax_count(cx: &mut TestAppContext) {
    let (view, cx) = virtual_fixture(cx);
    view.update(cx, |view, _| view.calls.borrow_mut().clear());
    cx.update(|window, cx| {
        view.read(cx)
            .scroll
            .scroll_to_item(5000, gpui::ScrollStrategy::Top);
        window.refresh();
    });
    draw(cx);
    let (calls, facts) = view.read_with(cx, |view, _| {
        (
            view.calls.borrow().clone(),
            view.facts.borrow().clone().unwrap(),
        )
    });
    assert_eq!(facts.rows.first().unwrap().index, 5000);
    assert_eq!(facts.rows.last().unwrap().index, 5004);
    assert_eq!(
        facts
            .rows
            .iter()
            .filter(|row| row.selected)
            .map(|row| row.index)
            .collect::<Vec<_>>(),
        vec![5000, 5001]
    );
    assert!(
        calls
            .iter()
            .all(|index| *index == 0 || (5000..5005).contains(index)),
        "Only visible rows and the native probe may be generated: {calls:?}"
    );
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        let table = nodes
            .values()
            .find(|node| node["aria"]["label"] == "Virtual members")
            .unwrap();
        assert_eq!(table["aria"]["row_count"], 10001);
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["role"] == "Row" && node["aria"]["row_index"] == 5002)
        );
        assert!(
            nodes
                .values()
                .filter(|node| node["aria"]["role"] == "Row")
                .count()
                <= 6
        );
    });
}
#[gpui::test]
fn virtual_scroll_clamps_at_end_and_after_count_shrink(cx: &mut TestAppContext) {
    let (view, cx) = virtual_fixture(cx);
    cx.update(|window, cx| {
        view.read(cx).scroll.scroll_to_bottom();
        window.refresh();
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view
            .facts
            .borrow()
            .as_ref()
            .unwrap()
            .rows
            .last()
            .unwrap()
            .index),
        9999
    );
    view.update(cx, |view, cx| {
        view.count = 7;
        cx.notify();
    });
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.facts.borrow().clone().unwrap());
    assert!(facts.rows.iter().all(|row| row.index < 7));
    assert_eq!(facts.rows.last().unwrap().index, 6);
    view.update(cx, |view, cx| {
        view.count = 0;
        view.calls.borrow_mut().clear();
        cx.notify();
    });
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.facts.borrow().clone().unwrap());
    assert!(facts.rows.is_empty());
    assert!(view.read_with(cx, |view, _| view.calls.borrow().is_empty()));
}
#[gpui::test]
fn virtual_tables_in_one_view_keep_scroll_and_row_registration_separate(cx: &mut TestAppContext) {
    let (view, cx) = virtual_fixture(cx);
    view.update(cx, |view, cx| {
        view.show_other = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        view.read(cx)
            .scroll
            .scroll_to_item(9000, gpui::ScrollStrategy::Top);
        window.refresh();
    });
    draw(cx);
    let (first, other) = view.read_with(cx, |view, _| {
        (
            view.facts.borrow().clone().unwrap(),
            view.other_facts.borrow().clone().unwrap(),
        )
    });
    assert_eq!(first.rows.first().unwrap().index, 9000);
    assert_eq!(
        other.rows.iter().map(|row| row.index).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    assert_ne!(first.body_bounds, other.body_bounds);
}
#[test]
#[should_panic(expected = "explicit Fixed or Flex")]
fn virtual_tables_reject_auto_columns_without_generating_rows() {
    DataTable::new("invalid", 10_000, |_, _, _| {
        panic!("Factory must not be called while validating columns")
    })
    .columns([TableColumn::new("name", "Name")])
    .appearance(virtual_appearance())
    .viewport_height(px(100.))
    .validate();
}

#[gpui::test]
fn virtual_scroll_work_is_bounded_for_one_hundred_and_ten_thousand_rows(cx: &mut TestAppContext) {
    let (view, cx) = virtual_fixture(cx);
    for count in [100, 10_000] {
        view.update(cx, |view, cx| {
            view.count = count;
            cx.notify();
        });
        let mut samples = Vec::with_capacity(64);
        let mut maximum_calls = 0;
        for step in 0..64 {
            let index = (step * 977) % count;
            cx.update(|window, cx| {
                let state = view.read(cx);
                state.calls.borrow_mut().clear();
                state.scroll.scroll_to_item(index, gpui::ScrollStrategy::Top);
                window.refresh();
            });
            let start = std::time::Instant::now();
            draw(cx);
            samples.push(start.elapsed().as_secs_f64() * 1000.);
            let (calls, rows) = view.read_with(cx, |view, _| {
                (view.calls.borrow().len(), view.facts.borrow().as_ref().unwrap().rows.len())
            });
            maximum_calls = maximum_calls.max(calls);
            assert!(calls < 40, "A scroll frame must not build the dataset: count={count},calls={calls}");
            assert!(rows <= 6, "Only viewport rows may stay registered: {rows}");
        }
        samples.sort_by(f64::total_cmp);
        eprintln!("DataTable count={count} scroll_samples=64 max_factory_calls={maximum_calls} headless_draw_wall_ms p50={:.3} p95={:.3} max={:.3}; GPU/display FPS not measured", samples[31],samples[60],samples[63]);
    }
}

#[gpui::test]
fn virtual_scroll_fade_is_optional_and_preserves_body_geometry_and_lazy_rows(cx: &mut TestAppContext) {
    let (view, cx) = virtual_fixture(cx);
    let original = view.read_with(cx, |view, _| view.facts.borrow().clone().unwrap());
    cx.update(|window, _| assert!(window.painted_alpha_mask_quads().is_empty()));
    view.update(cx, |view, cx| {
        view.fade = Some(crate::ScrollFade::new(gpui::Axis::Vertical, px(24.)));
        view.calls.borrow_mut().clear();
        cx.notify();
    });
    draw(cx);
    let faded = view.read_with(cx, |view, _| view.facts.borrow().clone().unwrap());
    assert_eq!(original.body_bounds, faded.body_bounds);
    assert_eq!(original.rows[0].bounds, faded.rows[0].bounds);
    cx.update(|window, _| {
        let masks = window.painted_alpha_mask_quads();
        assert!(!masks.is_empty(), "Opting in must paint the shared alpha mask");
        let body = faded.body_bounds.unwrap();
        let scale = window.scale_factor();
        for quad in masks {
            assert!(quad.bounds.origin.y.0 >= f32::from(body.origin.y) * scale - 0.01,
                "The header must remain outside the body fade");
            assert!(quad.bounds.bottom().0 <= f32::from(body.bottom()) * scale + 0.01,
                "The mask must remain inside the body viewport");
        }
    });
    cx.update(|window, cx| {
        view.read(cx).scroll.scroll_to_item(5000, gpui::ScrollStrategy::Top);
        window.refresh();
    });
    draw(cx);
    view.read_with(cx, |view, _| {
        let facts = view.facts.borrow();
        let facts = facts.as_ref().unwrap();
        assert_eq!(facts.rows.first().unwrap().index, 5000);
        assert!(view.calls.borrow().len() < 40, "Fading must preserve virtualization");
    });
}
