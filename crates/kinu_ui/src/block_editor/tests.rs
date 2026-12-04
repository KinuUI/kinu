use super::*;

#[gpui::test]
fn body_layout_keeps_empty_block_input_and_document_host_at_the_body_origin(cx: &mut gpui::TestAppContext) {
    struct Document { state: gpui::Entity<BlockEditorState> }
    impl gpui::Render for Document {
        fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
            BlockEditor::new(&self.state).w(gpui::px(800.)).viewport_height(gpui::px(180.))
                .document_renderer(|state,host,_,_,_|crate::TextView::new(state).document_host(host)
                    .viewport_height(gpui::px(180.))
                    .body_style(gpui::StyleRefinement::default().max_w(gpui::px(400.)).mx_auto().px(gpui::px(24.)).py(gpui::px(20.)))
                    .into_any_element())
        }
    }
    let (view,cx)=cx.add_window_view(|window,cx|{
        let session=crate::EditorSession::new(MarkdownDocument::new(""),cx);
        Document{state:cx.new(|cx|BlockEditorState::new(session,window,cx).unwrap())}
    });
    draw(cx);
    let state=view.read_with(cx,|view,_|view.state.clone());
    cx.update(|window,cx|state.update(cx,|state,cx|{
        state.active=Some(state.projection.leaves[0].id);
        state.select_source(crate::editor_core::Selection{anchor:0,head:0},window,cx).unwrap();
        window.focus(&state.focus,cx);
    }));
    draw(cx);
    let caret=native_input(cx,|input|input.bounds_for_range(0..0).unwrap());
    assert!(caret.left()>=gpui::px(224.) && caret.left()<gpui::px(300.));
    assert_eq!(caret.top(),gpui::px(20.));
    assert_eq!(state.read_with(cx,|state,cx|state.text_view.read(cx).scroll_handle().viewport_bounds().size.width),gpui::px(800.));
    native_input(cx,|input|input.replace_text_in_range(None,"日本語"));draw(cx);
    assert_eq!(state.read_with(cx,|state,_|state.session.read(|doc|doc.snapshot().text().to_string()).unwrap()),"日本語");
    key(cx,&primary("z"));
    assert_eq!(state.read_with(cx,|state,_|state.session.read(|doc|doc.snapshot().text().to_string()).unwrap()),"");
}
#[cfg(feature = "editor")]
use crate::{BoundEditorState, EditorSession};
#[cfg(feature = "editor")]
use gpui::{
    Context, Entity, IntoElement, Render, TestAppContext, VisualTestContext, Window, div,
    prelude::*, px,
};

#[cfg(feature = "editor")]
struct SharedHarness {
    session: EditorSession<MarkdownDocument>,
    sources: [BoundEditorState; 2],
}
#[cfg(feature = "editor")]
impl Render for SharedHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                self.sources[0]
                    .editor()
                    .w(px(600.))
                    .h(px(160.))
                    .text_size(px(14.))
                    .line_height(px(20.)),
            )
            .child(
                div()
                    .w(px(600.))
                    .debug_selector(|| "shared-source-b".into())
                    .child(
                        self.sources[1]
                            .editor()
                            .w(px(600.))
                            .h(px(160.))
                            .text_size(px(14.))
                            .line_height(px(20.)),
                    ),
            )
    }
}
#[cfg(feature = "editor")]
fn shared_harness(window: &mut Window, cx: &mut Context<SharedHarness>) -> SharedHarness {
    let session = EditorSession::new(MarkdownDocument::new(""), cx);
    let first = session.source_editor(window, cx).unwrap();
    let second = session.source_editor(window, cx).unwrap();
    SharedHarness {
        session,
        sources: [first, second],
    }
}
#[cfg(feature = "editor")]
fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
}
#[cfg(feature = "editor")]
fn focus(source: &BoundEditorState, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus(&source.focus_handle(cx), cx));
    draw(cx);
}
#[cfg(feature = "editor")]
fn key(cx: &mut VisualTestContext, key: &str) {
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    draw(cx);
}
#[cfg(feature = "editor")]
fn primary(key: &str) -> String {
    format!(
        "{}-{key}",
        if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        }
    )
}
#[cfg(feature = "editor")]
fn native_input<R>(
    cx: &mut VisualTestContext,
    inspect: impl FnOnce(&mut gpui::PlatformInputHandler) -> R,
) -> R {
    use gpui::PlatformWindow as _;
    let handle = cx.update(|window, _| window.window_handle());
    let mut window = cx.cx.test_window(handle);
    let mut input = window
        .take_input_handler()
        .expect("Focused shared editor owns native input");
    let result = inspect(&mut input);
    window.set_input_handler(input);
    result
}
#[cfg(feature = "editor")]
fn sources(view: &Entity<SharedHarness>, cx: &VisualTestContext) -> [BoundEditorState; 2] {
    view.read_with(cx, |view, _| view.sources.clone())
}

#[cfg(feature = "editor")]
#[gpui::test]
fn shared_source_views_edit_one_document_and_undo_from_either_view(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(shared_harness);
    let [first, second] = sources(&view, cx);
    draw(cx);
    focus(&first, cx);
    cx.simulate_input("ab");
    cx.simulate_input("c");
    draw(cx);
    assert_eq!(second.snapshot().unwrap().text().to_string(), "abc");
    focus(&second, cx);
    cx.simulate_input("Z");
    draw(cx);
    assert_eq!(first.snapshot().unwrap().text().to_string(), "abcZ");
    focus(&first, cx);
    key(cx, &primary("z"));
    assert_eq!(second.snapshot().unwrap().text().to_string(), "abc");
    focus(&second, cx);
    key(cx, &primary("z"));
    assert_eq!(first.snapshot().unwrap().text().to_string(), "");
    focus(&first, cx);
    key(cx, &primary("shift-z"));
    assert_eq!(second.snapshot().unwrap().text().to_string(), "abc");
    focus(&second, cx);
    key(cx, &primary("shift-z"));
    assert_eq!(first.snapshot().unwrap().text().to_string(), "abcZ");
    focus(&first, cx);
    key(cx, "left");
    assert_ne!(
        first.snapshot().unwrap().selection(),
        second.snapshot().unwrap().selection()
    );
    assert!(cx.update(|_, cx| first.last_error(cx)).is_none());
    assert!(cx.update(|_, cx| second.last_error(cx)).is_none());
}

#[cfg(feature = "editor")]
#[gpui::test]
fn external_edits_refresh_source_input_without_waiting_for_another_frame(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(shared_harness);
    let [first, second] = sources(&view, cx);
    let session = view.read_with(cx, |view, _| view.session.clone());
    focus(&first, cx);
    cx.simulate_input("a");
    cx.update(|window, cx| {
        session
            .update(cx, |document| {
                let external = document.attach_view();
                document.apply(
                    external,
                    &EditorTransaction {
                        revision: document.core().revision(),
                        edits: vec![TextEdit {
                            range: 0..1,
                            text: "日本🙂".into(),
                        }],
                        selection: None,
                    },
                )?;
                document.detach_view(external)
            })
            .unwrap();
        first.set_read_only(true, window, cx);
        first.set_read_only(false, window, cx);
        assert!(first.last_error(cx).is_none());
    });
    cx.simulate_input("!");
    draw(cx);
    assert_eq!(first.snapshot().unwrap().text().to_string(), "日本🙂!");
    assert_eq!(second.snapshot().unwrap().text().to_string(), "日本🙂!");
}

#[cfg(feature = "editor")]
#[gpui::test]
fn read_only_shared_view_blocks_input_while_another_view_remains_editable(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(shared_harness);
    let [first, second] = sources(&view, cx);
    cx.update(|window, cx| first.set_read_only(true, window, cx));
    focus(&first, cx);
    cx.simulate_input("blocked");
    draw(cx);
    assert_eq!(first.snapshot().unwrap().text().to_string(), "");
    focus(&second, cx);
    cx.simulate_input("allowed");
    draw(cx);
    assert_eq!(first.snapshot().unwrap().text().to_string(), "allowed");
}

#[cfg(feature = "editor")]
#[gpui::test]
fn native_shared_composition_keeps_one_owner_and_one_undo_group(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(shared_harness);
    let [first, second] = sources(&view, cx);
    focus(&first, cx);
    native_input(cx, |input| {
        input.replace_and_mark_text_in_range(None, "に", Some(1..1))
    });
    draw(cx);
    assert_eq!(first.snapshot().unwrap().marked(), Some(0..3));
    assert_eq!(second.snapshot().unwrap().marked(), None);
    native_input(cx, |input| {
        input.replace_and_mark_text_in_range(None, "日本🙂", Some(2..4));
        assert_eq!(input.marked_text_range(), Some(0..4));
        assert_eq!(input.selected_text_range(false).unwrap().range, 2..4);
    });
    draw(cx);
    native_input(cx, |input| input.replace_text_in_range(None, "日本"));
    draw(cx);
    assert_eq!(first.snapshot().unwrap().marked(), None);
    assert_eq!(second.snapshot().unwrap().text().to_string(), "日本");
    focus(&second, cx);
    key(cx, &primary("z"));
    assert_eq!(first.snapshot().unwrap().text().to_string(), "");
    key(cx, &primary("shift-z"));
    assert_eq!(first.snapshot().unwrap().text().to_string(), "日本");
}

#[cfg(feature = "editor")]
#[gpui::test]
fn right_clicking_another_source_commits_composition_before_selecting(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(shared_harness);
    let [first, second] = sources(&view, cx);
    let errors = std::rc::Rc::new(std::cell::RefCell::new(
        Vec::<crate::EditorBindingError>::new(),
    ));
    let received = errors.clone();
    view.update(cx, |_, cx| {
        second.subscribe_errors(cx, move |_, error, _| {
            received.borrow_mut().push(error.clone())
        })
    })
    .detach();
    focus(&first, cx);
    native_input(cx, |input| {
        input.replace_and_mark_text_in_range(None, "日本", Some(2..2))
    });
    draw(cx);
    assert_eq!(first.snapshot().unwrap().marked(), Some(0..6));
    let bounds = cx.debug_bounds("shared-source-b").unwrap();
    let position = bounds.center();
    cx.simulate_mouse_down(
        position,
        gpui::MouseButton::Right,
        gpui::Modifiers::default(),
    );
    cx.simulate_mouse_up(
        position,
        gpui::MouseButton::Right,
        gpui::Modifiers::default(),
    );
    draw(cx);
    assert_eq!(first.snapshot().unwrap().marked(), None);
    assert!(errors.borrow().is_empty(), "{:?}", errors.borrow());
}

#[cfg(feature = "editor")]
#[gpui::test]
fn dropping_a_source_releases_its_document_view_without_borrow_reentry(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(shared_harness);
    let session = view.read_with(cx, |view, _| view.session.clone());
    let temporary = cx.update(|window, cx| session.source_editor(window, cx).unwrap());
    assert_eq!(session.read(|document| document.views.len()).unwrap(), 3);
    session.read(|_| drop(temporary)).unwrap();
    cx.update(|_, _| ());
    assert_eq!(session.read(|document| document.views.len()).unwrap(), 2);
}

#[cfg(feature = "editor")]
#[test]
fn source_commands_match_existing_core_input_and_history() {
    let mut document = MarkdownDocument::new("A🙂Z");
    let view = document.attach_source_view();
    let mut expected = EditorCore::new("A🙂Z");
    let commands = [
        EditorSourceCommand::Select(Selection { anchor: 1, head: 5 }),
        EditorSourceCommand::ComposeUtf16 {
            range: None,
            text: "e\u{301}🙂".into(),
            selected: Some(1..3),
        },
        EditorSourceCommand::ComposeUtf16 {
            range: None,
            text: "漢".into(),
            selected: Some(1..1),
        },
        EditorSourceCommand::InsertUtf16 {
            range: None,
            text: "日本".into(),
        },
        EditorSourceCommand::Select(Selection { anchor: 0, head: 0 }),
        EditorSourceCommand::Undo,
        EditorSourceCommand::Redo,
        EditorSourceCommand::InsertUtf16 {
            range: Some(0..0),
            text: "\n".into(),
        },
        EditorSourceCommand::Undo,
    ];
    for command in commands {
        match &command {
            EditorSourceCommand::Select(selection) => expected.set_selection(*selection),
            EditorSourceCommand::ComposeUtf16 {
                range,
                text,
                selected,
            } => expected.compose_utf16(range.clone(), text, selected.clone()),
            EditorSourceCommand::InsertUtf16 { range, text } => {
                expected.insert_text_utf16(range.clone(), text);
            }
            EditorSourceCommand::Undo => {
                expected.undo();
            }
            EditorSourceCommand::Redo => {
                expected.redo();
            }
            _ => unreachable!("Fixture only uses native input and selection commands"),
        }
        let actual = document
            .source_command(view, document.core().revision(), &command)
            .unwrap();
        assert_eq!(
            actual.text().to_string(),
            expected.text().to_string(),
            "{command:?}"
        );
        assert_eq!(actual.selection(), expected.selection(), "{command:?}");
        assert_eq!(actual.marked(), expected.marked(), "{command:?}");
        assert_eq!(actual.can_undo(), expected.can_undo(), "{command:?}");
        assert_eq!(actual.can_redo(), expected.can_redo(), "{command:?}");
    }
}

#[cfg(feature = "editor")]
#[test]
fn source_stale_or_invalid_replacement_preserves_composition_and_history() {
    let mut document = MarkdownDocument::new("a");
    let view = document.attach_source_view();
    document
        .source_command(
            view,
            0,
            &EditorSourceCommand::ComposeUtf16 {
                range: Some(0..1),
                text: "漢".into(),
                selected: Some(1..1),
            },
        )
        .unwrap();
    let history = document.history_state();
    let revision = document.core().revision();
    let invalid = EditorSourceCommand::Replace {
        edit: TextEdit {
            range: 1..2,
            text: "x".into(),
        },
        intent: EditIntent::Atomic,
    };
    assert!(document.source_command(view, revision, &invalid).is_err());
    assert!(
        document
            .source_command(view, 0, &EditorSourceCommand::Undo)
            .is_err()
    );
    assert_eq!(document.history_state(), history);
    assert_eq!(document.source_snapshot(view).unwrap().marked(), Some(0..3));
    assert_eq!(document.snapshot().text().to_string(), "漢");
}

#[cfg(feature = "editor")]
#[test]
fn activating_another_source_commits_composition_before_changing_its_selection() {
    let mut document = MarkdownDocument::new("");
    let first = document.attach_source_view();
    let second = document.attach_source_view();
    document
        .source_command(
            first,
            0,
            &EditorSourceCommand::ComposeUtf16 {
                range: None,
                text: "日本".into(),
                selected: Some(2..2),
            },
        )
        .unwrap();
    let revision = document.core().revision();
    document
        .source_command(second, revision, &EditorSourceCommand::CommitComposition)
        .unwrap();
    assert_eq!(document.composition_owner(), Some(first));
    document
        .source_command(second, revision, &EditorSourceCommand::Activate)
        .unwrap();
    assert_eq!(document.composition_owner(), None);
    document
        .source_command(second, revision, &EditorSourceCommand::Undo)
        .unwrap();
    assert_eq!(document.snapshot().text().to_string(), "");
}

