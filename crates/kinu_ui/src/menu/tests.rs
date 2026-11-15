use super::*;
use crate::test_support::{click, draw, key};
use gpui::{AppContext, Entity, Modifiers, Render, TestAppContext, VisualTestContext, point};

gpui::actions!(menu_fixture, [AncestorHome, AncestorLetter]);
struct Fixture {
    open: bool,
    accept: bool,
    root_disabled: bool,
    modality: PopupModality,
    requests: Vec<(bool, MenuOpenChangeReason)>,
    invoked: Vec<u8>,
    trigger: FocusHandle,
    child: FocusHandle,
    include_child: bool,
    ancestor_calls: usize,
    decorate_trigger: bool,
    hover_open: bool,
    hover_offset: Pixels,
    geometry: Rc<Cell<Option<crate::popup::PopupGeometry>>>,
    highlighted: Rc<std::cell::Cell<Option<u8>>>,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|view, value: &(bool, MenuOpenChangeReason), _, cx| {
            view.requests.push(*value);
            if view.accept {
                view.open = value.0;
            }
            cx.notify();
        });
        let invoke = cx.listener(|view, value: &u8, _, cx| {
            view.invoked.push(*value);
            cx.notify();
        });
        let mut trigger = Button::new("menu-trigger")
            .track_focus(&self.trigger)
            .accessibility_label("Actions")
            .w(px(100.))
            .h(px(28.))
            .child("Actions");
        trigger.control.element = trigger
            .control
            .element
            .debug_selector(|| "menu-trigger".into());
        let geometry = self.geometry.clone();
        let mut first = div()
            .w(px(160.))
            .h(px(28.))
            .debug_selector(|| "copy".into())
            .child("Copy")
            .on_prepainted(move |_, window, _| {
                geometry.set(window.element_context::<crate::popup::PopupGeometry>().map(|value| *value));
            });
        if self.include_child {
            first = first.child(Button::new("child").track_focus(&self.child).child("Child"));
        }
        let observe = |value| {
            let highlighted = self.highlighted.clone();
            move |state: MenuItemState| {
                if state.highlighted {
                    highlighted.set(Some(value));
                }
                StyleRefinement::default()
            }
        };
        let menu = Menu::new("menu", self.open)
            .disabled(self.root_disabled)
            .open_on_hover(self.hover_open)
            .side_offset(self.hover_offset)
            .modality(self.modality)
            .trigger(trigger)
            .content(div().border_1().w(px(160.)))
            .item(
                MenuItem::new("copy", 1, "Copy")
                    .content(first)
                    .state_style(observe(1)),
            )
            .item(
                MenuItem::new("paste", 2, "Paste")
                    .state_style(observe(2))
                    .disabled(true)
                    .content(
                        div()
                            .h(px(28.))
                            .debug_selector(|| "paste".into())
                            .child("Paste"),
                    ),
            )
            .separator(div().h(px(1.)).debug_selector(|| "separator".into()))
            .item(
                MenuItem::new("delete", 3, "Delete")
                    .state_style(observe(3))
                    .content(
                        div()
                            .h(px(28.))
                            .debug_selector(|| "delete".into())
                            .child("Delete"),
                    ),
            )
            .on_open_change(move |open, reason, window, cx| change(&(open, reason), window, cx))
            .on_invoke(move |value, window, cx| invoke(value, window, cx));
        let menu = if self.decorate_trigger {
            menu.trigger_presentation(|button, _, _| {
                crate::Tooltip::new("trigger-tooltip", false)
                    .trigger(button)
                    .content(div().child("Full actions label"))
                    .into_any_element()
            })
        } else {
            menu
        };
        div()
            .key_context("MenuFixture")
            .p(px(40.))
            .on_action(cx.listener(|view, _: &AncestorHome, _, _| view.ancestor_calls += 1))
            .on_action(cx.listener(|view, _: &AncestorLetter, _, _| view.ancestor_calls += 1))
            .child(menu)
            .child(
                Button::new("outside")
                    .w(px(100.))
                    .h(px(28.))
                    .child("Outside"),
            )
    }
}
fn setup(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("home", AncestorHome, Some("MenuFixture")),
            KeyBinding::new("d", AncestorLetter, Some("MenuFixture")),
        ])
    });
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        open: false,
        accept: true,
        root_disabled: false,
        modality: PopupModality::Modal,
        requests: Vec::new(),
        invoked: Vec::new(),
        trigger: cx.focus_handle(),
        child: cx.focus_handle(),
        include_child: false,
        ancestor_calls: 0,
        decorate_trigger: false,
        hover_open: false,
        hover_offset: px(0.),
        geometry: Rc::new(Cell::new(None)),
        highlighted: Rc::new(std::cell::Cell::new(None)),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    (view, cx)
}
#[gpui::test]
fn keyboard_navigation_keeps_disabled_commands_discoverable_without_invoking_them(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    cx.update(|window, cx| view.read(cx).trigger.clone().focus(window, cx));
    draw(cx);
    key(cx, "down");
    cx.run_until_parked();
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.open));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    draw(cx);
    key(cx, "down");
    assert_eq!(view.read_with(cx, |v, _| v.highlighted.get()), Some(2));
    key(cx, "enter");
    assert!(view.read_with(cx, |v, _| v.open));
    assert!(view.read_with(cx, |v, _| v.invoked.is_empty()));
    key(cx, "end");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.invoked.clone()), [3]);
    assert!(!view.read_with(cx, |v, _| v.open));
    cx.update(|window, cx| assert!(view.read(cx).trigger.is_focused(window)));
    key(cx, "space");
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    draw(cx);
    key(cx, "home");
    key(cx, "space");
    assert_eq!(view.read_with(cx, |v, _| v.invoked.clone()), [3, 1]);
}
#[gpui::test]
fn pointer_activation_and_dismissal_respect_controlled_rejection_and_dynamic_disabled(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    view.update(cx, |v, cx| {
        v.accept = false;
        cx.notify();
    });
    draw(cx);
    click(cx, "menu-trigger");
    assert!(!view.read_with(cx, |v, _| v.open));
    assert_eq!(
        view.read_with(cx, |v, _| v.requests.last().copied()),
        Some((true, MenuOpenChangeReason::TriggerPress))
    );
    view.update(cx, |v, cx| {
        v.accept = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "menu-trigger");
    let copy = cx.debug_bounds("copy").unwrap().center();
    cx.simulate_mouse_move(copy, None, Modifiers::default());
    draw(cx);
    let separator = cx.debug_bounds("separator").unwrap().center();
    cx.simulate_mouse_move(separator, None, Modifiers::default());
    draw(cx);
    key(cx, "enter");
    assert!(
        view.read_with(cx, |view, _| view.invoked.is_empty()),
        "leaving a command for a separator must disarm Enter"
    );
    click(cx, "paste");
    assert!(view.read_with(cx, |v, _| v.open));
    assert!(view.read_with(cx, |v, _| v.invoked.is_empty()));
    click(cx, "delete");
    assert_eq!(view.read_with(cx, |v, _| v.invoked.clone()), [3]);
    click(cx, "menu-trigger");
    view.update(cx, |v, cx| {
        v.root_disabled = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "copy");
    assert_eq!(view.read_with(cx, |v, _| v.invoked.clone()), [3]);
    key(cx, "escape");
    assert!(!view.read_with(cx, |v, _| v.open));
    view.update(cx, |v, cx| {
        v.root_disabled = false;
        cx.notify();
    });
    draw(cx);
    click(cx, "menu-trigger");
    cx.simulate_click(point(px(5.), px(5.)), Modifiers::default());
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.open));
}
#[gpui::test]
fn menu_and_command_nodes_have_real_roles_names_and_relations(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.update(|window, _| {
        window.simulate_a11y_activation().unwrap();
    });
    cx.run_until_parked();
    draw(cx);
    click(cx, "menu-trigger");
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        let menu = nodes
            .values()
            .find(|node| node["aria"]["role"] == "Menu")
            .unwrap();
        let trigger = nodes
            .values()
            .find(|node| node["aria"]["label"] == "Actions")
            .unwrap();
        assert_eq!(
            trigger["aria"]["controls"],
            gpui::private::serde_json::json!([menu["accesskit_id"]])
        );
        assert_eq!(
            menu["aria"]["labelled_by"],
            gpui::private::serde_json::json!([trigger["accesskit_id"]])
        );
        for label in ["Copy", "Paste", "Delete"] {
            assert!(
                nodes.values().any(
                    |node| node["aria"]["role"] == "MenuItem" && node["aria"]["label"] == label
                )
            );
        }
    });
    let _ = view;
}
#[gpui::test]
fn typeahead_owns_command_focus_but_does_not_steal_keys_from_an_arbitrary_child(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    click(cx, "menu-trigger");
    key(cx, "d");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.invoked.clone()), [3]);
    assert_eq!(view.read_with(cx, |v, _| v.ancestor_calls), 0);
    view.update(cx, |v, cx| {
        v.open = true;
        v.include_child = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| view.read(cx).child.clone().focus(window, cx));
    draw(cx);
    key(cx, "home");
    key(cx, "d");
    assert_eq!(view.read_with(cx, |v, _| v.ancestor_calls), 2);
    assert_eq!(view.read_with(cx, |v, _| v.invoked.clone()), [3]);
}

