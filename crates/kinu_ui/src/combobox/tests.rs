use super::*;
use crate::test_support::{click, draw, key};
use gpui::prelude::FluentBuilder as _;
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
    custom_values: bool,
    control_slots: bool,
    slot_appearance: Option<ComboboxAppearance>,
    presentation: Option<Rc<std::cell::RefCell<Vec<ComboboxListPresentation>>>>,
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
        let combo = if self.custom_values {
            combo.custom_values(ComboboxCustomValues::new(
                |query| query.parse::<u8>().ok(),
                |value| value.to_string().into(),
                |left, right| u64::from(left.abs_diff(*right)),
                2,
            ))
        } else {
            combo
        };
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
        let combo = if self.control_slots {
            let combo = combo
                .control_prefix(
                    div()
                        .debug_selector(|| "combo-prefix".into())
                        .child("Prefix"),
                )
                .control_suffix(
                    div()
                        .debug_selector(|| "combo-suffix".into())
                        .child("Suffix"),
                )
                .control_frame(|shell, facts, _, _| {
                    assert!(!facts.control.disabled);
                    shell.debug_selector(|| "combo-prepared-frame".into())
                });
            match &self.slot_appearance {
                Some(appearance) => combo.appearance(appearance.clone()),
                None => combo,
            }
        } else {
            combo
        };
        let combo = if let Some(snapshots) = &self.presentation {
            let snapshots = snapshots.clone();
            combo
                .list_layers(ComboboxListLayers::new().behind(move |facts, _, _| {
                    snapshots.borrow_mut().push(facts.clone());
                    gpui::Empty.into_any_element()
                }))
                .viewport_presentation(|viewport, _, _| viewport)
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
        custom_values: false,
        control_slots: false,
        slot_appearance: None,
        presentation: None,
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

struct CreatableFixture {
    items: Vec<(ElementId, u8, SharedString)>,
    selection: Selection<u8>,
    query: SharedString,
    open: bool,
    create_enabled: bool,
    accept_creation: bool,
    hide_selected: bool,
    disabled: bool,
    static_empty: bool,
    focus: FocusHandle,
    creates: Vec<String>,
    changes: Vec<ComboboxValueChangeReason>,
    facts: Rc<std::cell::RefCell<Option<ComboboxListPresentation>>>,
}
impl Render for CreatableFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = cx.listener(|view, query: &SharedString, _, cx| {
            view.query = query.clone();
            cx.notify();
        });
        let selection = cx.listener(
            |view, change: &(Selection<u8>, ComboboxValueChangeReason), _, cx| {
                view.selection = change.0.clone();
                view.changes.push(change.1);
                cx.notify();
            },
        );
        let open = cx.listener(|view, open: &bool, _, cx| {
            view.open = *open;
            cx.notify();
        });
        let creator = cx.entity().downgrade();
        let facts = self.facts.clone();
        let mut combo = Combobox::new_selection(
            "creatable",
            self.selection.clone(),
            self.query.clone(),
            self.open,
        )
        .input(
            Input::new("creatable-input", self.query.clone())
                .track_focus(&self.focus)
                .w(px(200.))
                .h(px(28.)),
        )
        .content(div().w(px(200.)).border_1())
        .parts_presentation(ComboboxPartsPresentation::new().empty(|reason| {
            match reason {
                ComboboxEmptyReason::AllSelected => div()
                    .debug_selector(|| "all-selected-empty".into())
                    .child("Every item is selected"),
                ComboboxEmptyReason::NoMatches => div()
                    .debug_selector(|| "no-matches-empty".into())
                    .child("No results"),
            }
            .into_any_element()
        }))
        .auto_highlight(true)
        .hide_selected(self.hide_selected)
        .disabled(self.disabled)
        .list_layers(ComboboxListLayers::new().behind(move |snapshot, _, _| {
            *facts.borrow_mut() = Some(snapshot.clone());
            gpui::Empty.into_any_element()
        }))
        .on_query_change(move |value, _, window, cx| query(value, window, cx))
        .on_selection_change(move |value, reason, window, cx| {
            selection(&(value.clone(), reason), window, cx)
        })
        .on_open_change(move |value, _, window, cx| open(&value, window, cx));
        if self.static_empty {
            combo = combo.empty(
                div()
                    .debug_selector(|| "explicit-empty".into())
                    .child("Caller content"),
            );
        }
        if self.create_enabled {
            combo = combo.on_create(move |query, _, cx| {
                creator
                    .upgrade()
                    .expect("live creation owner")
                    .update(cx, |view, cx| {
                        view.creates.push(query.into());
                        if !view.accept_creation {
                            return None;
                        }
                        let value =
                            u8::try_from(view.items.len() + 1).expect("small fixture collection");
                        let id: ElementId = format!("created-{value}").into();
                        let label: SharedString = query.to_owned().into();
                        view.items.push((id.clone(), value, label.clone()));
                        cx.notify();
                        Some(ComboboxItem::new(id, value, label))
                    })
            });
        }
        for (id, value, label) in &self.items {
            combo = combo.item(ComboboxItem::new(id.clone(), *value, label.clone()));
        }
        div().p(px(20.)).child(combo)
    }
}
fn creatable_fixture<'a>(
    cx: &'a mut TestAppContext,
    selection: Selection<u8>,
) -> (Entity<CreatableFixture>, &'a mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| CreatableFixture {
        items: vec![
            ("gala".into(), 1, "Gala".into()),
            ("pear".into(), 2, "Pear".into()),
        ],
        selection,
        query: "".into(),
        open: false,
        create_enabled: true,
        accept_creation: true,
        hide_selected: false,
        disabled: false,
        static_empty: false,
        focus: cx.focus_handle(),
        creates: Vec::new(),
        changes: Vec::new(),
        facts: Rc::default(),
    });
    cx.update(|window, _| {
        window.activate_window();
        window.simulate_a11y_activation().unwrap();
    });
    draw(cx);
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    draw(cx);
    (view, cx)
}
#[gpui::test]
fn real_matches_precede_native_create_and_trimmed_creation_is_registered(cx: &mut TestAppContext) {
    let (view, cx) = creatable_fixture(cx, Selection::Single(None));
    cx.simulate_input("ga");
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.facts.borrow().clone().unwrap());
    assert_eq!(facts.rows.len(), 2, "A real match precedes the create row");
    assert_eq!(facts.rows[0].id, ElementId::from("gala"));
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selection.clone()),
        Selection::Single(Some(1))
    );
    assert!(view.read_with(cx, |view, _| view.creates.is_empty()));
    native(cx, |input| {
        input.replace_text_in_range(Some(0..4), " Kiwi ")
    });
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.facts.borrow().clone().unwrap());
    assert_eq!(facts.rows.len(), 1);
    cx.update(|window, cx| {
        assert!(view.read(cx).focus.is_focused(window));
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        assert!(
            tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .any(|node| node["aria"]["label"] == "Create “Kiwi”")
        );
    });
    key(cx, "enter");
    cx.run_until_parked();
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.creates.clone()),
        vec!["Kiwi".to_string()]
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.selection.clone()),
        Selection::Single(Some(3))
    );
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.query.to_string()), "Kiwi");
    assert_eq!(
        view.read_with(cx, |view, _| view.changes.last().copied()),
        Some(ComboboxValueChangeReason::Create)
    );
    native(cx, |input| input.replace_text_in_range(Some(0..4), "kiwi"));
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view
            .facts
            .borrow()
            .as_ref()
            .unwrap()
            .rows
            .len()),
        1,
        "An existing label never gets a second create row"
    );
}
#[gpui::test]
fn rejected_or_disabled_creation_preserves_selection_query_and_open(cx: &mut TestAppContext) {
    let (view, cx) = creatable_fixture(cx, Selection::Multiple(vec![1]));
    view.update(cx, |view, cx| {
        view.accept_creation = false;
        cx.notify();
    });
    native(cx, |input| input.replace_text_in_range(None, "Kiwi"));
    draw(cx);
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.selection.clone()),
        Selection::Multiple(vec![1])
    );
    assert_eq!(view.read_with(cx, |view, _| view.query.to_string()), "Kiwi");
    assert!(view.read_with(cx, |view, _| view.open));
    assert!(view.read_with(cx, |view, _| view.changes.is_empty()));
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.creates.len()),
        1,
        "Disabled controls cannot invoke creation"
    );
    view.update(cx, |view, cx| {
        view.disabled = false;
        view.accept_creation = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    key(cx, "down");
    key(cx, "enter");
    cx.run_until_parked();
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.selection.clone()),
        Selection::Multiple(vec![1, 3])
    );
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.query.to_string()), "");
}
#[gpui::test]
fn hidden_selected_values_stay_registered_and_empty_reasons_are_distinct(cx: &mut TestAppContext) {
    let (view, cx) = creatable_fixture(cx, Selection::Multiple(vec![1, 2]));
    view.update(cx, |view, cx| {
        view.create_enabled = false;
        view.hide_selected = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "down");
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.facts.borrow().clone().unwrap());
    assert!(facts.rows.is_empty());
    assert_eq!(facts.empty_reason, Some(ComboboxEmptyReason::AllSelected));
    assert!(cx.debug_bounds("all-selected-empty").is_some());
    assert!(cx.debug_bounds("no-matches-empty").is_none());
    native(cx, |input| input.replace_text_in_range(None, "missing"));
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view
            .facts
            .borrow()
            .as_ref()
            .unwrap()
            .empty_reason),
        Some(ComboboxEmptyReason::NoMatches)
    );
    assert!(cx.debug_bounds("no-matches-empty").is_some());
    assert!(cx.debug_bounds("all-selected-empty").is_none());
    view.update(cx, |view, cx| {
        view.static_empty = true;
        cx.notify();
    });
    draw(cx);
    assert!(cx.debug_bounds("explicit-empty").is_some());
    assert!(
        cx.debug_bounds("no-matches-empty").is_none(),
        "Explicit content must replace the part renderer"
    );
    view.update(cx, |view, cx| {
        view.query = "".into();
        view.selection = Selection::Multiple(vec![1]);
        cx.notify();
    });
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.facts.borrow().clone().unwrap());
    assert_eq!(facts.empty_reason, None);
    assert_eq!(facts.rows.len(), 1);
    assert_eq!(facts.rows[0].id, ElementId::from("pear"));
    assert_eq!(view.read_with(cx, |view, _| view.items.len()), 2);
    assert_eq!(
        view.read_with(cx, |view, _| view.selection.clone()),
        Selection::Multiple(vec![1])
    );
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

