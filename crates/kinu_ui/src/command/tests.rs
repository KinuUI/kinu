use super::*;
use crate::test_support::{draw, key};
use gpui::AppContext;
use gpui::{PlatformWindow as _, Render, TestAppContext, VisualTestContext, point, px, size};
fn native<R>(
    cx: &mut VisualTestContext,
    inspect: impl FnOnce(&mut gpui::PlatformInputHandler) -> R,
) -> R {
    let handle = cx.update(|window, _| window.window_handle());
    let mut window = cx.cx.test_window(handle);
    let mut handler = window
        .take_input_handler()
        .expect("command search owns native input");
    let result = inspect(&mut handler);
    window.set_input_handler(handler);
    result
}
fn tree(cx: &mut VisualTestContext) -> gpui::private::serde_json::Value {
    cx.update(|window, _| {
        gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
    })
}
struct Fixture {
    query: SharedString,
    activated: Vec<u8>,
    accept: bool,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Command::new("commands", self.query.clone())
            .w_full()
            .item(CommandItem::new("calendar", 1, "Calendar").group("Suggestions"))
            .item(
                CommandItem::new("search", 2, "Search Emoji")
                    .group("Suggestions")
                    .disabled(true),
            )
            .item(
                CommandItem::new("settings", 3, "Settings")
                    .group("Settings")
                    .keywords(vec!["preferences".into()]),
            )
            .on_query_change(cx.listener(|this, text: &SharedString, _, cx| {
                if this.accept {
                    this.query = text.clone();
                }
                cx.notify();
            }))
            .on_activate(cx.listener(|this, value: &u8, _, cx| {
                this.activated.push(*value);
                cx.notify();
            }))
    }
}
#[gpui::test]
fn fuzzy_search_navigation_activation_and_rejected_query_use_native_input(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        query: "".into(),
        activated: Vec::new(),
        accept: true,
    });
    cx.simulate_resize(size(px(400.), px(400.)));
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
    key(cx, "down");
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let active = tree["active_descendant_focus"]
            .as_str()
            .expect("Native command exposes its highlighted option to accessibility");
        assert_eq!(tree["nodes"][active]["aria"]["label"], "Settings");
        let owner = tree["gpui_focus"]
            .as_str()
            .expect("search input holds real keyboard focus");
        assert_ne!(owner, active);
        assert_eq!(tree["nodes"][owner]["aria"]["label"], "Command menu");
    });
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.activated.clone()), vec![3]);
    cx.simulate_input("pref");
    draw(cx);
    key(cx, "enter");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.activated.clone()), vec![3, 3]);
    assert_eq!(view.read_with(cx, |v, _| v.query.clone()), "pref");
    view.update(cx, |v, cx| {
        v.accept = false;
        cx.notify();
    });
    cx.simulate_input("z");
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.query.clone()), "pref");
    native(cx, |handler| {
        assert_eq!(handler.text_for_range(0..5, &mut None), Some("pref".into()));
        assert_eq!(handler.selected_text_range(false).unwrap().range, 4..4);
    });
}
#[gpui::test]
fn preedit_keeps_input_text_without_activating_or_highlighting_until_commit(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        query: "".into(),
        activated: Vec::new(),
        accept: true,
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
    draw(cx);
    native(cx, |handler| {
        handler.replace_and_mark_text_in_range(None, "漢", Some(1..1))
    });
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.query.is_empty()));
    assert!(tree(cx)["active_descendant_focus"].is_null());
    native(cx, |handler| {
        assert_eq!(handler.marked_text_range(), Some(0..1))
    });
    key(cx, "down");
    key(cx, "enter");
    key(cx, "ctrl-n");
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.activated.is_empty()));
    assert!(tree(cx)["active_descendant_focus"].is_null());
    native(cx, |handler| handler.replace_text_in_range(None, "pref"));
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.query.clone()), "pref");
    let current = tree(cx);
    let active = current["active_descendant_focus"].as_str().unwrap();
    assert_eq!(current["nodes"][active]["aria"]["label"], "Settings");
    key(cx, "enter");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.activated.clone()),
        vec![3]
    );
}
struct LongFixture {
    activated: Vec<usize>,
}
impl Render for LongFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = CommandAppearance {
            input: StyleRefinement::default().h(px(32.)),
            list: StyleRefinement::default().max_h(px(72.)),
            row: StyleRefinement::default().h(px(24.)).w_full(),
            ..Default::default()
        };
        let mut command = Command::new("long-commands", "")
            .w(px(300.))
            .appearance(appearance)
            .on_activate(cx.listener(|view, value: &usize, _, cx| {
                view.activated.push(*value);
                cx.notify();
            }));
        for index in 0..40 {
            command = command.item(
                CommandItem::new(index, index, format!("Command {index}")).content(
                    div()
                        .debug_selector(move || format!("command-row-{index}"))
                        .child(format!("Command {index}")),
                ),
            );
        }
        command
    }
}
#[gpui::test]
fn last_command_reveals_through_shared_viewport_and_activates_once(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| LongFixture {
        activated: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
    draw(cx);
    key(cx, "end");
    draw(cx);
    let last = cx.debug_bounds("command-row-39").unwrap();
    assert!(
        last.top() >= px(32.) && last.bottom() <= px(104.),
        "last={last:?}"
    );
    let current = tree(cx);
    let active = current["active_descendant_focus"].as_str().unwrap();
    assert_eq!(current["nodes"][active]["aria"]["label"], "Command 39");
    key(cx, "enter");
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.activated.clone()),
        vec![39]
    );
}

mod native_search_policy {
    use super::*;