mod submenu {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Request {
        Path(Vec<ElementId>, MenuOpenChangeReason),
        Root(bool, MenuOpenChangeReason),
    }
    struct BranchFixture {
        open: bool,
        path: Vec<ElementId>,
        accept_root: bool,
        accept_path: bool,
        disabled: bool,
        shown: bool,
        trigger: FocusHandle,
        requests: Vec<Request>,
        invoked: Vec<u8>,
        highlighted: Rc<Cell<Option<&'static str>>>,
        branch_state: Rc<Cell<Option<MenuSubmenuState>>>,
        command_first: bool,
        alternate_branch: bool,
        sibling_deeper: bool,
        replace_disabled_with_spacer: bool,
    }
    fn visual(label: &'static str) -> Div {
        div()
            .w(px(160.))
            .h(px(28.))
            .debug_selector(move || label.into())
            .child(label)
    }
    impl Render for BranchFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.highlighted.set(None);
            if !self.shown {
                return div().into_any_element();
            }
            let command_style = |label| {
                let highlighted = self.highlighted.clone();
                move |state: MenuItemState| {
                    if state.highlighted {
                        highlighted.set(Some(label));
                    }
                    StyleRefinement::default()
                }
            };
            let branch_style = |label| {
                let highlighted = self.highlighted.clone();
                let branch_state = self.branch_state.clone();
                move |state: MenuSubmenuState| {
                    branch_state.set(Some(state));
                    if state.highlighted {
                        highlighted.set(Some(label));
                    }
                    StyleRefinement::default()
                }
            };
            let path = cx.listener(
                |view, request: &(Vec<ElementId>, MenuOpenChangeReason), _, cx| {
                    view.requests
                        .push(Request::Path(request.0.clone(), request.1));
                    if view.accept_path {
                        view.path = request.0.clone();
                    }
                    cx.notify();
                },
            );
            let root = cx.listener(|view, request: &(bool, MenuOpenChangeReason), _, cx| {
                view.requests.push(Request::Root(request.0, request.1));
                if view.accept_root {
                    view.open = request.0;
                }
                cx.notify();
            });
            let invoked = cx.listener(|view, value: &u8, _, cx| {
                view.invoked.push(*value);
                cx.notify();
            });
            let deeper = MenuSubmenu::new("deep", "Deeper", div().w(px(160.)))
                .trigger_content(visual("Deeper"))
                .state_style(branch_style("Deeper"))
                .item(
                    MenuItem::new("child-value", 4, "Fourth")
                        .content(visual("Fourth"))
                        .state_style(command_style("Fourth")),
                );
            let branch = MenuSubmenu::new(
                if self.alternate_branch {
                    "other"
                } else {
                    "branch"
                },
                "More",
                div().w(px(160.)).border_1(),
            )
            .trigger_content(visual("More"))
            .state_style(branch_style("More"))
            .disabled(self.disabled)
            .side_offset(px(8.))
            .item(
                MenuItem::new("disabled", 2, "Disabled")
                    .disabled(true)
                    .content(visual("Disabled"))
                    .state_style(command_style("Disabled")),
            )
            .submenu(deeper)
            .item(
                MenuItem::new("last", 3, "Last")
                    .content(visual("Last"))
                    .state_style(command_style("Last")),
            );
            let branch = if self.sibling_deeper {
                branch.submenu(
                    MenuSubmenu::new("other-deep", "Other deeper", div().w(px(160.)))
                        .trigger_content(visual("Other deeper"))
                        .state_style(branch_style("Other deeper"))
                        .item(MenuItem::new("other-child", 5, "Fifth").content(visual("Fifth"))),
                )
            } else {
                branch
            };
            let mut branch = branch;
            if self.replace_disabled_with_spacer {
                branch.entries[0] = Entry::Separator(div().h(px(28.)));
            }
            let mut trigger = Button::new("branch-trigger")
                .track_focus(&self.trigger)
                .accessibility_label("Commands")
                .w(px(100.))
                .h(px(28.))
                .child("Commands");
            trigger.control.element = trigger
                .control
                .element
                .debug_selector(|| "branch-trigger".into());
            let menu = Menu::new("branch-menu", self.open)
                .open_path(self.path.clone())
                .trigger(trigger)
                .content(div().w(px(160.)).border_1());
            let command = MenuItem::new("root-last", 1, "Root last")
                .content(visual("Root last"))
                .state_style(command_style("Root last"));
            let menu = if self.command_first {
                menu.item(command).submenu(branch)
            } else {
                menu.submenu(branch).item(command)
            };
            let menu = menu
                .on_open_path_change(move |requested, reason, window, cx| {
                    path(&(requested.to_vec(), reason), window, cx)
                })
                .on_open_change(move |open, reason, window, cx| root(&(open, reason), window, cx))
                .on_invoke(move |value, window, cx| invoked(value, window, cx));
            div()
                .p(px(40.))
                .child(menu)
                .child(Button::new("branch-outside").child("Outside"))
                .into_any_element()
        }
    }
    fn setup_branch(cx: &mut TestAppContext) -> (Entity<BranchFixture>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, cx| BranchFixture {
            open: false,
            path: Vec::new(),
            accept_root: true,
            accept_path: true,
            disabled: false,
            shown: true,
            trigger: cx.focus_handle(),
            requests: Vec::new(),
            invoked: Vec::new(),
            highlighted: Rc::new(Cell::new(None)),
            branch_state: Rc::new(Cell::new(None)),
            command_first: false,
            alternate_branch: false,
            sibling_deeper: false,
            replace_disabled_with_spacer: false,
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        draw(cx);
        (view, cx)
    }
    fn next_frame(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        draw(cx);
    }
    fn advance(cx: &mut VisualTestContext, duration: Duration) {
        cx.run_until_parked();
        cx.executor().advance_clock(duration);
        cx.run_until_parked();
        draw(cx);
    }
    fn open_branch(view: &Entity<BranchFixture>, cx: &mut VisualTestContext) {
        click(cx, "branch-trigger");
        key(cx, "home");
        key(cx, "right");
        next_frame(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.path.clone()),
            [ElementId::from("branch")]
        );
    }

    #[gpui::test]
    fn controlled_branch_keyboard_reuses_each_level_and_restores_its_parent(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup_branch(cx);
        click(cx, "branch-trigger");
        key(cx, "home");
        view.update(cx, |view, cx| {
            view.accept_path = false;
            cx.notify();
        });
        draw(cx);
        key(cx, "right");
        next_frame(cx);
        assert!(view.read_with(cx, |view, _| view.path.is_empty()));
        assert!(cx.debug_bounds("Disabled").is_none());
        view.update(cx, |view, cx| {
            view.accept_path = true;
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "right");
        assert!(view.read_with(cx, |view, _| view.path.is_empty()));
        view.update(cx, |view, cx| {
            view.disabled = false;
            cx.notify();
        });
        draw(cx);
        key(cx, "right");
        next_frame(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.highlighted.get()),
            Some("Disabled")
        );
        key(cx, "enter");
        assert!(view.read_with(cx, |view, _| view.invoked.is_empty()));
        key(cx, "down");
        key(cx, "right");
        next_frame(cx);
        assert_eq!(view.read_with(cx, |view, _| view.path.len()), 2);
        assert_eq!(
            view.read_with(cx, |view, _| view.highlighted.get()),
            Some("Fourth")
        );
        key(cx, "escape");
        assert_eq!(view.read_with(cx, |view, _| view.path.len()), 1);
        assert!(view.read_with(cx, |view, _| view.open));
        key(cx, "left");
        assert!(view.read_with(cx, |view, _| view.path.is_empty()));
        assert_eq!(
            view.read_with(cx, |view, _| view.highlighted.get()),
            Some("More")
        );
        key(cx, "right");
        next_frame(cx);
        key(cx, "l");
        assert_eq!(
            view.read_with(cx, |view, _| view.highlighted.get()),
            Some("Last")
        );
        key(cx, "enter");
        assert_eq!(view.read_with(cx, |view, _| view.invoked.clone()), [3]);
        assert!(!view.read_with(cx, |view, _| view.open));
        cx.update(|window, cx| assert!(view.read(cx).trigger.is_focused(window)));
    }

    #[gpui::test]
    fn full_branch_close_requests_path_then_root_with_independent_acceptance(
        cx: &mut TestAppContext,
    ) {
        for (accept_path, accept_root) in
            [(false, false), (false, true), (true, false), (true, true)]
        {
            let (view, cx) = setup_branch(cx);
            open_branch(&view, cx);
            view.update(cx, |view, cx| {
                view.accept_path = accept_path;
                view.accept_root = accept_root;
                view.requests.clear();
                cx.notify();
            });
            draw(cx);
            key(cx, "end");
            key(cx, "enter");
            assert_eq!(view.read_with(cx, |view, _| view.invoked.clone()), [3]);
            assert_eq!(
                view.read_with(cx, |view, _| view.requests.clone()),
                [
                    Request::Path(
                        Vec::new(),
                        MenuOpenChangeReason::Dismiss(PopupDismissReason::Selection)
                    ),
                    Request::Root(
                        false,
                        MenuOpenChangeReason::Dismiss(PopupDismissReason::Selection)
                    ),
                ]
            );
            assert_eq!(view.read_with(cx, |view, _| view.open), !accept_root);
            assert_eq!(
                view.read_with(cx, |view, _| view.path.is_empty()),
                accept_path
            );
            if accept_root {
                assert!(
                    cx.debug_bounds("Last").is_none(),
                    "a rejected path clear cannot keep a child interactive after root closure"
                );
            }
        }
    }

    #[gpui::test]
    fn sibling_submenus_switch_grandchildren_without_pointer_reentry(cx: &mut TestAppContext) {
        let (view, cx) = setup_branch(cx);
        view.update(cx, |view, cx| {
            view.sibling_deeper = true;
            cx.notify();
        });
        draw(cx);
        click(cx, "branch-trigger");
        let row = cx.debug_bounds("More").unwrap();
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        for (label, branch, leaf) in [
            ("Deeper", "deep", "Fourth"),
            ("Other deeper", "other-deep", "Fifth"),
            ("Deeper", "deep", "Fourth"),
        ] {
            let row = cx.debug_bounds(label).unwrap();
            cx.simulate_mouse_move(row.center(), None, Modifiers::default());
            draw(cx);
            advance(cx, Duration::from_millis(100));
            assert_eq!(
                view.read_with(cx, |view, _| view.path.clone()),
                [ElementId::from("branch"), ElementId::from(branch)],
                "direct hover must expand {label} without leaving the menu"
            );
            assert!(cx.debug_bounds(leaf).is_some());
        }
    }

    #[gpui::test]
    fn removing_pending_last_submenu_cancels_hover_intent(cx: &mut TestAppContext) {
        let (view, cx) = setup_branch(cx);
        view.update(cx, |view, cx| {
            view.sibling_deeper = true;
            cx.notify();
        });
        draw(cx);
        open_branch(&view, cx);
        let row = cx.debug_bounds("Other deeper").unwrap();
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(50));
        view.update(cx, |view, cx| {
            view.sibling_deeper = false;
            cx.notify();
        });
        draw(cx);
        advance(cx, Duration::from_millis(100));
        assert_eq!(view.read_with(cx, |view, _| view.path.clone()), [ElementId::from("branch")]);
        assert!(cx.debug_bounds("Fifth").is_none());
    }

    #[gpui::test]
    fn reindexing_rows_preserves_hover_intent_for_the_same_submenu_id(cx: &mut TestAppContext) {
        let (view, cx) = setup_branch(cx);
        view.update(cx, |view, cx| {
            view.sibling_deeper = true;
            cx.notify();
        });
        draw(cx);
        open_branch(&view, cx);
        let row = cx.debug_bounds("Other deeper").unwrap();
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(50));
        view.update(cx, |view, cx| {
            view.replace_disabled_with_spacer = true;
            cx.notify();
        });
        draw(cx);
        assert_eq!(cx.debug_bounds("Other deeper").unwrap(), row,
            "the hovered submenu stays under the stationary pointer while its row index changes");
        advance(cx, Duration::from_millis(50));
        assert_eq!(
            view.read_with(cx, |view, _| view.path.clone()),
            [ElementId::from("branch"), ElementId::from("other-deep")]
        );
        assert!(cx.debug_bounds("Fifth").is_some());
        assert!(cx.debug_bounds("Fourth").is_none());
    }

    #[gpui::test]
    fn keyboard_closure_cancels_pending_sibling_submenu_hover(cx: &mut TestAppContext) {
        for close_key in ["escape", "left"] {
            let (view, cx) = setup_branch(cx);
            view.update(cx, |view, cx| {
                view.sibling_deeper = true;
                cx.notify();
            });
            draw(cx);
            open_branch(&view, cx);
            let first = cx.debug_bounds("Deeper").unwrap();
            cx.simulate_mouse_move(first.center(), None, Modifiers::default());
            draw(cx);
            advance(cx, Duration::from_millis(100));
            assert_eq!(view.read_with(cx, |view, _| view.path.len()), 2);
            let sibling = cx.debug_bounds("Other deeper").unwrap();
            cx.simulate_mouse_move(sibling.center(), None, Modifiers::default());
            draw(cx);
            advance(cx, Duration::from_millis(99));
            key(cx, close_key);
            let closed_path = view.read_with(cx, |view, _| view.path.clone());
            assert!(closed_path.len() < 2);
            advance(cx, Duration::from_millis(101));
            assert_eq!(
                view.read_with(cx, |view, _| view.path.clone()),
                closed_path,
                "{close_key} must not let a pending pointer intent reopen a submenu"
            );
        }
    }

    #[gpui::test]
    fn submenu_first_entry_from_previous_row_opens_without_reentry(cx: &mut TestAppContext) {
        let (view, cx) = setup_branch(cx);
        view.update(cx, |view, cx| {
            view.command_first = true;
            cx.notify();
        });
        draw(cx);
        click(cx, "branch-trigger");
        let previous = cx.debug_bounds("Root last").unwrap();
        let row = cx.debug_bounds("More").unwrap();
        cx.simulate_mouse_move(previous.center(), None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        let first_path = view.read_with(cx, |view, _| view.path.clone());
        cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        let reentry_path = view.read_with(cx, |view, _| view.path.clone());
        assert_eq!(reentry_path, [ElementId::from("branch")]);
        let previous = cx.debug_bounds("Disabled").unwrap();
        let deeper = cx.debug_bounds("Deeper").unwrap();
        cx.simulate_mouse_move(previous.center(), None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(deeper.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        let grandchild_path = view.read_with(cx, |view, _| view.path.clone());
        assert_eq!(
            (first_path, grandchild_path),
            (
                vec![ElementId::from("branch")],
                vec![ElementId::from("branch"), ElementId::from("deep")]
            ),
            "A preceding row's exit must not cancel the newly entered submenu's 100ms intent; reentry={reentry_path:?}"
        );
    }

    #[gpui::test]
    fn hover_open_first_activation_keeps_parent_focus_then_toggles(cx: &mut TestAppContext) {
        for activation in ["enter", "space"] {
            let (view, cx) = setup_branch(cx);
            click(cx, "branch-trigger");
            let row = cx.debug_bounds("More").unwrap();
            cx.simulate_mouse_move(row.center(), None, Modifiers::default());
            draw(cx);
            advance(cx, Duration::from_millis(100));
            assert_eq!(
                view.read_with(cx, |v, _| v.path.clone()),
                [ElementId::from("branch")]
            );
            key(cx, activation);
            assert_eq!(
                view.read_with(cx, |v, _| v.path.clone()),
                [ElementId::from("branch")]
            );
            assert_eq!(
                view.read_with(cx, |v, _| v.highlighted.get()),
                Some("More"),
                "first {activation} after hover must preserve the real parent-row focus"
            );
            key(cx, activation);
            assert!(
                view.read_with(cx, |v, _| v.path.is_empty()),
                "second {activation} must close only the child"
            );
            assert!(view.read_with(cx, |v, _| v.open));
            key(cx, activation);
            next_frame(cx);
            assert_eq!(
                view.read_with(cx, |v, _| v.highlighted.get()),
                Some("Disabled"),
                "activation of a closed branch enters its first discoverable row"
            );
            key(cx, "escape");
            key(cx, "right");
            next_frame(cx);
            let row = cx.debug_bounds("More").unwrap();
            cx.simulate_mouse_move(row.center(), None, Modifiers::default());
            draw(cx);
            key(cx, "right");
            next_frame(cx);
            assert_eq!(
                view.read_with(cx, |v, _| v.path.len()),
                1,
                "Right is navigation into the child, not repeated activation"
            );
            assert_eq!(
                view.read_with(cx, |v, _| v.highlighted.get()),
                Some("Disabled")
            );
        }
    }

    #[gpui::test]
    fn activation_origin_tracks_accepted_branch_and_survives_rejected_close(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup_branch(cx);
        click(cx, "branch-trigger");
        let row = cx.debug_bounds("More").unwrap();
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        key(cx, "enter");
        view.update(cx, |v, cx| {
            v.accept_path = false;
            v.requests.clear();
            cx.notify();
        });
        draw(cx);
        key(cx, "enter");
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |v, _| v.path.clone()),
            [ElementId::from("branch")]
        );
        assert_eq!(
            view.read_with(cx, |v, _| v.requests.clone()),
            [
                Request::Path(Vec::new(), MenuOpenChangeReason::Keyboard),
                Request::Path(Vec::new(), MenuOpenChangeReason::Keyboard),
            ],
            "a rejected close must not revert to hover-first activation or enter the child"
        );
        view.update(cx, |v, cx| {
            v.disabled = true;
            v.requests.clear();
            cx.notify();
        });
        draw(cx);
        key(cx, "enter");
        assert!(view.read_with(cx, |v, _| v.requests.is_empty()));
        view.update(cx, |v, cx| {
            v.disabled = false;
            v.accept_path = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "enter");
        assert!(view.read_with(cx, |v, _| v.path.is_empty()));
        // A fresh hover opening must receive a fresh first-activation allowance.
        cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        key(cx, "space");
        assert_eq!(view.read_with(cx, |v, _| v.highlighted.get()), Some("More"));
        key(cx, "space");
        cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        view.update(cx, |v, cx| {
            v.alternate_branch = true;
            v.path = vec![ElementId::from("other")];
            cx.notify();
        });
        draw(cx);
        let row = cx.debug_bounds("More").unwrap();
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        key(cx, "enter");
        assert!(
            view.read_with(cx, |v, _| v.path.is_empty()),
            "another accepted branch must not inherit a prior branch's hover allowance"
        );
        cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        // Dropping the root releases its transient activation history.
        view.update(cx, |v, cx| {
            v.shown = false;
            cx.notify();
        });
        draw(cx);
        view.update(cx, |v, cx| {
            v.shown = true;
            cx.notify();
        });
        draw(cx);
        let row = cx.debug_bounds("More").unwrap();
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        key(cx, "enter");
        assert!(
            view.read_with(cx, |v, _| v.path.is_empty()),
            "an externally retained open path is not a fresh hover opening after root remount"
        );
        key(cx, "m");
        key(cx, "space");
        assert!(
            view.read_with(cx, |v, _| v.path.is_empty()),
            "typing Space must remain typeahead, not branch activation"
        );
    }

    #[gpui::test]
    fn submenu_hover_delay_cancels_and_preserves_diagonal_passage(cx: &mut TestAppContext) {
        let (view, cx) = setup_branch(cx);
        click(cx, "branch-trigger");
        let row = cx.debug_bounds("More").unwrap();
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(99));
        assert!(view.read_with(cx, |view, _| view.path.is_empty()));
        cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        assert!(view.read_with(cx, |view, _| view.path.is_empty()));
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        assert_eq!(view.read_with(cx, |view, _| view.path.len()), 1);
        key(cx, "escape");
        assert!(
            view.read_with(cx, |view, _| view.path.is_empty()),
            "Escape from the hover-focused parent must close its top child"
        );
        assert!(view.read_with(cx, |view, _| view.open));
        cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(100));
        assert_eq!(view.read_with(cx, |view, _| view.path.len()), 1);
        let child = cx.debug_bounds("Last").unwrap();
        let exit = point(row.right() - px(1.), row.center().y);
        cx.simulate_mouse_move(exit, None, Modifiers::default());
        draw(cx);
        let gap = point((row.right() + child.left()) / 2., row.center().y + px(2.));
        cx.simulate_mouse_move(gap, None, Modifiers::default());
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.path.len()), 1);
        cx.simulate_mouse_move(child.center(), None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(40));
        assert_eq!(view.read_with(cx, |view, _| view.path.len()), 1);
        cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.path.is_empty()));
        cx.simulate_mouse_move(row.center(), None, Modifiers::default());
        draw(cx);
        view.update(cx, |view, cx| {
            view.shown = false;
            view.requests.clear();
            cx.notify();
        });
        draw(cx);
        advance(cx, Duration::from_millis(100));
        assert!(view.read_with(cx, |view, _| view.requests.is_empty()));
    }

    #[gpui::test]
    fn submenu_ax_relations_and_close_preserve_root_owned_names(cx: &mut TestAppContext) {
        let (view, cx) = setup_branch(cx);
        cx.update(|window, _| {
            window.simulate_a11y_activation().unwrap();
        });
        cx.run_until_parked();
        draw(cx);
        open_branch(&view, cx);
        cx.update(|window, _| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let nodes = tree["nodes"].as_object().unwrap();
            let trigger = nodes
                .values()
                .find(|node| node["aria"]["label"] == "More")
                .unwrap();
            let target = &trigger["aria"]["controls"][0];
            let menu = nodes
                .values()
                .find(|node| &node["accesskit_id"] == target)
                .unwrap();
            assert_eq!(trigger["aria"]["role"], "MenuItem");
            assert_eq!(menu["aria"]["role"], "Menu");
            assert_eq!(
                menu["aria"]["labelled_by"],
                gpui::private::serde_json::json!([trigger["accesskit_id"]])
            );
        });
        for expected_depth in [0, 1] {
            cx.update(|window, cx| {
                let tree: gpui::private::serde_json::Value =
                    gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                        .unwrap();
                let node = tree["nodes"]
                    .as_object()
                    .unwrap()
                    .values()
                    .find(|node| node["aria"]["label"] == "More")
                    .unwrap();
                let target_node = gpui::accesskit::NodeId(
                    node["accesskit_id"].as_str().unwrap().parse().unwrap(),
                );
                window.simulate_a11y_action(
                    gpui::accesskit::ActionRequest {
                        action: gpui::accesskit::Action::Click,
                        target_tree: gpui::accesskit::TreeId::ROOT,
                        target_node,
                        data: None,
                    },
                    cx,
                );
            });
            draw(cx);
            assert_eq!(
                view.read_with(cx, |view, _| view.path.len()),
                expected_depth
            );
            assert!(view.read_with(cx, |view, _| view.open));
        }
        view.update(cx, |view, _| view.requests.clear());
        click(cx, "branch-trigger");
        assert!(
            !view.read_with(cx, |view, _| view.open),
            "root trigger must close the tree; observed requests: {:?}",
            view.read_with(cx, |view, _| view.requests.clone()),
        );
        open_branch(&view, cx);
        key(cx, "escape");
        assert!(view.read_with(cx, |view, _| view.open));
        cx.update(|window, _| {
            let tree = window.debug_a11y_tree_json().unwrap();
            assert!(
                !tree.contains("Disabled"),
                "closed child commands must leave live AX"
            );
        });
        key(cx, "escape");
        assert!(!view.read_with(cx, |view, _| view.open));
    }
}