struct ChromeFixture {
    selection: Selection<u8>,
    accept_selection: bool,
    accept_query: bool,
    description: SharedString,
    query: SharedString,
    open: bool,
    disabled: bool,
    read_only: bool,
    focus: FocusHandle,
    alpha_highlighted: Rc<Cell<bool>>,
    values: Vec<(Selection<u8>, ComboboxValueChangeReason)>,
    queries: Vec<(SharedString, ComboboxQueryChangeReason)>,
    parts: ComboboxPartsPresentation,
}
fn test_chrome() -> ComboboxAppearance {
    let mut p = ComboboxAppearance::new(
        |_| ComboboxControlAppearance {
            base: StyleRefinement::default()
                .flex()
                .flex_wrap()
                .items_center()
                .w(px(200.)),
            ..Default::default()
        },
        |kind| {
            div()
                .size(px(10.))
                .debug_selector(move || {
                    match kind {
                        ComboboxGlyph::Trigger => "chrome-trigger",
                        ComboboxGlyph::Clear => "chrome-clear",
                        ComboboxGlyph::Indicator => "chrome-indicator",
                        ComboboxGlyph::ChipRemove => "chrome-remove",
                    }
                    .into()
                })
                .into_any_element()
        },
    );
    p.input = StyleRefinement::default().w(px(160.)).h(px(30.));
    p.action = StyleRefinement::default().size(px(20.));
    p.item = StyleRefinement::default().h(px(24.));
    p.popup = StyleRefinement::default().bg(gpui::white()).max_h(px(160.));
    p.chip = StyleRefinement::default().flex().items_center();
    p.chip_remove = StyleRefinement::default().size(px(20.));
    p
}
impl Render for ChromeFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let highlighted = self.alpha_highlighted.clone();
        let query = cx.entity().downgrade();
        let value = query.clone();
        let open = query.clone();
        Combobox::new_selection(
            "chrome",
            self.selection.clone(),
            self.query.clone(),
            self.open,
        )
        .appearance(test_chrome())
        .parts_presentation(self.parts.clone())
        .input(Input::new("chrome-input", self.query.clone()).track_focus(&self.focus))
        .accessibility_label("Letters")
        .accessibility_description(self.description.clone())
        .show_clear(true)
        .auto_highlight(true)
        .disabled(self.disabled)
        .read_only(self.read_only)
        .empty(
            div()
                .debug_selector(|| "chrome-empty".into())
                .h(px(24.))
                .child("No items"),
        )
        .item(ComboboxItem::new("blocked", 0, "Available blocked").disabled(true))
        .item(
            ComboboxItem::new("alpha", 1, "Alpha").state_style(move |facts| {
                highlighted.set(facts.highlighted);
                StyleRefinement::default()
            }),
        )
        .item(ComboboxItem::new("beta", 2, "Beta"))
        .on_query_change(move |next, reason, _, cx| {
            query
                .update(cx, |view, cx| {
                    view.queries.push((next.clone(), reason));
                    if view.accept_query {
                        view.query = next.clone();
                    }
                    cx.notify();
                })
                .expect("Live combobox fixture");
        })
        .on_selection_change(move |next, reason, _, cx| {
            value
                .update(cx, |view, cx| {
                    view.values.push((next.clone(), reason));
                    if view.accept_selection {
                        view.selection = next.clone();
                    }
                    cx.notify();
                })
                .expect("Live combobox fixture");
        })
        .on_open_change(move |next, _, _, cx| {
            open.update(cx, |view, cx| {
                view.open = next;
                cx.notify();
            })
            .expect("Live combobox fixture");
        })
    }
}
fn chrome_fixture<'a>(
    cx: &'a mut TestAppContext,
    selection: Selection<u8>,
    query: &str,
) -> (Entity<ChromeFixture>, &'a mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| ChromeFixture {
        selection,
        accept_selection: true,
        accept_query: true,
        description: "".into(),
        query: query.into(),
        open: false,
        disabled: false,
        read_only: false,
        focus: cx.focus_handle(),
        alpha_highlighted: Rc::new(Cell::new(false)),
        values: Vec::new(),
        queries: Vec::new(),
        parts: ComboboxPartsPresentation::default(),
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).focus.clone();
        focus.focus(window, cx);
    });
    draw(cx);
    (view, cx)
}
#[gpui::test]
fn clear_requests_empty_single_or_multiple_and_keeps_native_input_focus(cx: &mut TestAppContext) {
    for selection in [Selection::Single(Some(1)), Selection::Multiple(vec![1, 2])] {
        let (view, cx) = chrome_fixture(cx, selection.clone(), "Alpha");
        let button = cx.debug_bounds("chrome-clear").unwrap();
        cx.simulate_click(button.center(), gpui::Modifiers::default());
        draw(cx);
        view.read_with(cx, |view, _| {
            assert_eq!(
                view.selection,
                match selection {
                    Selection::Single(_) => Selection::Single(None),
                    Selection::Multiple(_) => Selection::Multiple(Vec::new()),
                }
            );
            assert_eq!(view.query.as_ref(), "");
            assert_eq!(
                view.values.last().unwrap().1,
                ComboboxValueChangeReason::Clear
            );
            assert_eq!(
                view.queries.last().unwrap().1,
                ComboboxQueryChangeReason::Clear
            );
            assert!(!view.open);
        });
        cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    }
}