fn replace(
    document: &mut MarkdownDocument,
    view: DocumentViewId,
    range: std::ops::Range<usize>,
    text: &str,
) -> EditorCoreChange {
    document
        .apply(
            view,
            &EditorTransaction {
                revision: document.core().revision(),
                edits: vec![TextEdit {
                    range,
                    text: text.into(),
                }],
                selection: None,
            },
        )
        .unwrap()
}

#[test]
fn views_share_source_and_history_but_keep_their_own_selection() {
    let mut document = MarkdownDocument::new("# 日本🙂\n");
    let first = document.attach_view();
    let second = document.attach_view();
    document
        .select(first, Selection { anchor: 2, head: 8 })
        .unwrap();
    document
        .select(
            second,
            Selection {
                anchor: 12,
                head: 12,
            },
        )
        .unwrap();
    let first_snapshot = document.view_snapshot(first).unwrap();
    assert_eq!(first_snapshot.selection(), Selection { anchor: 2, head: 8 });
    assert_eq!(
        document.view_snapshot(second).unwrap().selection(),
        Selection {
            anchor: 12,
            head: 12
        }
    );
    let snapshot = document.snapshot();
    replace(&mut document, first, 2..8, "Hello");
    assert_eq!(document.snapshot().text().to_string(), "# Hello🙂\n");
    assert_eq!(
        document.selection(first).unwrap(),
        Selection { anchor: 7, head: 7 }
    );
    assert_eq!(
        document.selection(second).unwrap(),
        Selection {
            anchor: 11,
            head: 11
        }
    );
    assert_eq!(snapshot.text().to_string(), "# 日本🙂\n");
    assert_eq!(first_snapshot.selection(), Selection { anchor: 2, head: 8 });
    assert_eq!(first_snapshot.document().text().to_string(), "# 日本🙂\n");
    document.undo(second).unwrap().unwrap();
    assert_eq!(document.snapshot().text().to_string(), "# 日本🙂\n");
    assert_eq!(
        document.selection(second).unwrap(),
        Selection { anchor: 2, head: 8 }
    );
    document.redo(first).unwrap().unwrap();
    assert_eq!(document.snapshot().text().to_string(), "# Hello🙂\n");
    assert!(document.undo(second).unwrap().is_some());
    assert!(document.undo(first).unwrap().is_none());
}

#[test]
fn stale_commands_and_detached_views_do_not_mutate_the_document() {
    let mut document = MarkdownDocument::new("ab");
    let first = document.attach_view();
    let second = document.attach_view();
    let old = EditorTransaction {
        revision: 0,
        edits: vec![TextEdit {
            range: 0..0,
            text: "x".into(),
        }],
        selection: None,
    };
    replace(&mut document, first, 2..2, "c");
    let history = document.history_state();
    assert!(matches!(
        document.apply(second, &old),
        Err(DocumentError::Transaction(
            EditorTransactionError::StaleRevision { .. }
        ))
    ));
    assert_eq!(document.history_state(), history);
    assert_eq!(document.selection(second).unwrap(), Selection::default());
    document.detach_view(second).unwrap();
    assert!(matches!(
        document.undo(second),
        Err(DocumentError::UnknownView { .. })
    ));
    assert_eq!(document.snapshot().text().to_string(), "abc");
}

#[test]
fn passive_selection_stays_on_grapheme_boundaries_after_joining_text() {
    let mut document = MarkdownDocument::new("eX\u{301}");
    let first = document.attach_view();
    let second = document.attach_view();
    document
        .select(second, Selection { anchor: 1, head: 1 })
        .unwrap();
    replace(&mut document, first, 1..2, "");
    assert_eq!(document.snapshot().text().to_string(), "e\u{301}");
    assert_eq!(document.selection(second).unwrap(), Selection::default());
}

#[test]
fn only_the_composing_view_can_commit_or_undo_pending_input() {
    let mut document = MarkdownDocument::new("**a**");
    let first = document.attach_view();
    let second = document.attach_view();
    document
        .select(first, Selection { anchor: 2, head: 3 })
        .unwrap();
    document
        .compose(
            first,
            &EditorTransaction {
                revision: 0,
                edits: vec![TextEdit {
                    range: 2..3,
                    text: "日本".into(),
                }],
                selection: Some(Selection { anchor: 8, head: 8 }),
            },
            2..8,
        )
        .unwrap();
    assert_eq!(document.composition_owner(), Some(first));
    assert_eq!(document.view_snapshot(first).unwrap().marked(), Some(2..8));
    assert_eq!(document.view_snapshot(second).unwrap().marked(), None);
    assert!(matches!(
        document.undo(second),
        Err(DocumentError::CompositionOwned { .. })
    ));
    assert_eq!(document.snapshot().text().to_string(), "**日本**");
    document.undo(first).unwrap().unwrap();
    assert_eq!(document.composition_owner(), None);
    assert_eq!(document.snapshot().text().to_string(), "**a**");
    document.redo(second).unwrap().unwrap();
    assert_eq!(document.snapshot().text().to_string(), "**日本**");
    assert_eq!(
        document.selection(second).unwrap(),
        Selection { anchor: 8, head: 8 }
    );
}

#[test]
fn closing_the_composing_view_commits_without_losing_undo() {
    let mut document = MarkdownDocument::new("");
    let first = document.attach_view();
    let second = document.attach_view();
    document
        .compose(
            first,
            &EditorTransaction {
                revision: 0,
                edits: vec![TextEdit {
                    range: 0..0,
                    text: "漢".into(),
                }],
                selection: None,
            },
            0..3,
        )
        .unwrap();
    document.detach_view(first).unwrap();
    assert_eq!(document.composition_owner(), None);
    assert_eq!(document.snapshot().marked(), None);
    document.undo(second).unwrap().unwrap();
    assert_eq!(document.snapshot().text().to_string(), "");
}

#[test]
fn batch_history_maps_sequential_ranges_and_clears_bookmarks_on_branch() {
    let mut document = MarkdownDocument::new("one two three");
    let first = document.attach_view();
    let second = document.attach_view();
    document
        .select(
            second,
            Selection {
                anchor: 13,
                head: 0,
            },
        )
        .unwrap();
    document
        .apply(
            first,
            &EditorTransaction {
                revision: 0,
                edits: vec![
                    TextEdit {
                        range: 0..3,
                        text: "1".into(),
                    },
                    TextEdit {
                        range: 8..13,
                        text: "3".into(),
                    },
                ],
                selection: None,
            },
        )
        .unwrap();
    assert_eq!(
        document.selection(second).unwrap(),
        Selection { anchor: 7, head: 1 }
    );
    document.undo(first).unwrap();
    assert_eq!(document.snapshot().text().to_string(), "one two three");
    replace(&mut document, second, 0..3, "ONE");
    assert!(document.redo(first).unwrap().is_none());
    assert_eq!(document.bookmarks.len(), 1);
}

#[test]
fn ordinary_typing_coalesces_but_typing_from_another_view_starts_a_group() {
    let mut document = MarkdownDocument::new("");
    let first = document.attach_view();
    let second = document.attach_view();
    for (position, text) in [(0, "a"), (1, "b")] {
        document
            .replace_input(
                first,
                document.core().revision(),
                &TextEdit {
                    range: position..position,
                    text: text.into(),
                },
                EditIntent::Typing,
            )
            .unwrap();
    }
    assert_eq!(document.history_state().undo.len(), 1);
    document
        .replace_input(
            second,
            document.core().revision(),
            &TextEdit {
                range: 2..2,
                text: "c".into(),
            },
            EditIntent::Typing,
        )
        .unwrap();
    assert_eq!(document.history_state().undo.len(), 2);
    document.undo(first).unwrap();
    assert_eq!(document.snapshot().text().to_string(), "ab");
    document.undo(second).unwrap();
    assert_eq!(document.snapshot().text().to_string(), "");
    assert_eq!(document.selection(second).unwrap(), Selection::default());
    document.redo(first).unwrap();
    assert_eq!(document.snapshot().text().to_string(), "ab");
    assert_eq!(
        document.selection(first).unwrap(),
        Selection { anchor: 2, head: 2 }
    );
}

#[cfg(all(test, feature = "text-view"))]
mod inline_source_tests {
    use crate::block_editor::{MarkdownDocument, projection::*};
    use crate::editor_core::{EditorTransaction, Selection};
    use crate::{TextViewDocument, TextViewFormat, TextViewNode, TextViewNodeKind};
    use std::{ops::Range, sync::Arc};
    fn leaf(document: &TextViewDocument) -> &TextViewNode {
        document.blocks().first().unwrap()
    }
    fn parse(source: &str) -> TextViewDocument {
        TextViewDocument::parse(Arc::<str>::from(source), TextViewFormat::Markdown).unwrap()
    }
    fn replace(
        source: &str,
        map: &InlineSourceMap,
        range: Range<usize>,
        replacement: &str,
    ) -> String {
        let mut document = MarkdownDocument::new(source);
        let view = document.attach_view();
        let edits = map
            .replacement(range, replacement, BoundaryBias::After)
            .unwrap();
        document
            .apply(
                view,
                &EditorTransaction {
                    revision: document.snapshot().revision(),
                    edits,
                    selection: Some(Selection::default()),
                },
            )
            .unwrap();
        document.snapshot().text().to_string()
    }
    #[test]
    fn hidden_marks_links_and_entities_use_exact_source_bytes() {
        let source = "# Hello **world** &amp; \\* [日本🙂](https://example.com)";
        let document = parse(source);
        let map = InlineSourceMap::from_node(source, leaf(&document)).unwrap();
        assert_eq!(map.text(), "Hello world & * 日本🙂");
        assert_eq!(
            map.source_position(DisplayByte(6), BoundaryBias::After)
                .unwrap(),
            SourceByte(10)
        );
        assert_eq!(
            map.source_position(DisplayByte(6), BoundaryBias::Before)
                .unwrap(),
            SourceByte(8)
        );
        assert!(
            map.units()
                .iter()
                .any(|unit| unit.kind == SourceUnitKind::Entity
                    && &source[unit.source.clone()] == "&amp;")
        );
        let changed = replace(source, &map, 7..8, "X");
        assert_eq!(
            changed,
            "# Hello **wXrld** &amp; \\* [日本🙂](https://example.com)"
        );
    }
    #[test]
    fn partial_entity_deletion_preserves_the_other_decoded_scalar() {
        let source = "A &fjlig; B &#x1F642; C &NotEqualTilde;";
        let document = parse(source);
        let map = InlineSourceMap::from_node(source, leaf(&document)).unwrap();
        assert_eq!(map.text(), "A fj B 🙂 C ≂\u{338}");
        let changed = replace(source, &map, 2..3, "");
        assert_eq!(changed, "A j B &#x1F642; C &NotEqualTilde;");
        assert_eq!(parse(&changed).text().trim_end(), "A j B 🙂 C ≂\u{338}");
    }
    #[test]
    fn partial_entity_insertion_materializes_all_remaining_characters() {
        let source = "&fjlig;";
        let document = parse(source);
        let map = InlineSourceMap::from_node(source, leaf(&document)).unwrap();
        let changed = replace(source, &map, 1..1, "&");
        assert_eq!(changed, "f\\&j");
        assert_eq!(parse(&changed).text().trim_end(), "f&j");
    }
    #[test]
    fn escaped_table_pipe_deletes_its_escape_together() {
        let source = "| A | B |\n|---|---|\n| a\\|b | **日** |\n";
        let document = parse(source);
        let table = leaf(&document);
        let cell = &table.children[1].children[0];
        assert!(matches!(cell.kind, TextViewNodeKind::TableCell { .. }));
        let map = InlineSourceMap::from_node(source, cell).unwrap();
        assert_eq!(map.text(), "a|b");
        let changed = replace(source, &map, 1..2, "");
        assert_eq!(changed, "| A | B |\n|---|---|\n| ab | **日** |\n");
        assert_eq!(parse(&changed).blocks()[0].children[1].children.len(), 2);
    }
    #[test]
    fn literal_insertions_do_not_create_markdown_syntax_or_extra_cells() {
        let source = "| A |\n|---|\n| ab |";
        let document = parse(source);
        let cell = &document.blocks()[0].children[1].children[0];
        let map = InlineSourceMap::from_node(source, cell).unwrap();
        let changed = replace(source, &map, 1..1, "*|&");
        let parsed = parse(&changed);
        let cell = &parsed.blocks()[0].children[1].children[0];
        let mapped = InlineSourceMap::from_node(&changed, cell).unwrap();
        assert_eq!(mapped.text(), "a*|&b");
        assert_eq!(parsed.blocks()[0].children[1].children.len(), 1);
    }
    #[test]
    fn utf8_boundaries_and_multi_scalar_entities_are_not_interchangeable() {
        let source = "日本🙂";
        let document = parse(source);
        let map = InlineSourceMap::from_node(source, leaf(&document)).unwrap();
        assert!(matches!(
            map.replacement(1..2, "x", BoundaryBias::After),
            Err(SourceMapError::InvalidDisplay { .. })
        ));
        assert_eq!(
            map.source_position(DisplayByte(6), BoundaryBias::After)
                .unwrap(),
            SourceByte(6)
        );
        assert_eq!(replace(source, &map, 6..10, ""), "日本");
    }
    #[test]
    fn source_hidden_syntax_and_entity_interiors_have_explicit_bias() {
        let source = "**a** &amp;";
        let document = parse(source);
        let map = InlineSourceMap::from_node(source, leaf(&document)).unwrap();
        assert_eq!(
            map.display_position(SourceByte(1), BoundaryBias::After)
                .unwrap(),
            DisplayByte(0)
        );
        assert_eq!(
            map.display_position(SourceByte(9), BoundaryBias::Before)
                .unwrap(),
            DisplayByte(2)
        );
        assert_eq!(
            map.display_position(SourceByte(9), BoundaryBias::After)
                .unwrap(),
            DisplayByte(3)
        );
        assert!(
            map.display_position(SourceByte(source.len() + 1), BoundaryBias::After)
                .is_err()
        );
    }
    #[test]
    fn quoted_multiline_text_keeps_container_prefixes_out_of_the_display() {
        let source = "> a &amp;\n> b";
        let document = parse(source);
        let paragraph = &document.blocks()[0].children[0];
        let map = InlineSourceMap::from_node(source, paragraph).unwrap();
        assert_eq!(map.text(), "a &\nb");
        assert_eq!(replace(source, &map, 4..5, "X"), "> a &amp;\n> X");
    }
    #[test]
    fn crlf_stays_in_the_original_source_outside_the_edited_range() {
        let source = "first\r\nsecond";
        let document = parse(source);
        let map = InlineSourceMap::from_node(source, leaf(&document)).unwrap();
        assert_eq!(map.text(), "first\r\nsecond");
        assert_eq!(replace(source, &map, 7..8, "S"), "first\r\nSecond");
    }
    #[test]
    fn inline_code_and_atomic_images_match_the_existing_richtext_projection() {
        let source = "A `` a`b `` ![alt](image.png)";
        let document = parse(source);
        let map = InlineSourceMap::from_node(source, leaf(&document)).unwrap();
        assert_eq!(map.text(), "A a`b \u{fffc}");
        let changed = replace(source, &map, map.text().len() - 3..map.text().len(), "");
        assert_eq!(changed, "A `` a`b `` ");
    }
    #[test]
    fn inline_html_without_exact_node_source_is_rejected_explicitly() {
        let source = "a <strong>b</strong>";
        let document = parse(source);
        assert!(matches!(
            InlineSourceMap::from_node(source, leaf(&document)),
            Err(SourceMapError::MissingSource { .. })
        ));
    }
    #[test]
    fn mapping_does_not_mutate_source_or_document_history() {
        let source = "# exact  \r\n\r\n**bold**\n\n[ref]: /target \"Title\"\n";
        let document = MarkdownDocument::new(source);
        let before = document.history_state();
        let parsed = parse(source);
        for node in parsed.blocks() {
            let _ = InlineSourceMap::from_node(source, node);
        }
        assert_eq!(document.snapshot().text().to_string(), source);
        assert_eq!(document.history_state(), before);
    }
}