    fn choices() -> Vec<CommandItem<u8>> {
        vec![
            CommandItem::new("alpha", 1, "Alpha")
                .description("Red document")
                .keywords(vec!["create".into()])
                .group("Actions"),
            CommandItem::new("beta", 2, "Beta")
                .description("Blue document")
                .group("Go to"),
            CommandItem::new("archive", 3, "Archive").group("Actions"),
            CommandItem::new("cafe", 4, "Café 東京")
                .description("Résumé")
                .group("Go to"),
        ]
    }
    fn labels(query: &str, suggestions: Option<&CommandSuggestions>) -> Vec<SharedString> {
        project_items(
            choices(),
            query,
            CommandSearch::AllWordsInSourceOrder,
            suggestions,
        )
        .into_iter()
        .map(|row| row.item.label)
        .collect()
    }
    #[test]
    fn every_query_word_matches_label_description_or_keywords_in_source_section_order() {
        assert_eq!(
            labels("document red", None),
            vec![SharedString::from("Alpha")]
        );
        assert_eq!(labels("DOC cre", None), vec![SharedString::from("Alpha")]);
        assert!(labels("blue alpha", None).is_empty());
        assert_eq!(
            labels("red\u{feff}document", None),
            vec![SharedString::from("Alpha")]
        );
        assert!(labels("red\u{0085}document", None).is_empty());
        assert_eq!(
            labels("東京 résumé", None),
            vec![SharedString::from("Café 東京")]
        );
        assert_eq!(
            labels("a", None),
            vec!["Alpha", "Archive", "Beta", "Café 東京"]
                .into_iter()
                .map(SharedString::from)
                .collect::<Vec<_>>()
        );
    }
    #[test]
    fn suggestions_lead_in_configured_order_without_duplicates_and_restore_original_groups_on_query()
     {
        let suggestions =
            CommandSuggestions::new(vec!["beta".into(), "alpha".into()], "Suggestions");
        let projected = project_items(
            choices(),
            "",
            CommandSearch::AllWordsInSourceOrder,
            Some(&suggestions),
        );
        assert_eq!(
            projected
                .iter()
                .map(|row| row.item.value)
                .collect::<Vec<_>>(),
            vec![2, 1, 3, 4]
        );
        assert_eq!(projected[0].heading.as_deref(), Some("Suggestions"));
        assert_eq!(projected[1].heading.as_deref(), Some("Suggestions"));
        let filtered = project_items(
            choices(),
            "document",
            CommandSearch::AllWordsInSourceOrder,
            Some(&suggestions),
        );
        assert_eq!(
            filtered
                .iter()
                .map(|row| row.item.value)
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert_eq!(filtered[0].item.group.as_deref(), Some("Actions"));
        assert_eq!(filtered[1].item.group.as_deref(), Some("Go to"));
    }
    #[test]
    fn suggestions_keep_original_metadata_and_do_not_merge_with_an_identically_named_regular_group()
    {
        let suggestions = CommandSuggestions::new(vec!["alpha".into()], "Suggestions");
        let projected = project_items(
            vec![
                CommandItem::new("alpha", 1, "Alpha").group("Actions"),
                CommandItem::new("regular", 2, "Regular").group("Suggestions"),
                CommandItem::new("other", 3, "Other").group("Actions"),
            ],
            "",
            CommandSearch::AllWordsInSourceOrder,
            Some(&suggestions),
        );
        assert_eq!(projected[0].item.group.as_deref(), Some("Actions"));
        assert_eq!(projected[0].heading.as_deref(), Some("Suggestions"));
        assert_eq!(projected[1].heading.as_deref(), Some("Suggestions"));
        assert_eq!(projected[0].section, CommandSection::Suggestions);
        assert_eq!(
            projected[1].section,
            CommandSection::Regular(Some("Suggestions".into()))
        );
        assert_ne!(projected[0].section, projected[1].section);
        assert_eq!(
            projected
                .iter()
                .map(|row| row.item.value)
                .collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }
    #[test]
    #[should_panic(expected = "duplicate item ID")]
    fn duplicate_suggestion_ids_are_rejected() {
        CommandSuggestions::new(vec!["alpha".into(), "alpha".into()], "Suggestions");
    }
    #[test]
    #[should_panic(expected = "registered choice")]
    fn unknown_suggestion_ids_are_rejected_even_when_a_query_hides_suggestions() {
        project_items(
            choices(),
            "text",
            CommandSearch::AllWordsInSourceOrder,
            Some(&CommandSuggestions::new(
                vec!["missing".into()],
                "Suggestions",
            )),
        );
    }

    struct PolicyFixture {
        query: SharedString,
        accept: bool,
        changes: Vec<SharedString>,
    }
    impl Render for PolicyFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Command::new("policy-command", self.query.clone())
                .search(CommandSearch::AllWordsInSourceOrder)
                .suggestions(CommandSuggestions::new(vec!["beta".into()], "Suggestions"))
                .boundary_navigation(CommandBoundaryPolicy::EmptyQuery)
                .escape_behavior(CommandEscapePolicy::ClearQuery)
                .navigation(CommandNavigation::Wrap)
                .item(
                    CommandItem::new("alpha", 1, "Alpha")
                        .description("Red document")
                        .group("Actions"),
                )
                .item(
                    CommandItem::new("disabled", 3, "Also disabled")
                        .group("Actions")
                        .disabled(true),
                )
                .item(
                    CommandItem::new("beta", 2, "Beta")
                        .description("Blue document")
                        .group("Go to"),
                )
                .on_query_change(cx.listener(|this, query: &SharedString, _, cx| {
                    this.changes.push(query.clone());
                    if this.accept {
                        this.query = query.clone();
                    }
                    cx.notify();
                }))
        }
    }
    fn policy_fixture(
        cx: &mut TestAppContext,
    ) -> (gpui::Entity<PolicyFixture>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, _| PolicyFixture {
            query: "".into(),
            accept: true,
            changes: Vec::new(),
        });
        cx.simulate_resize(size(px(400.), px(400.)));
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        cx.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
        draw(cx);
        (view, cx)
    }
    fn active_label(cx: &mut VisualTestContext) -> String {
        let tree = tree(cx);
        let active = tree["active_descendant_focus"]
            .as_str()
            .expect("accepted row is the active descendant");
        tree["nodes"][active]["aria"]["label"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    #[gpui::test]
    fn boundary_policy_preserves_nonempty_query_editing_and_escape_requests_controlled_clear(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = policy_fixture(cx);
        assert_eq!(active_label(cx), "Beta");
        cx.simulate_input("a");
        draw(cx);
        assert_eq!(active_label(cx), "Alpha");
        key(cx, "down");
        draw(cx);
        assert_eq!(active_label(cx), "Beta");
        key(cx, "home");
        draw(cx);
        assert_eq!(active_label(cx), "Beta");
        key(cx, "escape");
        draw(cx);
        assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "");
        assert_eq!(active_label(cx), "Beta");
        key(cx, "end");
        draw(cx);
        assert_eq!(active_label(cx), "Alpha");
        key(cx, "home");
        draw(cx);
        assert_eq!(active_label(cx), "Beta");
    }
    #[gpui::test]
    fn no_matches_clear_stale_active_descendant(cx: &mut TestAppContext) {
        let (_, cx) = policy_fixture(cx);
        cx.simulate_input("not-a-command");
        draw(cx);
        assert!(tree(cx)["active_descendant_focus"].is_null());
        key(cx, "down");
        draw(cx);
        assert!(tree(cx)["active_descendant_focus"].is_null());
    }
    #[gpui::test]
    fn rejected_escape_clear_preserves_query_and_input_ownership(cx: &mut TestAppContext) {
        let (view, cx) = policy_fixture(cx);
        cx.simulate_input("document");
        draw(cx);
        let owner = tree(cx)["gpui_focus"].clone();
        view.update(cx, |v, cx| {
            v.accept = false;
            cx.notify();
        });
        draw(cx);
        key(cx, "escape");
        draw(cx);
        assert_eq!(view.read_with(cx, |v, _| v.query.to_string()), "document");
        assert_eq!(
            view.read_with(cx, |v, _| v.changes.last().cloned()),
            Some("".into())
        );
        assert_eq!(tree(cx)["gpui_focus"], owner);
        assert_eq!(active_label(cx), "Alpha");
    }
}

mod accepted_presentation {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Probe {
        inputs: Vec<CommandInputFacts>,
        shortcuts: Vec<SharedString>,
        rows: Vec<CommandRowFacts>,
        active_labels: Vec<Option<SharedString>>,
        measured: Vec<(ElementId, bool)>,
        frames: Vec<(u64, u64, bool)>,
    }
    struct PresentationFixture {
        query: SharedString,
        activated: Vec<u8>,
        probe: Rc<RefCell<Probe>>,
    }
    impl Render for PresentationFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let input_probe = self.probe.clone();
            let shortcut_probe = self.probe.clone();
            let row_probe = self.probe.clone();
            let footer_probe = self.probe.clone();
            let layer_probe = self.probe.clone();
            let frame_probe = self.probe.clone();
            Command::new("presented-command", self.query.clone())
                .search(CommandSearch::AllWordsInSourceOrder)
                .suggestions(CommandSuggestions::new(vec!["beta".into()], "Suggestions"))
                .parts_presentation(
                    CommandPartsPresentation::new()
                        .search(move |facts, _, _| {
                            input_probe.borrow_mut().inputs.push(facts.clone());
                            div().size(px(16.)).into_any_element()
                        })
                        .shortcut(move |keys, _, _| {
                            shortcut_probe.borrow_mut().shortcuts.push(keys.clone());
                            div().child(keys.clone()).into_any_element()
                        })
                        .row(move |facts, _, _| {
                            row_probe.borrow_mut().rows.push(facts.clone());
                            div().child(facts.label.clone()).into_any_element()
                        })
                        .behind(move |facts, _, _| {
                            layer_probe.borrow_mut().measured = facts
                                .rows
                                .iter()
                                .map(|row| (row.id.clone(), row.bounds.is_some()))
                                .collect();
                            gpui::Empty.into_any_element()
                        })
                        .footer(move |facts, _, _| {
                            footer_probe
                                .borrow_mut()
                                .active_labels
                                .push(facts.active_label.clone());
                            div()
                                .child(
                                    facts
                                        .active_action
                                        .clone()
                                        .unwrap_or_else(|| "No action".into()),
                                )
                                .into_any_element()
                        })
                        .frame(move |prepared, facts, _, _| {
                            frame_probe.borrow_mut().frames.push((
                                facts.collection_revision,
                                facts.query_revision,
                                facts.empty,
                            ));
                            prepared
                        }),
                )
                .item(
                    CommandItem::new("alpha", 1, "Alpha")
                        .description("Red document")
                        .group("Actions")
                        .action_label("Open Alpha")
                        .shortcut("mod+p"),
                )
                .item(
                    CommandItem::new("beta", 2, "Beta")
                        .description("Blue document")
                        .group("Actions")
                        .action_label("Open Beta"),
                )
                .on_query_change(cx.listener(|this, query: &SharedString, _, cx| {
                    this.query = query.clone();
                    cx.notify();
                }))
                .on_activate(cx.listener(|this, value: &u8, _, cx| {
                    this.activated.push(*value);
                    cx.notify();
                }))
        }
    }
    #[gpui::test]
    fn presentation_reads_accepted_facts_without_replacing_native_input_or_activation(
        cx: &mut TestAppContext,
    ) {
        let probe = Rc::new(RefCell::new(Probe::default()));
        let capture = probe.clone();
        let (view, cx) = cx.add_window_view(move |_, _| PresentationFixture {
            query: "".into(),
            activated: Vec::new(),
            probe: capture,
        });
        cx.simulate_resize(size(px(400.), px(400.)));
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        cx.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
        draw(cx);
        assert!(
            probe
                .borrow()
                .rows
                .iter()
                .any(|row| row.label.as_ref() == "Beta"
                    && row.highlighted
                    && row.group.as_deref() == Some("Actions"))
        );
        assert_eq!(
            probe.borrow().active_labels.last(),
            Some(&Some("Beta".into()))
        );
        assert!(probe.borrow().inputs.last().unwrap().focused);
        assert!(
            probe
                .borrow()
                .shortcuts
                .iter()
                .any(|keys| keys.as_ref() == "mod+p")
        );
        assert!(
            probe
                .borrow()
                .rows
                .iter()
                .all(|row| row.owner == ElementId::from("presented-command"))
        );

        assert!(
            probe
                .borrow()
                .measured
                .iter()
                .all(|(_, measured)| *measured)
        );
        let owner = tree(cx)["gpui_focus"].clone();
        key(cx, "down");
        draw(cx);
        key(cx, "enter");
        draw(cx);
        assert_eq!(view.read_with(cx, |v, _| v.activated.clone()), vec![1]);
        assert_eq!(tree(cx)["gpui_focus"], owner);
        assert_eq!(
            probe.borrow().active_labels.last(),
            Some(&Some("Alpha".into()))
        );
        cx.simulate_input("missing");
        draw(cx);
        assert!(probe.borrow().frames.last().unwrap().2);
        assert!(probe.borrow().frames.last().unwrap().1 > 0);
        assert!(tree(cx)["active_descendant_focus"].is_null());
    }
}