#[gpui::test]
fn separate_clear_slot_retains_trigger_and_reserves_empty_clear_width(cx: &mut TestAppContext) {
    let (view, cx) = chrome_fixture(cx, Selection::Single(Some(1)), "Alpha");
    view.update(cx, |view, cx| {
        view.parts = ComboboxPartsPresentation::new().separate_clear_slot(true);
        cx.notify();
    });
    draw(cx);
    let trigger_before = cx.debug_bounds("chrome-trigger").expect("separate trigger");
    let clear = cx.debug_bounds("chrome-clear").expect("selected clear");
    assert!(clear.center().x < trigger_before.center().x);
    cx.simulate_click(clear.center(), gpui::Modifiers::default());
    draw(cx);
    assert!(cx.debug_bounds("chrome-clear").is_none());
    let trigger_after = cx.debug_bounds("chrome-trigger").expect("retained trigger");
    assert_eq!(
        trigger_after, trigger_before,
        "clearing must preserve field geometry"
    );
    cx.simulate_click(trigger_after.center(), gpui::Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
}

#[gpui::test]
fn presentation_reads_native_focus_and_retains_unselected_indicator_slots(cx: &mut TestAppContext) {
    let (view, cx) = chrome_fixture(cx, Selection::Single(Some(1)), "Alpha");
    let controls = Rc::new(std::cell::RefCell::new(Vec::new()));
    let indicators = Rc::new(std::cell::RefCell::new(Vec::new()));
    view.update(cx, |view, cx| {
        let control_log = controls.clone();
        let glyph_log = indicators.clone();
        view.parts = ComboboxPartsPresentation::new()
            .indicator_keep_mounted(true)
            .control(move |facts| {
                control_log.borrow_mut().push(*facts);
                (test_chrome().control)(facts.control)
            })
            .glyph_with_state(move |kind, facts, _, _| {
                if kind == ComboboxGlyph::Indicator {
                    glyph_log.borrow_mut().push(facts.clone());
                }
                (test_chrome().glyph)(kind)
            });
        view.open = true;
        cx.notify();
    });
    draw(cx);
    assert!(
        controls
            .borrow()
            .iter()
            .any(|facts| facts.focused && facts.open)
    );
    let facts = indicators.borrow();
    assert!(facts.iter().any(|facts| facts.selected));
    assert!(facts.iter().any(|facts| !facts.selected));
    assert!(facts.iter().all(|facts| facts.focused && facts.open));
}
#[gpui::test]
fn chip_remove_changes_only_selection_and_backspace_removes_the_last_chip(cx: &mut TestAppContext) {
    let (view, cx) = chrome_fixture(cx, Selection::Multiple(vec![1, 2]), "");
    key(cx, "backspace");
    draw(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.selection, Selection::Multiple(vec![1]));
        assert!(view.query.is_empty());
        assert!(!view.open);
        assert_eq!(
            view.values.last().unwrap().1,
            ComboboxValueChangeReason::ChipRemove
        );
    });
    let remove = cx.debug_bounds("chrome-remove").unwrap();
    cx.simulate_click(remove.center(), gpui::Modifiers::default());
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.selection.clone()),
        Selection::Multiple(Vec::new())
    );
    assert!(view.read_with(cx, |view, _| view.queries.is_empty()));
}
#[gpui::test]
fn clear_is_inert_when_disabled_read_only_or_composing(cx: &mut TestAppContext) {
    let (view, cx) = chrome_fixture(cx, Selection::Multiple(vec![1]), "Alpha");
    for (disabled, read_only) in [(true, false), (false, true)] {
        view.update(cx, |view, cx| {
            view.disabled = disabled;
            view.read_only = read_only;
            cx.notify();
        });
        draw(cx);
        let clear = cx.debug_bounds("chrome-clear").unwrap();
        cx.simulate_click(clear.center(), gpui::Modifiers::default());
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.values.is_empty()));
    }
    view.update(cx, |view, cx| {
        view.disabled = false;
        view.read_only = false;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).focus.clone();
        focus.focus(window, cx);
    });
    draw(cx);
    native(cx, |input| {
        input.replace_and_mark_text_in_range(None, "あ", Some(1..1))
    });
    let clear = cx.debug_bounds("chrome-clear").unwrap();
    cx.simulate_click(clear.center(), gpui::Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.values.is_empty()));
}
#[gpui::test]
fn automatic_highlight_skips_disabled_and_stops_during_ime_preedit(cx: &mut TestAppContext) {
    let (view, cx) = chrome_fixture(cx, Selection::Multiple(Vec::new()), "a");
    view.update(cx, |view, cx| {
        view.open = true;
        cx.notify();
    });
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.alpha_highlighted.get()));
    native(cx, |input| {
        input.replace_and_mark_text_in_range(None, "あ", Some(1..1))
    });
    assert!(!view.read_with(cx, |view, _| view.alpha_highlighted.get()));
    assert_eq!(
        view.read_with(cx, |view, _| view.selection.clone()),
        Selection::Multiple(Vec::new())
    );
}

struct ChipIntrinsicFixture;
impl Render for ChipIntrinsicFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .w_full()
            .min_h(px(32.))
            .gap(px(4.))
            .p(px(4.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h(px(21.))
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .px(px(6.))
                    .pr(px(0.))
                    .debug_selector(|| "intrinsic-chip".into())
                    .child("Next.js")
                    .child(
                        div()
                            .flex_none()
                            .size(px(24.))
                            .ml(px(-4.))
                            .debug_selector(|| "intrinsic-remove".into()),
                    ),
            )
            .child(
                div()
                    .min_w(px(0.))
                    .flex_1()
                    .h_full()
                    .h(px(28.))
                    .debug_selector(|| "intrinsic-input".into()),
            )
    }
}
#[gpui::test]
fn chip_intrinsic_width_contains_fixed_action_beside_flexible_input(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| ChipIntrinsicFixture);
    draw(cx);
    let chip = cx.debug_bounds("intrinsic-chip").unwrap();
    let remove = cx.debug_bounds("intrinsic-remove").unwrap();
    let input = cx.debug_bounds("intrinsic-input").unwrap();
    assert!(
        chip.size.width >= px(30.),
        "chip={chip:?}, remove={remove:?}, input={input:?}"
    );
    assert!(
        remove.right() <= chip.right(),
        "chip={chip:?}, remove={remove:?}"
    );
    assert!(
        input.left() >= chip.right(),
        "chip={chip:?}, input={input:?}"
    );
}

struct BareControlIntrinsicFixture {
    query: SharedString,
    open: bool,
    width: Option<gpui::Length>,
    layout: Rc<Cell<Option<LayoutId>>>,
    bounds: Rc<Cell<Option<gpui::Bounds<Pixels>>>>,
}
impl Render for BareControlIntrinsicFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut appearance = test_chrome();
        appearance.control = Rc::new(|_| ComboboxControlAppearance {
            base: StyleRefinement::default().flex().items_center().h(px(32.)),
            ..Default::default()
        });
        appearance.input = StyleRefinement::default()
            .min_w(px(0.))
            .flex_1()
            .h_full()
            .px(px(10.));
        let input = Input::new("bare-input", self.query.clone())
            .preferred_columns(20)
            .placeholder("Select a framework");
        let measured_layout = self.layout.clone();
        let measured_bounds = self.bounds.clone();
        div()
            .on_prepainted(move |_, window, _| {
                measured_bounds.set(Some(window.layout_bounds(measured_layout.get().unwrap())));
            })
            .flex()
            .flex_col()
            .items_center()
            .w(px(384.))
            .child(
                div()
                    .debug_selector(|| "placeholder-reference".into())
                    .child("Select a framework"),
            )
            .child(MeasuredLayout::new(
                Combobox::new_selection(
                    "bare-control",
                    Selection::<u8>::Single(None),
                    "",
                    self.open,
                )
                .appearance(appearance)
                .content(div().debug_selector(|| "bare-popup".into()))
                .item(ComboboxItem::new("one", 1, "One"))
                .input(input)
                .when_some(self.width, |control, width| control.w(width)),
                self.layout.clone(),
            ))
    }
}
#[gpui::test]
fn bare_control_preserves_input_intrinsic_width_in_centered_preview(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| BareControlIntrinsicFixture {
        query: "".into(),
        open: false,
        width: None,
        layout: Rc::new(Cell::new(None)),
        bounds: Rc::new(Cell::new(None)),
    });
    draw(cx);
    let input = view.read_with(cx, |view, _| view.bounds.get().unwrap());
    let reference = cx.debug_bounds("placeholder-reference").unwrap();
    let trigger = cx.debug_bounds("chrome-trigger").unwrap();
    assert_eq!(
        trigger.center().y,
        input.center().y,
        "trigger={trigger:?}, control={input:?}"
    );
    assert!(
        input.size.width >= reference.size.width + px(40.),
        "input={input:?}, placeholder={reference:?}"
    );
    view.update(cx, |view, cx| {
        view.query = "N".into();
        cx.notify();
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.bounds.get().unwrap().size.width),
        input.size.width
    );
    view.update(cx, |view, cx| {
        view.query = "A very long search query that exceeds twenty character columns".into();
        cx.notify();
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.bounds.get().unwrap().size.width),
        input.size.width
    );
    view.update(cx, |view, cx| {
        view.width = Some(px(300.).into());
        cx.notify();
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.bounds.get().unwrap().size.width),
        px(300.)
    );
    view.update(cx, |view, cx| {
        view.width = Some(gpui::relative(0.5).into());
        cx.notify();
    });
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.bounds.get().unwrap().size.width),
        px(192.)
    );
    view.update(cx, |view, cx| {
        view.width = Some(gpui::relative(1.).into());
        view.open = true;
        cx.notify();
    });
    draw(cx);
    let control = view.read_with(cx, |view, _| view.bounds.get().unwrap());
    let popup = cx.debug_bounds("bare-popup").unwrap();
    assert_eq!(control.size.width, px(384.));
    assert_eq!(
        popup.size.width, control.size.width,
        "popup={popup:?}, control={control:?}"
    );
}