#[cfg(all(test, feature = "text-view"))]
mod existing_geometry_probe {
    use gpui::{RichTextLayout, RichTextSpan, TestAppContext, point, px};
    #[gpui::test]
    fn existing_empty_rich_text_already_has_caret_position_and_line_box(cx: &mut TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, _| {
            let layout = RichTextLayout::shape(&[RichTextSpan::new("")], px(80.), window);
            assert_eq!(layout.lines().len(), 1);
            assert!(layout.lines()[0].bounds.size.height > px(0.));
            assert_eq!(
                layout.position_for_index(0),
                Some(layout.lines()[0].bounds.origin)
            );
        });
    }
    #[gpui::test]
    fn existing_rich_text_soft_wrap_discards_the_clicked_line_affinity(cx: &mut TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, _| {
            let layout = RichTextLayout::shape(
                &[RichTextSpan::new("one two three four five six")],
                px(70.),
                window,
            );
            assert!(layout.lines().len() > 1);
            let first = &layout.lines()[0];
            let next = &layout.lines()[1];
            assert_eq!(first.range.end, next.range.start);
            let click = point(first.bounds.right(), first.bounds.center().y);
            let index = layout.index_for_position(click);
            assert_eq!(index, first.range.end);
            let caret = layout.position_for_index(index).unwrap();
            assert!(
                f32::from(caret.y - next.bounds.top()).abs() < 0.001,
                "Compare the line, allowing subpixel floating-point rounding"
            );
            assert_ne!(
                caret.y,
                first.bounds.top(),
                "Byte-only round trips lose the clicked visual line"
            );
        });
    }
    #[gpui::test]
    fn affinity_aware_caret_round_trips_both_sides_of_a_soft_wrap(cx: &mut TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, _| {
            let layout = RichTextLayout::shape(
                &[RichTextSpan::new("one two three four five six")],
                px(70.),
                window,
            );
            let first = &layout.lines()[0];
            let second = &layout.lines()[1];
            let upstream =
                layout.caret_for_position(point(first.bounds.right(), first.bounds.center().y));
            let downstream = gpui::RichTextCaret {
                index: upstream.index,
                affinity: gpui::RichTextAffinity::Downstream,
            };
            assert_eq!(upstream.affinity, gpui::RichTextAffinity::Upstream);
            let a = layout.bounds_for_caret(upstream, px(1.)).unwrap();
            let b = layout.bounds_for_caret(downstream, px(1.)).unwrap();
            assert!((a.top() - first.bounds.top()).abs() < px(0.001));
            assert!((b.top() - second.bounds.top()).abs() < px(0.001));
        });
    }
}