#[test]
fn nearest_enabled_pointer_targets_list_gaps_and_ignores_disabled_rows() {
    fn entry(id: &str, top: f32, disabled: bool) -> Entry<u8> {
        Entry {
            id: ElementId::Name(id.to_owned().into()),
            value: 0,
            label: id.to_owned().into(),
            section: CommandSection::Regular(None),
            action_label: None,
            disabled,
            layout: Rc::new(Cell::new(None)),
            bounds: Some(Rc::new(Cell::new(Some(gpui::Bounds::new(
                point(px(0.), px(top)),
                size(px(100.), px(20.)),
            ))))),
        }
    }
    let entries = vec![
        entry("first", 0., false),
        entry("disabled", 30., true),
        entry("last", 60., false),
    ];
    assert_eq!(
        nearest_enabled(&entries, point(px(40.), px(5.))),
        Some("first".into())
    );
    assert_eq!(
        nearest_enabled(&entries, point(px(40.), px(38.))),
        Some("first".into())
    );
    assert_eq!(
        nearest_enabled(&entries, point(px(40.), px(48.))),
        Some("last".into())
    );
    assert_eq!(
        nearest_enabled(&entries, point(px(40.), px(90.))),
        Some("last".into())
    );
    assert_eq!(
        nearest_enabled(&[entry("disabled", 0., true)], point(px(40.), px(5.))),
        None
    );
}

mod retained_empty_layout {
    use super::*;
    use std::cell::RefCell;
    struct Fixture {
        query: SharedString,
        cap: gpui::Pixels,
        viewport: Rc<RefCell<Vec<gpui::Pixels>>>,
        owner: Rc<RefCell<Option<gpui::Entity<Runtime<usize>>>>>,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let cap = self.cap;
            let viewport = self.viewport.clone();
            let owner = self.owner.clone();
            let mut command = Command::new("retained-empty", self.query.clone())
                .search(CommandSearch::AllWordsInSourceOrder)
                .appearance(CommandAppearance {
                    input: StyleRefinement::default().h(px(24.)),
                    row: StyleRefinement::default().h(px(20.)),
                    empty: StyleRefinement::default().h(px(30.)),
                    ..Default::default()
                })
                .parts_presentation(
                    CommandPartsPresentation::new()
                        .list_layout(move |_| CommandListLayout {
                            viewport: StyleRefinement::default()
                                .w_full()
                                .max_h(cap)
                                .border_t_1()
                                .border_color(gpui::rgb(0x111111)),
                            content: StyleRefinement::default().flex().flex_col().p(px(4.)),
                            empty_content: StyleRefinement::default().p(px(0.)),
                        })
                        .frame(move |prepared, _, window, cx| {
                            let state = window.use_keyed_state(
                                (ElementId::from("retained-empty"), "command-state"),
                                cx,
                                |_, _| panic!("Command owner was prepared"),
                            );
                            *owner.borrow_mut() = Some(state);
                            prepared
                        })
                        .behind(move |facts, _, _| {
                            viewport
                                .borrow_mut()
                                .push(facts.viewport_bounds.size.height);
                            gpui::Empty.into_any_element()
                        }),
                )
                .on_query_change(cx.listener(|this, query: &SharedString, _, cx| {
                    this.query = query.clone();
                    cx.notify();
                }));
            for index in 0..12usize {
                command = command.item(CommandItem::new(index, index, format!("Choice {index}")));
            }
            command
        }
    }
    #[gpui::test]
    fn empty_list_keeps_visible_height_without_extra_border_overflow_and_viewport_cap_survives_resize(
        cx: &mut TestAppContext,
    ) {
        let viewport = Rc::new(RefCell::new(Vec::new()));
        let capture = viewport.clone();
        let owner = Rc::new(RefCell::new(None));
        let owner_capture = owner.clone();
        let (view, cx) = cx.add_window_view(move |_, _| Fixture {
            query: "".into(),
            cap: px(100.),
            viewport: capture,
            owner: owner_capture,
        });
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        cx.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
        draw(cx);
        let initial = *viewport.borrow().last().unwrap();
        assert_eq!(initial, px(100.));
        cx.simulate_input("no-result");
        draw(cx);
        assert_eq!(*viewport.borrow().last().unwrap(), initial);
        cx.update(|_, cx| {
            let owner = owner.borrow();
            let state = owner.as_ref().unwrap().read(cx);
            assert!(state.items.is_empty());
            assert_eq!(state.scroll.max_offset().y, px(0.));
        });
        assert!(tree(cx)["active_descendant_focus"].is_null());
        view.update(cx, |view, cx| {
            view.cap = px(60.);
            cx.notify();
        });
        draw(cx);
        assert_eq!(*viewport.borrow().last().unwrap(), px(60.));
    }
}

mod controlled_tabs {
    use super::*;
    struct Fixture {
        query: SharedString,
        selected: ElementId,
        accepted: bool,
        changes: Vec<ElementId>,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Command::new("tabbed-command", self.query.clone())
                .tabs(
                    CommandTabs::new(self.selected.clone())
                        .item(CommandTab::new("all", "All"))
                        .item(CommandTab::new("disabled", "Disabled").disabled(true))
                        .item(CommandTab::new("go", "Go to"))
                        .on_change(cx.listener(|this, id: &ElementId, _, cx| {
                            this.changes.push(id.clone());
                            if this.accepted {
                                this.selected = id.clone();
                            }
                            cx.notify();
                        })),
                )
                .appearance(CommandAppearance {
                    input: StyleRefinement::default().h(px(24.)),
                    row: StyleRefinement::default().h(px(20.)),
                    ..Default::default()
                })
                .parts_presentation(CommandPartsPresentation::new().tab(|facts, _, _| {
                    let name = format!("command-tab-{}", facts.id);
                    div()
                        .debug_selector(move || name.clone())
                        .w(px(80.))
                        .h(px(24.))
                        .child(facts.label.clone())
                        .into_any_element()
                }))
                .item(CommandItem::new("choice", 1u8, "abc"))
                .on_query_change(cx.listener(|this, query: &SharedString, _, cx| {
                    this.query = query.clone();
                    cx.notify();
                }))
        }
    }
    fn setup(cx: &mut TestAppContext) -> (gpui::Entity<Fixture>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, _| Fixture {
            query: "abc".into(),
            selected: ElementId::from("all"),
            accepted: false,
            changes: Vec::new(),
        });
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        cx.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
        draw(cx);
        (view, cx)
    }
    #[gpui::test]
    fn input_tab_navigation_is_controlled_skips_disabled_and_keeps_its_focus(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = setup(cx);
        let owner = tree(cx)["gpui_focus"].clone();
        key(cx, "right");
        draw(cx);
        view.read_with(cx, |view, _| {
            assert_eq!(view.changes, vec![ElementId::from("go")]);
            assert_eq!(view.selected, ElementId::from("all"));
            assert_eq!(view.query, "abc");
        });
        view.update(cx, |view, cx| {
            view.accepted = true;
            cx.notify();
        });
        key(cx, "right");
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            ElementId::from("go")
        );
        assert_eq!(tree(cx)["gpui_focus"], owner);
        let current = tree(cx);
        let nodes = current["nodes"].as_object().unwrap();
        assert_eq!(
            nodes
                .values()
                .filter(|n| n["aria"]["role"] == "Tab")
                .count(),
            3
        );
        assert!(!nodes.values().any(|n| n["aria"]["role"] == "TabPanel"));
        key(cx, "right");
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            ElementId::from("all")
        );
        let tab = cx.debug_bounds("command-tab-go").unwrap();
        cx.simulate_click(tab.center(), gpui::Modifiers::default());
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.selected.clone()),
            ElementId::from("go")
        );
        assert_eq!(
            tree(cx)["gpui_focus"],
            owner,
            "Pointer tab changes must preserve the native search owner"
        );
    }
    #[gpui::test]
    fn modified_arrows_and_preedit_remain_native_text_editing(cx: &mut TestAppContext) {
        let (view, cx) = setup(cx);
        key(cx, "shift-right");
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.changes.is_empty()));
        native(cx, |handler| {
            assert!(!handler.selected_text_range(false).unwrap().range.is_empty())
        });
        native(cx, |handler| {
            handler.replace_and_mark_text_in_range(None, "漢", Some(1..1))
        });
        draw(cx);
        key(cx, "right");
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.changes.is_empty()));
        native(cx, |handler| assert!(handler.marked_text_range().is_some()));
    }
}
gpui::actions!(command_dialog_shortcut_tests, [DialogShortcutFallback]);