#[gpui::test]
fn presentation_layers_keep_native_focus_geometry_and_reveal(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let snapshots = Rc::new(std::cell::RefCell::new(Vec::new()));
    view.update(cx, |view, cx| {
        view.long_list = true;
        view.presentation = Some(snapshots.clone());
        cx.notify();
    });
    draw(cx);
    key(cx, "down");
    key(cx, "end");
    draw(cx);
    let facts = snapshots.borrow().last().expect("native snapshot").clone();
    assert!(facts.open);
    assert!(facts.keyboard_origin);
    let active = facts
        .rows
        .iter()
        .find(|row| Some(&row.id) == facts.active_id.as_ref())
        .expect("active native row");
    let bounds = active.bounds.expect("row measured before decorative layer");
    assert!(bounds.top() >= facts.viewport_bounds.top());
    assert!(bounds.bottom() <= facts.viewport_bounds.bottom());
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    let session = facts.open_session;
    key(cx, "escape");
    key(cx, "down");
    draw(cx);
    assert!(snapshots.borrow().last().unwrap().open_session > session);
}

#[gpui::test]
fn custom_values_commit_complete_ime_once_and_keep_all_candidates(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| {
        view.custom_values = true;
        cx.notify();
    });
    draw(cx);
    native(cx, |input| {
        input.replace_and_mark_text_in_range(None, "8", Some(1..1))
    });
    key(cx, "enter");
    assert!(view.read_with(cx, |v, _| v.value_requests.is_empty()));
    native(cx, |input| input.unmark_text());
    assert!(cx.debug_bounds("gala").is_some());
    assert!(cx.debug_bounds("fuji").is_some());
    key(cx, "enter");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.value_requests.clone()),
        [Some(8)]
    );
    assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "8");
    assert!(!view.read_with(cx, |v, _| v.open));
}
#[gpui::test]
fn custom_value_policy_can_be_removed_without_leaving_focus_registrations(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| {
        view.custom_values = true;
        cx.notify();
    });
    draw(cx);
    view.update(cx, |view, cx| {
        view.custom_values = false;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        window.focus_next(cx);
    });
    draw(cx);
    cx.update(|window, cx| {
        window.focus_prev(cx);
    });
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.open));
    cx.simulate_input("fu");
    draw(cx);
    assert!(cx.debug_bounds("gala").is_none());
    assert!(cx.debug_bounds("fuji").is_some());
}

fn assert_control_slots_keep_native_input_and_accessibility(
    view: &Entity<Fixture>,
    cx: &mut VisualTestContext,
) {
    assert!(cx.debug_bounds("combo-prefix").is_some());
    assert!(cx.debug_bounds("combo-suffix").is_some());
    assert!(cx.debug_bounds("combo-prepared-frame").is_some());
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.run_until_parked();
    draw(cx);
    cx.simulate_input("fu");
    draw(cx);
    key(cx, "down");
    cx.update(|window, cx| {
        assert!(view.read(cx).focus.is_focused(window));
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        let input = nodes.get(tree["gpui_focus"].as_str().unwrap()).unwrap();
        assert_eq!(input["aria"]["role"], "ComboBox");
        assert_eq!(input["aria"]["label"], "Fruit");
        let choice = nodes
            .get(tree["active_descendant_focus"].as_str().unwrap())
            .unwrap();
        assert_eq!(choice["aria"]["label"], "Fuji 富士");
    });
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.value), Some(2));
}
#[gpui::test]
fn unstyled_control_slots_preserve_keyboard_focus_and_ax_owner(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| {
        view.control_slots = true;
        cx.notify();
    });
    draw(cx);
    assert_control_slots_keep_native_input_and_accessibility(&view, cx);
}
#[gpui::test]
fn styled_control_slots_preserve_keyboard_focus_and_ax_owner(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| {
        view.control_slots = true;
        view.slot_appearance = Some(ComboboxAppearance::new(
            |_| ComboboxControlAppearance::default(),
            |_| gpui::Empty.into_any_element(),
        ));
        cx.notify();
    });
    draw(cx);
    assert_control_slots_keep_native_input_and_accessibility(&view, cx);
}

#[gpui::test]
fn removing_the_first_chip_keeps_the_remaining_chip_and_remove_identity(cx: &mut TestAppContext) {
    let (view, visual) = chrome_fixture(cx, Selection::Multiple(vec![1, 2]), "");
    visual.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(visual);
    let beta_identity = |visual: &mut VisualTestContext| {
        visual.update(|window, _| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let beta = tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .find(|node| node["aria"]["label"] == "Remove Beta")
                .expect("The selected Beta chip keeps its removal button");
            (
                beta["element_id"].as_str().unwrap().to_owned(),
                beta["accesskit_id"].as_str().unwrap().to_owned(),
            )
        })
    };
    let before = beta_identity(visual);
    visual.update(|window, cx| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let alpha = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["label"] == "Remove Alpha")
            .expect("The first selected chip is Alpha");
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action: gpui::accesskit::Action::Click,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node: gpui::accesskit::NodeId(
                    alpha["accesskit_id"].as_str().unwrap().parse().unwrap(),
                ),
                data: None,
            },
            cx,
        );
    });
    draw(visual);
    assert_eq!(
        view.read_with(visual, |view, _| view.selection.clone()),
        Selection::Multiple(vec![2])
    );
    assert_eq!(
        beta_identity(visual),
        before,
        "Removing an earlier selection must preserve both the remaining remove element ID and its full accessible identity, including the chip ancestor"
    );
}

#[gpui::test]
fn prefix_presentation_tracks_native_focus_without_replacing_input_or_selection(
    cx: &mut TestAppContext,
) {
    let (view, cx) = chrome_fixture(cx, Selection::Single(Some(1)), "Alpha");
    let focused = Rc::new(Cell::new(false));
    let observed = focused.clone();
    view.update(cx, |view, cx| {
        view.parts = view.parts.clone().control_prefix(move |facts, _, _| {
            observed.set(facts.focused);
            div()
                .size(px(12.))
                .debug_selector(|| "native-prefix".into())
                .into_any_element()
        });
        cx.notify();
    });
    draw(cx);
    assert!(focused.get());
    assert!(cx.debug_bounds("native-prefix").is_some());
    key(cx, "down");
    key(cx, "enter");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.selection.clone()),
        Selection::Single(Some(1))
    );
    cx.update(|window, cx| window.blur(cx));
    draw(cx);
    assert!(!focused.get());
}