mod rich_view {
    use super::primary;
    use super::{draw, key, native_input};
    use crate::block_editor::{BlockEditor, BlockEditorState, MarkdownDocument};
    use crate::{BoundEditorState, EditorSession};
    use gpui::{
        AppContext as _, Context, Entity, Focusable, Render, TestAppContext, VisualTestContext,
        Window, div, prelude::*, px,
    };
    struct Host {
        session: EditorSession<MarkdownDocument>,
        rich: Entity<BlockEditorState>,
        source: BoundEditorState,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(650.))
                .h(px(800.))
                .flex()
                .flex_col()
                .child(self.source.editor().w_full().h(px(140.)))
                .child(
                    BlockEditor::new(&self.rich)
                        .placeholder("Empty guidance", gpui::rgb(0x777777).into())
                        .viewport_height(px(560.))
                        .text_size(px(14.))
                        .line_height(px(22.)),
                )
        }
    }
    fn host(source: &str, window: &mut Window, cx: &mut Context<Host>) -> Host {
        let session = EditorSession::new(MarkdownDocument::new(source), cx);
        let input = session.source_editor(window, cx).unwrap();
        let rich = cx.new(|cx| BlockEditorState::new(session.clone(), window, cx).unwrap());
        Host {
            session,
            rich,
            source: input,
        }
    }
    fn rich(view: &Entity<Host>, cx: &VisualTestContext) -> Entity<BlockEditorState> {
        view.read_with(cx, |view, _| view.rich.clone())
    }
    fn source(view: &Entity<Host>, cx: &VisualTestContext) -> String {
        view.read_with(cx, |view, _| {
            view.session
                .read(|document| document.snapshot().text().to_string())
                .unwrap()
        })
    }
    fn focus_leaf(
        view: &Entity<Host>,
        kind: super::super::projection::LeafKind,
        index: usize,
        cx: &mut VisualTestContext,
    ) {
        let state = rich(view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                let leaf = state
                    .projection
                    .leaves
                    .iter()
                    .filter(|leaf| leaf.kind == kind)
                    .nth(index)
                    .unwrap();
                let id = leaf.id;
                let at = leaf
                    .map
                    .source_position(
                        super::super::projection::DisplayByte(0),
                        super::super::projection::BoundaryBias::After,
                    )
                    .unwrap()
                    .0;
                state.active = Some(id);
                state
                    .select_source(
                        crate::editor_core::Selection {
                            anchor: at,
                            head: at,
                        },
                        window,
                        cx,
                    )
                    .unwrap();
                window.focus(&state.focus_handle(cx), cx);
            });
        });
        draw(cx);
    }
    #[gpui::test]
    fn heading_start_enter_preserves_the_existing_heading(cx: &mut TestAppContext) {
        for (initial,level) in [("# Heading",1),("## Heading",2),("### Heading",3),("#### Heading",4),("##### Heading",5),("###### Heading",6),("## **日本🙂**",2),("Heading\n===",1),("Heading\n---",2)] {
            let (view,cx)=cx.add_window_view(|window,cx|host(initial,window,cx));draw(cx);
            focus_leaf(&view,super::super::projection::LeafKind::Heading(level),0,cx);
            let before=native_input(cx,|input|input.bounds_for_range(0..0).unwrap());
            key(cx,"enter");
            assert_eq!(source(&view,cx),format!("\n\n{initial}"));
            let after=native_input(cx,|input|input.bounds_for_range(0..0).unwrap());
            assert!(after.top()>before.top(),"The complete heading must move down visually: {initial:?}, before={before:?},after={after:?}");
            let state=rich(&view,cx);
            state.read_with(cx,|state,_|assert_eq!(state.active_leaf().unwrap().kind,super::super::projection::LeafKind::Heading(level)));
            key(cx,&primary("z"));assert_eq!(source(&view,cx),initial);
            key(cx,&primary("shift-z"));assert_eq!(source(&view,cx),format!("\n\n{initial}"));
        }
    }
    #[gpui::test]
    fn undo_visible_edit_preserves_the_viewport(cx: &mut TestAppContext) {
        let text=(0..80).map(|i|format!("Paragraph {i}")).collect::<Vec<_>>().join("\n\n");
        let (view,cx)=cx.add_window_view(|window,cx|host(&text,window,cx));draw(cx);
        focus_leaf(&view,super::super::projection::LeafKind::Paragraph,7,cx);
        key(cx,"end");draw(cx);
        let state=rich(&view,cx);
        let before=state.read_with(cx,|state,cx|state.text_view.read(cx).scroll_handle().logical_scroll_top());
        native_input(cx,|input|input.replace_text_in_range(None," edited"));draw(cx);
        key(cx,&primary("z"));draw(cx);
        assert_eq!(source(&view,cx),text);
        let after=state.read_with(cx,|state,cx|state.text_view.read(cx).scroll_handle().logical_scroll_top());
        assert_eq!(after.item_ix,before.item_ix,"Undo must not top-align the active row: before={before:?}, after={after:?}");
        assert!((after.offset_in_item-before.offset_in_item).abs()<px(1.));
        key(cx,&primary("shift-z"));draw(cx);
        let after_redo=state.read_with(cx,|state,cx|state.text_view.read(cx).scroll_handle().logical_scroll_top());
        assert_eq!(after_redo.item_ix,before.item_ix);
        assert!((after_redo.offset_in_item-before.offset_in_item).abs()<px(1.));
        assert!(source(&view,cx).contains("Paragraph 7 edited"));
    }
    #[gpui::test]
    fn history_reveals_a_caret_scrolled_out_of_view(cx: &mut TestAppContext) {
        let text=(0..80).map(|i|format!("Paragraph {i}")).collect::<Vec<_>>().join("\n\n");
        let (view,cx)=cx.add_window_view(|window,cx|host(&text,window,cx));draw(cx);
        focus_leaf(&view,super::super::projection::LeafKind::Paragraph,7,cx);
        key(cx,"end");
        let state=rich(&view,cx);
        native_input(cx,|input|input.replace_text_in_range(None," edited"));draw(cx);
        cx.update(|_,cx|state.update(cx,|state,cx| {state.text_view.read(cx).scroll_handle().scroll_to(gpui::ListOffset{item_ix:60,offset_in_item:px(0.)});cx.notify();}));draw(cx);
        key(cx,&primary("z"));draw(cx);
        assert_eq!(source(&view,cx),text);
        let caret=native_input(cx,|input|input.bounds_for_range(0..0).unwrap());
        let viewport=state.read_with(cx,|state,cx|state.text_view.read(cx).scroll_handle().viewport_bounds());
        assert!(caret.top()>=viewport.top()&&caret.bottom()<=viewport.bottom(),"Offscreen Undo must reveal its measured caret: caret={caret:?}, viewport={viewport:?}");
    }
    #[gpui::test]
    fn rich_heading_edits_canonical_source_and_shares_undo_with_source(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| {
            host("# Title\n\nHello **world** &amp; 日本🙂", window, cx)
        });
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Heading(1), 0, cx);
        native_input(cx, |input| {
            input.replace_text_in_range(Some(0..5), "見出し🙂")
        });
        draw(cx);
        assert_eq!(
            source(&view, cx),
            "# 見出し🙂\n\nHello **world** &amp; 日本🙂"
        );
        let source_view = view.read_with(cx, |view, _| view.source.clone());
        cx.update(|window, cx| window.focus(&source_view.focus_handle(cx), cx));
        draw(cx);
        key(
            cx,
            if cfg!(target_os = "macos") {
                "cmd-z"
            } else {
                "ctrl-z"
            },
        );
        draw(cx);
        assert_eq!(source(&view, cx), "# Title\n\nHello **world** &amp; 日本🙂");
        let state = rich(&view, cx);
        assert!(state.read_with(cx, |state, _| state.last_error().is_none()));
    }
    #[gpui::test]
    fn rich_entity_edit_uses_display_utf16_and_preserves_raw_surroundings(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("A &fjlig; **日本🙂**", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        native_input(cx, |input| input.replace_text_in_range(Some(2..3), ""));
        draw(cx);
        assert_eq!(source(&view, cx), "A j **日本🙂**");
        native_input(cx, |input| {
            assert_eq!(
                input.text_for_range(0..11, &mut None).unwrap(),
                "A j 日本🙂"
            )
        });
    }
    #[gpui::test]
    fn rich_table_cell_typing_keeps_the_grid_and_source_history(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| {
            host("| A | B |\n|---|---|\n| a\\|b | cell |", window, cx)
        });
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Cell, 2, cx);
        native_input(cx, |input| input.replace_text_in_range(Some(1..2), ""));
        draw(cx);
        assert_eq!(source(&view, cx), "| A | B |\n|---|---|\n| ab | cell |");
        assert_eq!(
            rich(&view, cx).read_with(cx, |state, _| state
                .projection
                .leaves
                .iter()
                .filter(|leaf| leaf.kind == super::super::projection::LeafKind::Cell)
                .count()),
            4
        );
    }
    #[gpui::test]
    fn rich_code_typing_and_newlines_reuse_codeblock_geometry(cx: &mut TestAppContext) {
        let (view, cx) =
            cx.add_window_view(|window, cx| host("```rust\nlet x = 1;\n```", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Code, 0, cx);
        native_input(cx, |input| input.replace_text_in_range(Some(8..9), "2"));
        draw(cx);
        assert_eq!(source(&view, cx), "```rust\nlet x = 2;\n```");
        native_input(cx, |input| assert!(input.bounds_for_range(0..0).is_some()));
    }
    #[gpui::test]
    fn empty_list_guidance_preserves_source_and_native_input(cx: &mut TestAppContext) {
        for initial in ["- Parent", "1. Parent", "- [ ] Parent"] {
            let (view, cx) = cx.add_window_view(|window, cx| host(initial, window, cx));
            cx.update(|window, _| { window.simulate_a11y_activation().unwrap(); });
            draw(cx);
            focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
            key(cx, "end"); key(cx, "enter"); draw(cx);
            let before = source(&view, cx);
            let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
            assert!(tree.contains("Empty guidance"), "Missing empty list guidance: {initial}; tree={tree}");
            native_input(cx, |input| assert!(input.bounds_for_range(0..0).is_some()));
            native_input(cx, |input| input.replace_text_in_range(None, "Child")); draw(cx);
            assert_eq!(source(&view, cx), format!("{before}Child"));
            let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
            assert!(!tree.contains("Empty guidance"));
        }
    }
    #[gpui::test]
    fn rich_empty_document_does_not_insert_placeholder_source(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("", window, cx));
        draw(cx);
        assert_eq!(source(&view, cx), "");
        focus_leaf(&view, super::super::projection::LeafKind::Tail, 0, cx);
        native_input(cx, |input| input.replace_text_in_range(None, "日本🙂"));
        draw(cx);
        assert_eq!(source(&view, cx), "日本🙂");
    }
    #[gpui::test]
    fn rich_read_only_rejects_native_input(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("Text", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| state.update(cx, |state, cx| state.set_read_only(true, window, cx)));
        draw(cx);
        native_input(cx, |input| input.replace_text_in_range(None, "rejected"));
        draw(cx);
        assert_eq!(source(&view, cx), "Text");
    }
    #[gpui::test]
    fn rich_composition_commits_as_one_undo_group(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("Hello **world**", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        native_input(cx, |input| {
            input.replace_and_mark_text_in_range(Some(6..11), "に", Some(1..1))
        });
        draw(cx);
        native_input(cx, |input| {
            input.replace_and_mark_text_in_range(None, "日本", Some(2..2))
        });
        draw(cx);
        native_input(cx, |input| input.replace_text_in_range(None, "日本"));
        draw(cx);
        assert_eq!(source(&view, cx), "Hello **日本**");
        let state = rich(&view, cx);
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        assert_eq!(source(&view, cx), "Hello **world**");
    }
    #[gpui::test]
    fn rich_inline_code_replacement_keeps_literal_backticks(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("Text `code` end", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        native_input(cx, |input| input.replace_text_in_range(Some(6..7), "`"));
        draw(cx);
        assert_eq!(
            rich(&view, cx).read_with(cx, |state, _| state.projection.leaves[0]
                .map
                .text()
                .to_owned()),
            "Text c`de end"
        );
        assert!(rich(&view, cx).read_with(cx, |state, _| state.last_error().is_none()));
    }
    #[gpui::test]
    fn rich_empty_code_and_trailing_line_keep_an_editable_caret(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("```rust\n```", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Code, 0, cx);
        native_input(cx, |input| assert!(input.bounds_for_range(0..0).is_some()));
        native_input(cx, |input| input.replace_text_in_range(None, "a\n"));
        draw(cx);
        assert_eq!(source(&view, cx), "```rust\na\n\n```");
        native_input(cx, |input| assert!(input.bounds_for_range(2..2).is_some()));
    }
    #[gpui::test]
    fn rich_enter_inside_bold_preserves_both_formatted_halves(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("**abcd**", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .select_source(
                        crate::editor_core::Selection { anchor: 4, head: 4 },
                        window,
                        cx,
                    )
                    .unwrap()
            })
        });
        draw(cx);
        key(cx, "enter");
        draw(cx);
        assert_eq!(source(&view, cx), "**ab**\n\n**cd**");
    }
    #[gpui::test]
    fn rich_deleting_all_bold_text_removes_empty_delimiters(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("a **bc** d", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        native_input(cx, |input| input.replace_text_in_range(Some(2..4), ""));
        draw(cx);
        assert_eq!(source(&view, cx), "a  d");
    }

    #[gpui::test]
    fn rich_task_toggle_updates_only_marker_and_undoes_in_source(cx: &mut TestAppContext) {
        let (view, cx) =
            cx.add_window_view(|window, cx| host("- [ ] **Task**\n- [x] Done", window, cx));
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                let item = state.projection.document.blocks()[0].children[0].clone();
                state.toggle_task(&item, true, window, cx).unwrap();
            })
        });
        draw(cx);
        assert_eq!(source(&view, cx), "- [x] **Task**\n- [x] Done");
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        assert_eq!(source(&view, cx), "- [ ] **Task**\n- [x] Done");
    }
    #[gpui::test]
    fn rich_typing_groups_without_coalescing_paragraph_split(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("Text", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        native_input(cx, |input| input.replace_text_in_range(None, "a"));
        draw(cx);
        native_input(cx, |input| input.replace_text_in_range(None, "b"));
        draw(cx);
        assert_eq!(source(&view, cx), "abText");
        key(cx, "enter");
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        assert_eq!(source(&view, cx), "abText");
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        assert_eq!(source(&view, cx), "Text");
    }


    #[gpui::test]
    fn list_hierarchy_tab_preserves_input_owner_and_undo(cx: &mut TestAppContext) {
        let initial="- Parent\n- Child\n  - Grandchild\n- Last";
        let (view,cx)=cx.add_window_view(|window,cx|host(initial,window,cx));
        draw(cx);
        focus_leaf(&view,super::super::projection::LeafKind::Paragraph,1,cx);
        key(cx,"tab");draw(cx);
        assert_eq!(source(&view,cx),"- Parent\n  - Child\n    - Grandchild\n- Last");
        key(cx,"shift-tab");draw(cx);
        assert_eq!(source(&view,cx),initial);
        key(cx,&primary("z"));draw(cx);
        assert_eq!(source(&view,cx),"- Parent\n  - Child\n    - Grandchild\n- Last");
        native_input(cx,|input|input.replace_text_in_range(None,"日本"));draw(cx);
        assert_eq!(source(&view,cx),"- Parent\n  - 日本Child\n    - Grandchild\n- Last");
    }

    #[gpui::test]
    fn list_hierarchy_keeps_group_selection_on_the_moved_siblings(cx: &mut TestAppContext) {
        let initial="- Parent\n- First\n- Second\n- Last";
        let (view,cx)=cx.add_window_view(|window,cx|host(initial,window,cx));draw(cx);
        let state=rich(&view,cx);
        cx.update(|window,cx|state.update(cx,|state,cx|{
            let items=state.projection.list_items();
            state.select_list_items(state.projection.revision,items[1].source.clone(),items[2].source.clone(),window,cx).unwrap();
            state.execute(state.projection.revision,super::super::DocumentCommand::IndentList,window,cx).unwrap();
        }));draw(cx);
        assert!(state.read_with(cx,|state,_|matches!(state.document_selection,super::super::DocumentSelection::ListItems{anchor:0,head:1,..})));
        key(cx,"shift-tab");draw(cx);
        assert_eq!(source(&view,cx),initial);
        assert!(state.read_with(cx,|state,_|matches!(state.document_selection,super::super::DocumentSelection::ListItems{anchor:1,head:2,..})));
    }

    #[gpui::test]
    fn vertical_arrows_cross_heading_and_paragraph_gaps(cx: &mut TestAppContext) {
        let (view,cx)=cx.add_window_view(|window,cx|host("# Heading\n\nFirst paragraph\n\nSecond paragraph",window,cx));draw(cx);
        focus_leaf(&view,super::super::projection::LeafKind::Heading(1),0,cx);
        let state=rich(&view,cx);
        for expected in ["First paragraph","Second paragraph"] {
            key(cx,"down");draw(cx);
            assert_eq!(state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text().to_owned()),expected);
        }
        for expected in ["First paragraph","Heading"] {
            key(cx,"up");draw(cx);
            assert_eq!(state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text().to_owned()),expected);
        }
    }

    #[gpui::test]
    fn vertical_arrows_cross_large_block_gaps_and_extend_selection(cx: &mut TestAppContext) {
        struct Spaced { state: Entity<BlockEditorState> }
        impl Render for Spaced {
            fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement {
                let appearance=crate::TextViewAppearance{block_gap:px(80.),after_heading_gap:px(80.),..Default::default()};
                div().w(px(500.)).h(px(600.)).child(BlockEditor::new(&self.state).appearance(appearance).viewport_height(px(560.)))
            }
        }
        let text="# Heading\n\nFirst paragraph\n\nSecond paragraph";
        let (view,cx)=cx.add_window_view(|window,cx|{
            let session=EditorSession::new(MarkdownDocument::new(text),cx);
            Spaced{state:cx.new(|cx|BlockEditorState::new(session,window,cx).unwrap())}
        });
        let state=view.read_with(cx,|view,_|view.state.clone());draw(cx);
        cx.update(|window,cx|state.update(cx,|state,cx|{
            window.focus(&state.focus,cx);
            state.select_source(crate::editor_core::Selection{anchor:2,head:2},window,cx).unwrap();
        }));draw(cx);
        key(cx,"shift-down");draw(cx);
        assert_eq!(state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text().to_owned()),"First paragraph");
        assert_eq!(state.read_with(cx,|state,_|state.selection().unwrap().anchor),2);
        key(cx,"down");draw(cx);
        assert_eq!(state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text().to_owned()),"Second paragraph");
        key(cx,"up");draw(cx);
        assert_eq!(state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text().to_owned()),"First paragraph");
        assert_eq!(state.read_with(cx,|state,_|state.snapshot().unwrap().text().to_string()),text);
    }

    #[gpui::test]
    fn vertical_arrows_reach_unmounted_paragraphs_without_editing(cx: &mut TestAppContext) {
        let text=(0..40).map(|index|format!("Paragraph {index}")).collect::<Vec<_>>().join("\n\n");
        let (view,cx)=cx.add_window_view(|window,cx|host(&text,window,cx));draw(cx);
        focus_leaf(&view,super::super::projection::LeafKind::Paragraph,0,cx);
        let state=rich(&view,cx);
        for index in 1..40 {
            key(cx,"down");draw(cx);
            assert_eq!(state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text().to_owned()),format!("Paragraph {index}"));
        }
        for index in (0..39).rev() {
            key(cx,"up");draw(cx);
            assert_eq!(state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text().to_owned()),format!("Paragraph {index}"));
        }
        assert_eq!(source(&view,cx),text);
    }
    #[gpui::test]
    fn vertical_arrows_preserve_column_through_short_lines_and_code(cx: &mut TestAppContext) {
        let text="abcdefghij\n\nx\n\nabcdefghij\n\n```\nabcdef\nx\nabcdef\n```\n\nEnd";
        let (view,cx)=cx.add_window_view(|window,cx|host(text,window,cx));draw(cx);
        focus_leaf(&view,super::super::projection::LeafKind::Paragraph,0,cx);
        for _ in 0..5 {key(cx,"right");}
        key(cx,"down");draw(cx);
        key(cx,"down");draw(cx);
        let state=rich(&view,cx);
        assert_eq!(state.read_with(cx,|state,_|state.local_selection(state.active_leaf().unwrap()).unwrap()),5..5);
        let preferred=state.read_with(cx,|state,_|state.preferred_x);
        key(cx,"down");draw(cx);
        assert_eq!(state.read_with(cx,|state,_|state.active_leaf().unwrap().kind.clone()),super::super::projection::LeafKind::Code);
        key(cx,"down");draw(cx);
        key(cx,"down");draw(cx);
        // Proportional body and monospace code retain pixels, not character columns.
        let caret=state.read_with(cx,|state,_|state.local_selection(state.active_leaf().unwrap()).unwrap());
        assert!((9..=15).contains(&caret.start));
        assert_eq!(caret.start,caret.end);
        assert_eq!(state.read_with(cx,|state,_|state.preferred_x),preferred);
        assert_eq!(source(&view,cx),text);
    }

    #[gpui::test]
    fn vertical_arrows_visit_wrapped_rows_before_next_block(cx: &mut TestAppContext) {
        let paragraph="word ".repeat(70);let text=format!("{paragraph}\n\nNext");
        let (view,cx)=cx.add_window_view(|window,cx|host(&text,window,cx));draw(cx);
        focus_leaf(&view,super::super::projection::LeafKind::Paragraph,0,cx);
        let state=rich(&view,cx);
        key(cx,"down");draw(cx);
        assert!(state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text().starts_with("word ")));
        assert!(state.read_with(cx,|state,_|state.local_selection(state.active_leaf().unwrap()).unwrap().start)>0);
        for _ in 0..20 {
            if state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text()=="Next"){break;}
            key(cx,"down");draw(cx);
        }
        assert_eq!(state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text().to_owned()),"Next");
        key(cx,"up");draw(cx);
        assert!(state.read_with(cx,|state,_|state.active_leaf().unwrap().map.text().starts_with("word ")));
        assert!(state.read_with(cx,|state,_|state.local_selection(state.active_leaf().unwrap()).unwrap().start)>0);
    }

    #[gpui::test]
    fn tab_after_enter_creates_child_then_grandchild(cx: &mut TestAppContext) {
        for (initial,expected) in [
            ("- Parent","- Parent\n  - Child\n    - Grandchild"),
            ("1. Parent","1. Parent\n   1. Child\n      1. Grandchild"),
            ("- [x] Parent","- [x] Parent\n  - [ ] Child\n    - [ ] Grandchild"),
        ] {
            let (view,cx)=cx.add_window_view(|window,cx|host(initial,window,cx));draw(cx);
            focus_leaf(&view,super::super::projection::LeafKind::Paragraph,0,cx);
            key(cx,"end");key(cx,"enter");draw(cx);
            key(cx,"tab");draw(cx);
            assert!(rich(&view,cx).read_with(cx,|state,_|state.last_error.is_none()),"initial={initial}; error={:?}",rich(&view,cx).read_with(cx,|state,_|state.last_error.as_ref().map(ToString::to_string)));
            assert!(rich(&view,cx).read_with(cx,|state,_|state.active_leaf().unwrap().map.text().is_empty()));
            native_input(cx,|input|input.replace_text_in_range(None,"Child"));draw(cx);
            key(cx,"enter");draw(cx);key(cx,"tab");draw(cx);
            assert!(rich(&view,cx).read_with(cx,|state,_|state.last_error.is_none()),"initial={initial}; error={:?}",rich(&view,cx).read_with(cx,|state,_|state.last_error.as_ref().map(ToString::to_string)));
            assert!(rich(&view,cx).read_with(cx,|state,_|state.active_leaf().unwrap().map.text().is_empty()));
            native_input(cx,|input|input.replace_text_in_range(None,"Grandchild"));draw(cx);
            assert_eq!(source(&view,cx),expected,"initial: {initial}");
        }
    }
    gpui::actions!(block_tab_test, [AncestorTab]);
    #[gpui::test]
    fn table_tab_binding_precedes_application_focus_traversal(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys([gpui::KeyBinding::new("tab", AncestorTab, None)]));
        let (view, cx) =
            cx.add_window_view(|window, cx| host("| A | B |\n|---|---|\n| X | Y |", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Cell, 0, cx);
        key(cx, "tab");
        draw(cx);
        native_input(cx, |input| input.replace_text_in_range(None, "Z"));
        draw(cx);
        assert_eq!(source(&view, cx), "| A | ZB |\n|---|---|\n| X | Y |");
    }

    #[gpui::test]
    fn rich_arrow_collapses_selection_without_consuming_an_extra_character(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|window, cx| host("abcdef", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .select_source(
                        crate::editor_core::Selection { anchor: 1, head: 4 },
                        window,
                        cx,
                    )
                    .unwrap()
            })
        });
        draw(cx);
        key(cx, "right");
        draw(cx);
        assert_eq!(
            state.read_with(cx, |state, _| state.selection().unwrap()),
            crate::editor_core::Selection { anchor: 4, head: 4 }
        );
    }

    #[gpui::test]
    fn multiline_paste_leaves_caret_after_the_inserted_paragraphs(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("Hello", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        native_input(cx, |input| input.replace_text_in_range(None, "One\n\nTwo"));
        draw(cx);
        native_input(cx, |input| input.replace_text_in_range(None, "!"));
        draw(cx);
        assert_eq!(source(&view, cx), "One\n\nTwo\\!Hello");
    }
    #[gpui::test]
    fn indented_code_can_edit_without_losing_its_block_kind(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("    let x = 1;", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Code, 0, cx);
        native_input(cx, |input| input.replace_text_in_range(Some(8..9), "2"));
        draw(cx);
        assert_eq!(source(&view, cx), "    let x = 2;");
        assert!(rich(&view, cx).read_with(cx, |state, _| state.last_error().is_none()));
    }
    #[gpui::test]
    fn cross_cell_replacement_keeps_table_separators(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| {
            host("| A | B |\n|---|---|\n| Alpha | Beta |", window, cx)
        });
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Cell, 2, cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                let cells = state
                    .projection
                    .leaves
                    .iter()
                    .filter(|leaf| leaf.kind == super::super::projection::LeafKind::Cell)
                    .collect::<Vec<_>>();
                let anchor = cells[2]
                    .map
                    .source_position(
                        super::super::projection::DisplayByte(2),
                        super::super::projection::BoundaryBias::After,
                    )
                    .unwrap()
                    .0;
                let head = cells[3]
                    .map
                    .source_position(
                        super::super::projection::DisplayByte(2),
                        super::super::projection::BoundaryBias::Before,
                    )
                    .unwrap()
                    .0;
                state
                    .select_source(crate::editor_core::Selection { anchor, head }, window, cx)
                    .unwrap();
                state.insert_text("X", window, cx).unwrap();
            })
        });
        draw(cx);
        assert_eq!(source(&view, cx), "| A | B |\n|---|---|\n| AlX | ta |");
    }
    #[gpui::test]
    fn offscreen_leaf_selection_reuses_virtual_list_reveal(cx: &mut TestAppContext) {
        let text = (0..300)
            .map(|index| format!("Paragraph {index} 日本語🙂"))
            .collect::<Vec<_>>()
            .join("\n\n");
        let (view, cx) = cx.add_window_view(|window, cx| host(&text, window, cx));
        draw(cx);
        focus_leaf(
            &view,
            super::super::projection::LeafKind::Paragraph,
            299,
            cx,
        );
        native_input(cx, |input| {
            assert!(
                input
                    .text_for_range(0..100, &mut None)
                    .unwrap()
                    .starts_with("Paragraph 299")
            );
            assert!(input.bounds_for_range(0..0).is_some());
        });
    }
    #[gpui::test]
    fn typing_a_word_after_a_trailing_space_keeps_the_space(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("Hello", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "end");
        draw(cx);
        native_input(cx, |input| input.replace_text_in_range(None, " "));
        draw(cx);
        native_input(cx, |input| input.replace_text_in_range(None, "world"));
        draw(cx);
        assert_eq!(source(&view, cx), "Hello world");
    }
    #[gpui::test]
    fn multiline_code_hit_test_uses_the_clicked_rendered_row(cx: &mut TestAppContext) {
        let (view, cx) =
            cx.add_window_view(|window, cx| host("```text\none\ntwo\nthree\n```", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Code, 0, cx);
        let state = rich(&view, cx);
        let (frame, id) = state.read_with(cx, |state, _| {
            (
                state.frame.clone().unwrap(),
                state.active_leaf().unwrap().id,
            )
        });
        let bounds = frame
            .caret_bounds(
                crate::document_host::DocumentHit {
                    leaf: id,
                    caret: gpui::RichTextCaret {
                        index: 8,
                        affinity: gpui::RichTextAffinity::Downstream,
                    },
                },
                px(1.),
            )
            .unwrap();
        let hit = frame
            .hit_test(gpui::point(bounds.left(), bounds.center().y))
            .unwrap();
        assert_eq!(hit.caret.index, 8);
    }
    #[gpui::test]
    fn moving_blocks_preserves_markdown_and_is_one_shared_undo(cx: &mut TestAppContext) {
        let text = "# Heading\n\nA **bold** paragraph.\n\n```rust\nfn main() {}\n```";
        let (view, cx) = cx.add_window_view(|window, cx| host(text, window, cx));
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .move_block(state.projection.revision, 2, 0, window, cx)
                    .unwrap()
            })
        });
        draw(cx);
        assert!(source(&view, cx).starts_with("```rust\nfn main() {}\n```\n\n# Heading"));
        let input = view.read_with(cx, |view, _| view.source.clone());
        cx.update(|window, cx| window.focus(&input.focus_handle(cx), cx));
        draw(cx);
        key(
            cx,
            if cfg!(target_os = "macos") {
                "cmd-z"
            } else {
                "ctrl-z"
            },
        );
        draw(cx);
        assert_eq!(source(&view, cx), text);
    }
    #[gpui::test]
    fn moving_an_unclosed_fence_rejects_structural_absorption_without_a_write(
        cx: &mut TestAppContext,
    ) {
        let text = "First paragraph\n\n```rust\nlast code";
        let (view, cx) = cx.add_window_view(|window, cx| host(text, window, cx));
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                assert!(
                    state
                        .move_block(state.projection.revision, 1, 0, window, cx)
                        .is_err()
                )
            })
        });
        assert_eq!(source(&view, cx), text);
    }

    #[gpui::test]
    fn slash_heading_keeps_an_empty_heading_editable_and_undo_is_atomic(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("/heading", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "end");
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .execute_slash(state.projection.revision, "heading-1", window, cx)
                    .unwrap()
            })
        });
        draw(cx);
        assert_eq!(source(&view, cx), "# ");
        native_input(cx, |input| input.replace_text_in_range(None, "Title"));
        draw(cx);
        assert_eq!(source(&view, cx), "# Title");
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        assert_eq!(source(&view, cx), "# ");
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        assert_eq!(source(&view, cx), "/heading");
    }
    #[gpui::test]
    fn slash_bullet_creates_an_editable_empty_item_without_placeholder_source(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|window, cx| host("/bullet", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "end");
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .execute_slash(state.projection.revision, "bullet-list", window, cx)
                    .unwrap()
            })
        });
        draw(cx);
        assert_eq!(source(&view, cx), "- ");
        native_input(cx, |input| input.replace_text_in_range(None, "Item"));
        draw(cx);
        assert_eq!(source(&view, cx), "- Item");
    }
    #[gpui::test]
    fn slash_text_in_the_middle_keeps_a_real_source_caret_gap(cx: &mut TestAppContext) {
        let (view, cx) =
            cx.add_window_view(|window, cx| host("Before\n\n/text\n\nAfter", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 1, cx);
        key(cx, "end");
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .execute_slash(state.projection.revision, "paragraph", window, cx)
                    .unwrap()
            })
        });
        draw(cx);
        native_input(cx, |input| input.replace_text_in_range(None, "New"));
        draw(cx);
        assert_eq!(source(&view, cx), "Before\n\nNew\n\nAfter");
    }

    #[gpui::test]
    fn slash_keyboard_filters_activates_and_escape_preserves_source(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("/heading", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "end");
        draw(cx);
        key(cx, "down");
        draw(cx);
        key(cx, "enter");
        draw(cx);
        assert_eq!(source(&view, cx), "## ");
        let state = rich(&view, cx);
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        key(cx, "escape");
        draw(cx);
        assert_eq!(source(&view, cx), "/heading");
        assert!(
            state
                .read_with(cx, |state, _| state.slash_query().unwrap())
                .is_none()
        );
    }
    #[gpui::test]
    fn slash_commands_create_editable_task_quote_table_and_code(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("/", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "end");
        draw(cx);
        let state = rich(&view, cx);
        for (id, expected) in [
            ("task-list", "- [ ] X"),
            ("quote", "> X"),
            ("code", "```\nX\n```"),
            ("table", "| XColumn 1 | Column 2 |\n| --- | --- |\n|  |  |"),
        ] {
            cx.update(|window, cx| {
                state.update(cx, |state, cx| {
                    state
                        .execute_slash(state.projection.revision, id, window, cx)
                        .unwrap()
                })
            });
            draw(cx);
            native_input(cx, |input| input.replace_text_in_range(None, "X"));
            draw(cx);
            assert_eq!(source(&view, cx), expected);
            cx.update(|window, cx| {
                state.update(cx, |state, cx| {
                    state.undo(window, cx).unwrap();
                    state.undo(window, cx).unwrap();
                })
            });
            draw(cx);
        }
    }
    #[gpui::test]
    fn child_handle_hover_survives_crossing_from_text_into_its_gutter(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("- Parent\n  - Child\n    - Grandchild\n  - Sibling", window, cx));
        draw(cx);
        let state = rich(&view, cx);
        let (caret, expected) = state.read_with(cx, |state, _| {
            let leaf = state.projection.leaves.iter().find(|leaf| leaf.map.text() == "Child").unwrap();
            let caret = state.frame.as_ref().unwrap().caret_bounds(crate::document_host::DocumentHit { leaf: leaf.id, caret: gpui::RichTextCaret { index: 0, affinity: gpui::RichTextAffinity::Downstream } }, px(1.)).unwrap();
            let source = state.projection.list_items().into_iter().filter(|item| item.source.contains(&leaf.source.start)).min_by_key(|item| item.source.len()).unwrap().source.start;
            (caret, source)
        });
        for dx in [px(4.), -px(15.), -px(36.), -px(48.), -px(48.), -px(36.), px(4.)] {
            cx.simulate_mouse_move(gpui::point(caret.left() + dx, caret.center().y), None, gpui::Modifiers::default());
            for _ in 0..3 { draw(cx); assert_eq!(state.read_with(cx, |state, _| state.hovered_item), Some(expected), "offset={dx:?}"); }
        }
    }

    #[gpui::test]
    fn mouse_focused_parent_does_not_compete_with_a_hovered_child(cx: &mut TestAppContext) {
        struct Probe { rich:Entity<BlockEditorState>, handles:std::rc::Rc<std::cell::RefCell<std::collections::BTreeMap<usize,(bool,gpui::FocusHandle)>>> }
        impl Render for Probe {
            fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement {
                let handles=self.handles.clone();
                div().w(px(650.)).h(px(800.)).child(BlockEditor::new(&self.rich).viewport_height(px(560.)).drag_handle(move |facts,_,_| {
                    handles.borrow_mut().insert(facts.list_item.as_ref().unwrap().start,(facts.visible,facts.focus.clone()));
                    div().track_focus(&facts.focus).size(px(20.)).into_any_element()
                }))
            }
        }
        let handles=std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeMap::new()));
        let captured=handles.clone();
        let (view,cx)=cx.add_window_view(|window,cx| {
            let session=EditorSession::new(MarkdownDocument::new("- Parent\n  - Child"),cx);
            Probe {rich:cx.new(|cx|BlockEditorState::new(session,window,cx).unwrap()),handles:captured}
        });draw(cx);
        let state=view.read_with(cx,|view,_|view.rich.clone());
        let (parent,child)=state.read_with(cx,|state,_| {
            let point=|text:&str| {let leaf=state.projection.leaves.iter().find(|leaf|leaf.map.text()==text).unwrap();state.frame.as_ref().unwrap().caret_bounds(crate::document_host::DocumentHit{leaf:leaf.id,caret:gpui::RichTextCaret{index:0,affinity:gpui::RichTextAffinity::Downstream}},px(1.)).unwrap().center()};
            (point("Parent"),point("Child"))
        });
        cx.simulate_mouse_move(parent,None,gpui::Modifiers::default());draw(cx);
        let parent_start=0;
        let parent_focus=handles.borrow()[&parent_start].1.clone();
        cx.update(|window,cx|window.focus(&parent_focus,cx));draw(cx);
        cx.simulate_mouse_move(child,None,gpui::Modifiers::default());draw(cx);
        assert!(!handles.borrow()[&parent_start].0,"Mouse focus must not retain a second visible handle");
        assert_eq!(handles.borrow().values().filter(|(visible,_)|*visible).count(),1);
    }

    #[gpui::test]
    fn scrolling_only_the_document_discards_offscreen_handle_hit_regions(cx:&mut TestAppContext) {
        let source=(0..100).map(|index|format!("- Item {index}\n  - Child {index}\n")).collect::<String>();
        let (view,cx)=cx.add_window_view(|window,cx|host(&source,window,cx));draw(cx);
        let state=rich(&view,cx);
        assert!(state.read_with(cx,|state,_|state.item_bounds.borrow().contains_key(&0)));
        let document=state.read_with(cx,|state,_|state.text_view.clone());
        document.update(cx,|document,cx|{document.scroll_handle().scroll_to_end();cx.notify();});draw(cx);
        assert!(!state.read_with(cx,|state,_|state.item_bounds.borrow().contains_key(&0)),"Offscreen handles must not compete with the visible rows after a child-only scroll");
    }

    #[gpui::test]
    fn child_handle_moves_its_subtree_with_shared_undo(cx: &mut TestAppContext) {
        let initial = "- Parent\n  - First\n    - Grandchild\n  - Second\n- Other";
        let (view, cx) = cx.add_window_view(|window, cx| host(initial, window, cx));
        draw(cx);
        let state = rich(&view, cx);
        let points = state.read_with(cx, |state, _| {
            let frame = state.frame.as_ref().unwrap();
            ["First", "Second"].map(|text| {
                let leaf = state.projection.leaves.iter().find(|leaf| leaf.map.text() == text).unwrap();
                frame.caret_bounds(crate::document_host::DocumentHit { leaf: leaf.id, caret: gpui::RichTextCaret { index: 0, affinity: gpui::RichTextAffinity::Downstream } }, px(1.)).unwrap()
            })
        });
        let start = gpui::point(points[0].left() - px(48.), points[0].center().y);
        let end = gpui::point(points[1].left() + px(4.), points[1].bottom() + px(2.));
        cx.simulate_mouse_move(start, None, gpui::Modifiers::default());
        draw(cx);
        cx.simulate_mouse_down(start, gpui::MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_up(start, gpui::MouseButton::Left, gpui::Modifiers::default());
        draw(cx);
        assert!(state.read_with(cx, |state, _| matches!(state.document_selection(), super::super::DocumentSelection::ListItems { .. })));
        cx.update(|window, cx| state.update(cx, |state, cx| { state.execute(state.snapshot().unwrap().revision(), super::super::DocumentCommand::DeleteSelection, window, cx).unwrap(); }));
        draw(cx);
        assert_eq!(source(&view, cx), "- Parent\n  - Second\n- Other");
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        assert_eq!(source(&view, cx), initial);
        key(cx, "alt-shift-down");
        draw(cx);
        assert!(state.read_with(cx, |state, _| matches!(state.document_selection(), super::super::DocumentSelection::ListItems { anchor: 0, head: 1, .. })));
        assert_eq!(state.read_with(cx, |state, _| state.projection.selection_markdown(state.selection().unwrap(), state.document_selection()).unwrap()), "- First\n  - Grandchild\n- Second");
        cx.update(|window, cx| state.update(cx, |state, cx| { state.execute(state.snapshot().unwrap().revision(), super::super::DocumentCommand::DuplicateBlocks, window, cx).unwrap(); }));
        draw(cx);
        assert_eq!(source(&view, cx), "- Parent\n  - First\n    - Grandchild\n  - Second\n  - First\n    - Grandchild\n  - Second\n- Other");
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        cx.update(|window, cx| state.update(cx, |state, cx| { state.execute(state.snapshot().unwrap().revision(), super::super::DocumentCommand::DeleteSelection, window, cx).unwrap(); }));
        draw(cx);
        assert_eq!(source(&view, cx), "- Parent\n- Other");
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        cx.simulate_mouse_down(start, gpui::MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_up(start, gpui::MouseButton::Left, gpui::Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(start, None, gpui::Modifiers::default());
        draw(cx);
        cx.simulate_mouse_down(start, gpui::MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_move(end, Some(gpui::MouseButton::Left), gpui::Modifiers::default());
        draw(cx);
        cx.simulate_mouse_up(end, gpui::MouseButton::Left, gpui::Modifiers::default());
        draw(cx);
        assert_eq!(source(&view, cx), "- Parent\n  - Second\n  - First\n    - Grandchild\n- Other");
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        assert_eq!(source(&view, cx), initial);
    }

    #[gpui::test]
    fn deleting_all_selected_child_handles_keeps_keyboard_undo_owned(cx: &mut TestAppContext) {
        let initial = "- Parent\n  - One\n  - Two\n- Other";
        let (view, cx) = cx.add_window_view(|window, cx| host(initial, window, cx));
        draw(cx);
        let state = rich(&view, cx);
        let points = state.read_with(cx, |state, _| ["One", "Two"].map(|text| {
            let leaf = state.projection.leaves.iter().find(|leaf| leaf.map.text() == text).unwrap();
            let bounds = state.frame.as_ref().unwrap().caret_bounds(crate::document_host::DocumentHit { leaf: leaf.id, caret: gpui::RichTextCaret { index: 0, affinity: gpui::RichTextAffinity::Downstream } }, px(1.)).unwrap();
            gpui::point(bounds.left() - px(48.), bounds.center().y)
        }));
        for (index, point) in points.into_iter().enumerate() {
            let modifiers = gpui::Modifiers { shift: index == 1, ..Default::default() };
            cx.simulate_mouse_move(point, None, modifiers);
            draw(cx);
            cx.simulate_mouse_down(point, gpui::MouseButton::Left, modifiers);
            cx.simulate_mouse_up(point, gpui::MouseButton::Left, modifiers);
            draw(cx);
        }
        key(cx, "backspace");
        draw(cx);
        assert_eq!(source(&view, cx), "- Parent\n- Other");
        key(cx, &primary("z"));
        draw(cx);
        assert_eq!(source(&view, cx), initial);
    }

    #[gpui::test]
    fn pointer_drag_uses_existing_gpui_drag_and_shared_source_history(cx: &mut TestAppContext) {
        let (view, cx) =
            cx.add_window_view(|window, cx| host("First\n\nSecond\n\nThird", window, cx));
        draw(cx);
        let state = rich(&view, cx);
        let points = state.read_with(cx, |state, _| {
            let frame = state.frame.as_ref().unwrap();
            state
                .projection
                .leaves
                .iter()
                .take(3)
                .map(|leaf| {
                    frame
                        .caret_bounds(
                            crate::document_host::DocumentHit {
                                leaf: leaf.id,
                                caret: gpui::RichTextCaret {
                                    index: 0,
                                    affinity: gpui::RichTextAffinity::Downstream,
                                },
                            },
                            px(1.),
                        )
                        .unwrap()
                })
                .collect::<Vec<_>>()
        });
        let start = gpui::point(points[0].left() - px(24.), points[0].center().y);
        let end = gpui::point(points[2].left() + px(20.), points[2].bottom() + px(2.));
        cx.simulate_mouse_move(start, None, gpui::Modifiers::default());
        draw(cx);
        cx.simulate_mouse_down(start, gpui::MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_move(
            end,
            Some(gpui::MouseButton::Left),
            gpui::Modifiers::default(),
        );
        draw(cx);
        cx.simulate_mouse_up(end, gpui::MouseButton::Left, gpui::Modifiers::default());
        draw(cx);
        assert_eq!(source(&view, cx).trim(), "Second\n\nThird\n\nFirst");
        cx.update(|window, cx| state.update(cx, |state, cx| state.undo(window, cx).unwrap()));
        draw(cx);
        assert_eq!(source(&view, cx), "First\n\nSecond\n\nThird");
    }

    #[gpui::test]
    fn escaped_slash_query_can_be_cancelled_deleted_and_reopened(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("Text", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "home");
        key(cx, "shift-end");
        native_input(cx, |input| input.replace_text_in_range(None, "/heading"));
        draw(cx);
        key(cx, "escape");
        draw(cx);
        key(cx, "home");
        key(cx, "shift-end");
        key(cx, "backspace");
        draw(cx);
        assert_eq!(source(&view, cx), "");
        native_input(cx, |input| input.replace_text_in_range(None, "/table"));
        draw(cx);
        let state = rich(&view, cx);
        assert_eq!(
            state
                .read_with(cx, |state, _| state.slash_query().unwrap())
                .as_deref(),
            Some("table")
        );
    }

    #[gpui::test]
    fn slash_dispatch_mounts_only_while_its_editor_owns_focus(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("/heading", window, cx));
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                assert!(
                    !state
                        .slash_input
                        .request(crate::CommandInputAction::Next, window, cx)
                )
            })
        });
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "end");
        draw(cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                assert!(
                    state
                        .slash_input
                        .request(crate::CommandInputAction::Next, window, cx)
                )
            })
        });
        draw(cx);
        let source = view.read_with(cx, |view, _| view.source.clone());
        cx.update(|window, cx| window.focus(&source.focus_handle(cx), cx));
        draw(cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                assert!(
                    !state
                        .slash_input
                        .request(crate::CommandInputAction::Activate, window, cx)
                )
            })
        });
        assert_eq!(self::source(&view, cx), "/heading");
    }
    #[gpui::test]
    fn moves_reject_stale_revisions_and_read_only_preserves_source(cx: &mut TestAppContext) {
        let text = "First\r\n\r\n| A |\r\n|---|\r\n| B |\r\n\r\n- Item";
        let (view, cx) = cx.add_window_view(|window, cx| host(text, window, cx));
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .move_block(state.projection.revision, 1, 3, window, cx)
                    .unwrap()
            })
        });
        draw(cx);
        assert!(source(&view, cx).ends_with("| A |\r\n|---|\r\n| B |"));
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                assert!(state.move_block(0, 0, 2, window, cx).is_err());
                state.undo(window, cx).unwrap();
            })
        });
        draw(cx);
        assert_eq!(source(&view, cx), text);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_read_only(true, window, cx);
                state
                    .move_block(state.projection.revision, 0, 3, window, cx)
                    .unwrap();
            })
        });
        assert_eq!(source(&view, cx), text);
    }

    #[gpui::test]
    fn enter_exits_an_empty_slash_created_list_and_keeps_text_editable(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("/", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "end");
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .execute_slash(state.projection.revision, "bullet-list", window, cx)
                    .unwrap()
            })
        });
        draw(cx);
        key(cx, "enter");
        draw(cx);
        native_input(cx, |input| input.replace_text_in_range(None, "Paragraph"));
        draw(cx);
        assert_eq!(source(&view, cx), "\nParagraph");
    }

    #[gpui::test]
    fn empty_task_has_a_checkbox_and_enter_exits_the_item(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("/task", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "end");
        key(cx, "enter");
        draw(cx);
        let state = rich(&view, cx);
        assert_eq!(
            state.read_with(cx, |state, _| state
                .active_leaf()
                .unwrap()
                .map
                .text()
                .to_owned()),
            ""
        );
        assert!(state.read_with(cx, |state, _| matches!(
            state.projection.document.blocks()[0].children[0].kind,
            crate::TextViewNodeKind::ListItem {
                checked: Some(false)
            }
        )));
        key(cx, "enter");
        draw(cx);
        native_input(cx, |input| input.replace_text_in_range(None, "After task"));
        draw(cx);
        assert_eq!(source(&view, cx), "\nAfter task");
    }

    #[gpui::test]
    fn dragging_past_the_viewport_scrolls_and_escape_cancels_without_a_write(
        cx: &mut TestAppContext,
    ) {
        let text = (0..80)
            .map(|index| format!("Paragraph {index}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        let (view, cx) = cx.add_window_view(|window, cx| host(&text, window, cx));
        draw(cx);
        let state = rich(&view, cx);
        let bounds = state.read_with(cx, |state, _| {
            let leaf = &state.projection.leaves[0];
            state
                .frame
                .as_ref()
                .unwrap()
                .caret_bounds(
                    crate::document_host::DocumentHit {
                        leaf: leaf.id,
                        caret: gpui::RichTextCaret {
                            index: 0,
                            affinity: gpui::RichTextAffinity::Downstream,
                        },
                    },
                    px(1.),
                )
                .unwrap()
        });
        let start = gpui::point(bounds.left() - px(24.), bounds.center().y);
        cx.simulate_mouse_move(start, None, gpui::Modifiers::default());
        draw(cx);
        cx.simulate_mouse_down(start, gpui::MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_move(
            gpui::point(start.x + px(8.), start.y),
            Some(gpui::MouseButton::Left),
            gpui::Modifiers::default(),
        );
        draw(cx);
        let outside = gpui::point(start.x + px(40.), px(760.));
        cx.simulate_mouse_move(
            outside,
            Some(gpui::MouseButton::Left),
            gpui::Modifiers::default(),
        );
        draw(cx);
        let offset = state.read_with(cx, |state, cx| {
            state
                .text_view
                .read(cx)
                .scroll_handle()
                .logical_scroll_top()
        });
        assert!(
            offset.item_ix > 0 || offset.offset_in_item > px(0.),
            "Drag must scroll the existing virtual list: {offset:?}"
        );
        key(cx, "escape");
        assert!(!cx.update(|_, cx| cx.has_active_drag()));
        cx.simulate_mouse_up(outside, gpui::MouseButton::Left, gpui::Modifiers::default());
        draw(cx);
        assert_eq!(source(&view, cx), text);
    }
    #[gpui::test]
    fn enter_after_scrolling_preserves_the_visible_caret(cx: &mut TestAppContext) {
        let text = (0..80)
            .map(|index| format!("Paragraph {index}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        let (view, cx) = cx.add_window_view(|window, cx| host(&text, window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 30, cx);
        let state = rich(&view, cx);
        cx.update(|_, cx| {
            state.update(cx, |state, cx| {
                state
                    .text_view
                    .read(cx)
                    .scroll_handle()
                    .scroll_by(px(-180.));
                cx.notify();
            })
        });
        draw(cx);
        key(cx, "end");
        draw(cx);
        let before = state.read_with(cx, |state, cx| {
            state
                .text_view
                .read(cx)
                .scroll_handle()
                .logical_scroll_top()
        });
        for _ in 0..3 {
            key(cx, "enter");
            draw(cx);
        }
        let after = state.read_with(cx, |state, cx| {
            state
                .text_view
                .read(cx)
                .scroll_handle()
                .logical_scroll_top()
        });
        assert_eq!(
            after.item_ix, before.item_ix,
            "Visible edits preserve the scroll anchor"
        );
        assert!((after.offset_in_item - before.offset_in_item).abs() < px(1.));
        let caret = native_input(cx, |input| input.bounds_for_range(0..0).unwrap());
        let viewport = state.read_with(cx, |state, cx| {
            state.text_view.read(cx).scroll_handle().viewport_bounds()
        });
        assert!(
            caret.top() >= viewport.top() && caret.bottom() <= viewport.bottom(),
            "caret={caret:?}, viewport={viewport:?}"
        );
    }

    #[gpui::test]
    fn enter_at_document_end_reveals_only_the_caret(cx: &mut TestAppContext) {
        let text = (0..80)
            .map(|index| format!("Paragraph {index}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        let (view, cx) = cx.add_window_view(|window, cx| host(&text, window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 79, cx);
        key(cx, "end");
        for _ in 0..25 {
            key(cx, "enter");
            draw(cx);
        }
        let state = rich(&view, cx);
        let caret = native_input(cx, |input| input.bounds_for_range(0..0).unwrap());
        let viewport = state.read_with(cx, |state, cx| {
            state.text_view.read(cx).scroll_handle().viewport_bounds()
        });
        assert!(
            caret.top() >= viewport.top() && caret.bottom() <= viewport.bottom(),
            "caret={caret:?}, viewport={viewport:?}"
        );
        assert!(
            caret.top() > viewport.top() + px(100.),
            "Editing must not align the caret to the viewport top"
        );
    }

    #[gpui::test]
    fn enter_in_visible_paragraph_keeps_the_viewport_instead_of_aligning_the_new_row_to_top(
        cx: &mut TestAppContext,
    ) {
        let text = (0..80)
            .map(|index| format!("Paragraph {index}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        let (view, cx) = cx.add_window_view(|window, cx| host(&text, window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 7, cx);
        key(cx, "end");
        draw(cx);
        let state = rich(&view, cx);
        let before = state.read_with(cx, |state, cx| {
            state
                .text_view
                .read(cx)
                .scroll_handle()
                .logical_scroll_top()
        });
        key(cx, "enter");
        draw(cx);
        let after = state.read_with(cx, |state, cx| {
            state
                .text_view
                .read(cx)
                .scroll_handle()
                .logical_scroll_top()
        });
        assert_eq!(
            after.item_ix, before.item_ix,
            "Enter must not top-align the newly unmeasured paragraph: before={before:?} after={after:?}"
        );
        assert!((after.offset_in_item - before.offset_in_item).abs() < px(1.));
        native_input(cx, |input| {
            assert!(input.bounds_for_range(0..0).is_some());
            input.replace_text_in_range(None, "New text");
        });
        draw(cx);
        let typed = state.read_with(cx, |state, cx| {
            state
                .text_view
                .read(cx)
                .scroll_handle()
                .logical_scroll_top()
        });
        assert_eq!(typed.item_ix, before.item_ix);
    }
    #[gpui::test]
    fn list_enter_moves_the_measured_caret_to_the_new_empty_item(cx:&mut TestAppContext) {
        for text in ["- - Child", "- One", "1. One", "- [x] Done", "- Parent\n  - Child\n    - Grandchild\n  - Sibling", "1. Parent\n   1. Child\n      1. Grandchild", "- [ ] Parent\n  - [x] Child\n    - [ ] Grandchild"] {
            let (view,cx)=cx.add_window_view(|window,cx|host(text,window,cx));draw(cx);
            let state=rich(&view,cx);
            let end=text.find("Child").map_or_else(||text.len(),|start|start+"Child".len());
            cx.update(|window,cx|state.update(cx,|state,cx|{
                state.select_source(crate::editor_core::Selection{anchor:end,head:end},window,cx).unwrap();window.focus(&state.focus_handle(cx),cx);
            }));draw(cx);
            let caret=|cx:&VisualTestContext|state.read_with(cx,|state,_|{
                let leaf=state.active_leaf().unwrap();
                let position=leaf.map.display_position(super::super::projection::SourceByte(state.selection().unwrap().head),super::super::projection::BoundaryBias::Before).unwrap().0;
                state.frame.as_ref().unwrap().caret_bounds(crate::document_host::DocumentHit{leaf:leaf.id,caret:gpui::RichTextCaret{index:position,affinity:state.affinity}},px(1.)).unwrap()
            });
            if text.contains("Child") {state.read_with(cx,|state,_|assert_eq!(state.active_leaf().unwrap().map.text(),"Child","Source selection must remain on the existing child: {text}"));}
            let before=caret(cx);key(cx,"enter");draw(cx);
            state.read_with(cx,|state,_|assert!(state.active_leaf().unwrap().map.text().is_empty(),"The active leaf must be the newly inserted empty item: {text}"));
            let after=caret(cx);assert!(after.top()>before.top(),"The measured caret must move down immediately after Enter: {text}");
        }
    }

    #[gpui::test]
    fn list_enter_creates_a_sibling_with_structure_and_numbering(cx: &mut TestAppContext) {
        for (text, expected) in [
            ("1. One", "1. One\n2. "),
            ("9. Nine", "9. Nine\n10. "),
            ("- Parent\n\n  3. Child", "- Parent\n\n  3. Child\n  4. "),
            ("7. Seven\n1. Eight", "7. Seven\n1. Eight\n9. "),
            ("- Parent\n  - Child", "- Parent\n  - Child\n  - "),
            ("- [x] Done", "- [x] Done\n- [ ] "),
        ] {
            let (view, cx) = cx.add_window_view(|window, cx| host(text, window, cx));
            draw(cx);
            let state = rich(&view, cx);
            cx.update(|window, cx| {
                state.update(cx, |state, cx| {
                    state
                        .select_source(
                            crate::editor_core::Selection {
                                anchor: text.len(),
                                head: text.len(),
                            },
                            window,
                            cx,
                        )
                        .unwrap();
                    window.focus(&state.focus_handle(cx), cx);
                })
            });
            draw(cx);
            key(cx, "enter");
            assert_eq!(source(&view, cx), expected);
            assert!(
                state.read_with(cx, |state, _| state.projection.leaves.iter().all(
                    |leaf| !matches!(leaf.kind, super::super::projection::LeafKind::Heading(_))
                ))
            );
            native_input(cx, |input| input.replace_text_in_range(None, "Next"));
            draw(cx);
            assert_eq!(source(&view, cx), format!("{expected}Next"));
            key(cx, &primary("z"));
            key(cx, &primary("z"));
            assert_eq!(source(&view, cx), text);
        }
    }
    #[gpui::test]
    fn shift_enter_keeps_the_same_list_item_and_empty_nested_enter_outdents(
        cx: &mut TestAppContext,
    ) {
        for (text, key_name, expected) in [
            ("1. One", "shift-enter", "1. One  \n   "),
            ("- Parent\n\n  - ", "enter", "- Parent\n\n- "),
        ] {
            let (view, cx) = cx.add_window_view(|window, cx| host(text, window, cx));
            draw(cx);
            let state = rich(&view, cx);
            cx.update(|window, cx| {
                state.update(cx, |state, cx| {
                    state
                        .select_source(
                            crate::editor_core::Selection {
                                anchor: text.len(),
                                head: text.len(),
                            },
                            window,
                            cx,
                        )
                        .unwrap();
                    window.focus(&state.focus_handle(cx), cx);
                })
            });
            draw(cx);
            key(cx, key_name);
            assert_eq!(source(&view, cx), expected);
            native_input(cx, |input| input.replace_text_in_range(None, "Next"));
            draw(cx);
            assert_eq!(source(&view, cx), format!("{expected}Next"));
        }
    }
    #[gpui::test]
    fn empty_line_keeps_body_origin_when_typing_and_undoing(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Tail, 0, cx);
        let state = rich(&view, cx);
        let body_left = |cx: &VisualTestContext| {
            state.read_with(cx, |state, _| {
                let leaf = state.active_leaf().unwrap();
                state
                    .frame
                    .as_ref()
                    .unwrap()
                    .caret_bounds(
                        crate::document_host::DocumentHit {
                            leaf: leaf.id,
                            caret: gpui::RichTextCaret {
                                index: 0,
                                affinity: gpui::RichTextAffinity::Downstream,
                            },
                        },
                        px(1.),
                    )
                    .unwrap()
                    .left()
            })
        };
        let empty = body_left(cx);
        native_input(cx, |input| input.replace_text_in_range(None, "Hello"));
        draw(cx);
        assert_eq!(
            body_left(cx),
            empty,
            "The operation gutter must not shift the body"
        );
        key(cx, &primary("z"));
        assert_eq!(body_left(cx), empty);
    }
    #[gpui::test]
    fn unchanged_toolbar_queries_do_not_replan_structural_edits(cx: &mut TestAppContext) {
        use super::super::{DocumentCommand, InlineMark, TableCommand};
        let document = (0..1000).map(|index| format!("- Item {index}\n")).collect::<String>();
        let (view, cx) = cx.add_window_view(|window, cx| host(&document, window, cx));
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| state.update(cx, |state, cx| {
            let revision = state.snapshot().unwrap().revision();
            let item = state.projection.list_items()[0].source.clone();
            state.select_list_items(revision, item.clone(), item, window, cx).unwrap();
            let commands = [
                DocumentCommand::ToggleMark(InlineMark::Bold),
                DocumentCommand::ToggleMark(InlineMark::Italic),
                DocumentCommand::Table(TableCommand::InsertRowAfter),
                DocumentCommand::Table(TableCommand::InsertColumnAfter),
                DocumentCommand::Table(TableCommand::DeleteRows),
                DocumentCommand::Table(TableCommand::DeleteColumns),
                DocumentCommand::DuplicateBlocks,
            ];
            let expected = commands.iter().map(|command| state.check_command(revision, command)).collect::<Vec<_>>();
            let planned = state.projection.command_plans.get();
            for _ in 0..3 {
                let actual = commands.iter().map(|command| state.check_command(revision, command)).collect::<Vec<_>>();
                assert_eq!(actual, expected);
            }
            assert_eq!(state.projection.command_plans.get(), planned,
                "Unchanged render-time toolbar queries must not rerun Markdown edit planning");
            assert_eq!(state.snapshot().unwrap().text().to_string(), document);
            assert!(!state.snapshot().unwrap().can_undo());
            state.set_read_only(true, window, cx);
            assert!(state.check_command(revision, &DocumentCommand::DuplicateBlocks).is_err());
            state.set_read_only(false, window, cx);
            state.set_disabled(true, window, cx);
            assert!(state.check_command(revision, &DocumentCommand::DuplicateBlocks).is_err());
            state.set_disabled(false, window, cx);
            state.execute(revision, DocumentCommand::DuplicateBlocks, window, cx).unwrap();
            assert!(state.check_command(revision, &DocumentCommand::DuplicateBlocks).is_err());
        }));
    }
    #[gpui::test]
    fn toolbar_queries_observe_selection_structure_and_tab_settings(cx: &mut TestAppContext) {
        use super::super::{DocumentCommand, DocumentSelection, InlineMark};
        let (view, cx) = cx.add_window_view(|window, cx| host("Hello", window, cx));
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| state.update(cx, |state, cx| {
            let revision = state.snapshot().unwrap().revision();
            let bold = DocumentCommand::ToggleMark(InlineMark::Bold);
            state.select_source(crate::editor_core::Selection { anchor: 0, head: 0 }, window, cx).unwrap();
            assert!(state.check_command(revision, &bold).is_err());
            state.select_source(crate::editor_core::Selection { anchor: 0, head: 5 }, window, cx).unwrap();
            assert!(state.check_command(revision, &bold).is_ok());
            state.select_source(crate::editor_core::Selection { anchor: 0, head: 0 }, window, cx).unwrap();
            assert!(state.check_command(revision, &bold).is_err());
            state.select_blocks(revision, 0, 0, window, cx).unwrap();
            assert!(state.check_command(revision, &DocumentCommand::DuplicateBlocks).is_ok());
            let planned = state.projection.command_plans.get();
            state.document_selection = DocumentSelection::Text;
            assert!(state.check_command(revision, &DocumentCommand::DuplicateBlocks).is_err());
            assert!(state.projection.command_plans.get() > planned);
            let planned = state.projection.command_plans.get();
            state.set_tab_size(crate::EditorTabSize { width: std::num::NonZeroUsize::new(2).unwrap(), soft_tabs: true }, cx);
            assert!(state.check_command(revision, &DocumentCommand::DuplicateBlocks).is_err());
            assert!(state.projection.command_plans.get() > planned);
        }));
    }
    #[gpui::test]
    fn registered_commands_use_one_history_and_custom_slash_range(cx: &mut TestAppContext) {
        use super::super::{DocumentCommand, MarkdownBlockKind, RegisteredCommand, SlashCommand};
        let (view, cx) = cx.add_window_view(|window, cx| host("/custom", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "end");
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .register_command(RegisteredCommand::new("custom", |context| {
                        Ok(crate::editor_core::EditorTransaction {
                            revision: context.snapshot.revision(),
                            edits: vec![crate::editor_core::TextEdit {
                                range: context.replacement_range.clone(),
                                text: "# Custom".into(),
                            }],
                            selection: Some(crate::editor_core::Selection { anchor: 8, head: 8 }),
                        })
                    }))
                    .unwrap();
                state
                    .set_slash_commands(
                        vec![SlashCommand::new(
                            "custom",
                            "Custom",
                            MarkdownBlockKind::Registered("custom".into()),
                        )],
                        cx,
                    )
                    .unwrap();
                state
                    .execute_slash(state.snapshot().unwrap().revision(), "custom", window, cx)
                    .unwrap();
            })
        });
        draw(cx);
        assert_eq!(source(&view, cx), "# Custom");
        let source_view = view.read_with(cx, |view, _| view.source.clone());
        cx.update(|window, cx| window.focus(&source_view.focus_handle(cx), cx));
        draw(cx);
        key(cx, &primary("z"));
        assert_eq!(source(&view, cx), "/custom");
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                assert!(
                    state
                        .execute(0, DocumentCommand::Registered("missing".into()), window, cx)
                        .is_err()
                );
            })
        });
    }
    #[gpui::test]
    fn invalid_extension_transaction_never_changes_source_or_history(cx: &mut TestAppContext) {
        use super::super::{DocumentCommand, RegisteredCommand};
        let (view, cx) = cx.add_window_view(|window, cx| host("日本", window, cx));
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .register_command(RegisteredCommand::new("invalid", |context| {
                        Ok(crate::editor_core::EditorTransaction {
                            revision: context.snapshot.revision(),
                            edits: vec![crate::editor_core::TextEdit {
                                range: 1..2,
                                text: "x".into(),
                            }],
                            selection: Some(crate::editor_core::Selection::default()),
                        })
                    }))
                    .unwrap();
                assert!(
                    state
                        .execute(0, DocumentCommand::Registered("invalid".into()), window, cx)
                        .is_err()
                );
                assert!(!state.snapshot().unwrap().can_undo());
                state.set_read_only(true, window, cx);
                assert!(
                    state
                        .execute(0, DocumentCommand::InsertMarkdown("x".into()), window, cx)
                        .is_err()
                );
            })
        });
        assert_eq!(source(&view, cx), "日本");
    }
    #[gpui::test]
    fn multi_block_move_restores_structural_selection_on_undo_and_redo(cx: &mut TestAppContext) {
        use super::super::{DocumentCommand, DocumentSelection};
        let (view, cx) =
            cx.add_window_view(|window, cx| host("# Title\n\nAlpha\n\nBeta\n\nTail", window, cx));
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.select_blocks(0, 1, 2, window, cx).unwrap();
                state
                    .execute(0, DocumentCommand::MoveBlocks { before: 4 }, window, cx)
                    .unwrap();
                assert_eq!(
                    state.document_selection(),
                    &DocumentSelection::Blocks { anchor: 2, head: 3 }
                );
                state.undo(window, cx).unwrap();
                assert_eq!(
                    state.document_selection(),
                    &DocumentSelection::Blocks { anchor: 1, head: 2 }
                );
                state.redo(window, cx).unwrap();
                assert_eq!(
                    state.document_selection(),
                    &DocumentSelection::Blocks { anchor: 2, head: 3 }
                );
            })
        });
        draw(cx);
        assert_eq!(source(&view, cx), "# Title\n\nTail\n\nAlpha\n\nBeta");
        key(cx, "backspace");
        assert!(!source(&view, cx).contains("Alpha"));
        key(cx, &primary("z"));
        assert!(source(&view, cx).contains("Alpha"));
    }
    #[gpui::test]
    fn rectangular_cell_copy_paste_and_shared_undo_keep_the_grid(cx: &mut TestAppContext) {
        use super::super::{CellPosition, DocumentCommand, TableCommand};
        let original = "| A | B |\n|---|---|\n| one | two |";
        let (view, cx) = cx.add_window_view(|window, cx| host(original, window, cx));
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .select_cells(
                        0,
                        0,
                        CellPosition { row: 1, column: 0 },
                        CellPosition { row: 1, column: 1 },
                        window,
                        cx,
                    )
                    .unwrap();
                state.copy_selection(cx).unwrap();
                assert_eq!(
                    cx.read_from_clipboard().unwrap().text().as_deref(),
                    Some("one\ttwo")
                );
                state
                    .execute(
                        0,
                        DocumentCommand::PasteCells("日本\t🙂".into()),
                        window,
                        cx,
                    )
                    .unwrap();
            })
        });
        draw(cx);
        assert!(source(&view, cx).contains("| 日本 | 🙂 |"));
        key(cx, &primary("z"));
        assert_eq!(source(&view, cx), original);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state
                    .execute(
                        state.snapshot().unwrap().revision(),
                        DocumentCommand::Table(TableCommand::InsertColumnAfter),
                        window,
                        cx,
                    )
                    .unwrap();
            })
        });
        draw(cx);
        let parsed =
            crate::TextViewDocument::parse(source(&view, cx), crate::TextViewFormat::Markdown)
                .unwrap();
        assert_eq!(parsed.blocks()[0].children[0].children.len(), 3);
    }
    #[gpui::test]
    fn code_shortcuts_use_shared_tab_settings_and_preserve_one_input_owner(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|window, cx| host("```rust\n  first\n```", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Code, 0, cx);
        key(cx, "end");
        key(cx, "enter");
        assert!(source(&view, cx).contains("  first\n  "));
        let state = rich(&view, cx);
        cx.update(|_, cx| {
            state.update(cx, |state, cx| {
                state.set_tab_size(
                    crate::EditorTabSize {
                        width: std::num::NonZeroUsize::new(2).unwrap(),
                        soft_tabs: true,
                    },
                    cx,
                )
            })
        });
        key(cx, "tab");
        assert!(source(&view, cx).contains("  first\n    "));
        key(cx, "shift-tab");
        assert!(source(&view, cx).contains("  first\n  "));
        key(cx, "backspace");
        assert!(source(&view, cx).contains("  first\n\n```"));
        native_input(cx, |input| input.replace_text_in_range(None, "日本"));
        draw(cx);
        assert!(source(&view, cx).contains("日本"));
    }
    #[gpui::test]
    fn bold_shortcut_and_fragment_clipboard_keep_formatting(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("Hello\n\nTarget", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "home");
        for _ in 0..5 {
            key(cx, "shift-right");
        }
        key(cx, &primary("b"));
        assert_eq!(source(&view, cx), "**Hello**\n\nTarget");
        key(cx, &primary("c"));
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 1, cx);
        key(cx, "end");
        key(cx, &primary("v"));
        assert_eq!(source(&view, cx), "**Hello**\n\nTarget**Hello**");
    }
    #[gpui::test]
    fn semantic_command_does_not_commit_active_native_composition(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("Hello", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        native_input(cx, |input| {
            input.replace_and_mark_text_in_range(None, "日本", Some(0..2))
        });
        draw(cx);
        let state = rich(&view, cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                let revision = state.snapshot().unwrap().revision();
                assert!(
                    state
                        .execute(
                            revision,
                            super::super::DocumentCommand::InsertMarkdown("x".into()),
                            window,
                            cx
                        )
                        .is_err()
                );
                assert!(state.snapshot().unwrap().marked().is_some());
            })
        });
        assert!(source(&view, cx).starts_with("日本"));
    }
    #[gpui::test]
    fn keyboard_block_extension_and_group_move_use_the_same_command_path(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| host("Alpha\n\nBeta\n\nTail", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Paragraph, 0, cx);
        key(cx, "alt-shift-down");
        let state = rich(&view, cx);
        assert_eq!(
            state.read_with(cx, |state, _| state.document_selection().clone()),
            super::super::DocumentSelection::Blocks { anchor: 0, head: 1 }
        );
        key(cx, "alt-down");
        assert_eq!(source(&view, cx), "Tail\n\nAlpha\n\nBeta");
        key(cx, &primary("z"));
        assert_eq!(source(&view, cx), "Alpha\n\nBeta\n\nTail");
    }
    #[gpui::test]
    fn cell_shift_arrow_at_a_boundary_extends_the_rectangle(cx: &mut TestAppContext) {
        let (view, cx) = cx
            .add_window_view(|window, cx| host("| A | B |\n|---|---|\n| one | two |", window, cx));
        draw(cx);
        focus_leaf(&view, super::super::projection::LeafKind::Cell, 2, cx);
        key(cx, "end");
        key(cx, "shift-right");
        let state = rich(&view, cx);
        assert_eq!(
            state.read_with(cx, |state, _| state.document_selection().clone()),
            super::super::DocumentSelection::Cells {
                table: 0,
                anchor: super::super::CellPosition { row: 1, column: 0 },
                head: super::super::CellPosition { row: 1, column: 1 }
            }
        );
        key(cx, &primary("c"));
        cx.update(|_, cx| {
            assert_eq!(
                cx.read_from_clipboard().unwrap().text().as_deref(),
                Some("one\ttwo")
            )
        });
    }
}