mod choice_rows {
    use super::*;
    use crate::Selection;
    use std::cell::RefCell;

    #[derive(Clone)]
    struct RadioValue {
        id: u8,
        metadata: &'static str,
    }
    impl PartialEq for RadioValue {
        fn eq(&self, other: &Self) -> bool {
            self.id == other.id
        }
    }
    type Observed = Rc<RefCell<Vec<(&'static str, MenuChoiceState)>>>;
    #[derive(IntoElement)]
    struct Probe {
        observed: Observed,
    }
    impl RenderOnce for Probe {
        fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
            self.observed.borrow_mut().push((
                "layout",
                *window
                    .element_context::<MenuChoiceState>()
                    .expect("choice drawing facts"),
            ));
            let prepaint = self.observed.clone();
            gpui::canvas(
                move |_, window, _| {
                    prepaint.borrow_mut().push((
                        "prepaint",
                        *window
                            .element_context::<MenuChoiceState>()
                            .expect("choice prepaint facts"),
                    ));
                },
                move |_, _, window, _| {
                    self.observed.borrow_mut().push((
                        "paint",
                        *window
                            .element_context::<MenuChoiceState>()
                            .expect("choice paint facts"),
                    ));
                },
            )
            .size(px(1.))
        }
    }
    struct ChoicesFixture {
        open: bool,
        path: Vec<ElementId>,
        checks: Selection<&'static str>,
        radio: Selection<RadioValue>,
        accept_value: bool,
        accept_close: bool,
        nested: bool,
        close: bool,
        root_disabled: bool,
        group_disabled: bool,
        row_disabled: bool,
        shown: bool,
        trigger: FocusHandle,
        check_requests: Vec<Selection<&'static str>>,
        radio_requests: Vec<Selection<RadioValue>>,
        invoked: Vec<u8>,
        events: Vec<&'static str>,
        facts: Rc<Cell<Option<MenuChoiceState>>>,
        observed: Observed,
    }
    fn content(label: &'static str) -> Div {
        div()
            .w(px(180.))
            .h(px(28.))
            .debug_selector(move || label.into())
            .child(label)
    }
    impl Render for ChoicesFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if !self.shown {
                return div().into_any_element();
            }
            let checks = cx.listener(|view, value: &Selection<&'static str>, _, cx| {
                view.check_requests.push(value.clone());
                view.events.push("value");
                if view.accept_value {
                    view.checks = value.clone();
                }
                cx.notify();
            });
            let radio = cx.listener(|view, value: &Selection<RadioValue>, _, cx| {
                view.radio_requests.push(value.clone());
                view.events.push("value");
                if view.accept_value {
                    view.radio = value.clone();
                }
                cx.notify();
            });
            let opened = cx.listener(|view, value: &bool, _, cx| {
                view.events.push("root");
                if *value || view.accept_close {
                    view.open = *value;
                }
                cx.notify();
            });
            let path = cx.listener(|view, path: &Vec<ElementId>, _, cx| {
                view.events.push("path");
                view.path = path.clone();
                cx.notify();
            });
            let invoke = cx.listener(|view, value: &u8, _, cx| {
                view.invoked.push(*value);
                cx.notify();
            });
            let facts = self.facts.clone();
            let observed = self.observed.clone();
            let editor = MenuChoices::new("editor", self.checks.clone())
                .label("Editor")
                .disabled(self.group_disabled)
                .item(
                    MenuChoice::new("line-numbers", "line", "Line numbers").content_with_state(
                        move |state| {
                            facts.set(Some(state));
                            content("Line numbers").child(gpui::deferred(Probe { observed }))
                        },
                    ),
                )
                .item(
                    MenuChoice::new("word-wrap", "wrap", "Word wrap")
                        .disabled(self.row_disabled)
                        .close_on_activate(self.close)
                        .content_with_state(|_| content("Word wrap")),
                )
                .item(
                    MenuChoice::new("sidebar", "sidebar", "Sidebar")
                        .content_with_state(|_| content("Sidebar")),
                )
                .on_value_change(move |value, window, cx| checks(value, window, cx));
            let theme = MenuChoices::new("theme", self.radio.clone())
                .label("Theme")
                .item(
                    MenuChoice::new(
                        "light",
                        RadioValue {
                            id: 0,
                            metadata: "registered-light",
                        },
                        "Light",
                    )
                    .content_with_state(|_| content("Light")),
                )
                .item(
                    MenuChoice::new(
                        "dark",
                        RadioValue {
                            id: 1,
                            metadata: "registered-dark",
                        },
                        "Dark",
                    )
                    .close_on_activate(self.close)
                    .content_with_state(|_| content("Dark")),
                )
                .on_value_change(move |value, window, cx| radio(value, window, cx));
            let mut trigger = Button::new("choice-trigger")
                .track_focus(&self.trigger)
                .accessibility_label("Settings")
                .w(px(100.))
                .h(px(28.))
                .child("Settings");
            trigger.control.element = trigger
                .control
                .element
                .debug_selector(|| "choice-trigger".into());
            let mut menu = Menu::new("settings", self.open)
                .open_path(self.path.clone())
                .disabled(self.root_disabled)
                .trigger(trigger)
                .content(div().w(px(180.)))
                .item(MenuItem::new("run", 9, "Run").content(content("Run")))
                .on_open_change(move |value, _, window, cx| opened(&value, window, cx))
                .on_open_path_change(move |value, _, window, cx| path(&value.to_vec(), window, cx))
                .on_invoke(move |value, window, cx| invoke(value, window, cx));
            menu = if self.nested {
                menu.submenu(
                    MenuSubmenu::new("more-settings", "More settings", div().w(px(180.)))
                        .trigger_content(content("More settings"))
                        .choices(editor)
                        .choices(theme),
                )
            } else {
                menu.choices(editor).choices(theme)
            };
            div().p(px(40.)).child(menu).into_any_element()
        }
    }
    fn setup_choices(cx: &mut TestAppContext) -> (Entity<ChoicesFixture>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, cx| ChoicesFixture {
            open: false,
            path: Vec::new(),
            checks: Selection::Multiple(vec!["line"]),
            radio: Selection::Single(Some(RadioValue {
                id: 1,
                metadata: "current-dark",
            })),
            accept_value: true,
            accept_close: true,
            nested: false,
            close: false,
            root_disabled: false,
            group_disabled: false,
            row_disabled: false,
            shown: true,
            trigger: cx.focus_handle(),
            check_requests: Vec::new(),
            radio_requests: Vec::new(),
            invoked: Vec::new(),
            events: Vec::new(),
            facts: Rc::new(Cell::new(None)),
            observed: Rc::new(RefCell::new(Vec::new())),
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        draw(cx);
        (view, cx)
    }
    fn settle(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        draw(cx);
    }
    fn node(cx: &mut VisualTestContext, label: &str) -> gpui::private::serde_json::Value {
        cx.update(|window, _| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .find(|node| node["aria"]["label"] == label)
                .expect("live named node")
                .clone()
        })
    }
    fn ax_click(cx: &mut VisualTestContext, label: &str) {
        let node = node(cx, label);
        let target_node =
            gpui::accesskit::NodeId(node["accesskit_id"].as_str().unwrap().parse().unwrap());
        cx.update(|window, cx| {
            window.simulate_a11y_action(
                gpui::accesskit::ActionRequest {
                    action: gpui::accesskit::Action::Click,
                    target_tree: gpui::accesskit::TreeId::ROOT,
                    target_node,
                    data: None,
                },
                cx,
            )
        });
        draw(cx);
    }

    #[gpui::test]
    fn choices_share_navigation_but_only_activation_proposes_typed_values(cx: &mut TestAppContext) {
        let (view, cx) = setup_choices(cx);
        click(cx, "choice-trigger");
        key(cx, "home");
        key(cx, "down");
        assert!(view.read_with(cx, |view, _| view.check_requests.is_empty()));
        key(cx, "space");
        assert_eq!(
            view.read_with(cx, |view, _| view.checks.clone()),
            Selection::Multiple(Vec::new())
        );
        key(cx, "down");
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |view, _| view.checks.clone()),
            Selection::Multiple(vec!["wrap"])
        );
        assert!(view.read_with(cx, |view, _| view.open));
        key(cx, "down");
        key(cx, "down");
        assert!(view.read_with(cx, |view, _| view.radio_requests.is_empty()));
        key(cx, "space");
        key(cx, "space");
        assert_eq!(view.read_with(cx, |view, _| view.radio_requests.len()), 2);
        assert_eq!(
            view.read_with(cx, |view, _| match &view.radio {
                Selection::Single(Some(value)) => (value.id, value.metadata),
                _ => panic!("radio stays selected"),
            }),
            (0, "registered-light")
        );
        let before = view.read_with(cx, |view, _| view.check_requests.len());
        key(cx, "l");
        key(cx, "space");
        assert_eq!(
            view.read_with(cx, |view, _| view.check_requests.len()),
            before,
            "typing Space is query text,not a checkbox press"
        );
        assert!(view.read_with(cx, |view, _| view.invoked.is_empty()));
        key(cx, "home");
        key(cx, "enter");
        assert_eq!(view.read_with(cx, |view, _| view.invoked.clone()), [9]);
        assert!(!view.read_with(cx, |view, _| view.open));
        view.update(cx, |view, cx| {
            view.open = true;
            view.checks = Selection::Multiple(vec!["line", "wrap"]);
            view.check_requests.clear();
            cx.notify();
        });
        draw(cx);
        for label in ["Sidebar", "Word wrap"] {
            let position = cx.debug_bounds(label).unwrap().center();
            cx.simulate_mouse_move(position, None, Modifiers::default());
            draw(cx);
            click(cx, label);
        }
        assert_eq!(
            view.read_with(cx, |view, _| view.checks.clone()),
            Selection::Multiple(vec!["line", "sidebar"])
        );
        let pointer = cx.update(|window, _| window.mouse_position());
        key(cx, "up");
        assert_eq!(
            view.read_with(cx, |view, _| view.checks.clone()),
            Selection::Multiple(vec!["line", "sidebar"]),
            "Up moves focus without changing values"
        );
        assert!(
            view.read_with(cx, |view, _| view.facts.get().unwrap().highlighted),
            "Up from the second checkbox focuses/highlights the first while pointer remains over the second"
        );
        key(cx, "space");
        assert_eq!(
            view.read_with(cx, |view, _| view.checks.clone()),
            Selection::Multiple(vec!["sidebar"]),
            "the stationary pointer must not redirect keyboard activation to Sidebar"
        );
        assert_eq!(view.read_with(cx, |view, _| view.check_requests.len()), 3);
        cx.update(|window, _| assert_eq!(window.mouse_position(), pointer));
    }

    #[gpui::test]
    fn choice_rejection_and_close_are_independent_in_nested_menus(cx: &mut TestAppContext) {
        for radio in [false, true] {
            for (accept_value, accept_close) in
                [(false, false), (false, true), (true, false), (true, true)]
            {
                let (view, cx) = setup_choices(cx);
                view.update(cx, |view, cx| {
                    view.nested = true;
                    view.close = true;
                    view.accept_value = accept_value;
                    view.accept_close = accept_close;
                    view.checks = Selection::Multiple(vec!["unregistered", "line"]);
                    cx.notify();
                });
                draw(cx);
                click(cx, "choice-trigger");
                key(cx, "end");
                key(cx, "right");
                settle(cx);
                assert_eq!(view.read_with(cx, |view, _| view.path.len()), 1);
                if radio {
                    key(cx, "end");
                } else {
                    key(cx, "home");
                    key(cx, "down");
                }
                view.update(cx, |view, _| view.events.clear());
                key(cx, "enter");
                assert_eq!(
                    view.read_with(cx, |view, _| view.events.clone()),
                    ["value", "path", "root"]
                );
                assert_eq!(view.read_with(cx, |view, _| view.open), !accept_close);
                assert!(view.read_with(cx, |view, _| view.path.is_empty()));
                assert!(view.read_with(cx, |view, _| view.invoked.is_empty()));
                if radio {
                    assert_eq!(view.read_with(cx, |view, _| view.radio_requests.len()), 1);
                    assert_eq!(
                        view.read_with(cx, |view, _| match &view.radio {
                            Selection::Single(Some(value)) => (value.id, value.metadata),
                            _ => panic!("radio does not clear"),
                        }),
                        (
                            1,
                            if accept_value {
                                "registered-dark"
                            } else {
                                "current-dark"
                            }
                        )
                    );
                } else {
                    assert_eq!(view.read_with(cx, |view, _| view.check_requests.len()), 1);
                    let mut expected = vec!["unregistered", "line"];
                    if accept_value {
                        expected.push("wrap");
                    }
                    assert_eq!(
                        view.read_with(cx, |view, _| view.checks.clone()),
                        Selection::Multiple(expected)
                    );
                }
            }
        }
    }

    #[gpui::test]
    fn choice_roles_checked_state_and_drawing_facts_follow_only_accepted_values(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup_choices(cx);
        cx.update(|window, _| {
            window.simulate_a11y_activation().unwrap();
        });
        cx.run_until_parked();
        draw(cx);
        click(cx, "choice-trigger");
        for (label, role, checked) in [
            ("Line numbers", "MenuItemCheckBox", "True"),
            ("Word wrap", "MenuItemCheckBox", "False"),
            ("Light", "MenuItemRadio", "False"),
            ("Dark", "MenuItemRadio", "True"),
        ] {
            let node = node(cx, label);
            assert_eq!(node["aria"]["role"], role);
            assert_eq!(node["aria"]["toggled"], checked);
        }
        ax_click(cx, "Dark");
        assert_eq!(view.read_with(cx, |view, _| view.radio_requests.len()), 1);
        assert_eq!(
            view.read_with(cx, |view, _| match &view.radio {
                Selection::Single(Some(value)) => value.metadata,
                _ => panic!("radio stays selected"),
            }),
            "registered-dark"
        );
        view.update(cx, |view, cx| {
            view.group_disabled = true;
            view.close = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "home");
        key(cx, "down");
        key(cx, "enter");
        ax_click(cx, "Word wrap");
        assert!(view.read_with(cx, |view, _| view.check_requests.is_empty()));
        assert!(view.read_with(cx, |view, _| view.open));
        assert!(view.read_with(cx, |view, _| view.facts.get().unwrap().disabled));
        view.update(cx, |view, cx| {
            view.group_disabled = false;
            view.row_disabled = true;
            view.close = false;
            view.checks = Selection::Single(None);
            view.observed.borrow_mut().clear();
            cx.notify();
        });
        draw(cx);
        assert_eq!(node(cx, "Line numbers")["aria"]["role"], "MenuItemRadio");
        ax_click(cx, "Word wrap");
        assert!(view.read_with(cx, |view, _| view.check_requests.is_empty()));
        ax_click(cx, "Line numbers");
        assert_eq!(
            view.read_with(cx, |view, _| view.checks.clone()),
            Selection::Single(Some("line"))
        );
        assert_eq!(node(cx, "Line numbers")["aria"]["toggled"], "True");
        let observed = view.read_with(cx, |view, _| view.observed.borrow().clone());
        for phase in ["layout", "prepaint", "paint"] {
            assert!(
                observed
                    .iter()
                    .any(|(observed_phase, state)| *observed_phase == phase
                        && state.checked
                        && !state.disabled),
                "current drawing facts in {phase}"
            );
        }
        view.update(cx, |view, cx| {
            view.root_disabled = true;
            cx.notify();
        });
        draw(cx);
        ax_click(cx, "Line numbers");
        assert_eq!(view.read_with(cx, |view, _| view.check_requests.len()), 1);
        key(cx, "escape");
        assert!(!view.read_with(cx, |view, _| view.open));
        cx.update(|window, _| {
            assert!(
                !window
                    .debug_a11y_tree_json()
                    .unwrap()
                    .contains("Line numbers")
            )
        });
    }

    #[test]
    #[should_panic(
        expected = "menu choices duplicate-group: row second at position 1 duplicates the value of row first at position 0"
    )]
    fn duplicate_choice_values_report_group_rows_and_positions_without_debug_bound() {
        Menu::<()>::new("duplicate-menu", false).choices(
            MenuChoices::new("duplicate-group", Selection::Single(None))
                .item(MenuChoice::new(
                    "first",
                    RadioValue {
                        id: 1,
                        metadata: "a",
                    },
                    "First",
                ))
                .item(MenuChoice::new(
                    "second",
                    RadioValue {
                        id: 1,
                        metadata: "b",
                    },
                    "Second",
                )),
        );
    }
}