#[gpui::test]
fn accessible_description_updates_without_changing_combobox_name_role_or_value(
    cx: &mut TestAppContext,
) {
    let (view, cx) = chrome_fixture(cx, Selection::Single(Some(1)), "Alpha");
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    for description in ["Pick a letter to continue.", ""] {
        view.update(cx, |view, cx| {
            view.description = description.into();
            cx.notify();
        });
        draw(cx);
        cx.update(|window, cx| {
            assert!(view.read(cx).focus.is_focused(window));
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let input = &tree["nodes"][tree["gpui_focus"].as_str().unwrap()];
            assert_eq!(input["aria"]["role"], "ComboBox");
            assert_eq!(input["aria"]["label"], "Letters");
            assert_eq!(
                input["aria"]["description"].as_str().unwrap_or(""),
                description
            );
            assert_eq!(view.read(cx).selection, Selection::Single(Some(1)));
        });
    }
}

fn assert_chip_ax_focus(cx: &mut VisualTestContext, label: &str) {
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let node = &tree["nodes"][tree["gpui_focus"]
            .as_str()
            .expect("A real GPUI focus owner")];
        assert_eq!(node["aria"]["role"], "Group", "{tree}");
        assert_eq!(node["aria"]["label"], label, "{tree}");
    });
}

#[gpui::test]
fn chip_arrows_move_real_focus_and_accessible_name_without_changing_selection(
    cx: &mut TestAppContext,
) {
    let (view, visual) = chrome_fixture(cx, Selection::Multiple(vec![1, 2]), "");
    visual.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(visual);
    key(visual, "left");
    assert_chip_ax_focus(visual, "Beta");
    key(visual, "left");
    assert_chip_ax_focus(visual, "Alpha");
    key(visual, "right");
    assert_chip_ax_focus(visual, "Beta");
    key(visual, "right");
    visual.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    key(visual, "left");
    key(visual, "left");
    key(visual, "left");
    visual.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    assert_eq!(
        view.read_with(visual, |view, _| view.selection.clone()),
        Selection::Multiple(vec![1, 2])
    );
    assert!(view.read_with(visual, |view, _| view.values.is_empty()));
}

#[gpui::test]
fn deleting_focused_chips_keeps_the_next_position_then_previous_then_input(
    cx: &mut TestAppContext,
) {
    let (view, visual) = chrome_fixture(cx, Selection::Multiple(vec![1, 2]), "");
    visual.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(visual);
    key(visual, "left");
    key(visual, "left");
    key(visual, "delete");
    assert_eq!(
        view.read_with(visual, |view, _| view.selection.clone()),
        Selection::Multiple(vec![2])
    );
    assert_chip_ax_focus(visual, "Beta");
    key(visual, "backspace");
    assert_eq!(
        view.read_with(visual, |view, _| view.selection.clone()),
        Selection::Multiple(vec![])
    );
    visual.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    view.update(visual, |view, cx| {
        view.selection = Selection::Multiple(vec![1, 2]);
        cx.notify();
    });
    draw(visual);
    key(visual, "left");
    key(visual, "delete");
    assert_chip_ax_focus(visual, "Alpha");
    assert_eq!(
        view.read_with(visual, |view, _| view.selection.clone()),
        Selection::Multiple(vec![1])
    );
}

#[gpui::test]
fn chip_deletion_rejection_and_read_only_preserve_the_focused_chip(cx: &mut TestAppContext) {
    let (view, visual) = chrome_fixture(cx, Selection::Multiple(vec![1, 2]), "");
    visual.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(visual);
    key(visual, "left");
    view.update(visual, |view, cx| {
        view.accept_selection = false;
        cx.notify();
    });
    draw(visual);
    key(visual, "delete");
    assert_chip_ax_focus(visual, "Beta");
    assert_eq!(
        view.read_with(visual, |view, _| view.selection.clone()),
        Selection::Multiple(vec![1, 2])
    );
    assert_eq!(
        view.read_with(visual, |view, _| view.values.last().unwrap().0.clone()),
        Selection::Multiple(vec![1])
    );
    let requests = view.read_with(visual, |view, _| view.values.len());
    view.update(visual, |view, cx| {
        view.read_only = true;
        cx.notify();
    });
    draw(visual);
    key(visual, "backspace");
    key(visual, "x");
    assert_chip_ax_focus(visual, "Beta");
    assert!(view.read_with(visual, |view, _| view.queries.is_empty()));
    assert_eq!(
        view.read_with(visual, |view, _| view.values.len()),
        requests
    );
    view.update(visual, |view, cx| {
        view.read_only = false;
        view.disabled = true;
        cx.notify();
    });
    draw(visual);
    key(visual, "delete");
    assert_eq!(
        view.read_with(visual, |view, _| view.values.len()),
        requests
    );
}

#[gpui::test]
fn left_enters_chips_only_at_the_unselected_input_start(cx: &mut TestAppContext) {
    let (view, visual) = chrome_fixture(cx, Selection::Multiple(vec![1, 2]), "xy");
    visual.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(visual);
    key(visual, "end");
    key(visual, "left");
    visual.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    key(visual, "home");
    key(visual, "shift-right");
    key(visual, "left");
    visual.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    key(visual, "left");
    assert_chip_ax_focus(visual, "Beta");
    assert!(view.read_with(visual, |view, _| view.values.is_empty()));
}

#[gpui::test]
fn typing_on_a_chip_uses_the_native_document_and_respects_query_rejection(cx: &mut TestAppContext) {
    let (view, visual) = chrome_fixture(cx, Selection::Multiple(vec![1, 2]), "");
    visual.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(visual);
    key(visual, "left");
    assert_chip_ax_focus(visual, "Beta");
    key(visual, "z");
    assert_eq!(view.read_with(visual, |view, _| view.query.clone()), "z");
    assert!(view.read_with(visual, |view, _| view.open));
    visual.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    assert!(view.read_with(visual, |view, _| view.values.is_empty()));
    view.update(visual, |view, cx| {
        view.query = "".into();
        view.accept_query = false;
        cx.notify();
    });
    draw(visual);
    key(visual, "home");
    key(visual, "left");
    assert_chip_ax_focus(visual, "Beta");
    key(visual, "q");
    assert_eq!(view.read_with(visual, |view, _| view.query.clone()), "");
    assert_eq!(
        view.read_with(visual, |view, _| view.queries.last().unwrap().0.clone()),
        "q"
    );
    visual.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    crate::input::native_input_handler(visual, |handler| {
        let mut range = None;
        assert_eq!(
            handler.text_for_range(0..100, &mut range),
            Some(String::new())
        );
    });
}

#[gpui::test]
fn ime_started_on_a_chip_keeps_one_document_and_returns_focus_before_marking(
    cx: &mut TestAppContext,
) {
    let (view, visual) = chrome_fixture(cx, Selection::Multiple(vec![1, 2]), "");
    visual.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(visual);
    key(visual, "left");
    assert_chip_ax_focus(visual, "Beta");
    crate::input::native_input_handler(visual, |handler| {
        handler.replace_and_mark_text_in_range(None, "に", Some(1..1));
    });
    draw(visual);
    visual.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    assert_eq!(view.read_with(visual, |view, _| view.query.clone()), "");
    crate::input::native_input_handler(visual, |handler| {
        assert_eq!(handler.marked_text_range(), Some(0..1));
    });
    key(visual, "left");
    key(visual, "backspace");
    assert!(view.read_with(visual, |view, _| view.values.is_empty()));
    crate::input::native_input_handler(visual, |handler| {
        assert_eq!(handler.marked_text_range(), Some(0..1));
        handler.replace_text_in_range(None, "日本");
    });
    draw(visual);
    assert_eq!(view.read_with(visual, |view, _| view.query.clone()), "日本");
    assert_eq!(view.read_with(visual, |view, _| view.queries.len()), 1);
    assert!(view.read_with(visual, |view, _| view.open));
    assert!(view.read_with(visual, |view, _| view.values.is_empty()));
}