mod editing_transforms {
    use super::super::*;
    use crate::editor_core::{EditorCore, Selection};
    fn apply(
        source: &str,
        selection: Selection,
        structural: DocumentSelection,
        command: DocumentCommand,
    ) -> String {
        let mut core = EditorCore::new(source);
        let projection = projection::Projection::parse(&core.snapshot(), None).unwrap();
        let tx = projection
            .command_transaction(
                &command,
                selection,
                &structural,
                crate::EditorTabSize::default(),
            )
            .unwrap();
        core.apply_transaction(&tx).unwrap();
        core.snapshot().text().to_string()
    }
    #[test]
    fn structural_selection_rejects_overflow_without_panicking() {
        assert_eq!(
            DocumentSelection::Blocks {
                anchor: 0,
                head: usize::MAX
            }
            .blocks(),
            None
        );
        let core = EditorCore::new("Paragraph");
        let projection = projection::Projection::parse(&core.snapshot(), None).unwrap();
        assert!(
            projection
                .command_transaction(
                    &DocumentCommand::DuplicateBlocks,
                    Selection::default(),
                    &DocumentSelection::Blocks {
                        anchor: usize::MAX,
                        head: 0
                    },
                    crate::EditorTabSize::default(),
                )
                .is_err()
        );
    }
    #[test]
    fn duplicate_rejects_markdown_merging_selected_list_blocks() {
        let core = EditorCore::new("- One\n- Two");
        let projection = projection::Projection::parse(&core.snapshot(), None).unwrap();
        assert!(
            projection
                .command_transaction(
                    &DocumentCommand::DuplicateBlocks,
                    Selection::default(),
                    &DocumentSelection::Blocks { anchor: 0, head: 0 },
                    crate::EditorTabSize::default(),
                )
                .is_err()
        );
    }
    #[test]
    fn marks_toggle_without_changing_visible_text_or_unselected_blocks() {
        let text = "Hello world\n\nUntouched _source_.";
        let bold = apply(
            text,
            Selection { anchor: 0, head: 5 },
            DocumentSelection::Text,
            DocumentCommand::ToggleMark(InlineMark::Bold),
        );
        assert_eq!(bold, "**Hello** world\n\nUntouched _source_.");
        let plain = apply(
            &bold,
            Selection { anchor: 2, head: 7 },
            DocumentSelection::Text,
            DocumentCommand::ToggleMark(InlineMark::Bold),
        );
        assert_eq!(plain, text);
        let partial = apply(
            "**Hello world**",
            Selection {
                anchor: 8,
                head: 13,
            },
            DocumentSelection::Text,
            DocumentCommand::ToggleMark(InlineMark::Bold),
        );
        assert_eq!(partial, "**Hello** world");
    }
    #[test]
    fn marks_preserve_links_entities_images_and_other_marks() {
        let source = "Hello [**日本** &amp; Rust](https://example.com) ![alt](image.png)";
        let result = apply(
            source,
            Selection {
                anchor: 0,
                head: source.len(),
            },
            DocumentSelection::Text,
            DocumentCommand::ToggleMark(InlineMark::Italic),
        );
        let parsed =
            crate::TextViewDocument::parse(result, crate::TextViewFormat::Markdown).unwrap();
        assert_eq!(
            parsed.text(),
            crate::TextViewDocument::parse(source, crate::TextViewFormat::Markdown)
                .unwrap()
                .text()
        );
    }
    #[test]
    fn table_row_column_edits_and_tsv_paste_keep_inline_source() {
        let source = "Before\n\n| A | **B** |\n| :---: | ---: |\n| one | two |\n\nAfter";
        let structural = DocumentSelection::Cells {
            table: 1,
            anchor: CellPosition { row: 1, column: 0 },
            head: CellPosition { row: 1, column: 1 },
        };
        let result = apply(
            source,
            Selection::default(),
            structural.clone(),
            DocumentCommand::Table(TableCommand::InsertRowAfter),
        );
        assert!(
            result.contains("| A | **B** |\n| :---: | ---: |\n| one | two |\n|  |  |"),
            "{result}"
        );
        assert!(result.ends_with("\n\nAfter"));
        let result = apply(
            source,
            Selection::default(),
            structural,
            DocumentCommand::PasteCells("a|b\tc\\d\n日本\t🙂".into()),
        );
        assert!(result.contains("a\\|b"));
        assert!(result.contains("c\\\\d"));
        assert!(result.contains("日本"));
    }
    #[test]
    fn deleting_cells_clears_contents_without_deleting_the_table() {
        let result = apply(
            "| A | B |\n|---|---|\n| one | two |",
            Selection::default(),
            DocumentSelection::Cells {
                table: 0,
                anchor: CellPosition { row: 1, column: 0 },
                head: CellPosition { row: 1, column: 1 },
            },
            DocumentCommand::DeleteSelection,
        );
        assert!(result.contains("|  |  |"));
        assert!(result.contains("| A | B |"), "{result}");
    }
    #[test]
    fn moving_selected_blocks_is_one_source_transaction() {
        let text = "# Title\n\nAlpha\n\nBeta\n\n```rust\nx\n```";
        let result = apply(
            text,
            Selection {
                anchor: 9,
                head: 20,
            },
            DocumentSelection::Blocks { anchor: 1, head: 2 },
            DocumentCommand::MoveBlocks { before: 4 },
        );
        assert_eq!(result, "# Title\n\n```rust\nx\n```\n\nAlpha\n\nBeta");
    }
    #[test]
    fn code_indent_preserves_fence_and_language() {
        let text = "```rust\nfirst\n  second\n```";
        let result = apply(
            text,
            Selection {
                anchor: 8,
                head: 22,
            },
            DocumentSelection::Text,
            DocumentCommand::IndentCode,
        );
        assert_eq!(result, "```rust\n    first\n      second\n```");
        let result = apply(
            &result,
            Selection {
                anchor: 12,
                head: 30,
            },
            DocumentSelection::Text,
            DocumentCommand::OutdentCode,
        );
        assert_eq!(result, text);
    }
    #[test]
    fn rich_fragment_paste_merges_adjacent_marks_and_preserves_unselected_text() {
        let result = apply(
            "**Target**",
            Selection { anchor: 8, head: 8 },
            DocumentSelection::Text,
            DocumentCommand::InsertMarkdown("**Hello**".into()),
        );
        assert_eq!(result, "**TargetHello**");
        let result = apply(
            "BeforeAfter",
            Selection { anchor: 6, head: 6 },
            DocumentSelection::Text,
            DocumentCommand::InsertMarkdown("# Heading\n\nText".into()),
        );
        assert_eq!(result, "Before\n\n# Heading\n\nText\n\nAfter");
    }
    #[test]
    fn table_delete_columns_and_rows_and_bad_tsv_are_explicit() {
        let source = "| A | B |\n|---|---|\n| one | two |";
        let cells = DocumentSelection::Cells {
            table: 0,
            anchor: CellPosition { row: 1, column: 1 },
            head: CellPosition { row: 1, column: 1 },
        };
        let result = apply(
            source,
            Selection::default(),
            cells.clone(),
            DocumentCommand::Table(TableCommand::DeleteColumns),
        );
        assert!(result.contains("| A |\n| --- |\n| one |"));
        let projection =
            projection::Projection::parse(&EditorCore::new(source).snapshot(), None).unwrap();
        assert!(
            projection
                .command_transaction(
                    &DocumentCommand::PasteCells("\"two\nlines\"".into()),
                    Selection::default(),
                    &cells,
                    crate::EditorTabSize::default()
                )
                .is_err()
        );
    }
}