mod long_list {
    use super::*;

    struct LongFixture {
        open: bool,
        path: Vec<ElementId>,
        choices: bool,
        row_count: usize,
        selection: crate::Selection<usize>,
        invoked: Vec<usize>,
        trigger: FocusHandle,
        outside: FocusHandle,
    }
    fn row(index: usize) -> Div {
        div()
            .w(px(160.))
            .h(px(28.))
            .debug_selector(move || format!("long-row-{index}"))
            .child(if index == 39 {
                "Zulu".to_string()
            } else {
                format!("Command {index}")
            })
    }
    fn surface(selector: &'static str) -> Div {
        div()
            .w(px(220.))
            .min_h(px(100.))
            .max_h(px(140.))
            .p(px(6.))
            .border_2()
            .border_color(gpui::rgb(0x171717))
            .debug_selector(move || selector.into())
    }
    impl Render for LongFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut trigger = Button::new("long-trigger")
                .track_focus(&self.trigger)
                .w(px(100.))
                .h(px(28.))
                .child("Commands");
            trigger.control.element = trigger
                .control
                .element
                .debug_selector(|| "long-trigger".into());
            let mut menu = Menu::<usize>::new("long-menu", self.open)
                .modality(PopupModality::NonModal)
                .trigger(trigger)
                .content(surface("long-surface"))
                .open_path(self.path.clone());
            if self.choices {
                let mut group =
                    MenuChoices::new("long-choices", self.selection.clone()).label("Options");
                for index in 0..self.row_count {
                    group = group.item(
                        MenuChoice::new(
                            ("option", index),
                            index,
                            if index == 39 {
                                "Zulu".to_string()
                            } else {
                                format!("Command {index}")
                            },
                        )
                        .content_with_state(move |_| row(index)),
                    );
                }
                let change = cx.listener(|view, value: &crate::Selection<usize>, _, cx| {
                    view.selection = value.clone();
                    cx.notify();
                });
                menu =
                    menu.choices(group.on_value_change(move |value, w, cx| change(value, w, cx)));
            } else {
                for index in 0..self.row_count {
                    if index == 1 {
                        let mut branch =
                            MenuSubmenu::new("long-branch", "Branch", surface("long-child"))
                                .trigger_content(row(index))
                                .side_offset(px(8.));
                        for child in 0..40 {
                            branch = branch.item(
                                MenuItem::new(("child", child), child, format!("Child {child}"))
                                    .content(
                                        div()
                                            .h(px(28.))
                                            .w(px(160.))
                                            .debug_selector(move || format!("long-child-{child}"))
                                            .child(format!("Child {child}")),
                                    ),
                            );
                        }
                        menu = menu.submenu(branch);
                    } else {
                        menu = menu.item(
                            MenuItem::new(
                                ("command", index),
                                index,
                                if index == 39 {
                                    "Zulu".to_string()
                                } else {
                                    format!("Command {index}")
                                },
                            )
                            .content(row(index)),
                        );
                    }
                }
            }
            let open = cx.listener(|view, open: &bool, _, cx| {
                view.open = *open;
                cx.notify();
            });
            let path = cx.listener(|view, path: &Vec<ElementId>, _, cx| {
                view.path = path.clone();
                cx.notify();
            });
            let invoked = cx.listener(|view, value: &usize, _, cx| {
                view.invoked.push(*value);
                cx.notify();
            });
            div()
                .p(px(40.))
                .child(
                    menu.on_open_change(move |v, _, w, cx| open(&v, w, cx))
                        .on_open_path_change(move |v, _, w, cx| path(&v.to_vec(), w, cx))
                        .on_invoke(move |v, w, cx| invoked(v, w, cx)),
                )
                .child(
                    Button::new("long-outside")
                        .track_focus(&self.outside)
                        .child("Outside"),
                )
        }
    }
    fn setup_long(
        cx: &mut TestAppContext,
        choices: bool,
    ) -> (Entity<LongFixture>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, cx| LongFixture {
            open: false,
            path: Vec::new(),
            choices,
            row_count: 40,
            selection: crate::Selection::Multiple(Vec::new()),
            invoked: Vec::new(),
            trigger: cx.focus_handle(),
            outside: cx.focus_handle(),
        });
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        draw(cx);
        (view, cx)
    }
    fn frame(cx: &mut VisualTestContext) {
        cx.update(|w, cx| w.simulate_next_frame(cx));
        cx.run_until_parked();
        draw(cx);
    }
    fn wheel_at(cx: &mut VisualTestContext, position: Point<Pixels>, delta: f32) {
        cx.simulate_event(gpui::ScrollEvent {
            position,
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(delta))),
            modifiers: Modifiers::default(),
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        });
        draw(cx);
    }
    fn assert_visible(
        cx: &mut VisualTestContext,
        selector: &'static str,
        surface: &'static str,
    ) -> Bounds<Pixels> {
        let row = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} has no real prepaint bounds in {surface}"));
        let viewport = cx.debug_bounds(surface).unwrap();
        assert!(
            row.top() >= viewport.top() + px(2.) && row.bottom() <= viewport.bottom() - px(2.),
            "{selector} must be visible inside {surface}: row={row:?}, viewport={viewport:?}"
        );
        row
    }
    #[gpui::test]
    fn long_list_keyboard_reveals_real_rows_and_clicks_them(cx: &mut TestAppContext) {
        let (view, cx) = setup_long(cx, false);
        cx.update(|w, cx| view.read(cx).trigger.clone().focus(w, cx));
        draw(cx);
        key(cx, "down");
        frame(cx);
        assert_visible(cx, "long-row-0", "long-surface");
        key(cx, "end");
        let last = assert_visible(cx, "long-row-39", "long-surface");
        cx.simulate_click(last.center(), Modifiers::default());
        draw(cx);
        assert_eq!(view.read_with(cx, |v, _| v.invoked.clone()), [39]);
        assert!(!view.read_with(cx, |v, _| v.open));
        key(cx, "up");
        frame(cx);
        assert_visible(cx, "long-row-39", "long-surface");
        key(cx, "home");
        assert_visible(cx, "long-row-0", "long-surface");
        key(cx, "z");
        assert_visible(cx, "long-row-39", "long-surface");
    }
    #[gpui::test]
    fn long_list_wheel_keeps_caller_dimensions_and_reopen_resets_offset(cx: &mut TestAppContext) {
        let (view, cx) = setup_long(cx, false);
        click(cx, "long-trigger");
        frame(cx);
        let viewport = cx.debug_bounds("long-surface").unwrap();
        assert_eq!(viewport.size, size(px(220.), px(140.)));
        let before = cx.debug_bounds("long-row-0").unwrap();
        wheel_at(cx, viewport.center(), -84.);
        let moved = cx.debug_bounds("long-row-0").unwrap();
        assert!(
            moved.top() < before.top(),
            "wheel must move actual row geometry"
        );
        let visible = assert_visible(cx, "long-row-4", "long-surface");
        cx.simulate_mouse_move(visible.center(), None, Modifiers::default());
        draw(cx);
        frame(cx);
        assert_eq!(
            cx.debug_bounds("long-row-4").unwrap(),
            visible,
            "hover and rerender must not replay keyboard reveal"
        );
        assert_eq!(cx.debug_bounds("long-surface").unwrap(), viewport);
        key(cx, "escape");
        click(cx, "long-trigger");
        frame(cx);
        assert_eq!(
            assert_visible(cx, "long-row-0", "long-surface"),
            before,
            "accepted reopen starts at offset zero"
        );
        view.update(cx, |v, cx| {
            v.row_count = 1;
            cx.notify();
        });
        draw(cx);
        assert_eq!(
            cx.debug_bounds("long-surface").unwrap().size,
            size(px(220.), px(100.)),
            "caller min-height survives the shared viewport"
        );
    }
    #[gpui::test]
    fn long_list_groups_and_child_levels_reveal_without_scroll_dismissal(cx: &mut TestAppContext) {
        let (view, cx) = setup_long(cx, true);
        click(cx, "long-trigger");
        frame(cx);
        key(cx, "end");
        let last = assert_visible(cx, "long-row-39", "long-surface");
        cx.simulate_click(last.center(), Modifiers::default());
        draw(cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            crate::Selection::Multiple(vec![39])
        );
        view.update(cx, |v, cx| {
            v.row_count = 3;
            cx.notify();
        });
        draw(cx);
        assert!(
            view.read_with(cx, |v, _| v.open),
            "removing the focused menu row must preserve the open menu"
        );
        key(cx, "home");
        assert_visible(cx, "long-row-0", "long-surface");
        key(cx, "escape");
        view.update(cx, |v, cx| {
            v.choices = false;
            v.row_count = 40;
            cx.notify();
        });
        draw(cx);
        click(cx, "long-trigger");
        frame(cx);
        key(cx, "home");
        key(cx, "down");
        key(cx, "right");
        frame(cx);
        key(cx, "end");
        assert_visible(cx, "long-child-39", "long-child");
        let child_before = cx.debug_bounds("long-child").unwrap();
        let parent = cx.debug_bounds("long-surface").unwrap();
        // Keep the pointer in viewport padding, outside command-row hover regions.
        wheel_at(cx, point(parent.left() + px(4.), parent.center().y), -84.);
        assert_eq!(
            view.read_with(cx, |v, _| v.path.clone()),
            [ElementId::from("long-branch")],
            "scroll alone does not request submenu dismissal"
        );
        let child_after = cx.debug_bounds("long-child").unwrap();
        assert!(
            child_after.top() < child_before.top(),
            "child position follows its actual scrolled row anchor"
        );
        key(cx, "escape");
        key(cx, "right");
        frame(cx);
        assert_visible(cx, "long-child-0", "long-child");
        cx.update(|window, cx| view.read(cx).outside.clone().focus(window, cx));
        view.update(cx, |v, cx| {
            v.path.clear();
            v.row_count = 1;
            cx.notify();
        });
        draw(cx);
        cx.update(|window, cx| {
            assert!(
                view.read(cx).outside.is_focused(window),
                "removing rows must not steal an explicitly focused external control"
            )
        });
    }
}