#[gpui::test]
fn exiting_chips_stop_exposing_removal_actions_before_the_visual_exit_finishes(
    cx: &mut TestAppContext,
) {
    let (view, visual) = chrome_fixture(cx, Selection::Multiple(vec![1]), "");
    view.update(visual, |view, cx| {
        view.parts = ComboboxPartsPresentation::new()
            .chip_list(|_| {
                StyleRefinement::default()
                    .relative()
                    .flex()
                    .flex_wrap()
                    .flex_1()
                    .min_w_0()
            })
            .chip_motion(ComboboxChipMotion {
                enter: gpui::Animation::new(std::time::Duration::from_millis(80)),
                exit: gpui::Animation::new(std::time::Duration::from_secs(2)),
                initial_opacity: 0.,
                initial_scale: 0.9,
                layout: gpui::SpringConfig::new(800., 60., 1.),
            });
        cx.notify();
    });
    visual.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(visual);
    view.update(visual, |view, cx| {
        view.selection = Selection::Multiple(vec![2]);
        cx.notify();
    });
    draw(visual);
    visual.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["label"] == "Remove Beta")
        );
        assert!(
            !nodes
                .values()
                .any(|node| node["aria"]["label"] == "Remove Alpha"),
            "The removed chip is presentation-only throughout its exit"
        );
    });
}

struct ChipMotionGeometryFixture {
    selected: Vec<u8>,
    row_height: Pixels,
    padding: Pixels,
    fixed_height: Option<Pixels>,
    labels: Rc<std::cell::RefCell<std::collections::HashMap<String, gpui::Bounds<Pixels>>>>,
}
impl Render for ChipMotionGeometryFixture {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let row = self.row_height;
        let padding = self.padding;
        let fixed = self.fixed_height;
        let labels = self.labels.clone();
        let mut appearance = ComboboxAppearance::new(
            move |_| ComboboxControlAppearance {
                base: {
                    let style = StyleRefinement::default()
                        .flex()
                        .flex_nowrap()
                        .items_start()
                        .w(px(200.))
                        .min_h(row + padding * 2.)
                        .p(padding)
                        .gap(px(4.));
                    match fixed {
                        Some(height) => style.h(height),
                        None => style.h_auto(),
                    }
                },
                ..Default::default()
            },
            |_| div().size(px(4.)).into_any_element(),
        );
        appearance.input = StyleRefinement::default()
            .w(px(24.))
            .h(row)
            .min_w_0()
            .flex_none()
            .p_0()
            .border_0()
            .line_height(row);
        appearance.chip = StyleRefinement::default()
            .flex()
            .flex_none()
            .items_center()
            .w(px(40.))
            .h(row);
        appearance.chip_remove = StyleRefinement::default().size(row - px(4.));
        appearance.action = StyleRefinement::default().w(px(20.)).h(row);
        Combobox::new_selection(
            "motion-geometry",
            Selection::Multiple(self.selected.clone()),
            "",
            false,
        )
        .accessibility_label("Motion field")
        .appearance(appearance)
        .parts_presentation(
            ComboboxPartsPresentation::new()
                .chip_list(|_| {
                    StyleRefinement::default()
                        .relative()
                        .flex()
                        .flex_wrap()
                        .flex_1()
                        .min_w_0()
                        .items_start()
                        .gap(px(4.))
                })
                .chip_input(
                    StyleRefinement::default()
                        .w(px(24.))
                        .min_w(px(24.))
                        .flex_none(),
                )
                .label(move |label| {
                    let observed = labels.clone();
                    let name = label.to_string();
                    div()
                        .w(px(12.))
                        .h(row)
                        .child(label)
                        .on_prepainted(move |bounds, window, _| {
                            observed
                                .borrow_mut()
                                .insert(name.clone(), window.element_to_window(bounds));
                        })
                        .into_any_element()
                })
                .chip_motion(ComboboxChipMotion {
                    enter: gpui::Animation::new(std::time::Duration::from_millis(80)),
                    exit: gpui::Animation::new(std::time::Duration::from_millis(60)),
                    initial_opacity: 0.,
                    initial_scale: 0.9,
                    layout: gpui::SpringConfig::new(800., 60., 1.),
                }),
        )
        .control_frame(|frame, _, _, _| frame.debug_selector(|| "motion-field".into()))
        .items((1u8..=6).map(|value| {
            ComboboxItem::new(
                ("motion-item", usize::from(value)),
                value,
                char::from(b'A' + value - 1).to_string(),
            )
        }))
    }
}

fn motion_input_bounds(cx: &mut VisualTestContext) -> gpui::Bounds<Pixels> {
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let node = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["label"] == "Motion field")
            .unwrap();
        let id = node["accesskit_id"].as_str().unwrap().parse().unwrap();
        let bounds = window
            .debug_a11y_node(gpui::accesskit::NodeId(id))
            .unwrap()
            .bounds()
            .unwrap();
        gpui::Bounds::from_corners(
            gpui::point(px(bounds.x0 as f32), px(bounds.y0 as f32)),
            gpui::point(px(bounds.x1 as f32), px(bounds.y1 as f32)),
        )
    })
}

fn advance_chip_motion(cx: &mut VisualTestContext) {
    for _ in 0..80 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        draw(cx);
    }
}

#[gpui::test]
fn wrapping_chips_measure_natural_rows_and_animate_only_the_field_and_chips(
    cx: &mut TestAppContext,
) {
    for (row_height, padding) in [(px(24.), px(6.)), (px(20.), px(4.))] {
        let labels = Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
        let observed = labels.clone();
        let (view, visual) = cx.add_window_view(move |_, _| ChipMotionGeometryFixture {
            selected: vec![1],
            row_height,
            padding,
            fixed_height: None,
            labels: observed,
        });
        visual.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(visual);
        let one_row = visual.debug_bounds("motion-field").unwrap();
        assert_eq!(one_row.size.height, row_height + padding * 2.);
        let before_input = motion_input_bounds(visual);
        view.update(visual, |view, cx| {
            view.selected = (1..=6).collect();
            cx.notify();
        });
        draw(visual);
        let pinned = visual.debug_bounds("motion-field").unwrap();
        assert_eq!(
            pinned.size.height, one_row.size.height,
            "The field must retain its old layout height in the first wrapping frame"
        );
        let snapped_input = motion_input_bounds(visual);
        assert!(
            snapped_input.top() > before_input.top(),
            "The input must immediately move to the new row"
        );
        advance_chip_motion(visual);
        let two_rows = visual.debug_bounds("motion-field").unwrap();
        assert_eq!(
            two_rows.size.height,
            row_height * 2. + px(4.) + padding * 2.,
            "Natural chip rows must not be crushed by the pinned parent height"
        );
        assert_eq!(
            motion_input_bounds(visual),
            snapped_input,
            "The input must stay at its snapped location during the field's height spring"
        );
        let beta_before = labels.borrow()["B"];
        view.update(visual, |view, cx| {
            view.selected = vec![2, 3];
            cx.notify();
        });
        draw(visual);
        let beta_first_frame = labels.borrow()["B"];
        advance_chip_motion(visual);
        let beta_settled = labels.borrow()["B"];
        assert_eq!(
            beta_first_frame.origin, beta_before.origin,
            "A surviving chip must begin at its previous visual position"
        );
        assert!(
            beta_settled.left() < beta_first_frame.left(),
            "The surviving chip must spring into the removed chip's slot"
        );
        assert_eq!(
            visual.debug_bounds("motion-field").unwrap().size.height,
            one_row.size.height
        );
        view.update(visual, |view, cx| {
            view.selected = vec![2];
            cx.notify();
        });
        draw(visual);
        advance_chip_motion(visual);
        assert_eq!(
            visual.debug_bounds("motion-field").unwrap().size.height,
            one_row.size.height
        );
    }
}