#[test]
fn nested_list_move_keeps_descendants_and_outer_document() {
    let source = "Before\n\n- Parent\n  - First\n    - Grandchild\n  - Second\n- Other\n\nAfter";
    let core = crate::editor_core::EditorCore::new(source);
    let projection = projection::Projection::parse(&core.snapshot(), None).unwrap();
    let items = projection.list_items();
    let first = items.iter().find(|item| source[item.source.clone()].starts_with("- First")).unwrap();
    let second = items.iter().find(|item| source[item.source.clone()].starts_with("- Second")).unwrap();
    let transaction = projection.command_transaction(&DocumentCommand::MoveListItem {
        source: first.source.clone(), target: second.source.clone(), edge: ListItemEdge::After,
    }, Selection { anchor: first.source.start + 2, head: first.source.start + 2 }, &DocumentSelection::Text, crate::EditorTabSize::default()).unwrap();
    let mut actual = source.to_owned();
    for edit in transaction.edits.iter().rev() { actual.replace_range(edit.range.clone(), &edit.text); }
    assert_eq!(actual, "Before\n\n- Parent\n  - Second\n  - First\n    - Grandchild\n- Other\n\nAfter");
}

#[test]
fn numbered_child_reordering_retains_list_start_and_rejects_wrong_parent() {
    let source = "- Parent\n\n  3. First\n  4. Second\n- Other\n  - Child";
    let core = crate::editor_core::EditorCore::new(source);
    let projection = projection::Projection::parse(&core.snapshot(), None).unwrap();
    let items = projection.list_items();
    let first = items.iter().find(|item| source[item.source.clone()].starts_with("3. First")).unwrap();
    let second = items.iter().find(|item| source[item.source.clone()].starts_with("4. Second")).unwrap();
    let selection = Selection { anchor: first.source.start, head: first.source.start };
    let command = DocumentCommand::MoveListItem { source: first.source.clone(), target: second.source.clone(), edge: ListItemEdge::After };
    let transaction = projection.command_transaction(&command, selection, &DocumentSelection::Text, crate::EditorTabSize::default()).unwrap();
    let mut actual = source.to_owned();
    for edit in transaction.edits.iter().rev() { actual.replace_range(edit.range.clone(), &edit.text); }
    assert_eq!(actual, "- Parent\n\n  3. Second\n  4. First\n- Other\n  - Child");
    let child = items.iter().find(|item| source[item.source.clone()].starts_with("- Child")).unwrap();
    assert!(projection.command_transaction(&DocumentCommand::MoveListItem { source: first.source.clone(), target: child.source.clone(), edge: ListItemEdge::Before }, selection, &DocumentSelection::Text, crate::EditorTabSize::default()).is_err());
}