struct DialogShortcutFixture {
    first_open: bool,
    second_open: bool,
    first_visible: bool,
    second_visible: bool,
    second_scoped: bool,
    second_key: gpui::Keystroke,
    reverse: bool,
    accept: bool,
    consume: bool,
    fallbacks: usize,
    inside: FocusHandle,
    outside: FocusHandle,
    changes: Vec<(u8, bool)>,
}
impl DialogShortcutFixture {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            first_open: false,
            second_open: false,
            first_visible: true,
            second_visible: true,
            second_scoped: false,
            second_key: gpui::Keystroke::parse("secondary-k").unwrap(),
            reverse: false,
            accept: true,
            consume: false,
            fallbacks: 0,
            inside: cx.focus_handle(),
            outside: cx.focus_handle(),
            changes: Vec::new(),
        }
    }
    fn registration(&self, peer: u8, cx: &mut Context<Self>) -> CommandDialogShortcut {
        let (id, key, open, scope) = match peer {
            1 => (
                "shortcut-first",
                gpui::Keystroke::parse("secondary-k").unwrap(),
                self.first_open,
                None,
            ),
            2 => (
                "shortcut-second",
                self.second_key.clone(),
                self.second_open,
                self.second_scoped.then(|| self.inside.clone()),
            ),
            _ => panic!("unknown shortcut test peer: {peer}"),
        };
        let change = cx.listener(move |this, &open, _, cx| {
            this.changes.push((peer, open));
            if this.accept {
                match peer {
                    1 => this.first_open = open,
                    2 => this.second_open = open,
                    _ => unreachable!(),
                }
            }
            cx.notify();
        });
        CommandDialogShortcut::new(id, key, open, scope, move |open, window, cx| {
            change(&open, window, cx)
        })
        .unwrap()
    }
}
impl Render for DialogShortcutFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut declarations = Vec::new();
        for peer in if self.reverse { [2, 1] } else { [1, 2] } {
            if (peer == 1 && self.first_visible) || (peer == 2 && self.second_visible) {
                declarations.push(self.registration(peer, cx));
            }
        }
        let consume = self.consume;
        div()
            .id("shortcut-outside")
            .track_focus(&self.outside)
            .on_action(move |_: &ToggleCommandDialog, _, cx| {
                if !consume {
                    cx.propagate();
                }
            })
            .on_action(cx.listener(|this, _: &DialogShortcutFallback, _, _| {
                this.fallbacks += 1;
            }))
            .child(div().id("shortcut-scope").track_focus(&self.inside))
            .children(declarations)
    }
}

#[gpui::test]
fn dialog_shortcuts_preserve_mount_order_and_prioritize_open_peers(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, cx| DialogShortcutFixture::new(cx));
    draw(cx);
    key(cx, "secondary-k");
    assert_eq!(host.read_with(cx, |h, _| h.changes.clone()), [(2, true)]);
    host.update(cx, |h, cx| {
        h.reverse = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "secondary-k");
    assert_eq!(
        host.read_with(cx, |h, _| h.changes.clone()),
        [(2, true), (2, false)]
    );
    key(cx, "secondary-k");
    assert_eq!(
        host.read_with(cx, |h, _| h.changes.last().copied()),
        Some((2, true)),
        "reordered painting must not change mount priority"
    );
    host.update(cx, |h, cx| {
        h.first_open = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "secondary-k");
    assert_eq!(
        host.read_with(cx, |h, _| h.changes.last().copied()),
        Some((1, false)),
        "the first mounted open peer wins over a newer open peer"
    );
}

#[gpui::test]
fn dialog_shortcuts_use_explicit_focus_scope_and_remain_controlled(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, cx| DialogShortcutFixture::new(cx));
    host.update(cx, |h, cx| {
        h.second_scoped = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        let focus = host.read(cx).outside.clone();
        focus.focus(window, cx);
    });
    key(cx, "secondary-k");
    assert_eq!(
        host.read_with(cx, |h, _| h.changes.last().copied()),
        Some((1, true))
    );
    host.update(cx, |h, cx| {
        h.first_open = false;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        let focus = host.read(cx).inside.clone();
        focus.focus(window, cx);
    });
    key(cx, "secondary-k");
    assert_eq!(
        host.read_with(cx, |h, _| h.changes.last().copied()),
        Some((2, true))
    );
    cx.update(|window, cx| {
        let focus = host.read(cx).outside.clone();
        focus.focus(window, cx);
    });
    key(cx, "secondary-k");
    assert_eq!(
        host.read_with(cx, |h, _| h.changes.last().copied()),
        Some((2, false)),
        "closing an open peer does not require its scope to contain focus"
    );
    host.update(cx, |h, cx| {
        h.accept = false;
        cx.notify();
    });
    draw(cx);
    key(cx, "secondary-k");
    key(cx, "secondary-k");
    assert_eq!(
        host.read_with(cx, |h, _| h
            .changes
            .iter()
            .rev()
            .take(2)
            .copied()
            .collect::<Vec<_>>()),
        [(1, true), (1, true)],
        "rejected controlled changes must not create internal open state"
    );
}

#[gpui::test]
fn dialog_shortcuts_expire_on_unmount_and_key_change_remounts_priority(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, cx| DialogShortcutFixture::new(cx));
    draw(cx);
    host.update(cx, |h, cx| {
        h.second_visible = false;
        cx.notify();
    });
    draw(cx);
    key(cx, "secondary-k");
    assert_eq!(
        host.read_with(cx, |h, _| h.changes.last().copied()),
        Some((1, true))
    );
    host.update(cx, |h, cx| {
        h.first_open = false;
        h.second_visible = true;
        h.second_key = gpui::Keystroke::parse("secondary-p").unwrap();
        cx.notify();
    });
    draw(cx);
    key(cx, "secondary-p");
    assert_eq!(
        host.read_with(cx, |h, _| h.changes.last().copied()),
        Some((2, true))
    );
    host.update(cx, |h, cx| {
        h.first_open = false;
        h.second_open = false;
        h.second_key = gpui::Keystroke::parse("secondary-k").unwrap();
        cx.notify();
    });
    draw(cx);
    key(cx, "secondary-k");
    assert_eq!(
        host.read_with(cx, |h, _| h.changes.last().copied()),
        Some((2, true))
    );
    host.update(cx, |h, cx| {
        h.first_visible = false;
        h.second_visible = false;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        assert!(!window.is_action_available(
            &ToggleCommandDialog(gpui::Keystroke::parse("secondary-k").unwrap()),
            cx
        ));
        let registry = window
            .window_state::<std::cell::RefCell<DialogShortcutRegistry>>()
            .unwrap();
        assert!(
            registry
                .borrow_mut()
                .winner(&gpui::Keystroke::parse("secondary-k").unwrap(), window, cx)
                .is_none()
        );
        assert!(registry.borrow().entries.is_empty());
    });
}