#[gpui::test]
fn explicit_field_height_is_preserved_when_chips_wrap(cx: &mut TestAppContext) {
    let (view, visual) = cx.add_window_view(|_, _| ChipMotionGeometryFixture {
        selected: vec![1],
        row_height: px(24.),
        padding: px(6.),
        fixed_height: Some(px(48.)),
        labels: Rc::new(std::cell::RefCell::new(std::collections::HashMap::new())),
    });
    draw(visual);
    view.update(visual, |view, cx| {
        view.selected = (1..=6).collect();
        cx.notify();
    });
    draw(visual);
    advance_chip_motion(visual);
    assert_eq!(
        visual.debug_bounds("motion-field").unwrap().size.height,
        px(48.)
    );
}

#[gpui::test]
fn reduced_motion_wraps_and_unwraps_the_field_in_the_same_layout_frame(cx: &mut TestAppContext) {
    let labels = Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
    let observed = labels.clone();
    let (view, visual) = cx.add_window_view(move |_, _| ChipMotionGeometryFixture {
        selected: vec![1],
        row_height: px(24.),
        padding: px(6.),
        fixed_height: None,
        labels: observed,
    });
    visual.update(|_, cx| cx.set_reduce_motion(true));
    draw(visual);
    assert_eq!(
        visual.debug_bounds("motion-field").unwrap().size.height,
        px(36.)
    );
    view.update(visual, |view, cx| {
        view.selected = (1..=6).collect();
        cx.notify();
    });
    draw(visual);
    assert_eq!(
        visual.debug_bounds("motion-field").unwrap().size.height,
        px(64.),
        "Reduced motion must not pin the previous one-row height for a frame"
    );
    assert_eq!(
        labels.borrow()["B"].size.width,
        px(12.),
        "Reduced motion must not scale a newly inserted chip"
    );
    view.update(visual, |view, cx| {
        view.selected = vec![2, 3];
        cx.notify();
    });
    draw(visual);
    assert_eq!(
        visual.debug_bounds("motion-field").unwrap().size.height,
        px(36.)
    );
}
mod scale_tests {
    use super::*;
    struct ScaleFixture {
        count: usize,
        query: SharedString,
        open: bool,
        focus: FocusHandle,
        generated: Rc<Cell<usize>>,
        filtered: Rc<Cell<usize>>,
    }
    impl Render for ScaleFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let filtered = self.filtered.clone();
            let generated = self.generated.clone();
            Combobox::new("scale-combo", None::<usize>, self.query.clone(), self.open)
                .input(
                    Input::new("scale-input", self.query.clone())
                        .track_focus(&self.focus)
                        .w(px(240.))
                        .h(px(28.)),
                )
                .content(div().w(px(240.)).max_h(px(160.)).debug_selector(|| "scale-popup".into()))
                .filter(move |_, label, query| {
                    filtered.set(filtered.get() + 1);
                    label.contains(query)
                })
                .items((0..self.count).map(move |index| {
                    let generated = generated.clone();
                    let label = format!("Member {index:05}");
                    ComboboxItem::new(("candidate", index), index, label.clone())
                        .content_with_state(move |_| {
                            generated.set(generated.get() + 1);
                            div().h(px(24.)).debug_selector(move || format!("scale-row-{index}").into()).child(label.clone())
                        })
                }))
        }
    }
    #[gpui::test]
    fn combobox_scale_baseline(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| ScaleFixture {
            count: 100,
            query: "".into(),
            open: false,
            focus: cx.focus_handle(),
            generated: Rc::new(Cell::new(0)),
            filtered: Rc::new(Cell::new(0)),
        });
        cx.update(|window, cx| {
            window.activate_window();
            let focus = view.read(cx).focus.clone();
            focus.focus(window, cx);
        });
        draw(cx);
        for count in [100, 1_000, 10_000] {
            for (phase, query, open) in [
                ("closed", "", false),
                ("open", "", true),
                ("redraw", "", true),
                ("filtered", "000", true),
            ] {
                view.update(cx, |view, cx| {
                    view.count = count;
                    view.query = query.into();
                    view.open = open;
                    view.generated.set(0);
                    view.filtered.set(0);
                    cx.notify();
                });
                let start = std::time::Instant::now();
                draw(cx);
                let elapsed = start.elapsed().as_secs_f64() * 1000.;
                let (generated, filtered) =
                    view.read_with(cx, |v, _| (v.generated.get(), v.filtered.get()));
                eprintln!(
                    "Combobox count={count} phase={phase} row_factory_calls={generated} filter_calls={filtered} headless_draw_wall_ms={elapsed:.3}; GPU/display FPS not measured"
                );
                if !open {
                    assert_eq!(generated, 0, "Closed lists must not generate row content");
                }
                if open {
                    assert!(
                        generated > 0,
                        "Open lists must render the matching candidates"
                    );
                }
            }
        }
    }

    #[gpui::test]
    fn reusable_row_generation_stays_bounded_as_candidate_count_grows(cx: &mut TestAppContext) {
        let mut samples = Vec::new();
        for count in [1_000, 10_000] {
            let (view, visual) = cx.add_window_view(|_, cx| ScaleFixture {
                count, query: "".into(), open: true, focus: cx.focus_handle(),
                generated: Rc::new(Cell::new(0)), filtered: Rc::new(Cell::new(0)),
            });
            visual.simulate_resize(gpui::size(px(600.), px(400.)));
            visual.update(|window, cx| { window.activate_window(); let focus = view.read(cx).focus.clone(); focus.focus(window, cx); });
            draw(visual);
            let generated = view.read_with(visual, |view, _| view.generated.get());
            assert!(generated > 0 && generated < 256,
                "Viewport generation must remain bounded, count={count}, generated={generated}");
            samples.push(generated);
            view.update(visual, |view, cx| { view.generated.set(0); cx.notify(); });
            draw(visual);
            let redrawn = view.read_with(visual, |view, _| view.generated.get());
            assert!(redrawn > 0 && redrawn < 256,
                "Unchanged redraw must not generate every candidate: count={count}, generated={redrawn}");
            view.update(visual, |view, cx| {
                view.generated.set(0); view.query = format!("Member {:05}", count - 1).into(); cx.notify();
            });
            draw(visual);
            let filtered = view.read_with(visual, |view, _| view.generated.get());
            assert!(filtered > 0 && filtered < 32, "A single match must only generate that result: {filtered}");
        }
        assert!(samples[1] <= samples[0] * 2 + 16,
            "Tenfold data growth must not produce tenfold row generation: {samples:?}");
    }

    #[derive(Clone, Copy)]
    enum VariableContent { Owned, Reusable }
    struct VariableFixture {
        source: VariableContent,
        heights: [Pixels; 3],
        focus: FocusHandle,
    }
    impl Render for VariableFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = ComboboxAppearance::new(|_| ComboboxControlAppearance::default(), |_| div().into_any_element());
            appearance.item = StyleRefinement::default().flex().items_center();
            let mut combo = Combobox::new("variable-combo", None::<usize>, "", true)
                .appearance(appearance)
                .input(Input::new("variable-input", "").track_focus(&self.focus).w(px(240.)).h(px(28.)))
                .content(div().w(px(240.)).max_h(px(160.)).debug_selector(|| "variable-popup".into()));
            for (index, height) in self.heights.into_iter().enumerate() {
                let label = format!("Variable {index}");
                let build = move || div().h(height).debug_selector(move || format!("variable-row-{index}").into()).child(label.clone());
                let item = ComboboxItem::new(("variable", index), index, format!("Variable {index}"));
                let item = match self.source {
                    VariableContent::Owned => item.content(build()),
                    VariableContent::Reusable => item.content_with_state(move |_| build()),
                };
                combo = combo.item(item);
            }
            combo
        }
    }

    #[gpui::test]
    fn initial_height_hint_does_not_force_reusable_rows_to_one_height(cx: &mut TestAppContext) {
        let (view, visual) = cx.add_window_view(|_, cx| VariableFixture {
            source: VariableContent::Reusable, heights: [px(20.), px(44.), px(28.)], focus: cx.focus_handle(),
        });
        visual.update(|window, cx| { window.activate_window(); let focus = view.read(cx).focus.clone(); focus.focus(window, cx); });
        draw(visual);
        for (selector, height) in [("variable-row-0", 20.), ("variable-row-1", 44.), ("variable-row-2", 28.)] {
            assert_eq!(visual.debug_bounds(selector).expect("Materialized row").size.height, px(height));
        }
        assert_eq!(visual.debug_bounds("variable-row-2").unwrap().size.width,
            visual.debug_bounds("variable-row-0").unwrap().size.width,
            "The final virtual row must use the same available width as preceding rows");
        assert_eq!(visual.debug_bounds("variable-popup").expect("Natural popup bounds").size.height, px(92.),
            "A short list must retain the sum of its actual row heights");
        view.update(visual, |view, cx| { view.heights[1] = px(68.); cx.notify(); });
        draw(visual);
        assert_eq!(visual.debug_bounds("variable-row-1").unwrap().size.height, px(68.));
        assert_eq!(visual.debug_bounds("variable-popup").unwrap().size.height, px(116.));
    }

    #[gpui::test]
    fn owned_static_rows_keep_arbitrary_height_and_are_not_dropped(cx: &mut TestAppContext) {
        let (view, visual) = cx.add_window_view(|_, cx| VariableFixture {
            source: VariableContent::Owned, heights: [px(20.), px(44.), px(28.)], focus: cx.focus_handle(),
        });
        visual.update(|window, cx| { window.activate_window(); let focus = view.read(cx).focus.clone(); focus.focus(window, cx); });
        draw(visual);
        for (selector, height) in [("variable-row-0", 20.), ("variable-row-1", 44.), ("variable-row-2", 28.)] {
            assert_eq!(visual.debug_bounds(selector).expect("Owned row").size.height, px(height));
        }
        assert_eq!(visual.debug_bounds("variable-popup").unwrap().size.height, px(92.));
        view.update(visual, |view, cx| { view.heights[1] = px(68.); cx.notify(); });
        draw(visual);
        assert_eq!(visual.debug_bounds("variable-popup").unwrap().size.height, px(116.));
    }

    #[gpui::test]
    fn navigating_to_an_offscreen_tail_mounts_its_ax_node_without_moving_input_focus(cx: &mut TestAppContext) {
        let (view, visual) = cx.add_window_view(|_, cx| ScaleFixture {
            count: 128, query: "".into(), open: true, focus: cx.focus_handle(),
            generated: Rc::new(Cell::new(0)), filtered: Rc::new(Cell::new(0)),
        });
        visual.simulate_resize(gpui::size(px(600.), px(400.)));
        visual.update(|window, cx| {
            window.activate_window(); window.simulate_a11y_activation().expect("Enable AX");
            let focus = view.read(cx).focus.clone(); focus.focus(window, cx);
        });
        draw(visual);
        for _ in 0..128 { key(visual, "down"); }
        draw(visual);
        let assert_tail = |window: &Window, cx: &App| {
            assert!(view.read(cx).focus.is_focused(window), "The input retains native focus");
            let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().expect("AX tree")).unwrap();
            let nodes = tree["nodes"].as_object().unwrap();
            let id = tree["active_descendant_focus"].as_str().expect("Real active option AX node");
            let active = nodes.get(id).expect("Mounted active option");
            assert_eq!(active["aria"]["role"], "ListBoxOption");
            assert_eq!(active["aria"]["label"], "Member 00127");
        };
        visual.update(|window, cx| assert_tail(window, cx));
        let row = visual.debug_bounds("scale-row-127").expect("Tail row must mount");
        let popup = visual.debug_bounds("scale-popup").expect("Popup bounds");
        assert!(row.top() >= popup.top() && row.bottom() <= popup.bottom(),
            "Tail is revealed inside the popup: row={row:?}, popup={popup:?}");
        key(visual, "end");
        draw(visual);
        visual.update(|window, cx| assert_tail(window, cx));
    }
}