#[test]
fn list_hierarchy_commands_preserve_subtrees_caret_and_history() {
    for (source, needle, command, expected) in [
        ("- Parent\n- Child\n  - Grandchild\n- Last", "Child", DocumentCommand::IndentList, "- Parent\n  - Child\n    - Grandchild\n- Last"),
        ("- Parent\n  - Child\n    - Grandchild\n  - Next\n- Last", "Child", DocumentCommand::OutdentList, "- Parent\n- Child\n  - Grandchild\n  - Next\n- Last"),
        ("1. Parent\n2. Child\n   - Grandchild\n3. Last", "Child", DocumentCommand::IndentList, "1. Parent\n   1. Child\n      - Grandchild\n3. Last"),
        ("- [x] Parent\n- [ ] Child\n  - [x] Grandchild", "Child", DocumentCommand::IndentList, "- [x] Parent\n  - [ ] Child\n    - [x] Grandchild"),
        ("- Parent\r\n- Child\r\n  - Grandchild", "Child", DocumentCommand::IndentList, "- Parent\r\n  - Child\r\n    - Grandchild"),
        ("1. Parent\n   1. Child\n      1. Grandchild", "Grandchild", DocumentCommand::OutdentList, "1. Parent\n   1. Child\n   2. Grandchild"),
    ] {
        let mut core=crate::editor_core::EditorCore::new(source);
        let at=source.find(needle).unwrap()+2;
        let selection=Selection{anchor:at,head:at};
        let projection=projection::Projection::parse(&core.snapshot(),None).unwrap();
        let tx=projection.command_transaction(&command,selection,&DocumentSelection::Text,crate::EditorTabSize::default()).unwrap();
        core.apply_transaction(&tx).unwrap();
        assert_eq!(core.text().to_string(),expected);
        let caret=tx.selection.unwrap().head;
        assert_eq!(&expected[caret-2..caret+needle.len()-2],needle);
        assert!(core.undo());assert_eq!(core.text().to_string(),source);
        assert!(core.redo());assert_eq!(core.text().to_string(),expected);
    }
}