#[test]
fn static_groups_do_not_add_submenu_path_segments() {
    let entries = vec![Entry::Group(
        MenuGroup::new("group").label("Tools").submenu(
            MenuSubmenu::new("branch", "More", div()).item(MenuItem::new("inside", 1u8, "Inside")),
        ),
    )];
    validate_entry_ids(&entries, &[]);
    let branch = entries_at_path(&entries, &[ElementId::from("branch")]);
    assert!(matches!(&branch[0], Entry::Command(item) if item.label == "Inside"));
}
#[test]
#[should_panic(expected = "duplicate item ID")]
fn static_groups_share_the_same_level_item_identity_namespace() {
    let entries = vec![
        Entry::Group(MenuGroup::new("first").item(MenuItem::new("duplicate", 1u8, "First"))),
        Entry::Group(MenuGroup::new("second").item(MenuItem::new("duplicate", 2u8, "Second"))),
    ];
    validate_entry_ids(&entries, &[]);
}

struct GroupFixture {
    open: bool,
    path: Vec<ElementId>,
    invoked: Vec<u8>,
    label: SharedString,
    glyph_calls: Rc<Cell<usize>>,
}
impl Render for GroupFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let glyph_calls = self.glyph_calls.clone();
        let appearance = MenuAppearance::new(
            |_| StyleRefinement::default().w(px(200.)).p(px(4.)),
            |_| MenuRowAppearance {
                row: StyleRefinement::default().flex().h(px(32.)).gap(px(8.)),
                label: StyleRefinement::default(),
                icon: StyleRefinement::default().size(px(12.)),
                shortcut: StyleRefinement::default().ml_auto(),
                indicator: StyleRefinement::default().size(px(12.)),
                indicator_placement: MenuIndicatorPlacement::Trailing,
            },
        )
        .indicator(move |_| {
            glyph_calls.set(glyph_calls.get() + 1);
            div().size(px(12.)).into_any_element()
        });
        let view = cx.entity().downgrade();
        let invoked = cx.listener(|view, value: &u8, _, cx| {
            view.invoked.push(*value);
            cx.notify();
        });
        let path = cx.listener(|view, path: &Vec<ElementId>, _, cx| {
            view.path = path.clone();
            cx.notify();
        });
        Menu::new("grouped", self.open)
            .appearance(appearance)
            .content(div())
            .trigger(Button::new("trigger").child("Open"))
            .open_path(self.path.clone())
            .group(
                MenuGroup::new("tools")
                    .label(self.label.clone())
                    .item(
                        MenuItem::new("first", 1, "First")
                            .shortcut("Ctrl+1")
                            .icon(div),
                    )
                    .group(
                        MenuGroup::new("nested-static").submenu(
                            MenuSubmenu::new("branch", "More", div())
                                .item(MenuItem::new("inside", 2, "Inside")),
                        ),
                    ),
            )
            .item(MenuItem::new("last", 3, "Last"))
            .choices(
                MenuChoices::new("settings", crate::Selection::Single(Some("on")))
                    .item(MenuChoice::new("choice", "on", "Enabled")),
            )
            .on_open_path_change(move |values, _, window, cx| path(&values.to_vec(), window, cx))
            .on_invoke(move |value, window, cx| invoked(value, window, cx))
            .on_open_change(move |open, _, _, cx| {
                if let Some(view) = view.upgrade() {
                    view.update(cx, |view, cx| {
                        view.open = open;
                        cx.notify();
                    });
                }
            })
    }
}
#[gpui::test]
fn static_group_navigation_reuses_the_flat_collection_and_native_submenus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| GroupFixture {
        open: true,
        path: Vec::new(),
        invoked: Vec::new(),
        label: "Tools".into(),
        glyph_calls: Rc::new(Cell::new(0)),
    });
    draw(cx);
    key(cx, "home");
    key(cx, "down");
    key(cx, "right");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.path.clone()),
        vec![ElementId::from("branch")]
    );
    let parent_focus = cx.update(|window, cx| window.focused(cx));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    draw(cx);
    let child_focus = cx.update(|window, cx| window.focused(cx));
    assert!(child_focus.is_some());
    assert_ne!(
        parent_focus, child_focus,
        "the submenu takes focus on its next frame"
    );
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.invoked.clone()), vec![2]);
    assert!(!view.read_with(cx, |view, _| view.open));
}
#[gpui::test]
fn group_names_have_stable_native_owners_and_no_heading_or_focus_entry(cx: &mut TestAppContext) {
    let calls = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view(|_, _| GroupFixture {
        open: true,
        path: Vec::new(),
        invoked: Vec::new(),
        label: "Tools".into(),
        glyph_calls: calls.clone(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.run_until_parked();
    draw(cx);
    let before = cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert!(!nodes.values().any(|node| node["aria"]["role"] == "Heading"));
        assert_eq!(
            nodes
                .values()
                .filter(|node| matches!(
                    node["aria"]["role"].as_str(),
                    Some("MenuItem" | "MenuItemRadio")
                ))
                .count(),
            4
        );
        nodes
            .values()
            .find(|node| node["aria"]["role"] == "Group" && node["aria"]["label"] == "Tools")
            .unwrap()["accesskit_id"]
            .clone()
    });
    view.update(cx, |view, cx| {
        view.label = "Utilities".into();
        cx.notify();
    });
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let owner = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["role"] == "Group" && node["aria"]["label"] == "Utilities")
            .unwrap();
        assert_eq!(owner["accesskit_id"], before);
    });
    assert!(
        calls.get() > 0,
        "native row assembly requests fresh indicator glyphs"
    );
}