mod lazy_reveal_padding_parity {
    use super::*;

    #[derive(Clone, Copy)]
    enum Source {
        Owned,
        Reusable,
    }
    struct Fixture {
        source: Source,
        reveal_padding: Pixels,
        focus: FocusHandle,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = ComboboxAppearance::new(|_| ComboboxControlAppearance::default(), |_| div().into_any_element());
            appearance.list = div().p(px(4.)).style().clone();
            appearance.scroll_padding = gpui::Edges::all(self.reveal_padding);
            let mut combo = Combobox::new("padding-combo", None::<usize>, "", true)
                .input(
                    Input::new("padding-input", "")
                        .track_focus(&self.focus)
                        .w(px(240.))
                        .h(px(28.)),
                )
                .content(
                    div()
                        .w(px(240.))
                        .max_h(px(104.))
                        .debug_selector(|| "padding-popup".into()),
                )
                .appearance(appearance);
            for index in 0..24 {
                let item = ComboboxItem::new(("padding-row", index), index, format!("Row {index}"));
                let build = move || {
                    div()
                        .h(px(20.))
                        .w_full()
                        .debug_selector(move || format!("padding-row-{index}").into())
                        .child(format!("Row {index}"))
                };
                let item = match self.source {
                    Source::Owned => item.content(build()),
                    Source::Reusable => item.content_with_state(move |_| build()),
                };
                combo = combo.item(item);
            }
            combo
        }
    }

    fn bottom_clearance(cx: &mut TestAppContext, source: Source, reveal_padding: Pixels) -> Pixels {
        let (view, visual) = cx.add_window_view(|_, cx| Fixture {
            source,
            reveal_padding,
            focus: cx.focus_handle(),
        });
        visual.simulate_resize(gpui::size(px(600.), px(400.)));
        visual.update(|window, cx| {
            window.activate_window();
            window.simulate_a11y_activation().expect("Activate comparison AX");
            let focus = view.read(cx).focus.clone(); focus.focus(window, cx);
        });
        draw(visual);
        key(visual, "home");
        for _ in 0..7 {
            key(visual, "down");
            draw(visual);
        }
        draw(visual);
        let active_label = visual.update(|window, _| {
            let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
                &window.debug_a11y_tree_json().expect("Comparison AX tree"),
            ).expect("Valid comparison AX tree");
            let active_id = tree["active_descendant_focus"].as_str()
                .expect("Keyboard navigation owns an actual active option");
            let active = tree["nodes"].as_object().expect("AX nodes")
                .get(active_id).expect("Active option exists in the real AX tree");
            assert_eq!(active["aria"]["role"], "ListBoxOption");
            let label = active["aria"]["label"].as_str().expect("Active option label");
            assert_eq!(label, "Row 6", "Seven Down presses from no highlight select the seventh row");
            label.to_owned()
        });
        let selector = match active_label.as_str() {
            "Row 6" => "padding-row-6",
            _ => unreachable!("The active option label was asserted before geometry lookup"),
        };
        let row = visual
            .debug_bounds(selector)
            .expect("The real AX keyboard target is materialized");
        let popup = visual
            .debug_bounds("padding-popup")
            .expect("Popup is materialized");
        assert!(
            row.top() >= popup.top() && row.bottom() <= popup.bottom(),
            "Keyboard target must stay inside the popup: {row:?} / {popup:?}"
        );
        popup.bottom() - row.bottom()
    }

    #[gpui::test]
    fn matching_layout_and_reveal_padding_preserve_owned_lazy_parity(cx: &mut TestAppContext) {
        let owned = bottom_clearance(cx, Source::Owned, px(4.));
        let lazy = bottom_clearance(cx, Source::Reusable, px(4.));
        assert!(
            (owned - lazy).abs() <= px(1.),
            "Matching4px layout/reveal padding must have the same clearance: owned={owned:?}, lazy={lazy:?}"
        );
    }

    #[gpui::test]
    fn independent_reveal_padding_preserves_owned_lazy_parity(cx: &mut TestAppContext) {
        let owned = bottom_clearance(cx, Source::Owned, px(20.));
        let lazy = bottom_clearance(cx, Source::Reusable, px(20.));
        assert!(
            (owned - lazy).abs() <= px(1.),
            "Caller20px reveal padding must have the same clearance despite4px layout padding: owned={owned:?}, lazy={lazy:?}"
        );
    }
}
