use super::*;
use crate::test_support::{click, draw, key};
use gpui::{Entity, KeyBinding, PlatformWindow as _, Render, TestAppContext, VisualTestContext};

gpui::actions!(combobox_fixture, [Next]);
struct Fixture {
    value: Option<u8>,
    query: SharedString,
    open: bool,
    accept: bool,
    focus: FocusHandle,
    query_requests: Vec<SharedString>,
    value_requests: Vec<Option<u8>>,
    live: Vec<SharedString>,
    submits: usize,
    read_only: bool,
    long_list: bool,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = cx.listener(|view, text: &SharedString, _, cx| {
            view.query_requests.push(text.clone());
            if view.accept {
                view.query = text.clone();
            }
            cx.notify();
        });
        let value = cx.listener(|view, value: &Option<u8>, _, cx| {
            view.value_requests.push(*value);
            if view.accept {
                view.value = *value;
            }
            cx.notify();
        });
        let open = cx.listener(|view, open: &bool, _, cx| {
            if view.accept {
                view.open = *open;
            }
            cx.notify();
        });
        let live = cx.listener(|view, text: &SharedString, _, cx| {
            view.live.push(text.clone());
            cx.notify();
        });
        let input = Input::new("input", self.query.clone())
            .track_focus(&self.focus)
            .accessibility_label("Fruit")
            .w(px(180.))
            .h(px(28.))
            .read_only(self.read_only)
            .on_submit(cx.listener(|view, _: &SharedString, _, cx| {
                view.submits += 1;
                cx.notify();
            }))
            .on_change(move |text, window, cx| live(text, window, cx));
        let combo = Combobox::new("combo", self.value, self.query.clone(), self.open)
            .input(input)
            .content(if self.long_list {
                div()
                    .w(px(220.))
                    .min_h(px(100.))
                    .max_h(px(140.))
                    .p(px(6.))
                    .border_2()
                    .border_color(gpui::rgb(0x171717))
                    .debug_selector(|| "long-combo-surface".into())
            } else {
                div().w(px(180.)).border_1()
            })
            .item(
                ComboboxItem::new("gala", 1, "Gala").content(
                    div()
                        .h(px(26.))
                        .debug_selector(|| "gala".into())
                        .child("Gala"),
                ),
            )
            .item(
                ComboboxItem::new("fuji", 2, "Fuji 富士").content(
                    div()
                        .h(px(26.))
                        .debug_selector(|| "fuji".into())
                        .child("Fuji 富士"),
                ),
            )
            .item(
                ComboboxItem::new("disabled", 3, "Fuji disabled")
                    .disabled(true)
                    .content(
                        div()
                            .h(px(26.))
                            .debug_selector(|| "disabled".into())
                            .child("Fuji disabled"),
                    ),
            )
            .item(
                ComboboxItem::new("pink", 4, "Pink Lady").content(
                    div()
                        .h(px(26.))
                        .debug_selector(|| "pink".into())
                        .child("Pink Lady"),
                ),
            )
            .on_query_change(move |text, _, window, cx| query(text, window, cx))
            .on_value_change(move |selected, _, window, cx| value(selected, window, cx))
            .on_open_change(move |show, _, window, cx| open(&show, window, cx));
        let combo = if self.long_list {
            combo.items((0..40u8).map(|index| {
                ComboboxItem::new(
                    ("long-choice", index as usize),
                    index + 10,
                    format!("Row {index:02}"),
                )
                .content(
                    div()
                        .h(px(26.))
                        .debug_selector(move || format!("combo-row-{index}"))
                        .child(format!("Row {index:02}")),
                )
            }))
        } else {
            combo
        };
        div()
            .p(px(40.))
            .on_action(|_: &Next, window, cx| window.focus_next(cx))
            .child(combo)
            .child(crate::Button::new("after").child("After"))
    }
}
fn setup(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut VisualTestContext) {
    cx.update(|cx| cx.bind_keys([KeyBinding::new("tab", Next, None)]));
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        value: None,
        query: "".into(),
        open: false,
        accept: true,
        focus: cx.focus_handle(),
        query_requests: Vec::new(),
        value_requests: Vec::new(),
        live: Vec::new(),
        submits: 0,
        read_only: false,
        long_list: false,
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    draw(cx);
    (view, cx)
}
fn native<R>(
    cx: &mut VisualTestContext,
    inspect: impl FnOnce(&mut gpui::PlatformInputHandler) -> R,
) -> R {
    let handle = cx.update(|window, _| window.window_handle());
    let mut window = cx.cx.test_window(handle);
    let mut handler = window
        .take_input_handler()
        .expect("combobox Input owns native text services");
    let result = inspect(&mut handler);
    window.set_input_handler(handler);
    draw(cx);
    result
}
#[gpui::test]
fn typed_query_filters_without_selecting_and_arrows_enter_keep_input_focus(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    cx.simulate_input("fu");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "fu");
    assert!(view.read_with(cx, |v, _| v.open));
    assert_eq!(view.read_with(cx, |v, _| v.value), None);
    assert!(cx.debug_bounds("gala").is_none());
    assert!(cx.debug_bounds("fuji").is_some());
    key(cx, "down");
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(2));
    assert!(!view.read_with(cx, |v, _| v.open));
    assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "Fuji 富士");
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    key(cx, "escape");
    assert_eq!(view.read_with(cx, |v, _| v.value), None);
    assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "");
}
#[gpui::test]
fn preedit_survives_redraw_and_only_complete_native_text_filters_once(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    native(cx, |input| {
        input.replace_and_mark_text_in_range(None, "富", Some(1..1))
    });
    assert!(view.read_with(cx, |v, _| v.open));
    assert!(view.read_with(cx, |v, _| v.query_requests.is_empty()));
    assert!(cx.debug_bounds("gala").is_some());
    key(cx, "down");
    key(cx, "enter");
    assert!(view.read_with(cx, |v, _| v.value_requests.is_empty()));
    native(cx, |input| {
        assert_eq!(input.marked_text_range(), Some(0..1));
        input.replace_and_mark_text_in_range(Some(0..1), "富士", Some(2..2));
    });
    assert!(view.read_with(cx, |v, _| v.query_requests.is_empty()));
    native(cx, |input| input.unmark_text());
    assert_eq!(
        view.read_with(cx, |v, _| v.query_requests.clone()),
        [SharedString::from("富士")]
    );
    assert!(cx.debug_bounds("gala").is_none());
    assert!(cx.debug_bounds("fuji").is_some());
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(2));
    assert_eq!(
        view.read_with(cx, |v, _| v.live.clone()),
        [SharedString::from("富"), SharedString::from("富士")]
    );
}
#[gpui::test]
fn pointer_rejection_read_only_and_tab_exit_preserve_input_contract(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |v, cx| {
        v.accept = false;
        cx.notify();
    });
    draw(cx);
    cx.simulate_input("fu");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "");
    assert!(!view.read_with(cx, |v, _| v.open));
    view.update(cx, |v, cx| {
        v.accept = true;
        v.open = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "disabled");
    assert_eq!(view.read_with(cx, |v, _| v.value), None);
    assert!(view.read_with(cx, |v, _| v.open));
    click(cx, "pink");
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(4));
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    view.update(cx, |v, cx| {
        v.read_only = true;
        v.open = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "gala");
    assert_eq!(view.read_with(cx, |v, _| v.value), Some(4));
    key(cx, "escape");
    assert!(!view.read_with(cx, |v, _| v.open));
    view.update(cx, |v, cx| {
        v.read_only = false;
        v.open = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "tab");
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.open));
    cx.update(|window, cx| assert!(!view.read(cx).focus.is_focused(window)));
}
#[gpui::test]
fn real_accessibility_tracks_virtual_choice_while_native_focus_stays_on_input(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    cx.update(|window, _| {
        window.simulate_a11y_activation().unwrap();
    });
    cx.run_until_parked();
    draw(cx);
    key(cx, "down");
    draw(cx);
    cx.update(|window, cx| {
        assert!(view.read(cx).focus.is_focused(window));
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        let input = nodes.get(tree["gpui_focus"].as_str().unwrap()).unwrap();
        assert_eq!(input["aria"]["role"], "ComboBox");
        assert_eq!(input["aria"]["label"], "Fruit");
        let choice = nodes
            .get(
                tree["active_descendant_focus"]
                    .as_str()
                    .expect("highlighted choice is an actual focused ancestor descendant"),
            )
            .unwrap();
        assert_eq!(choice["aria"]["role"], "ListBoxOption");
        assert_eq!(choice["aria"]["label"], "Gala");
        let list = nodes
            .values()
            .find(|node| node["aria"]["role"] == "ListBox")
            .unwrap();
        assert_eq!(
            input["aria"]["controls"],
            gpui::private::serde_json::json!([list["accesskit_id"]])
        );
    });
}