#[gpui::test]
fn native_row_icon_defaults_do_not_override_explicit_icon_dimensions(cx: &mut TestAppContext) {
    struct Icons;
    impl Render for Icons {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Menu::new("icon-menu", true)
                .trigger(Button::new("trigger").child("Open"))
                .content(div().w(px(200.)))
                .appearance(MenuAppearance::new(
                    |_| StyleRefinement::default(),
                    |_| MenuRowAppearance {
                        row: StyleRefinement::default().flex().items_center().h(px(32.)),
                        icon: StyleRefinement::default().size(px(16.)),
                        ..MenuRowAppearance::default()
                    },
                ))
                .item(MenuItem::new("default", 1u8, "Default").icon(|| {
                    div()
                        .id("default-glyph")
                        .debug_selector(|| "default-glyph".into())
                }))
                .item(MenuItem::new("custom", 2u8, "Custom").icon(|| {
                    div()
                        .id("custom-glyph")
                        .size(px(18.))
                        .debug_selector(|| "custom-glyph".into())
                }))
        }
    }
    let (_, cx) = cx.add_window_view(|_, _| Icons);
    draw(cx);
    assert_eq!(
        cx.debug_bounds("default-glyph").unwrap().size,
        size(px(16.), px(16.))
    );
    assert_eq!(
        cx.debug_bounds("custom-glyph").unwrap().size,
        size(px(18.), px(18.))
    );
}

#[gpui::test]
fn caller_activation_can_prevent_the_menu_trigger_default(cx: &mut TestAppContext) {
    struct Prevented {
        open: bool,
        activations: usize,
        requests: usize,
    }
    impl Render for Prevented {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let activation = cx.listener(|view, _: &gpui::ClickEvent, window, _| {
                view.activations += 1;
                window.prevent_default();
            });
            let requested = cx.listener(|view, open: &bool, _, cx| {
                view.requests += 1;
                view.open = *open;
                cx.notify();
            });
            Menu::new("prevented-menu", self.open)
                .trigger(
                    Button::new("prevented-trigger")
                        .w(px(100.))
                        .h(px(32.))
                        .child("Open")
                        .on_click(activation),
                )
                .content(div().w(px(160.)))
                .item(MenuItem::new("item", 1u8, "First"))
                .on_open_change(move |open, _, window, cx| requested(&open, window, cx))
        }
    }
    let (view, cx) = cx.add_window_view(|_, _| Prevented {
        open: false,
        activations: 0,
        requests: 0,
    });
    draw(cx);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    draw(cx);
    key(cx, "space");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| (view.open, view.activations, view.requests)),
        (false, 2, 0)
    );
    key(cx, "enter");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| (view.open, view.activations, view.requests)),
        (false, 3, 0)
    );
}