#[gpui::test]
fn dialog_shortcuts_respect_focused_actions_repeats_and_separate_windows(cx: &mut TestAppContext) {
    let (host, first) = cx.add_window_view(|_, cx| DialogShortcutFixture::new(cx));
    host.update(first, |h, cx| {
        h.consume = true;
        cx.notify();
    });
    draw(first);
    first.update(|window, cx| {
        let focus = host.read(cx).outside.clone();
        focus.focus(window, cx);
    });
    key(first, "secondary-k");
    assert!(host.read_with(first, |h, _| h.changes.is_empty()));
    host.update(first, |h, cx| {
        h.consume = false;
        cx.notify();
    });
    draw(first);
    key(first, "secondary-k");
    let keystroke = gpui::Keystroke::parse("secondary-k").unwrap();
    first.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: true,
        prefer_character_input: false,
    });
    first.simulate_event(gpui::KeyUpEvent { keystroke });
    draw(first);
    assert_eq!(host.read_with(first, |h, _| h.changes.clone()), [(2, true)]);
    let (other, second) = first.add_window_view(|_, cx| DialogShortcutFixture::new(cx));
    draw(second);
    key(second, "secondary-k");
    assert_eq!(
        other.read_with(second, |h, _| h.changes.clone()),
        [(2, true)]
    );
    assert_eq!(host.read_with(first, |h, _| h.changes.clone()), [(2, true)]);
}

#[test]
fn dialog_shortcut_keys_use_gpui_normalization_and_reject_text_or_multiple_keys() {
    let secondary = dialog_shortcut_key(gpui::Keystroke::parse("secondary-k").unwrap()).unwrap();
    let alias = gpui::Keystroke::parse(if cfg!(target_os = "macos") {
        "cmd-k"
    } else {
        "ctrl-k"
    })
    .unwrap();
    assert_eq!(secondary, dialog_shortcut_key(alias).unwrap());
    assert!(dialog_shortcut_key(gpui::Keystroke::parse("alt-shift-p").unwrap()).is_ok());
    for key in ["k", "shift-k", "shift-space"] {
        let error = dialog_shortcut_key(gpui::Keystroke::parse(key).unwrap()).unwrap_err();
        assert!(error.to_string().contains("Command dialog shortcut"));
        assert!(error.to_string().contains("received"));
    }
    for key in ["", "k p"] {
        let mut invalid = gpui::Keystroke::parse("secondary-k").unwrap();
        invalid.key = key.into();
        assert!(dialog_shortcut_key(invalid).is_err());
    }
}

struct CachedDialogShortcutOwner {
    open: bool,
    renders: Rc<Cell<usize>>,
    changes: Rc<std::cell::RefCell<Vec<bool>>>,
}
impl Render for CachedDialogShortcutOwner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let change = cx.listener(|this, &open, _, cx| {
            this.changes.borrow_mut().push(open);
            this.open = open;
            cx.notify();
        });
        CommandDialogShortcut::new(
            "cached-command-shortcut",
            gpui::Keystroke::parse("secondary-k").unwrap(),
            self.open,
            None,
            move |open, window, cx| change(&open, window, cx),
        )
        .unwrap()
    }
}
struct CachedDialogShortcutHost {
    owner: gpui::Entity<CachedDialogShortcutOwner>,
    deferred: bool,
    visible: bool,
}
impl CachedDialogShortcutHost {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            owner: cx.new(|_| CachedDialogShortcutOwner {
                open: false,
                renders: Rc::new(Cell::new(0)),
                changes: Rc::new(std::cell::RefCell::new(Vec::new())),
            }),
            deferred: false,
            visible: true,
        }
    }
}
impl Render for CachedDialogShortcutHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut root = div();
        if self.visible {
            let owner = self
                .owner
                .clone()
                .cached(StyleRefinement::default().size(px(1.)));
            let content = if self.deferred {
                gpui::deferred(owner).into_any_element()
            } else {
                owner.into_any_element()
            };
            root = root.child(content);
        }
        root
    }
}
#[gpui::test]
fn dialog_shortcuts_follow_cached_deferred_owner_lifetime(cx: &mut TestAppContext) {
    for deferred in [false, true] {
        let (host, cx) = cx.add_window_view(|_, cx| CachedDialogShortcutHost::new(cx));
        host.update(cx, |h, cx| {
            h.deferred = deferred;
            cx.notify();
        });
        draw(cx);
        let owner = host.read_with(cx, |h, _| h.owner.clone());
        let renders = owner.read_with(cx, |o, _| o.renders.get());
        host.update(cx, |_, cx| cx.notify());
        draw(cx);
        assert_eq!(
            owner.read_with(cx, |o, _| o.renders.get()),
            renders,
            "the owner must actually be cached"
        );
        key(cx, "secondary-k");
        key(cx, "secondary-k");
        assert_eq!(
            owner.read_with(cx, |o, _| o.changes.borrow().clone()),
            [true, false]
        );
        host.update(cx, |h, cx| {
            h.visible = false;
            cx.notify();
        });
        draw(cx);
        key(cx, "secondary-k");
        assert_eq!(
            owner.read_with(cx, |o, _| o.changes.borrow().clone()),
            [true, false],
            "an unmounted cached/deferred owner cannot receive window actions"
        );
    }
}

#[gpui::test]
fn dialog_shortcuts_accept_programmatic_actions_without_inventing_key_metadata(
    cx: &mut TestAppContext,
) {
    let (host, cx) = cx.add_window_view(|_, cx| DialogShortcutFixture::new(cx));
    draw(cx);
    cx.update(|window, cx| {
        window.dispatch_action(
            Box::new(ToggleCommandDialog(
                gpui::Keystroke::parse("secondary-k").unwrap(),
            )),
            cx,
        );
    });
    draw(cx);
    assert_eq!(host.read_with(cx, |h, _| h.changes.clone()), [(2, true)]);
}
#[gpui::test]
fn scoped_dialog_shortcut_outside_scope_preserves_existing_binding_repeats(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            "secondary-p",
            DialogShortcutFallback,
            None,
        )])
    });
    let (host, cx) = cx.add_window_view(|_, cx| DialogShortcutFixture::new(cx));
    host.update(cx, |h, cx| {
        h.first_visible = false;
        h.second_key = gpui::Keystroke::parse("secondary-p").unwrap();
        h.second_scoped = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        let focus = host.read(cx).outside.clone();
        focus.focus(window, cx);
    });
    let keystroke = gpui::Keystroke::parse("secondary-p").unwrap();
    for is_held in [false, true] {
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held,
            prefer_character_input: false,
        });
        draw(cx);
    }
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    assert_eq!(
        host.read_with(cx, |h, _| h.fallbacks),
        2,
        "an out-of-scope dialog cannot reserve repeats of a binding it does not handle"
    );
    assert!(host.read_with(cx, |h, _| h.changes.is_empty()));
}