#[gpui::test]
fn composite_confirmation_precedes_input_submit_and_closed_enter_still_submits(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.submits), 1);
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.value), Some(1));
    assert_eq!(view.read_with(cx, |view, _| view.submits), 1);
    assert!(!view.read_with(cx, |view, _| view.open));
    view.update(cx, |view, cx| {
        view.open = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "enter");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.submits), 2);
    native(cx, |input| {
        input.replace_and_mark_text_in_range(Some(0..4), "富", Some(1..1))
    });
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.submits), 2);
    assert_eq!(view.read_with(cx, |view, _| view.value), Some(1));
}

mod multiple_selection {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    struct PresentationProbe {
        body: RefCell<Vec<(&'static str, ComboboxItemState)>>,
        style: RefCell<Vec<(&'static str, ComboboxItemState)>>,
    }
    fn fact_marker(facts: ComboboxItemState) -> gpui::Hsla {
        gpui::rgb(if facts.disabled {
            0xce30a0
        } else if facts.highlighted {
            if facts.selected { 0xe6a125 } else { 0x2596d6 }
        } else if facts.selected {
            0x208f47
        } else {
            0x727272
        })
        .into()
    }
    struct SelectionFixture {
        selection: Selection<u8>,
        query: SharedString,
        open: bool,
        accept_selection: bool,
        accept_query: bool,
        accept_open: bool,
        disabled: bool,
        read_only: bool,
        focus: FocusHandle,
        proposals: Vec<Selection<u8>>,
        query_proposals: Vec<SharedString>,
        presentation: Option<Rc<PresentationProbe>>,
    }
    impl Render for SelectionFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let selection = cx.listener(|view, proposed: &Selection<u8>, _, cx| {
                view.proposals.push(proposed.clone());
                if view.accept_selection {
                    view.selection = proposed.clone();
                }
                cx.notify();
            });
            let query = cx.listener(|view, proposed: &SharedString, _, cx| {
                view.query_proposals.push(proposed.clone());
                if view.accept_query {
                    view.query = proposed.clone();
                }
                cx.notify();
            });
            let open = cx.listener(|view, proposed: &bool, _, cx| {
                if view.accept_open {
                    view.open = *proposed;
                }
                cx.notify();
            });
            let mut combo = Combobox::new_selection(
                "selection-combo",
                self.selection.clone(),
                self.query.clone(),
                self.open,
            )
            .input(
                Input::new("selection-input", self.query.clone())
                    .track_focus(&self.focus)
                    .accessibility_label("Multiple fruit")
                    .w(px(180.))
                    .h(px(28.)),
            )
            .content(div().w(px(180.)).border_1())
            .disabled(self.disabled)
            .read_only(self.read_only)
            .on_selection_change(move |value, _, window, cx| selection(value, window, cx))
            .on_query_change(move |value, _, window, cx| query(value, window, cx))
            .on_open_change(move |value, _, window, cx| open(&value, window, cx));
            for (id, value, label, disabled) in [
                ("gala", 1, "Gala", false),
                ("fuji", 2, "Fuji 富士", false),
                ("disabled", 3, "Fuji disabled", true),
                ("pink", 4, "Pink Lady", false),
            ] {
                let mut item = ComboboxItem::new(id, value, label)
                    .disabled(disabled)
                    .content(
                        div()
                            .h(px(26.))
                            .debug_selector(move || id.into())
                            .child(label),
                    );
                if let Some(probe) = &self.presentation {
                    let body = probe.clone();
                    let style = probe.clone();
                    item = item
                        .content_with_state(move |facts| {
                            body.body.borrow_mut().push((id, facts));
                            div()
                                .h(px(26.))
                                .bg(fact_marker(facts))
                                .debug_selector(move || id.into())
                                .child(label)
                        })
                        .state_style(move |facts| {
                            if id != "pink" {
                                style.style.borrow_mut().push((id, facts));
                            }
                            StyleRefinement::default()
                        });
                    if id == "pink" {
                        item = item
                            .content_with_state(|_| panic!("replaced content builder must not run"))
                            .content(
                                div()
                                    .h(px(26.))
                                    .debug_selector(|| "pink".into())
                                    .child(label),
                            );
                    }
                }
                combo = combo.item(item);
            }
            div().p(px(40.)).child(combo)
        }
    }
    fn setup_selection(
        cx: &mut TestAppContext,
        selection: Selection<u8>,
    ) -> (Entity<SelectionFixture>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, cx| SelectionFixture {
            selection,
            query: "".into(),
            open: false,
            accept_selection: true,
            accept_query: true,
            accept_open: true,
            disabled: false,
            read_only: false,
            focus: cx.focus_handle(),
            proposals: Vec::new(),
            query_proposals: Vec::new(),
            presentation: None,
        });
        cx.update(|window, _| {
            window.activate_window();
            window.simulate_a11y_activation().unwrap();
        });
        cx.run_until_parked();
        draw(cx);
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        draw(cx);
        (view, cx)
    }
    fn assert_presentation(
        probe: &PresentationProbe,
        cx: &mut VisualTestContext,
        id: &'static str,
        expected: ComboboxItemState,
    ) {
        assert!(!probe.body.borrow().is_empty());
        assert_eq!(
            *probe.body.borrow(),
            *probe.style.borrow(),
            "body and style receive one shared fact sequence"
        );
        assert_eq!(
            probe
                .body
                .borrow()
                .iter()
                .rev()
                .find(|(value, _)| *value == id)
                .map(|(_, facts)| *facts),
            Some(expected)
        );
        cx.update(|window, _| {
            assert!(
                window
                    .painted_quads()
                    .iter()
                    .any(|quad| quad.background.as_solid() == Some(fact_marker(expected))),
                "stateful body was painted"
            )
        });
    }
    #[gpui::test]
    fn body_and_style_share_accepted_item_facts_after_focus_selection_and_rejection(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup_selection(cx, Selection::Multiple(vec![1]));
        let probe = Rc::new(PresentationProbe::default());
        view.update(cx, |view, cx| {
            view.open = true;
            view.presentation = Some(probe.clone());
            cx.notify();
        });
        draw(cx);
        assert_presentation(
            &probe,
            cx,
            "gala",
            ComboboxItemState {
                selected: true,
                highlighted: false,
                disabled: false,
            },
        );
        key(cx, "down");
        assert_presentation(
            &probe,
            cx,
            "gala",
            ComboboxItemState {
                selected: true,
                highlighted: true,
                disabled: false,
            },
        );
        key(cx, "down");
        assert_presentation(
            &probe,
            cx,
            "fuji",
            ComboboxItemState {
                selected: false,
                highlighted: true,
                disabled: false,
            },
        );
        key(cx, "enter");
        assert_presentation(
            &probe,
            cx,
            "fuji",
            ComboboxItemState {
                selected: true,
                highlighted: true,
                disabled: false,
            },
        );
        view.update(cx, |view, cx| {
            view.accept_selection = false;
            cx.notify();
        });
        draw(cx);
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |view, _| view.proposals.last().cloned()),
            Some(Selection::Multiple(vec![1]))
        );
        assert_presentation(
            &probe,
            cx,
            "fuji",
            ComboboxItemState {
                selected: true,
                highlighted: true,
                disabled: false,
            },
        );
        view.update(cx, |view, cx| {
            view.read_only = true;
            cx.notify();
        });
        draw(cx);
        assert_presentation(
            &probe,
            cx,
            "fuji",
            ComboboxItemState {
                selected: true,
                highlighted: true,
                disabled: true,
            },
        );
        cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    }
    #[gpui::test]
    fn multiple_toggles_in_order_keeps_empty_query_open_and_exposes_real_selection(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup_selection(cx, Selection::Multiple(Vec::new()));
        key(cx, "down");
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1])
        );
        assert!(view.read_with(cx, |v, _| v.open));
        key(cx, "down");
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1, 2])
        );
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1])
        );
        click(cx, "pink");
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1, 4])
        );
        let requests = view.read_with(cx, |v, _| v.proposals.len());
        click(cx, "disabled");
        assert_eq!(view.read_with(cx, |v, _| v.proposals.len()), requests);
        cx.update(|window, cx| {
            assert!(view.read(cx).focus.is_focused(window));
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let nodes = tree["nodes"].as_object().unwrap();
            let list = nodes
                .values()
                .find(|n| n["aria"]["role"] == "ListBox")
                .unwrap();
            assert_eq!(list["aria"]["multiselectable"], true);
            for label in ["Gala", "Pink Lady"] {
                let option = nodes
                    .values()
                    .find(|n| n["aria"]["label"] == label)
                    .unwrap();
                assert_eq!(option["aria"]["selected"], true);
            }
        });
        view.update(cx, |v, cx| {
            v.accept_selection = false;
            cx.notify();
        });
        draw(cx);
        click(cx, "gala");
        assert_eq!(
            view.read_with(cx, |v, _| v.proposals.last().cloned()),
            Some(Selection::Multiple(vec![4]))
        );
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1, 4])
        );
        view.update(cx, |v, cx| {
            v.read_only = true;
            cx.notify();
        });
        draw(cx);
        let requests = view.read_with(cx, |v, _| v.proposals.len());
        click(cx, "fuji");
        assert_eq!(view.read_with(cx, |v, _| v.proposals.len()), requests);
        view.update(cx, |v, cx| {
            v.read_only = false;
            v.disabled = true;
            cx.notify();
        });
        draw(cx);
        click(cx, "fuji");
        assert_eq!(view.read_with(cx, |v, _| v.proposals.len()), requests);
    }
    #[gpui::test]
    fn multiple_outside_query_closes_then_clears_without_erasing_selected_values(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup_selection(cx, Selection::Multiple(vec![1]));
        cx.simulate_input("fu");
        draw(cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1])
        );
        key(cx, "down");
        key(cx, "enter");
        cx.run_until_parked();
        draw(cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1, 2])
        );
        assert!(!view.read_with(cx, |v, _| v.open));
        assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "");
        view.update(cx, |v, cx| {
            v.open = true;
            v.accept_open = false;
            cx.notify();
        });
        draw(cx);
        cx.simulate_input("pi");
        draw(cx);
        key(cx, "down");
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1, 2, 4])
        );
        assert!(view.read_with(cx, |v, _| v.open));
        assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "pi");
        native(cx, |input| input.replace_text_in_range(Some(0..2), ""));
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1, 2, 4])
        );
        assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "");
        key(cx, "escape");
        assert!(view.read_with(cx, |v, _| v.open));
        view.update(cx, |v, cx| {
            v.accept_open = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "escape");
        assert!(!view.read_with(cx, |v, _| v.open));
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1, 2, 4])
        );
        key(cx, "escape");
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(Vec::new())
        );
        view.update(cx, |v, cx| {
            v.selection = Selection::Single(None);
            cx.notify();
        });
        draw(cx);
        key(cx, "down");
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Single(Some(1))
        );
        assert!(!view.read_with(cx, |v, _| v.open));
        assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "Gala");
        view.update(cx, |v, cx| {
            v.selection = Selection::Multiple(vec![1]);
            v.query = "".into();
            cx.notify();
        });
        draw(cx);
        key(cx, "down");
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(Vec::new())
        );
        assert!(view.read_with(cx, |v, _| v.open));
    }
    #[gpui::test]
    fn multiple_composition_keeps_one_native_document_and_does_not_select_preedit(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup_selection(cx, Selection::Multiple(vec![1]));
        native(cx, |input| {
            input.replace_and_mark_text_in_range(None, "富", Some(1..1))
        });
        key(cx, "down");
        key(cx, "enter");
        assert!(view.read_with(cx, |v, _| v.proposals.is_empty()));
        assert!(view.read_with(cx, |v, _| v.query_proposals.is_empty()));
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1])
        );
        native(cx, |input| {
            assert_eq!(input.marked_text_range(), Some(0..1));
            input.replace_and_mark_text_in_range(Some(0..1), "富士", Some(2..2));
        });
        native(cx, |input| input.unmark_text());
        assert_eq!(
            view.read_with(cx, |v, _| v.query_proposals.clone()),
            [SharedString::from("富士")]
        );
        assert!(cx.debug_bounds("gala").is_none());
        key(cx, "down");
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |v, _| v.selection.clone()),
            Selection::Multiple(vec![1, 2])
        );
        cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    }
    #[gpui::test]
    fn single_adapters_and_selection_callbacks_share_one_last_builder_slot(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = super::setup(cx);
        let old_hits = Rc::new(Cell::new(0));
        let selection_hits = Rc::new(Cell::new(0));
        let old = old_hits.clone();
        let selection = selection_hits.clone();
        let unified = Combobox::new("single-adapter", None, "", false)
            .on_value_change(move |value: &Option<u8>, _, _, _| {
                assert_eq!(*value, Some(2));
                old.set(old.get() + 1);
            })
            .on_selection_change(move |value, _, _, _| {
                assert_eq!(value, &Selection::Single(Some(2)));
                selection.set(selection.get() + 1);
            });
        cx.update(|window, cx| {
            unified.value_change.as_ref().unwrap()(
                &Selection::Single(Some(2)),
                ComboboxValueChangeReason::ItemPress,
                window,
                cx,
            )
        });
        assert_eq!((old_hits.get(), selection_hits.get()), (0, 1));
        let old = old_hits.clone();
        let selection = selection_hits.clone();
        let legacy =
            Combobox::new_selection("selection-adapter", Selection::Single(None), "", false)
                .on_selection_change(move |_: &Selection<u8>, _, _, _| {
                    selection.set(selection.get() + 1)
                })
                .on_value_change(move |value, _, _, _| {
                    assert_eq!(*value, Some(2));
                    old.set(old.get() + 1);
                });
        cx.update(|window, cx| {
            legacy.value_change.as_ref().unwrap()(
                &Selection::Single(Some(2)),
                ComboboxValueChangeReason::ItemPress,
                window,
                cx,
            )
        });
        assert_eq!((old_hits.get(), selection_hits.get()), (1, 1));
    }
    #[test]
    #[should_panic(
        expected = "on_value_change accepts Single mode; Multiple requires on_selection_change"
    )]
    fn multiple_rejects_a_single_only_callback_instead_of_dropping_values() {
        let _ = Combobox::<u8>::new_selection(
            "invalid-multiple-adapter",
            Selection::Multiple(Vec::new()),
            "",
            false,
        )
        .on_value_change(|_, _, _, _| {});
    }
}

