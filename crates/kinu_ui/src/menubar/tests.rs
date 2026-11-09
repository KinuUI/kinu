use super::*;
use crate::{
    Input, MenuItemState,
    test_support::{click, draw, key},
};
use gpui::{Entity, Modifiers, Render, TestAppContext, VisualTestContext, px};

gpui::actions!(menubar_fixture, [AncestorLeft, AncestorHome]);
struct Fixture {
    open: Option<ElementId>,
    accept: bool,
    disabled_edit: bool,
    headers: [FocusHandle; 3],
    before: FocusHandle,
    after: FocusHandle,
    child: FocusHandle,
    include_child: bool,
    include_submenu: bool,
    submenu_path: Vec<ElementId>,
    child_text: SharedString,
    requests: Vec<(Option<ElementId>, MenubarOpenChangeReason)>,
    invoked: Vec<u8>,
    background_calls: usize,
    ancestor_calls: usize,
    highlighted: Rc<Cell<Option<u8>>>,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(
            |view, request: &(Option<ElementId>, MenubarOpenChangeReason), _, cx| {
                view.requests.push(request.clone());
                if view.accept {
                    view.open = request.0.clone();
                }
                cx.notify();
            },
        );
        let invoke = cx.listener(|view, value: &u8, _, cx| {
            view.invoked.push(*value);
            cx.notify();
        });
        let mut bar = Menubar::new("bar", self.open.clone())
            .accessibility_label("Application")
            .flex()
            .gap(px(8.))
            .w(px(340.))
            .h(px(30.))
            .on_open_change(move |open, reason, window, cx| {
                change(&(open.clone(), reason), window, cx)
            })
            .on_invoke(move |value, window, cx| invoke(value, window, cx));
        for (index, (id, label, selector)) in [
            ("file", "File", "file-trigger"),
            ("edit", "Edit", "edit-trigger"),
            ("view", "View", "view-trigger"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut trigger = Button::new((ElementId::from(id), "trigger"))
                .track_focus(&self.headers[index])
                .accessibility_label(label)
                .disabled(index == 1 && self.disabled_edit)
                .w(px(100.))
                .h(px(30.))
                .child(label);
            trigger.control.element = trigger
                .control
                .element
                .debug_selector(move || selector.into());
            let mut first = div().h(px(30.)).child("New");
            first = first.debug_selector(move || format!("{id}-new").into());
            if self.include_child {
                let input = Input::new(
                    (ElementId::from(id), "child-input"),
                    self.child_text.clone(),
                )
                .track_focus(&self.child)
                .w(px(130.))
                .h(px(28.))
                .on_change(cx.listener(|view, text: &SharedString, _, cx| {
                    view.child_text = text.clone();
                    cx.notify();
                }));
                first = first.h(px(60.)).child(input);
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
            let mut menu = MenubarMenu::new(id, trigger, div().w(px(160.)).border_1())
                .item(
                    MenuItem::new("new", 1, "New")
                        .content(first)
                        .state_style(observe(1)),
                )
                .item(
                    MenuItem::new("open", 2, "Open")
                        .disabled(true)
                        .content(div().h(px(30.)).child("Open"))
                        .state_style(observe(2)),
                )
                .separator(div().h(px(1.)))
                .item(
                    MenuItem::new("quit", 3, "Quit")
                        .content(
                            div()
                                .h(px(30.))
                                .debug_selector(move || format!("{id}-quit").into())
                                .child("Quit"),
                        )
                        .state_style(observe(3)),
                );
            if self.include_submenu && index == 0 {
                let path = cx.listener(|view, path: &Vec<ElementId>, _, cx| {
                    view.submenu_path = path.clone();
                    cx.notify();
                });
                menu = menu
                    .open_path(self.submenu_path.clone())
                    .submenu(
                        crate::MenuSubmenu::new("more", "More", div().w(px(160.)))
                            .trigger_content(div().h(px(30.)).child("More"))
                            .item(
                                MenuItem::new("nested-command", 4, "Nested command")
                                    .content(div().h(px(30.)).child("Nested command")),
                            ),
                    )
                    .on_open_path_change(move |requested, _, window, cx| {
                        path(&requested.to_vec(), window, cx);
                    });
            }
            bar = bar.menu(menu);
        }
        let mut after = Button::new("after")
            .track_focus(&self.after)
            .w(px(120.))
            .h(px(30.))
            .child("After")
            .on_click(cx.listener(|view, _, _, cx| {
                view.background_calls += 1;
                cx.notify();
            }));
        after.control.element = after.control.element.debug_selector(|| "after".into());
        div()
            .p(px(40.))
            .key_context("MenubarFixture")
            .on_action(cx.listener(|view, _: &AncestorLeft, _, _| view.ancestor_calls += 1))
            .on_action(cx.listener(|view, _: &AncestorHome, _, _| view.ancestor_calls += 1))
            .child(
                Button::new("before")
                    .track_focus(&self.before)
                    .child("Before"),
            )
            .child(bar)
            .child(after)
    }
}
fn setup(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("left", AncestorLeft, Some("MenubarFixture")),
            KeyBinding::new("home", AncestorHome, Some("MenubarFixture")),
        ])
    });
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        open: None,
        accept: true,
        disabled_edit: true,
        headers: std::array::from_fn(|_| cx.focus_handle()),
        before: cx.focus_handle(),
        after: cx.focus_handle(),
        child: cx.focus_handle(),
        include_child: false,
        include_submenu: false,
        submenu_path: Vec::new(),
        child_text: "hello".into(),
        requests: Vec::new(),
        invoked: Vec::new(),
        background_calls: 0,
        ancestor_calls: 0,
        highlighted: Rc::new(Cell::new(None)),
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
fn focus_header(view: &Entity<Fixture>, cx: &mut VisualTestContext, index: usize) {
    cx.update(|window, cx| view.read(cx).headers[index].clone().focus(window, cx));
    draw(cx);
}
#[gpui::test]
fn closed_headers_roving_skips_disabled_and_remembers_the_tab_entry(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.read(cx).before.clone().focus(window, cx);
        window.focus_next(cx);
        assert!(view.read(cx).headers[0].is_focused(window));
    });
    draw(cx);
    key(cx, "left");
    cx.update(|window, cx| assert!(view.read(cx).headers[2].is_focused(window)));
    key(cx, "right");
    cx.update(|window, cx| assert!(view.read(cx).headers[0].is_focused(window)));
    key(cx, "end");
    cx.update(|window, cx| assert!(view.read(cx).headers[2].is_focused(window)));
    key(cx, "home");
    cx.update(|window, cx| assert!(view.read(cx).headers[0].is_focused(window)));
    key(cx, "right");
    cx.update(|window, cx| {
        window.focus_next(cx);
        assert!(view.read(cx).after.is_focused(window));
        window.focus_prev(cx);
        assert!(view.read(cx).headers[2].is_focused(window));
    });
    assert!(view.read_with(cx, |view, _| view.open.is_none()));
    assert_eq!(view.read_with(cx, |view, _| view.ancestor_calls), 0);
}
#[gpui::test]
fn keyboard_switches_shared_menus_and_preserves_command_navigation(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    focus_header(&view, cx, 0);
    key(cx, "up");
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("file".into())
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.highlighted.get()),
        Some(3)
    );
    key(cx, "right");
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("view".into())
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.highlighted.get()),
        Some(1)
    );
    key(cx, "end");
    assert_eq!(
        view.read_with(cx, |view, _| view.highlighted.get()),
        Some(3)
    );
    key(cx, "home");
    key(cx, "down");
    key(cx, "enter");
    assert!(view.read_with(cx, |view, _| view.invoked.is_empty()));
    key(cx, "end");
    key(cx, "space");
    assert_eq!(view.read_with(cx, |view, _| view.invoked.clone()), [3]);
    assert!(view.read_with(cx, |view, _| view.open.is_none()));
    cx.update(|window, cx| assert!(view.read(cx).headers[2].is_focused(window)));
    key(cx, "down");
    settle(cx);
    key(cx, "escape");
    assert!(view.read_with(cx, |view, _| view.open.is_none()));
    cx.update(|window, cx| assert!(view.read(cx).headers[2].is_focused(window)));
}
#[gpui::test]
fn modal_bar_keeps_sibling_headers_operable_without_accepting_controlled_requests(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    let hover = cx.debug_bounds("view-trigger").unwrap().center();
    cx.simulate_mouse_move(hover, None, Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open.is_none()));
    click(cx, "file-trigger");
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    cx.simulate_mouse_move(hover, None, Modifiers::default());
    draw(cx);
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("file".into())
    );
    assert!(
        view.read_with(cx, |view, _| view.requests.iter().any(|request| {
            request.0 == Some("view".into()) && request.1 == MenubarOpenChangeReason::Hover
        }))
    );
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "view-trigger");
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("view".into())
    );
    let before = view.read_with(cx, |view, _| view.background_calls);
    click(cx, "after");
    assert_eq!(view.read_with(cx, |view, _| view.background_calls), before);
    assert!(view.read_with(cx, |view, _| view.open.is_none()));
}
#[gpui::test]
fn ax_roles_relations_and_focused_child_input_keep_distinct_owners(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.update(|window, _| {
        window.simulate_a11y_activation().unwrap();
    });
    cx.run_until_parked();
    draw(cx);
    click(cx, "file-trigger");
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        let bar = nodes
            .values()
            .find(|node| node["aria"]["role"] == "MenuBar")
            .unwrap();
        assert_eq!(bar["aria"]["label"], "Application");
        let trigger = nodes
            .values()
            .find(|node| node["aria"]["label"] == "File")
            .unwrap();
        assert_eq!(trigger["aria"]["role"], "MenuItem");
        let menu = nodes
            .values()
            .find(|node| node["aria"]["role"] == "Menu")
            .unwrap();
        assert_eq!(
            trigger["aria"]["controls"],
            gpui::private::serde_json::json!([menu["accesskit_id"]])
        );
        assert_eq!(
            menu["aria"]["labelled_by"],
            gpui::private::serde_json::json!([trigger["accesskit_id"]])
        );
    });
    view.update(cx, |view, cx| {
        view.include_child = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| view.read(cx).child.clone().focus(window, cx));
    draw(cx);
    key(cx, "home");
    key(cx, "right");
    cx.simulate_input("X");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("file".into())
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.child_text.clone()),
        "hXello"
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.ancestor_calls),
        0,
        "the focused input owns Home before ancestor bindings and bar navigation"
    );
    assert!(view.read_with(cx, |view, _| view.invoked.is_empty()));
}

#[gpui::test]
fn submenu_keys_precede_bar_switching_regardless_of_binding_registration_order(
    cx: &mut TestAppContext,
) {
    struct EarlierMenu;
    impl Render for EarlierMenu {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Menu::<u8>::new("earlier-menu", false)
                .trigger(Button::new("earlier-trigger").child("Earlier"))
                .content(div())
        }
    }
    let (_, earlier) = cx.add_window_view(|_, _| EarlierMenu);
    draw(earlier);
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| {
        view.disabled_edit = false;
        view.include_submenu = true;
        cx.notify();
    });
    draw(cx);
    focus_header(&view, cx, 0);
    key(cx, "down");
    settle(cx);
    key(cx, "end");
    key(cx, "right");
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("file".into())
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.submenu_path.clone()),
        [ElementId::from("more")]
    );
    key(cx, "left");
    assert!(view.read_with(cx, |view, _| view.submenu_path.is_empty()));
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("file".into())
    );
    key(cx, "right");
    settle(cx);
    key(cx, "right");
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("edit".into()),
        "an unhandled leaf Right still switches the top-level menu"
    );
}