#[gpui::test]
fn unmounted_dialog_key_does_not_reserve_repeats_while_another_key_remains(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            "secondary-p",
            DialogShortcutFallback,
            None,
        )])
    });
    let (host, cx) = cx.add_window_view(|_, cx| DialogShortcutFixture::new(cx));
    host.update(cx, |h, cx| {
        h.second_key = gpui::Keystroke::parse("secondary-p").unwrap();
        cx.notify();
    });
    draw(cx);
    host.update(cx, |h, cx| {
        h.second_visible = false;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| {
        let focus = host.read(cx).outside.clone();
        focus.focus(window, cx);
    });
    let keystroke = gpui::Keystroke::parse("secondary-p").unwrap();
    for is_held in [false, true] {
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held,
            prefer_character_input: false,
        });
        draw(cx);
    }
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    assert_eq!(
        host.read_with(cx, |h, _| h.fallbacks),
        2,
        "a different live dialog key cannot retain a removed key's repeat reservation"
    );
    assert!(host.read_with(cx, |h, _| h.changes.is_empty()));
}
mod combined_tab_filters {
    use super::*;
    struct Fixture {
        query: SharedString,
        selected: ElementId,
        filter_clicks: usize,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Command::new("combined-command", self.query.clone())
                .tabs(
                    CommandTabs::new(self.selected.clone())
                        .item(CommandTab::new("all", "All"))
                        .item(CommandTab::new("go", "Go"))
                        .on_change(cx.listener(|this, id: &ElementId, _, cx| {
                            this.selected = id.clone();
                            cx.notify();
                        })),
                )
                .filters(
                    crate::Button::new("filter-action")
                        .child(
                            div()
                                .debug_selector(|| "combined-filter".into())
                                .w(px(80.))
                                .h(px(24.))
                                .child("Filter"),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.filter_clicks += 1;
                            cx.notify();
                        })),
                )
                .appearance(CommandAppearance {
                    input: StyleRefinement::default().h(px(24.)),
                    ..Default::default()
                })
                .parts_presentation(
                    CommandPartsPresentation::new()
                        .tab(|facts, _, _| {
                            let name = format!("combined-tab-{}", facts.id);
                            div()
                                .debug_selector(move || name.clone())
                                .w(px(60.))
                                .h(px(24.))
                                .child(facts.label.clone())
                                .into_any_element()
                        })
                        .tabs_with_filters(|prepared, filters, _, _| {
                            // Replacing the list mirrors the styled tab-strip adapter.
                            div()
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .child(prepared.list(div().flex())),
                                )
                                .children(filters)
                                .into_any_element()
                        }),
                )
                .item(CommandItem::new("abc", 1u8, "abc"))
                .on_query_change(cx.listener(|this, query: &SharedString, _, cx| {
                    this.query = query.clone();
                    cx.notify();
                }))
        }
    }
    #[gpui::test]
    fn tab_click_preserves_search_focus_after_list_replacement_without_blocking_filters(
        cx: &mut TestAppContext,
    ) {
        let (host, cx) = cx.add_window_view(|_, _| Fixture {
            query: "abc".into(),
            selected: "all".into(),
            filter_clicks: 0,
        });
        cx.simulate_resize(size(px(300.), px(300.)));
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        cx.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
        draw(cx);
        let owner = tree(cx)["gpui_focus"].clone();
        let tab = cx.debug_bounds("combined-tab-go").unwrap();
        let filter = cx.debug_bounds("combined-filter").unwrap();
        assert_eq!(tab.top(), filter.top(), "tabs and filters share one row");
        assert!(tab.right() <= filter.left());
        cx.simulate_click(tab.center(), gpui::Modifiers::default());
        draw(cx);
        assert_eq!(
            host.read_with(cx, |h, _| h.selected.clone()),
            ElementId::from("go")
        );
        assert_eq!(
            tree(cx)["gpui_focus"],
            owner,
            "the trigger owns pointer focus suppression even when its list is replaced"
        );
        cx.simulate_input("z");
        draw(cx);
        let query = host.read_with(cx, |h, _| h.query.clone());
        assert!(query.contains('z'));
        assert_eq!(query.chars().count(), 4);
        cx.simulate_click(filter.center(), gpui::Modifiers::default());
        draw(cx);
        assert_eq!(host.read_with(cx, |h, _| h.filter_clicks), 1);
        assert_ne!(
            tree(cx)["gpui_focus"],
            owner,
            "filter controls keep their own native focus behavior"
        );
    }
}

#[test]
#[ignore = "Manual projection timing; not a native frame benchmark"]
fn profile_command_projection() {
    for count in [15, 1_000, 10_000] {
        for query in ["", " ", "document red"] {
            let mut samples = Vec::new();
            for _ in 0..32 {
                let items = (0..count)
                    .map(|index| {
                        CommandItem::new(
                            format!("item-{index}"),
                            index,
                            format!("Document {index}"),
                        )
                        .description("Red document with searchable metadata")
                        .keywords(vec!["create".into(), "workspace".into()])
                        .group(if index % 2 == 0 {
                            "Actions"
                        } else {
                            "Go to"
                        })
                    })
                    .collect();
                let started = std::time::Instant::now();
                let projected =
                    project_items(items, query, CommandSearch::AllWordsInSourceOrder, None);
                assert_eq!(std::hint::black_box(&projected).len(), count);
                samples.push(started.elapsed().as_secs_f64() * 1000.);
            }
            samples.sort_by(f64::total_cmp);
            eprintln!(
                "COMMAND_PROJECTION count={count} query={query:?} p50={:.3}ms p95={:.3}ms",
                samples[16], samples[30]
            );
        }
    }
}

#[test]
fn empty_word_queries_preserve_disabled_choices_and_section_order() {
    for query in ["", " ", "\t\u{feff}\u{3000}"] {
        let projected = project_items(
            vec![
                CommandItem::new("first", 1, "東京").group("One"),
                CommandItem::new("second", 2, "Résumé")
                    .group("Two")
                    .disabled(true),
                CommandItem::new("third", 3, "Café").group("One"),
            ],
            query,
            CommandSearch::AllWordsInSourceOrder,
            None,
        );
        assert_eq!(
            projected
                .iter()
                .map(|row| row.item.value)
                .collect::<Vec<_>>(),
            vec![1, 3, 2]
        );
        assert!(projected[2].item.disabled);
    }
}

#[gpui::test]
#[ignore = "Manual row rebuild timing; excludes native presentation"]
fn profile_command_row_rebuilds(cx: &mut TestAppContext) {
    struct RebuildFixture {
        count: usize,
        renders: Rc<Cell<usize>>,
        rows: Rc<Cell<usize>>,
    }
    impl Render for RebuildFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let rows = self.rows.clone();
            let mut command = Command::new("rebuild-profile", "")
                .search(CommandSearch::AllWordsInSourceOrder)
                .w_full();
            for index in 0..self.count {
                let rows = rows.clone();
                command = command.item(
                    CommandItem::new(format!("row-{index}"), index, format!("Row {index}"))
                        .content_with_state(move |facts, _, _| {
                            rows.set(rows.get() + 1);
                            gpui::div().child(facts.label.clone()).into_any_element()
                        }),
                );
            }
            command
        }
    }
    for count in [15, 250, 1_000] {
        let renders = Rc::new(Cell::new(0));
        let rows = Rc::new(Cell::new(0));
        let (view, cx) = cx.add_window_view(|_, _| RebuildFixture {
            count,
            renders: renders.clone(),
            rows: rows.clone(),
        });
        cx.simulate_resize(size(px(540.), px(500.)));
        draw(cx);
        let mut samples = Vec::new();
        let before = rows.get();
        let renders_before = renders.get();
        for _ in 0..16 {
            let started = std::time::Instant::now();
            view.update(cx, |_, cx| cx.notify());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            samples.push(started.elapsed().as_secs_f64() * 1000.);
        }
        samples.sort_by(f64::total_cmp);
        assert_eq!(
            rows.get() - before,
            (renders.get() - renders_before) * count
        );
        eprintln!(
            "COMMAND_REBUILD count={count} p50={:.3}ms p95={:.3}ms rows_per_render={count} renders={}",
            samples[8],
            samples[15],
            renders.get() - renders_before
        );
    }
}

mod lazy_generation_scale {
    use super::*;
    use std::{cell::Cell, rc::Rc, time::Instant};