#[gpui::test]
fn long_list_reveals_keyboard_rows_without_replaying_on_wheel_or_hover(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |v, cx| {
        v.long_list = true;
        cx.notify();
    });
    draw(cx);
    for _ in 0..43 {
        key(cx, "down");
    }
    // Three enabled short rows precede the forty long rows; the disabled row is skipped.
    let viewport = cx.debug_bounds("long-combo-surface").unwrap();
    assert_eq!(viewport.size, gpui::size(px(220.), px(140.)));
    let last = cx.debug_bounds("combo-row-39").unwrap();
    assert!(
        last.top() >= viewport.top() + px(2.) && last.bottom() <= viewport.bottom() - px(2.),
        "keyboard highlight must be visible: {last:?} in {viewport:?}"
    );
    cx.update(|w, cx| assert!(view.read(cx).focus.is_focused(w)));
    let before_wheel = cx.debug_bounds("combo-row-36").unwrap();
    cx.simulate_event(gpui::ScrollEvent {
        position: viewport.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(78.))),
        modifiers: gpui::Modifiers::default(),
        touch_phase: gpui::TouchPhase::Moved,
        source: gpui::ScrollSource::Pointer,
    });
    draw(cx);
    let row = cx.debug_bounds("combo-row-36").unwrap();
    assert!(
        row.top() > before_wheel.top(),
        "wheel must move actual row geometry: before={before_wheel:?}, after={row:?}"
    );
    cx.simulate_mouse_move(row.center(), None, gpui::Modifiers::default());
    draw(cx);
    assert_eq!(
        cx.debug_bounds("combo-row-36").unwrap(),
        row,
        "hover/rerender must not replay keyboard reveal"
    );
    native(cx, |input| {
        input.replace_text_in_range(Some(0..0), "Row 39")
    });
    assert_eq!(
        cx.debug_bounds("long-combo-surface").unwrap().size,
        gpui::size(px(220.), px(100.)),
        "caller min height survives filtering"
    );
    key(cx, "down");
    let row = cx.debug_bounds("combo-row-39").unwrap();
    let viewport = cx.debug_bounds("long-combo-surface").unwrap();
    assert!(viewport.contains(&row.center()));
    cx.simulate_click(row.center(), gpui::Modifiers::default());
    draw(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.value),
        Some(49),
        "filtered visible index must commit its original typed value"
    );
    cx.update(|w, cx| assert!(view.read(cx).focus.is_focused(w)));
}