#[test]
fn list_hierarchy_boundaries_do_not_mutate_source() {
    let source="- First\n- Second";
    let core=crate::editor_core::EditorCore::new(source);
    let projection=projection::Projection::parse(&core.snapshot(),None).unwrap();
    for command in [DocumentCommand::IndentList,DocumentCommand::OutdentList] {
        let tx=projection.command_transaction(&command,Selection{anchor:3,head:3},&DocumentSelection::Text,crate::EditorTabSize::default()).unwrap();
        assert!(tx.edits.is_empty());
    }
}

#[test]
fn list_hierarchy_groups_preserve_following_siblings() {
    let source="Before\n\n- Parent\n- First\n  - Descendant\n- Second\n- Last\n\nAfter";
    let core=crate::editor_core::EditorCore::new(source);
    let projection=projection::Projection::parse(&core.snapshot(),None).unwrap();
    let items=projection.list_items();
    let first=items.iter().find(|item|source[item.source.clone()].starts_with("- First")).unwrap();
    let selection=DocumentSelection::ListItems{parent:first.parent.source_range.clone().unwrap(),anchor:1,head:2};
    let tx=projection.command_transaction(&DocumentCommand::IndentList,Selection{anchor:first.source.start,head:first.source.end},&selection,crate::EditorTabSize::default()).unwrap();
    let mut actual=source.to_owned();for edit in tx.edits.iter().rev(){actual.replace_range(edit.range.clone(),&edit.text);}
    assert_eq!(actual,"Before\n\n- Parent\n  - First\n    - Descendant\n  - Second\n- Last\n\nAfter");
}

#[test]
fn list_hierarchy_rejects_ambiguous_inline_and_cross_type_promotion_atomically() {
    for (source,at,command) in [
        ("- - Child",4,DocumentCommand::OutdentList),
        ("- Parent\n  1. Child",14,DocumentCommand::OutdentList),
        ("Paragraph",3,DocumentCommand::IndentList),
    ] {
        let core=crate::editor_core::EditorCore::new(source);
        let projection=projection::Projection::parse(&core.snapshot(),None).unwrap();
        assert!(projection.command_transaction(&command,Selection{anchor:at,head:at},&DocumentSelection::Text,crate::EditorTabSize::default()).is_err());
        assert_eq!(core.text().to_string(),source);
    }
}