    struct ScaleFixture {
        count: usize,
        generated: Rc<Cell<usize>>,
        reveal: CommandRevealPolicy,
    }
    impl Render for ScaleFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = CommandAppearance::default();
            appearance.list = div().max_h(px(160.)).style().clone();
            let mut command = Command::new("command-scale", "")
                .w(px(320.))
                .appearance(appearance)
                .scroll_reveal(self.reveal);
            for index in 0..self.count {
                let generated = self.generated.clone();
                command = command.item(
                    CommandItem::new(("scale", index), index, format!("Item {index:05}"))
                        .content_with_state(move |facts, _, _| {
                            generated.set(generated.get() + 1);
                            div()
                                .w_full()
                                .h(px(20.))
                                .child(facts.label.clone())
                                .into_any_element()
                        }),
                );
            }
            command
        }
    }

    fn record_scale(cx: &mut TestAppContext, reveal: CommandRevealPolicy, label: &str) {
        for count in [100, 1_000, 10_000] {
            let generated = Rc::new(Cell::new(0));
            let (view, visual) = cx.add_window_view(|_, _| ScaleFixture {
                count,
                generated: generated.clone(),
                reveal,
            });
            visual.simulate_resize(size(px(600.), px(400.)));
            let mounted_at = Instant::now();
            draw(visual);
            let mount_us = mounted_at.elapsed().as_micros();
            let mounted_rows = generated.replace(0);
            let redraw_at = Instant::now();
            for _ in 0..5 {
                view.update(visual, |_, cx| cx.notify());
                visual.update(|window, _| window.refresh());
                draw(visual);
            }
            let redraw_us = redraw_at.elapsed().as_micros();
            let redrawn_rows = generated.get();
            eprintln!(
                "{label} count={count} mount_rows={mounted_rows} mount_us={mount_us} forced_draws=5 redraw_rows={redrawn_rows} redraw_us={redraw_us}"
            );
            assert!(
                mounted_rows > 0 && redrawn_rows > 0,
                "The fixture must execute real row rendering"
            );
        }
    }
    #[gpui::test]
    fn records_presented_row_generation_and_forced_draw_cost(cx: &mut TestAppContext) {
        record_scale(cx, CommandRevealPolicy::Nearest, "COMMAND_LAZY_SCALE");
    }
    #[gpui::test]
    fn records_centered_row_generation_and_forced_draw_cost(cx: &mut TestAppContext) {
        record_scale(
            cx,
            CommandRevealPolicy::CenteredSpring(gpui::SpringConfig::new(625., 50., 1.)),
            "COMMAND_CENTER_LAZY_SCALE",
        );
    }
    fn assert_bounded_generation(
        cx: &mut TestAppContext,
        reveal: CommandRevealPolicy,
        maximum_generated: usize,
    ) {
        for count in [100, 1_000, 10_000] {
            let generated = Rc::new(Cell::new(0));
            let (view, visual) = cx.add_window_view(|_, _| ScaleFixture {
                count,
                generated: generated.clone(),
                reveal,
            });
            visual.simulate_resize(size(px(600.), px(400.)));
            draw(visual);
            assert!(
                generated.get() > 0 && generated.get() < maximum_generated,
                "Only viewport rows and overdraw may be constructed: count={count}, generated={}",
                generated.get()
            );
            generated.set(0);
            view.update(visual, |_, cx| cx.notify());
            visual.update(|window, _| window.refresh());
            draw(visual);
            assert!(
                generated.get() > 0 && generated.get() < maximum_generated,
                "A normal redraw must retain lazy generation: count={count}, generated={}",
                generated.get()
            );
        }
    }

    #[gpui::test]
    fn repeatable_row_generation_is_bounded_on_unchanged_forced_draw(cx: &mut TestAppContext) {
        assert_bounded_generation(cx, CommandRevealPolicy::Nearest, 256);
    }
    #[gpui::test]
    fn centered_row_generation_is_bounded_on_unchanged_forced_draw(cx: &mut TestAppContext) {
        assert_bounded_generation(
            cx,
            CommandRevealPolicy::CenteredSpring(gpui::SpringConfig::new(625., 50., 1.)),
            512,
        );
    }
}
mod lazy_command_regression {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    enum Content {
        Owned,
        Presented,
    }
    struct GeometryFixture {
        content: Content,
        generated: Rc<Cell<usize>>,
    }
    impl Render for GeometryFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = CommandAppearance::default();
            appearance.list = div().p(px(4.)).gap(px(4.)).max_h(px(240.)).style().clone();
            appearance.group = div().p(px(4.)).style().clone();
            appearance.heading = div().h(px(16.)).style().clone();
            appearance.separator = div().h(px(1.)).style().clone();
            let mut command = Command::new("geometry-command", "")
                .w(px(320.))
                .appearance(appearance);
            for (index, height) in [20., 44., 28., 36.].into_iter().enumerate() {
                let item =
                    CommandItem::new(("geometry", index), index, format!("Geometry {index}"))
                        .group(if index < 2 { "First" } else { "Second" });
                let generated = self.generated.clone();
                let build = move || {
                    generated.set(generated.get() + 1);
                    div()
                        .h(px(height))
                        .w_full()
                        .debug_selector(move || match index {
                            0 => "command-geometry-0".into(),
                            1 => "command-geometry-1".into(),
                            2 => "command-geometry-2".into(),
                            _ => "command-geometry-3".into(),
                        })
                        .child(format!("Geometry {index}"))
                };
                command = command.item(match self.content {
                    Content::Owned => item.content(build()),
                    Content::Presented => {
                        item.content_with_state(move |_, _, _| build().into_any_element())
                    }
                });
            }
            command
        }
    }
    fn geometry(cx: &mut TestAppContext, content: Content) -> [gpui::Bounds<gpui::Pixels>; 4] {
        let (_, visual) = cx.add_window_view(|_, _| GeometryFixture {
            content,
            generated: Rc::new(Cell::new(0)),
        });
        visual.simulate_resize(size(px(600.), px(500.)));
        draw(visual);
        [
            "command-geometry-0",
            "command-geometry-1",
            "command-geometry-2",
            "command-geometry-3",
        ]
        .map(|selector| {
            visual
                .debug_bounds(selector)
                .expect("All short-list rows must be materialized")
        })
    }
    #[gpui::test]
    fn repeatable_groups_keep_owned_padding_headings_separators_and_variable_heights(
        cx: &mut TestAppContext,
    ) {
        let owned = geometry(cx, Content::Owned);
        let presented = geometry(cx, Content::Presented);
        assert_eq!(
            owned, presented,
            "Lazy rows must preserve the existing eager composition's measured geometry"
        );
    }
}

mod lazy_command_semantic_regression {
    use super::*;
    struct Snapshot {
        viewport: gpui::Bounds<gpui::Pixels>,
        rows: Vec<Option<gpui::Bounds<gpui::Pixels>>>,
    }
    struct SemanticFixture {
        query: SharedString,
        snapshot: Rc<std::cell::RefCell<Option<Snapshot>>>,
    }
    impl Render for SemanticFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = CommandAppearance::default();
            appearance.list = div().max_h(px(120.)).p(px(4.)).style().clone();
            let snapshot = self.snapshot.clone();
            let parts = CommandPartsPresentation::new().behind(move |facts, _, _| {
                *snapshot.borrow_mut() = Some(Snapshot {
                    viewport: facts.viewport_bounds,
                    rows: facts.rows.iter().map(|row| row.bounds).collect(),
                });
                gpui::Empty.into_any_element()
            });
            let mut command = Command::new("semantic-command", self.query.clone())
                .w(px(320.))
                .appearance(appearance)
                .search(CommandSearch::AllWordsInSourceOrder)
                .pointer_navigation(CommandPointerPolicy::NearestEnabled)
                .parts_presentation(parts);
            for index in 0..200 {
                command = command.item(
                    CommandItem::new(
                        ("semantic-row", index as usize),
                        index,
                        format!("Item {index:05}"),
                    )
                    .disabled(index == 1)
                    .content_with_state(|facts, _, _| {
                        div()
                            .w_full()
                            .h(px(20.))
                            .child(facts.label.clone())
                            .into_any_element()
                    }),
                );
            }
            command
        }
    }
    fn assert_active(
        visual: &mut VisualTestContext,
        expected_label: &str,
        expected_position: usize,
        expected_total: usize,
    ) {
        let tree = tree(visual);
        let active = tree["active_descendant_focus"]
            .as_str()
            .expect("Real active option");
        let owner = tree["gpui_focus"]
            .as_str()
            .expect("Input keeps keyboard focus");
        assert_ne!(active, owner);
        assert_eq!(tree["nodes"][owner]["aria"]["label"], "Command menu");
        let node = &tree["nodes"][active];
        assert_eq!(node["aria"]["role"], "ListBoxOption");
        assert_eq!(node["aria"]["label"], expected_label);
        assert_eq!(node["aria"]["position_in_set"], expected_position);
        assert_eq!(node["aria"]["size_of_set"], expected_total);
    }
    #[gpui::test]
    fn lazy_navigation_skips_disabled_keeps_input_focus_and_updates_filtered_ax_positions(
        cx: &mut TestAppContext,
    ) {
        let (view, visual) = cx.add_window_view(|_, _| SemanticFixture {
            query: "".into(),
            snapshot: Rc::new(std::cell::RefCell::new(None)),
        });
        visual.simulate_resize(size(px(600.), px(400.)));
        visual.update(|window, _| {
            window.activate_window();
            window.simulate_a11y_activation().unwrap();
        });
        draw(visual);
        visual.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
        key(visual, "down");
        draw(visual);
        assert_active(visual, "Item 00002", 3, 200);
        for _ in 0..39 {
            key(visual, "down");
            draw(visual);
        }
        assert_active(visual, "Item 00041", 42, 200);
        view.update(visual, |view, cx| {
            view.query = "Item 00199".into();
            cx.notify();
        });
        draw(visual);
        assert_active(visual, "Item 00199", 1, 1);
    }

    #[gpui::test]
    fn lazy_pointer_uses_only_current_materialized_rows_after_keyboard_reveal(
        cx: &mut TestAppContext,
    ) {
        let snapshot = Rc::new(std::cell::RefCell::new(None));
        let (_, visual) = cx.add_window_view(|_, _| SemanticFixture {
            query: "".into(),
            snapshot: snapshot.clone(),
        });
        visual.simulate_resize(size(px(600.), px(400.)));
        visual.update(|window, _| {
            window.activate_window();
            window.simulate_a11y_activation().unwrap();
        });
        draw(visual);
        visual.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
        for _ in 0..40 {
            key(visual, "down");
            draw(visual);
        }
        assert_active(visual, "Item 00041", 42, 200);
        let (index, target) = {
            let snapshot = snapshot.borrow();
            let snapshot = snapshot.as_ref().expect("Real native row projection");
            assert!(
                snapshot.rows[0].is_none(),
                "The initial row's old rectangle must not survive a far reveal"
            );
            snapshot
                .rows
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != 1)
                .filter_map(|(index, bounds)| bounds.map(|bounds| (index, bounds)))
                .find(|(_, bounds)| snapshot.viewport.contains(&bounds.center()))
                .expect("An enabled materialized row is under the viewport")
        };
        visual.simulate_mouse_move(target.center(), None, gpui::Modifiers::default());
        draw(visual);
        assert_active(visual, &format!("Item {index:05}"), index + 1, 200);
    }
}