#[test]
fn per_item_parts_refine_global_presentation_without_visual_variant_tags() {
    let facts = MenuRowState {
        kind: MenuRowKind::Command,
        highlighted: true,
        disabled: false,
        inset: true,
    };
    let global = MenuAppearance::new(
        |_| StyleRefinement::default(),
        |_| MenuRowAppearance {
            row: StyleRefinement::default().text_color(gpui::rgb(0x123456)),
            icon: StyleRefinement::default().text_color(gpui::rgb(0x654321)),
            indicator_placement: MenuIndicatorPlacement::Leading,
            ..MenuRowAppearance::default()
        },
    );
    let customize = move |state: MenuRowState, mut parts: MenuRowAppearance| {
        assert_eq!(state, facts);
        assert_eq!(parts.row.text.color, Some(gpui::rgb(0x123456).into()));
        assert_eq!(parts.indicator_placement, MenuIndicatorPlacement::Leading);
        parts.row = parts.row.text_color(gpui::rgb(0xff0000));
        parts
    };
    let rows = [
        MenuItem::new("command", 1u8, "Command")
            .row_appearance(customize)
            .data,
        MenuChoice::new("choice", 1u8, "Choice")
            .row_appearance(customize)
            .data,
        MenuSubmenu::<u8>::new("branch", "Branch", div())
            .row_appearance(customize)
            .data,
    ];
    for row in rows {
        let parts = row.presentation(facts, Some(&global)).unwrap();
        assert_eq!(parts.row.text.color, Some(gpui::rgb(0xff0000).into()));
        assert_eq!(parts.icon.text.color, Some(gpui::rgb(0x654321).into()));
    }
    assert!(RowData::default().presentation(facts, None).is_none());
    let standalone = MenuItem::new("standalone", 1u8, "Standalone").row_appearance(|_, parts| {
        MenuRowAppearance {
            row: parts.row.text_color(gpui::rgb(0xabcdef)),
            ..parts
        }
    });
    assert_eq!(
        standalone
            .data
            .presentation(facts, None)
            .unwrap()
            .row
            .text
            .color,
        Some(gpui::rgb(0xabcdef).into())
    );
}

struct PresentationFixture {
    open: bool,
    path: Vec<ElementId>,
    samples: Rc<std::cell::RefCell<Vec<MenuListPresentation>>>,
    rows: Rc<std::cell::RefCell<HashMap<(ElementId, ElementId), MenuIconPresentation>>>,
}
impl Render for PresentationFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, value: &bool, _, cx| { this.open = *value; cx.notify(); });
        let path = cx.listener(|this, value: &Vec<ElementId>, _, cx| { this.path = value.clone(); cx.notify(); });
        let samples = self.samples.clone();
        let rows = self.rows.clone();
        let parts = MenuPartsPresentation::new()
            .decorative_active_row(|facts| {
                if facts.keyboard_origin {
                    return facts.keyboard_focused.as_ref()
                        .filter(|id| facts.rows.iter().any(|row| &row.id == *id && row.enabled)).cloned();
                }
                let Some(position) = facts.pointer_position else {
                    return facts.focused.as_ref().filter(|id| facts.rows.iter()
                        .any(|row| &row.id == *id && row.enabled)).cloned();
                };
                facts.rows.iter().filter(|row| row.enabled).filter_map(|row| {
                    Some((&row.id, row.bounds?))
                }).min_by(|(_, a), (_, b)| {
                    f32::from(a.center().y - position.y).abs()
                        .total_cmp(&f32::from(b.center().y - position.y).abs())
                }).map(|(id, _)| id.clone())
            })
            .row(move |facts, parts| { rows.borrow_mut().insert((facts.owner_id.clone(), facts.id.clone()), facts.clone()); parts });
        Menu::new("presentation-menu", self.open)
            .focus_first_item()
            .trigger(Button::new("presentation-trigger").w(px(100.)).h(px(28.)).child("Actions"))
            .content(div().w(px(288.)))
            .appearance(MenuAppearance::new(|_| StyleRefinement::default().w(px(288.)).p(px(4.)), |_| {
                MenuRowAppearance { row: StyleRefinement::default().h(px(36.)), ..Default::default() }
            }))
            .parts_presentation(parts)
            .list_layers(MenuListLayers::new().behind(move |facts, _, _| {
                samples.borrow_mut().push(facts.clone()); div().into_any_element()
            }))
            .item(MenuItem::new("first", 0, "First"))
            .item(MenuItem::new("disabled", 1, "Disabled").disabled(true))
            .submenu(MenuSubmenu::new("branch", "Branch", div())
                .item(MenuItem::new("first", 2, "Child")))
            .open_path(self.path.clone())
            .on_open_change(move |value, _, window, cx| open(&value, window, cx))
            .on_open_path_change(move |value, _, window, cx| path(&value.to_vec(), window, cx))
    }
}
#[gpui::test]
fn presentation_layers_share_registered_row_facts_without_replacing_navigation(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| PresentationFixture {
        open: false, path: Vec::new(), samples: Default::default(), rows: Default::default(),
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    cx.simulate_click(gpui::point(px(20.), px(12.)), Modifiers::default());
    draw(cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    draw(cx);
    draw(cx);
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.samples.borrow().last().unwrap().clone());
    assert!(facts.open);
    assert_eq!(facts.rows.len(), 3);
    assert!(facts.rows.iter().all(|row| row.bounds.is_some()));
    assert_eq!(facts.decorative_active_id, Some("first".into()));
    let row = view.read_with(cx, |view, _| view.rows.borrow()[&(facts.owner_id.clone(), ElementId::from("first"))].clone());
    assert!(row.decorative_active);
    assert_eq!(facts.focused, Some("first".into()));
    assert!(!facts.keyboard_origin, "pointer opening must not be relabeled as keyboard input");
    let registered = facts.rows.clone();
    let before_redraw = view.read_with(cx, |view, _| view.samples.borrow().len());
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.samples.borrow().len()) > before_redraw);
    assert!(view.read_with(cx, |view, _| Rc::ptr_eq(
        &registered, &view.samples.borrow().last().unwrap().rows,
    )));
    key(cx, "down");
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.samples.borrow().last().unwrap().clone());
    assert_eq!(facts.keyboard_focused, Some("disabled".into()));
    assert!(facts.decorative_active_id.is_none());
    key(cx, "down");
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.samples.borrow().last().unwrap().clone());
    assert_eq!(facts.decorative_active_id, Some("branch".into()));
    key(cx, "right");
    draw(cx);
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.path.clone()), vec![ElementId::from("branch")]);
    let samples = view.read_with(cx, |view, _| view.samples.borrow().clone());
    let child = samples.iter().rev().find(|facts| facts.owner_id != samples[0].owner_id)
        .expect("actual deferred child must publish its own owner facts");
    assert_eq!(child.rows.len(), 1);
    assert_eq!(child.rows[0].id, ElementId::from("first"));
    let child_icon = view.read_with(cx, |view, _| {
        view.rows.borrow()[&(child.owner_id.clone(), ElementId::from("first"))].clone()
    });
    assert_ne!(row.owner_id, child_icon.owner_id);
    assert_eq!(row.id, child_icon.id);

    assert!(samples.iter().rev().any(|facts| facts.rows.iter().any(|row| {
        row.id == "branch".into() && matches!(row.kind, MenuRowKind::Submenu { open: true })
    }) && facts.decorative_active_id == Some("branch".into())));
}

#[derive(Clone, Copy, Debug)]
enum WidthConstraint {
    Minimum,
    Match,
}
#[derive(Clone, Copy, Debug)]
enum SurfaceWidth {
    Intrinsic,
    Definite(f32),
}
struct WidthFixture {
    open: bool,
    trigger_width: f32,
    surface_width: SurfaceWidth,
    constraint: WidthConstraint,
    surface: Rc<Cell<Option<Bounds<Pixels>>>>,
}
impl Render for WidthFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let surface = self.surface.clone();
        let change = cx.listener(|this, value: &bool, _, cx| { this.open = *value; cx.notify(); });
        let content = div().relative().child(
            gpui::canvas(move |bounds, window, _| {
                surface.set(Some(window.element_to_window(bounds)));
            }, |_, _, _, _| {}).absolute().inset_0(),
        );
        let content = match self.surface_width {
            SurfaceWidth::Intrinsic => content,
            SurfaceWidth::Definite(width) => content.w(px(width)),
        };
        let menu = Menu::new("width-menu", self.open)
            .trigger(Button::new("width-trigger").w(px(self.trigger_width)).h(px(28.)).child("Actions"))
            .content(content)
            .item(MenuItem::new("item", (), "Item").content(div().w(px(288.)).h(px(36.))))
            .on_open_change(move |value, _, window, cx| change(&value, window, cx));
        match self.constraint {
            WidthConstraint::Minimum => menu.min_anchor_width(px(0.)),
            WidthConstraint::Match => menu.match_anchor_width(),
        }
    }
}
#[gpui::test]
fn minimum_anchor_width_preserves_source_width_while_matching_still_tracks_the_trigger(cx: &mut TestAppContext) {
    for (trigger_width, constraint, surface_width, expected) in [
        (100., WidthConstraint::Minimum, SurfaceWidth::Definite(288.), 288.),
        (400., WidthConstraint::Minimum, SurfaceWidth::Definite(288.), 400.),
        (100., WidthConstraint::Match, SurfaceWidth::Definite(288.), 288.),
        (400., WidthConstraint::Match, SurfaceWidth::Definite(288.), 400.),
        (100., WidthConstraint::Match, SurfaceWidth::Intrinsic, 100.),
        (400., WidthConstraint::Match, SurfaceWidth::Intrinsic, 400.),
    ] {
        let (view, cx) = cx.add_window_view(|_, _| WidthFixture {
            open: false, trigger_width, constraint, surface_width, surface: Default::default(),
        });
        cx.update(|window, _| window.activate_window());
        draw(cx);
        cx.simulate_click(point(px(20.), px(12.)), Modifiers::default());
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.open));
        let width = view.read_with(cx, |view, _| view.surface.get().expect("native menu surface bounds").size.width);
        assert_eq!(width, px(expected), "trigger_width={trigger_width} constraint={constraint:?} surface_width={surface_width:?}");
    }
}

#[derive(Clone, Copy)]
enum MaskPlacement {
    WholeSurface,
    InteriorList,
}
struct MaskFixture {
    open: bool,
    path: Vec<ElementId>,
    placement: MaskPlacement,
    masks: Rc<Cell<usize>>,
}
impl Render for MaskFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|this, value: &bool, _, cx| { this.open = *value; cx.notify(); });
        let path = cx.listener(|this, value: &Vec<ElementId>, _, cx| { this.path = value.clone(); cx.notify(); });
        let mut parts = MenuPartsPresentation::new();
        if matches!(self.placement, MaskPlacement::InteriorList) {
            parts = parts.list_style(StyleRefinement::default().flex().flex_col().p(px(4.)));
        }
        let masks = self.masks.clone();
        Menu::new("masked-menu", self.open)
            .trigger(Button::new("masked-trigger").w(px(100.)).h(px(28.)).child("Actions"))
            .content(div())
            .appearance(MenuAppearance::new(|_| StyleRefinement::default().w(px(160.))
                .bg(gpui::rgb(0xffffff)).rounded(px(8.)).shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(3.), gpui::black().opacity(0.3))
                        .blur_radius(px(6.)),
                ]), |_| MenuRowAppearance {
                    row: StyleRefinement::default().h(px(36.)).flex_none(), ..Default::default()
                }))
            .parts_presentation(parts)
            .viewport_presentation(move |viewport, _, _| {
                let masks = masks.clone();
                viewport.mask(move |bounds, _, window| {
                    masks.set(masks.get() + 1);
                    window.paint_quad(gpui::fill(bounds, gpui::white()));
                })
            })
            .item(MenuItem::new("first", (), "First"))
            .submenu(MenuSubmenu::new("child", "Child menu", div())
                .item(MenuItem::new("first", (), "Child action")))
            .open_path(self.path.clone())
            .on_open_change(move |value, _, window, cx| open(&value, window, cx))
            .on_open_path_change(move |value, _, window, cx| path(&value.to_vec(), window, cx))
    }
}
#[gpui::test]
fn interior_viewport_masks_do_not_capture_root_or_submenu_surface_shadows(cx: &mut TestAppContext) {
    for (placement, expected_depth) in [
        (MaskPlacement::WholeSurface, 1), (MaskPlacement::InteriorList, 0),
    ] {
        let (view, cx) = cx.add_window_view(|_, _| MaskFixture {
            open: false, path: Vec::new(), placement, masks: Default::default(),
        });
        cx.update(|window, _| window.activate_window());
        draw(cx);
        cx.simulate_click(point(px(20.), px(12.)), Modifiers::default());
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.open));
        cx.update(|window, _| {
            assert_eq!(window.painted_shadow_mask_depths(), vec![expected_depth]);
        });
        assert!(view.read_with(cx, |view, _| view.masks.get()) > 0);
        key(cx, "end");
        key(cx, "right");
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        draw(cx);
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.path.clone()), vec![ElementId::from("child")]);
        cx.update(|window, _| {
            let depths = window.painted_shadow_mask_depths();
            assert_eq!(depths.len(), 2, "root and actual deferred submenu shadows: {depths:?}");
            assert!(depths.iter().all(|depth| *depth == expected_depth), "mask depths: {depths:?}");
        });
    }
}

#[gpui::test]
fn decorated_trigger_preserves_menu_click_keyboard_and_anchor(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| { view.decorate_trigger = true; cx.notify(); });
    draw(cx);
    let trigger = cx.debug_bounds("menu-trigger").expect("decorated trigger is rendered");
    click(cx, "menu-trigger");
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
    let popup = cx.debug_bounds("copy").expect("menu row is rendered");
    assert!((popup.left() - trigger.left()).abs() < px(2.));
    key(cx, "escape");
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| view.read(cx).trigger.clone().focus(window, cx));
    draw(cx);
    key(cx, "down");
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
}

fn advance_root_hover(cx: &mut VisualTestContext, duration: Duration) {
    cx.run_until_parked();
    cx.executor().advance_clock(duration);
    cx.run_until_parked();
    draw(cx);
}
fn trigger_center(cx: &mut VisualTestContext) -> Point<Pixels> {
    cx.debug_bounds("menu-trigger").unwrap().center()
}
#[gpui::test]
fn root_hover_initial_stationary_pointer_opens_after_delay_without_moving_focus(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let position = trigger_center(cx);
    cx.simulate_mouse_move(position, None, Modifiers::default());
    let prior = view.read_with(cx, |view, _| view.trigger.clone());
    cx.update(|window, cx| prior.focus(window, cx));
    view.update(cx, |view, cx| { view.hover_open = true; cx.notify(); });
    draw(cx);
    advance_root_hover(cx, Duration::from_millis(99));
    assert!(!view.read_with(cx, |view, _| view.open));
    advance_root_hover(cx, Duration::from_millis(1));
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, _| assert!(prior.is_focused(window)));
    assert_eq!(view.read_with(cx, |view, _| view.requests.clone()), vec![(true, MenuOpenChangeReason::Hover)]);
}
#[gpui::test]
fn root_hover_composes_with_tooltip_and_click_promotes_instead_of_closing(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| { view.hover_open = true; view.decorate_trigger = true; cx.notify(); });
    draw(cx);
    let position = trigger_center(cx);
    cx.simulate_mouse_move(position, None, Modifiers::default());
    advance_root_hover(cx, Duration::from_millis(100));
    assert!(view.read_with(cx, |view, _| view.open));
    click(cx, "menu-trigger");
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.invoked.clone()), vec![1]);
}
#[gpui::test]
fn root_hover_controlled_rejection_and_exit_cancel_do_not_repeat_requests(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| { view.hover_open = true; view.accept = false; cx.notify(); });
    draw(cx);
    let position = trigger_center(cx);
    cx.simulate_mouse_move(position, None, Modifiers::default());
    advance_root_hover(cx, Duration::from_millis(100));
    assert!(!view.read_with(cx, |view, _| view.open));
    advance_root_hover(cx, Duration::from_secs(1));
    assert_eq!(view.read_with(cx, |view, _| view.requests.len()), 1);
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
    cx.simulate_mouse_move(position, None, Modifiers::default());
    advance_root_hover(cx, Duration::from_millis(50));
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
    advance_root_hover(cx, Duration::from_millis(100));
    assert_eq!(view.read_with(cx, |view, _| view.requests.len()), 1);
}

#[gpui::test]
fn root_hover_safe_corridor_reaches_content_without_stealing_focus_then_closes_on_exit(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let focus = view.read_with(cx, |view, _| view.trigger.clone());
    cx.update(|window, cx| focus.focus(window, cx));
    view.update(cx, |view, cx| { view.hover_open = true; view.hover_offset = px(20.); cx.notify(); });
    draw(cx);
    let trigger = cx.debug_bounds("menu-trigger").unwrap();
    cx.simulate_mouse_move(trigger.center(), None, Modifiers::default());
    advance_root_hover(cx, Duration::from_millis(100));
    let row = cx.debug_bounds("copy").unwrap();
    let gap = point(trigger.center().x, (trigger.bottom() + row.top()) / 2.);
    cx.simulate_mouse_move(gap, None, Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
    cx.simulate_mouse_move(row.center(), None, Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, _| assert!(focus.is_focused(window)));
    cx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::default());
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
}
#[gpui::test]
fn root_hover_keyboard_promotion_stays_open_after_pointer_exit(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let focus = view.read_with(cx, |view, _| view.trigger.clone());
    cx.update(|window, cx| focus.focus(window, cx));
    view.update(cx, |view, cx| { view.hover_open = true; cx.notify(); });
    draw(cx);
    let position = trigger_center(cx);
    cx.simulate_mouse_move(position, None, Modifiers::default());
    advance_root_hover(cx, Duration::from_millis(100));
    key(cx, "down");
    cx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.invoked.clone()), vec![1]);
}

#[gpui::test]
fn root_hover_waits_for_pointer_rest_without_restarting_on_stationary_redraw(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| { view.hover_open = true; cx.notify(); });
    draw(cx);
    let position = trigger_center(cx);
    cx.simulate_mouse_move(position, None, Modifiers::default());
    advance_root_hover(cx, Duration::from_millis(90));
    cx.simulate_mouse_move(position + point(px(1.), px(0.)), None, Modifiers::default());
    advance_root_hover(cx, Duration::from_millis(90));
    assert!(!view.read_with(cx, |view, _| view.open));
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    advance_root_hover(cx, Duration::from_millis(9));
    assert!(!view.read_with(cx, |view, _| view.open));
    advance_root_hover(cx, Duration::from_millis(1));
    assert!(view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn root_hover_defers_corridor_decisions_until_geometry_matches_the_current_trigger(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| { view.open = true; cx.notify(); });
    draw(cx);
    let template = view.read_with(cx, |view, _| view.geometry.get().expect("Real menu prepaint geometry"));
    cx.update(|window, cx| {
        let requests = Rc::new(Cell::new(0));
        let observed = requests.clone();
        let state = cx.new(Runtime::<u8>::new);
        state.update(cx, |state, cx| {
            let current_anchor = Bounds::new(point(px(700.), px(700.)), size(px(100.), px(28.)));
            let old_anchor = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(28.)));
            let point_in_new_popup = point(px(780.), px(760.));
            let geometry = |anchor, bounds| {
                let mut geometry = template;
                geometry.anchor = anchor;
                geometry.position.bounds = bounds;
                geometry.position.side = PopupSide::Bottom;
                geometry.position.align = PopupAlign::Start;
                geometry
            };
            state.open = true;
            state.root_hover.enabled = true;
            state.root_hover.passive = true;
            state.root_hover.trigger_bounds = Some(current_anchor);
            state.change = Some(Rc::new(move |_, _, _, _| observed.set(observed.get() + 1)));
            state.geometry.set(Some(geometry(old_anchor,
                Bounds::new(point(px(0.), px(28.)), size(px(160.), px(56.))))));
            state.root_hover_pointer(point_in_new_popup, window, cx);
            assert_eq!(requests.get(), 0, "Stale geometry must not close a moved popup");
            assert!(state.root_hover.corridor.is_none());
            state.geometry.set(Some(geometry(current_anchor,
                Bounds::new(point(px(700.), px(728.)), size(px(160.), px(56.))))));
            state.root_hover_pointer(point_in_new_popup, window, cx);
            assert_eq!(requests.get(), 0, "The refreshed family contains the stationary pointer");
            assert!(!state.root_hover.close_requested);
        });
    });
}

#[gpui::test]
fn short_padded_menu_has_zero_scroll_extent_before_and_after_hover(cx: &mut TestAppContext) {
    struct FitMenu {
        observed: Rc<Cell<Option<crate::scroll_area::ScrollAreaState>>>,
    }
    impl Render for FitMenu {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let observed = self.observed.clone();
            Menu::new("fit-menu", true)
                .trigger(Button::new("fit-trigger").child("Open"))
                .content(div().w(px(220.)))
                .parts_presentation(
                    MenuPartsPresentation::new().list_style(
                        StyleRefinement::default().flex().flex_col().min_h_0().p(px(4.)),
                    ),
                )
                .viewport_presentation(move |viewport, _, _| {
                    let observed = observed.clone();
                    viewport.scrollbar(
                        crate::ScrollAreaScrollbar::new(
                            gpui::Axis::Vertical,
                            crate::ScrollAreaThumb::new(),
                        )
                        .keep_mounted(true)
                        .w(px(10.))
                        .state_style(move |state| {
                            observed.set(Some(state.area));
                            StyleRefinement::default()
                        }),
                    )
                })
                .items([
                    MenuItem::new("documentation", 0_u8, "Documentation")
                        .content(div().h(px(36.)).child("Documentation")),
                    MenuItem::new("blocks", 1, "Building blocks")
                        .content(div().h(px(36.)).child("Building blocks").debug_selector(|| "fit-row".into())),
                    MenuItem::new("navigation", 2, "Navigation")
                        .content(div().h(px(36.)).child("Navigation")),
                ])
        }
    }
    let observed = Rc::new(Cell::new(None));
    let observation = observed.clone();
    let (_, cx) = cx.add_window_view(move |_, _| FitMenu { observed });
    for _ in 0..3 {
        draw(cx);
    }
    let state = observation.get().expect("Kept scrollbar must receive measured viewport facts");
    assert_eq!(state.max_position.y, px(0.));
    assert!(!state.has_overflow_y);
    let row = cx.debug_bounds("fit-row").expect("Open menu row");
    cx.simulate_mouse_move(row.center(), None, Modifiers::default());
    for _ in 0..3 {
        draw(cx);
    }
    let state = observation.get().unwrap();
    assert!(state.hovering);
    assert_eq!(state.max_position.y, px(0.));
    assert!(!state.has_overflow_y, "Interior padding must not create phantom overflow");
}