mod lazy_command_centered_regression {
    use super::*;
    use std::{cell::RefCell, rc::Rc, time::Duration};
    struct Snapshot {
        viewport: gpui::Bounds<gpui::Pixels>,
        rows: Vec<Option<gpui::Bounds<gpui::Pixels>>>,
    }
    struct CenterFixture {
        snapshot: Rc<RefCell<Option<Snapshot>>>,
    }
    impl Render for CenterFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut appearance = CommandAppearance::default();
            appearance.list = div().max_h(px(160.)).p(px(4.)).gap(px(4.)).style().clone();
            appearance.heading = div().h(px(60.)).style().clone();
            appearance.separator = div().h(px(1.)).style().clone();
            let snapshot = self.snapshot.clone();
            let parts = CommandPartsPresentation::new().behind(move |facts, _, _| {
                *snapshot.borrow_mut() = Some(Snapshot {
                    viewport: facts.viewport_bounds,
                    rows: facts.rows.iter().map(|row| row.bounds).collect(),
                });
                gpui::Empty.into_any_element()
            });
            let mut command = Command::new("centered-command", "")
                .w(px(320.))
                .appearance(appearance)
                .parts_presentation(parts)
                .pointer_navigation(CommandPointerPolicy::NearestEnabled)
                .scroll_reveal(CommandRevealPolicy::CenteredSpring(
                    gpui::SpringConfig::new(625., 50., 1.),
                ));
            for index in 0..100 {
                command = command.item(
                    CommandItem::new(
                        ("centered-row", index as usize),
                        index,
                        format!("Centered {index:03}"),
                    )
                    .group(format!("Group {}", index / 5))
                    .content_with_state(move |facts, _, _| {
                        div()
                            .w_full()
                            .h(px(if index % 2 == 0 { 20. } else { 44. }))
                            .child(facts.label.clone())
                            .into_any_element()
                    }),
                );
            }
            command
        }
    }
    fn mount(cx: &mut TestAppContext) -> (Rc<RefCell<Option<Snapshot>>>, &mut VisualTestContext) {
        let snapshot = Rc::new(RefCell::new(None));
        let (_, visual) = cx.add_window_view(|_, _| CenterFixture {
            snapshot: snapshot.clone(),
        });
        visual.simulate_resize(size(px(600.), px(400.)));
        visual.update(|window, _| {
            window.activate_window();
            window.simulate_a11y_activation().unwrap();
        });
        draw(visual);
        visual.simulate_click(point(px(20.), px(10.)), gpui::Modifiers::default());
        for _ in 0..20 {
            key(visual, "down");
            draw(visual);
        }
        (snapshot, visual)
    }
    fn assert_real_active(visual: &mut VisualTestContext, index: usize) {
        let tree = tree(visual);
        let active = tree["active_descendant_focus"]
            .as_str()
            .expect("Active option must survive every spring frame");
        let focus = tree["gpui_focus"].as_str().expect("Native input focus");
        assert_ne!(active, focus);
        assert_eq!(tree["nodes"][focus]["aria"]["label"], "Command menu");
        assert_eq!(
            tree["nodes"][active]["aria"]["label"],
            format!("Centered {index:03}")
        );
    }
    #[gpui::test]
    fn reduced_motion_centers_actual_option_below_its_section_prefix(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (snapshot, visual) = mount(cx);
        draw(visual);
        assert_real_active(visual, 20);
        let snapshot = snapshot.borrow();
        let snapshot = snapshot.as_ref().expect("Current list snapshot");
        let target = snapshot.rows[20].expect("Actual option body bounds");
        assert!(
            (target.center().y - snapshot.viewport.center().y).abs() <= px(1.),
            "Center the actual option, not its preceding60px heading: target={target:?}, viewport={:?}",
            snapshot.viewport
        );
    }
    #[gpui::test]
    fn spring_retains_distant_active_ax_and_pointer_cancels_without_late_motion(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| cx.set_reduce_motion(false));
        let (snapshot, visual) = mount(cx);
        assert_real_active(visual, 20);
        visual.executor().advance_clock(Duration::from_millis(30));
        draw(visual);
        assert_real_active(visual, 20);
        let (index, target) = {
            let snapshot = snapshot.borrow();
            let snapshot = snapshot.as_ref().expect("Mid-spring snapshot");
            snapshot
                .rows
                .iter()
                .enumerate()
                .filter_map(|(index, bounds)| bounds.map(|bounds| (index, bounds)))
                .find(|(_, bounds)| snapshot.viewport.contains(&bounds.center()))
                .expect("A real visible row can receive pointer hover")
        };
        visual.simulate_mouse_move(target.center(), None, gpui::Modifiers::default());
        draw(visual);
        assert_real_active(visual, index);
        let stopped =
            snapshot.borrow().as_ref().unwrap().rows[index].expect("Hovered option bounds");
        visual.executor().advance_clock(Duration::from_millis(500));
        draw(visual);
        assert_real_active(visual, index);
        let after = snapshot.borrow().as_ref().unwrap().rows[index]
            .expect("Hovered option remains mounted");
        assert!(
            (stopped.top() - after.top()).abs() <= px(1.),
            "Pointer cancellation must prevent a delayed scroll: stopped={stopped:?}, after={after:?}"
        );
    }
}

struct ExternalFixture {
    host: CommandInputHost,
    query: SharedString,
    activated: Vec<u8>,
}
impl Render for ExternalFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w(px(320.))
            .child(
                Input::new("external-query", self.query.clone())
                    .track_focus(&self.host.focus)
                    .accessibility_label("External query")
                    .on_change(cx.listener(|state, value: &SharedString, _, cx| {
                        state.query = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                Command::new("external-results", self.query.clone())
                    .external_input(self.host.clone())
                    .item(CommandItem::new("alpha", 1u8, "Alpha"))
                    .item(CommandItem::new("beta", 2u8, "Beta"))
                    .on_activate(cx.listener(|state, value: &u8, _, cx| {
                        state.activated.push(*value);
                        cx.notify();
                    })),
            )
    }
}
#[gpui::test]
fn external_owner_keeps_native_input_and_activation_releases_its_update_lease(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| ExternalFixture {
        host: CommandInputHost::new(cx.focus_handle(), "external-query-owner"),
        query: "".into(),
        activated: Vec::new(),
    });
    cx.update(|window, cx| {
        window.simulate_a11y_activation().unwrap();
        let focus = view.read(cx).host.focus.clone();
        window.focus(&focus, cx);
    });
    draw(cx);
    native(cx, |input| {
        assert_eq!(input.text_for_range(0..100, &mut None).unwrap(), "")
    });
    cx.update(|window, cx| {
        view.update(cx, |state, cx| {
            assert!(state.host.request(CommandInputAction::Next, window, cx));
            assert!(state.host.request(CommandInputAction::Activate, window, cx));
        })
    });
    cx.run_until_parked();
    draw(cx);
    assert_eq!(
        view.read_with(cx, |state, _| state.activated.clone()),
        vec![2]
    );
    native(cx, |input| input.replace_text_in_range(None, "Al"));
    draw(cx);
    native(cx, |input| {
        assert_eq!(input.text_for_range(0..100, &mut None).unwrap(), "Al")
    });
    let json = tree(cx).to_string();
    assert!(json.contains("External query"));
    assert!(
        !json.contains("Command menu"),
        "External command must not mount another query input"
    );
    let host = view.read_with(cx, |state, _| state.host.clone());
    host.disconnect();
    cx.update(|window, cx| assert!(!host.request(CommandInputAction::Activate, window, cx)));
}
