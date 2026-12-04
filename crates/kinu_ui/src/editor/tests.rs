use super::*;
use crate::{input::native_input_handler, test_support::{draw, key}};
use gpui::{AppContext as _, TestAppContext, VisualTestContext, point};

struct Harness {
    editor: Entity<EditorState>,
    other_focus: FocusHandle,
    ancestor_commands: usize,
}
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().flex_col()
            .on_action(cx.listener(|view, _: &InputCommand, _, _| {
                view.ancestor_commands += 1;
            }))
            .child(Editor::new(&self.editor).w(px(600.)).h(px(400.))
                .text_size(px(14.)).line_height(px(20.)))
            .child(div().id("editor-other-focus").track_focus(&self.other_focus)
                .w(px(20.)).h(px(20.)))
    }
}
fn harness(text: &str, window: &mut Window, cx: &mut Context<Harness>) -> Harness {
    Harness {
        editor: cx.new(|cx| { let mut state = EditorState::new(text, window, cx); state.set_soft_wrap(false, cx); state }),
        other_focus: cx.focus_handle(),
        ancestor_commands: 0,
    }
}
fn editor(view: &Entity<Harness>, cx: &VisualTestContext) -> Entity<EditorState> {
    view.read_with(cx, |view, _| view.editor.clone())
}
fn focus(state: &Entity<EditorState>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| { let focus = state.read(cx).focus.clone(); window.focus(&focus, cx); });
    draw(cx);
}
fn primary(key: &str) -> String {
    format!("{}-{key}", if cfg!(target_os = "macos") { "cmd" } else { "ctrl" })
}

#[gpui::test]
fn source_editor_attaches_to_existing_core_without_resetting_selection_or_history(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut core = document::EditorCore::new("original");
        core.insert_text_utf16(Some(0..8), "日本語🙂");
        let editor = cx.new(|cx| EditorState::from_core(core, window, cx));
        Harness { editor, other_focus: cx.focus_handle(), ancestor_commands: 0 }
    });
    let state = editor(&view, cx);
    draw(cx);
    focus(&state, cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "日本語🙂");
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 5..5);
    key(cx, &primary("z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "original");
    key(cx, &primary("shift-z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "日本語🙂");
}

#[gpui::test]
fn core_transaction_uses_native_history_annotations_and_immutable_notifications(cx: &mut TestAppContext) {
    use crate::editor_core::{EditorCoreChange, EditorTransaction, Selection, TextEdit};
    let (view, cx) = cx.add_window_view(|window, cx| harness("one\n日本\nthree", window, cx));
    let state = editor(&view, cx);
    draw(cx);
    focus(&state, cx);
    let changes = Rc::new(RefCell::new(Vec::<EditorCoreChange>::new()));
    let received = changes.clone();
    cx.update(|_, cx| cx.subscribe(&state, move |_, change: &EditorCoreChange, _| received.borrow_mut().push(change.clone()))).detach();
    let collection = state.update(cx, |state, cx| state.create_decorations_collection(vec![
        EditorTextDecoration::new(4..10, gpui::HighlightStyle { color: Some(gpui::red()), ..Default::default() }),
    ], cx));
    state.update_in(cx, |state, window, cx| state.apply_transaction(&EditorTransaction {
        revision: state.revision(),
        edits: vec![TextEdit { range: 0..3, text: "first".into() }, TextEdit { range: 11..16, text: "last".into() }],
        selection: Some(Selection { anchor: 6, head: 12 }),
    }, window, cx).unwrap());
    draw(cx);
    assert_eq!(cx.update(|_, cx| collection.get_ranges(cx).unwrap()), vec![6..12]);
    assert_eq!(changes.borrow().len(), 1);
    assert_eq!(changes.borrow()[0].snapshot.text().to_string(), "first\n日本\nlast");
    key(cx, &primary("z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "one\n日本\nthree");
    assert_eq!(cx.update(|_, cx| collection.get_ranges(cx).unwrap()), vec![4..10]);
    assert_eq!(changes.borrow()[0].snapshot.text().to_string(), "first\n日本\nlast");
    key(cx, &primary("shift-z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "first\n日本\nlast");
}

#[gpui::test]
fn core_transactions_reject_protected_or_composing_editors_without_mutation(cx: &mut TestAppContext) {
    use crate::editor_core::{EditorTransaction, EditorTransactionError, TextEdit};
    let (view, cx) = cx.add_window_view(|window, cx| harness("abc", window, cx));
    let state = editor(&view, cx);
    draw(cx);
    focus(&state, cx);
    let transaction = EditorTransaction { revision: 0, edits: vec![TextEdit { range: 0..1, text: "x".into() }], selection: None };
    state.update_in(cx, |state, window, cx| {
        state.set_read_only(true, window, cx);
        assert!(matches!(state.apply_transaction(&transaction, window, cx), Err(EditorTransactionError::ReadOnly)));
        state.set_read_only(false, window, cx);
        state.set_disabled(true, window, cx);
        assert!(matches!(state.apply_transaction(&transaction, window, cx), Err(EditorTransactionError::Disabled)));
        state.set_disabled(false, window, cx);
    });
    draw(cx);
    native_input_handler(cx, |handler| handler.replace_and_mark_text_in_range(Some(0..1), "漢", Some(1..1)));
    state.update_in(cx, |state, window, cx| {
        let current = EditorTransaction { revision: state.revision(), edits: transaction.edits.clone(), selection: None };
        assert!(matches!(state.apply_transaction(&current, window, cx), Err(EditorTransactionError::CompositionActive { .. })));
        assert_eq!(state.text().to_string(), "漢bc");
        assert_eq!(state.document.marked(), Some(0..3));
    });
    native_input_handler(cx, |handler| handler.unmark_text());
    key(cx, &primary("z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "abc");
}

#[gpui::test]
fn native_unicode_composition_commits_as_one_undo(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("A🙂Z\nnext", window, cx));
    let state = editor(&view, cx);
    draw(cx);
    focus(&state, cx);
    native_input_handler(cx, |handler| {
        handler.set_selected_text_range(1..3);
        handler.replace_and_mark_text_in_range(None, "é🙂", Some(1..3));
        assert_eq!(handler.marked_text_range(), Some(1..4));
        assert_eq!(handler.selected_text_range(false).unwrap().range, 2..4);
    });
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "Aé🙂Z\nnext");
    native_input_handler(cx, |handler| {
        handler.replace_and_mark_text_in_range(None, "漢", Some(1..1));
    });
    draw(cx);
    key(cx, "enter");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "A漢Z\nnext");
    native_input_handler(cx, |handler| handler.replace_text_in_range(None, "漢字"));
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "A漢字Z\nnext");
    key(cx, &primary("z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "A🙂Z\nnext");
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 1..3);
    key(cx, &primary("shift-z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "A漢字Z\nnext");
    native_input_handler(cx, |handler| {
        let mut adjusted = None;
        assert_eq!(handler.text_for_range(1..3, &mut adjusted), Some("漢字".into()));
        assert_eq!(adjusted, Some(1..3));
        assert_eq!(handler.marked_text_range(), None);
    });
}

#[gpui::test]
fn readonly_keeps_selection_copy_and_rejects_mutation(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("copy🙂\nline", window, cx));
    let state = editor(&view, cx);
    draw(cx);
    focus(&state, cx);
    state.update_in(cx, |state, window, cx| state.set_read_only(true, window, cx));
    draw(cx);
    key(cx, &primary("a"));
    key(cx, &primary("c"));
    cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "copy🙂\nline"));
    key(cx, "backspace");
    key(cx, "enter");
    key(cx, "tab");
    key(cx, &primary("x"));
    cx.simulate_input("blocked");
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "copy🙂\nline");
    state.update_in(cx, |state, window, cx| state.set_disabled(true, window, cx));
    draw(cx);
    state.update_in(cx, |state, window, cx| {
        assert!(state.selected_text_range(false, window, cx).is_none());
        state.replace_text_in_range(None, "blocked", window, cx);
        assert_eq!(state.text().to_string(), "copy🙂\nline");
    });
}

#[gpui::test]
fn typed_commands_belong_to_focused_editor_and_tab_is_editor_only(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("first\nsecond", window, cx));
    let state = editor(&view, cx);
    draw(cx);
    focus(&state, cx);
    key(cx, "end");
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 5..5);
    key(cx, "tab");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "first    \nsecond");
    assert_eq!(view.read_with(cx, |view, _| view.ancestor_commands), 0);
    cx.update(|window, cx| { let focus = view.read(cx).other_focus.clone(); window.focus(&focus, cx); });
    draw(cx);
    let before = state.read_with(cx, |state, _| (state.revision(), state.selection()));
    cx.update(|window, cx| {
        window.dispatch_action(Box::new(InputCommand { command: TextCommand::SelectAll }), cx);
    });
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| (state.revision(), state.selection())), before);
    assert_eq!(view.read_with(cx, |view, _| view.ancestor_commands), 1);
}

#[gpui::test]
fn accessibility_exposes_multiline_label_value_and_updates_after_edit(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("one\ntwo", window, cx));
    let state = editor(&view, cx);
    state.update(cx, |state, cx| state.set_accessibility_label("Source editor", cx));
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.run_until_parked();
    draw(cx);
    let inspect = |window: &Window, expected: &str| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
            &window.debug_a11y_tree_json().expect("active editor AX tree")
        ).unwrap();
        let entry = tree["nodes"].as_object().unwrap().values()
            .find(|node| node["aria"]["label"] == "Source editor").expect("editor AX node");
        let id = entry["accesskit_id"].as_str().unwrap().parse::<u64>().unwrap();
        let node = window.debug_a11y_node(gpui::accesskit::NodeId(id)).unwrap();
        assert_eq!(node.role(), gpui::accesskit::Role::MultilineTextInput);
        assert_eq!(node.value(), Some(expected));
    };
    cx.update(|window, _| inspect(window, "one\ntwo"));
    state.update_in(cx, |state, window, cx| state.set_text("changed\nvalue", window, cx));
    draw(cx);
    cx.update(|window, _| inspect(window, "changed\nvalue"));
}

#[gpui::test]
fn hundred_thousand_lines_layout_only_viewport_rows_at_head_middle_and_tail(cx: &mut TestAppContext) {
    let text = (0..100_000).map(|row| format!("row {row:06}")).collect::<Vec<_>>().join("\n");
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    state.update_in(cx, |state, window, cx| state.set_scroll_beyond_last_line(Some(0), window, cx));
    draw(cx);
    for target in [0, 50_000, 99_999] {
        state.update(cx, |state, cx| {
            state.scroll.set_offset(point(px(0.), -px(target as f32 * 20.)));
            cx.notify();
        });
        draw(cx);
        state.read_with(cx, |state, _| {
            let cached = state.layout.borrow();
            let layout = cached.as_ref().expect("completed editor layout");
            assert_eq!(layout.line_height, px(20.));
            assert!(!layout.rows.is_empty());
            assert!(layout.rows.len() <= (layout.viewport.size.height / layout.line_height).ceil() as usize + 1);
            assert!(layout.rows.len() <= 21, "400px viewport cannot lay out the document");
            assert!(layout.rows.iter().any(|row| row.row == target), "target row {target} must be visible");
            assert!(layout.rows.iter().all(|row| row.row < 100_000));
            assert_eq!(layout.content_size.height, px(2_000_000.));
        });
    }
}

#[gpui::test]
fn long_line_boundary_reveals_caret_and_preserves_pointer_selection(cx: &mut TestAppContext) {
    let text = format!("short\n{}\ntail", "abcdefghij ".repeat(100));
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    draw(cx);
    focus(&state, cx);
    key(cx, "down");
    key(cx, "end");
    draw(cx);
    let end = text.find("\ntail").unwrap();
    state.read_with(cx, |state, _| {
        assert_eq!(state.document.selection().head, end);
        assert!(state.scroll.offset().x < px(-100.), "line-end action must reveal the overflowing caret: offset={:?}, bounds={:?}, content={:?}, requested={}", state.scroll.offset(), state.scroll.bounds(), state.layout.borrow().as_ref().map(|layout| layout.content_size), state.reveal_caret);
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        let row = layout.rows.iter().find(|row| row.row == 1).unwrap();
        let caret_x = row.origin.x + row.line.x_for_index(row.byte_len);
        assert!(caret_x >= layout.viewport.left());
        assert!(caret_x <= layout.viewport.right());
    });
    key(cx, "home");
    draw(cx);
    let position = state.read_with(cx, |state, _| {
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        let row = layout.rows.iter().find(|row| row.row == 1).unwrap();
        row.origin + point(row.line.x_for_index(3), px(10.))
    });
    cx.simulate_mouse_move(position, None, gpui::Modifiers::default());
    cx.simulate_mouse_down(position, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.simulate_mouse_up(position, gpui::MouseButton::Left, gpui::Modifiers::default());
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.document.selection().head), 6 + 3);
    cx.simulate_input("INSERT");
    draw(cx);
    assert!(state.read_with(cx, |state, _| state.text().to_string()).starts_with("short\nabcINSERTdef"));
}

struct PresentationHarness {
    state: Entity<EditorState>,
    observed: Rc<RefCell<Vec<crate::TextInputState>>>,
    caller_width: f32,
}
impl Render for PresentationHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let observed = self.observed.clone();
        Editor::new(&self.state)
            .style_with_state(move |state, _, _| {
                observed.borrow_mut().push(state);
                StyleRefinement::default().w(px(100.)).h(px(80.)).p(px(12.))
                    .bg(if state.disabled { gpui::rgb(0x330033) } else { gpui::rgb(0x003333) })
            })
            .w(px(self.caller_width)).h(px(180.))
            .text_size(px(14.)).line_height(px(20.))
    }
}

#[gpui::test]
fn native_presentation_observes_owner_focus_hover_readonly_and_disabled(cx: &mut TestAppContext) {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|window, cx| PresentationHarness {
        state: cx.new(|cx| EditorState::new("one\ntwo", window, cx)),
        observed: observed.clone(), caller_width: 360.,
    });
    draw(cx);
    let state = view.read_with(cx, |view, _| view.state.clone());
    assert!(!observed.borrow().last().unwrap().focused);
    let bounds = view.read_with(cx, |view, cx| view.state.read(cx).scroll.bounds());
    cx.simulate_mouse_move(bounds.center(), None, gpui::Modifiers::default());
    draw(cx);
    assert!(observed.borrow().last().unwrap().hovered);
    focus(&state, cx);
    assert!(observed.borrow().last().unwrap().focused);
    state.update_in(cx, |state, window, cx| state.set_read_only(true, window, cx));
    draw(cx);
    assert!(observed.borrow().last().unwrap().read_only);
    state.update_in(cx, |state, window, cx| state.set_disabled(true, window, cx));
    draw(cx);
    let facts = *observed.borrow().last().unwrap();
    assert!(facts.disabled && facts.read_only && facts.multiline);
    assert!(!facts.hovered);
    assert!(!facts.invalid);
}

#[gpui::test]
fn presentation_scope_keeps_native_viewport_size_and_caller_style_last(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| PresentationHarness {
        state: cx.new(|cx| EditorState::new("one\ntwo", window, cx)),
        observed: Rc::new(RefCell::new(Vec::new())), caller_width: 360.,
    });
    draw(cx);
    let first = view.read_with(cx, |view, cx| view.state.read(cx).scroll.bounds());
    assert_eq!(first.size, gpui::size(px(336.), px(156.)));
    view.update(cx, |view, cx| { view.caller_width = 420.; cx.notify(); });
    draw(cx);
    let next = view.read_with(cx, |view, cx| view.state.read(cx).scroll.bounds());
    assert_eq!(next.size, gpui::size(px(396.), px(156.)));
    let state = view.read_with(cx, |view, _| view.state.clone());
    state.read_with(cx, |state, _| {
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        assert_eq!(layout.viewport.size.width + layout.gutter_bounds.size.width, px(396.));
        assert_eq!(layout.viewport.size.height, px(156.));
    });
}

#[test]
fn presentation_context_equality_tracks_callback_transition_and_caller_style() {
    let callback: EditorStateStyle = Rc::new(|_, _, _| StyleRefinement::default());
    let transition = Rc::new(gpui::StyleTransition::new(gpui::Animation::new(std::time::Duration::from_millis(100))));
    let original = EditorPresentation { fold_indicator: None,
        context_menu: None, code_action_content: None, code_action_style: None, completion_content: None, completion_style: None, hover_content: None, diagnostic_content: None, search_style: None, callback: Some(callback.clone()), transition: Some(transition.clone()),
        style: StyleRefinement::default().w(px(120.)), body_style: None,
    };
    assert!(original == original.clone());
    let mut changed = original.clone();
    changed.callback = Some(Rc::new(|_, _, _| StyleRefinement::default()));
    assert!(original != changed);
    changed = original.clone();
    changed.transition = Some(Rc::new((*transition).clone()));
    assert!(original != changed);
    changed = original.clone();
    changed.style = changed.style.w(px(140.));
    assert!(original != changed);
}

#[gpui::test]
fn body_layout_preserves_empty_editor_caret_input_and_full_scroll_viewport(cx: &mut TestAppContext) {
    struct Document { state: Entity<EditorState> }
    impl Render for Document {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Editor::new(&self.state).w(px(800.)).h(px(180.))
                .body_style(StyleRefinement::default().max_w(px(400.)).mx_auto().px(px(24.)).py(px(20.)))
                .text_size(px(14.)).line_height(px(20.))
        }
    }
    let (view,cx)=cx.add_window_view(|window,cx|Document{state:cx.new(|cx|{
        let mut state=EditorState::new("",window,cx);state.set_soft_wrap(true,cx);state.set_line_number(false,cx);state
    })});
    draw(cx);
    let state=view.read_with(cx,|view,_|view.state.clone());focus(&state,cx);
    state.read_with(cx,|state,_|{
        assert_eq!(state.scroll.bounds().size.width,px(800.));
        let layout=state.layout.borrow();let layout=layout.as_ref().unwrap();
        assert_eq!(layout.geometry.element.left(),px(224.));
        assert_eq!(layout.geometry.element.top(),px(20.));
        assert_eq!(layout.geometry.element.size.width,px(352.));
        assert_eq!(layout.rows.len(),1);
    });
    native_input_handler(cx,|handler|handler.replace_and_mark_text_in_range(None,"に",Some(1..1)));draw(cx);
    assert_eq!(state.read_with(cx,|state,_|state.text().to_string()),"に");
    native_input_handler(cx,|handler|handler.replace_text_in_range(None,"日本語"));draw(cx);
    key(cx,&primary("z"));
    assert_eq!(state.read_with(cx,|state,_|state.text().to_string()),"");
}

#[gpui::test]
fn padded_viewport_reveals_both_horizontal_and_vertical_caret_edges(cx: &mut TestAppContext) {
    let text = format!("short\n{}\n{}", "abcdefghij ".repeat(100), "tail\n".repeat(50));
    let (view, cx) = cx.add_window_view(|window, cx| PresentationHarness {
        state: cx.new(|cx| EditorState::new(&text, window, cx)),
        observed: Rc::new(RefCell::new(Vec::new())), caller_width: 360.,
    });
    draw(cx);
    let state = view.read_with(cx, |view, _| view.state.clone());
    focus(&state, cx);
    key(cx, "down");
    key(cx, "end");
    draw(cx);
    let check_caret = |state: &EditorState| {
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        let head = state.document.selection().head;
        let row = layout.rows.iter().find(|row| head >= row.start && head <= row.start + row.byte_len)
            .expect("Caret target must be in the visible rows");
        let left = row.origin.x + row.line.x_for_index(head - row.start);
        assert!(left >= layout.viewport.left());
        assert!(left + px(1.) <= layout.viewport.right(), "Padded horizontal caret edge must be visible: left={left:?}, viewport={:?}, offset={:?}, max={:?}, size={:?}", layout.viewport, state.scroll.offset(), state.scroll.max_offset(), layout.content_size);
        assert!(row.origin.y >= layout.viewport.top());
        assert!(row.origin.y + layout.line_height <= layout.viewport.bottom(), "Padded vertical caret edge must be visible");
    };
    state.read_with(cx, |state, _| check_caret(state));
    key(cx, &primary("down"));
    draw(cx);
    state.read_with(cx, |state, _| check_caret(state));
}

#[gpui::test]
fn page_navigation_uses_viewport_rows_and_extends_selection(cx: &mut TestAppContext) {
    let text = (0..80).map(|row| format!("row{row:02}")).collect::<Vec<_>>().join("\n");
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    key(cx, "pagedown");
    draw(cx);
    state.read_with(cx, |state, _| {
        let expected = (state.layout.borrow().as_ref().unwrap().viewport.size.height / px(20.)).floor() as usize;
        assert_eq!(state.row_for_offset(state.document.selection().head), expected);
        assert_eq!(state.document.selection().anchor, state.document.selection().head);
    });
    let end = state.read_with(cx, |state, _| state.document.selection().head);
    key(cx, "shift-pageup");
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.document.selection()), Selection { anchor: end, head: 0 });
    state.update_in(cx, |state, window, cx| state.set_read_only(true, window, cx));
    key(cx, "pageup");
    assert_eq!(state.read_with(cx, |state, _| state.document.selection()), Selection { anchor: 0, head: 0 });
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), text);
}

#[gpui::test]
fn tab_settings_block_indent_outdent_and_history_share_one_edit(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("one\ntwo\nthree", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    state.update_in(cx, |state, window, cx| {
        state.set_tab_size(EditorTabSize {
            width: std::num::NonZeroUsize::new(2).unwrap(), soft_tabs: true,
        }, cx);
        state.select(crate::InputSelection { range: 0..8, reversed: true }, window, cx);
    });
    draw(cx);
    key(cx, "tab");
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "  one\n  two\nthree");
    assert!(state.read_with(cx, |state, _| state.selection().reversed));
    key(cx, &primary("z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "one\ntwo\nthree");
    assert_eq!(state.read_with(cx, |state, _| state.selection()), crate::InputSelection { range: 0..8, reversed: true });
    key(cx, "tab");
    key(cx, "shift-tab");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "one\ntwo\nthree");
    state.update_in(cx, |state, window, cx| {
        state.set_tab_size(EditorTabSize {
            width: std::num::NonZeroUsize::new(8).unwrap(), soft_tabs: false,
        }, cx);
        state.select(crate::InputSelection { range: 0..0, reversed: false }, window, cx);
    });
    draw(cx);
    key(cx, "tab");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "\tone\ntwo\nthree");
    key(cx, "shift-tab");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "one\ntwo\nthree");
    let revision = state.read_with(cx, |state, _| state.revision());
    state.update_in(cx, |state, window, cx| state.set_read_only(true, window, cx));
    key(cx, "tab");
    key(cx, "shift-tab");
    assert_eq!(state.read_with(cx, |state, _| state.revision()), revision);
}

#[gpui::test]
fn auto_indent_preserves_leading_whitespace_with_one_undo_and_can_be_disabled(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness(" \tα", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    key(cx, "end");
    key(cx, "enter");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), " \tα\n \t");
    key(cx, &primary("z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), " \tα");
    key(cx, &primary("shift-z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), " \tα\n \t");
    key(cx, &primary("z"));
    state.update(cx, |state, cx| state.set_auto_indent(false, cx));
    key(cx, "enter");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), " \tα\n");
}

#[cfg(target_os = "macos")]
#[gpui::test]
fn mac_editor_aliases_move_select_and_delete_with_native_history(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("abc\ndef", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    key(cx, "ctrl-e");
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 3..3);
    key(cx, "ctrl-b");
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 2..2);
    key(cx, "ctrl-f");
    key(cx, "ctrl-n");
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 7..7);
    key(cx, "ctrl-p");
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 3..3);
    key(cx, "ctrl-a");
    key(cx, "ctrl-shift-e");
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 0..3);
    key(cx, "ctrl-h");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "\ndef");
    key(cx, "cmd-z");
    key(cx, "ctrl-e");
    key(cx, "ctrl-k");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "abcdef");
    key(cx, "ctrl-u");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "def");
    key(cx, "cmd-z");
    key(cx, "cmd-z");
    key(cx, "ctrl-d");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "abcdef");
    state.update_in(cx, |state, window, cx| state.set_read_only(true, window, cx));
    let revision = state.read_with(cx, |state, _| state.revision());
    key(cx, "ctrl-h"); key(cx, "ctrl-d"); key(cx, "ctrl-k");
    assert_eq!(state.read_with(cx, |state, _| state.revision()), revision);
}

#[gpui::test]
fn composing_editor_consumes_page_and_indent_without_changing_marked_text(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("one\ntwo", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    native_input_handler(cx, |handler| handler.replace_and_mark_text_in_range(None, "に", Some(1..1)));
    let before = state.read_with(cx, |state, _| (state.text().to_string(), state.document.marked(), state.document.selection()));
    key(cx, "pagedown"); key(cx, "tab"); key(cx, "shift-tab");
    #[cfg(target_os = "macos")]
    { key(cx, "ctrl-k"); key(cx, "ctrl-a"); }
    assert_eq!(state.read_with(cx, |state, _| (state.text().to_string(), state.document.marked(), state.document.selection())), before);
}

#[gpui::test]
fn source_line_numbers_measure_digit_changes_and_only_shape_visible_rows(cx: &mut TestAppContext) {
    let text = (0..9).map(|_| "text").collect::<Vec<_>>().join("\n");
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    draw(cx);
    let one_digit_width = state.read_with(cx, |state, _| {
        assert!(state.line_number, "source line numbers are enabled by default");
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        assert!(layout.gutter_bounds.size.width > px(10.));
        for row in &layout.rows {
            assert_eq!(row.number.as_ref().unwrap().text.trim(), (row.buffer_row + 1).to_string());
        }
        layout.gutter_bounds.size.width
    });
    let text = (0..1_000).map(|_| "text").collect::<Vec<_>>().join("\n");
    state.update_in(cx, |state, window, cx| state.set_text(&text, window, cx));
    draw(cx);
    state.read_with(cx, |state, _| {
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        assert!(layout.gutter_bounds.size.width > one_digit_width);
        assert!(layout.rows.len() <= 21, "source numbers must not shape the whole document");
        for row in &layout.rows {
            assert_eq!(row.number.as_ref().unwrap().text.trim(), (row.buffer_row + 1).to_string());
        }
    });
    state.update(cx, |state, cx| state.set_line_number(false, cx));
    draw(cx);
    state.read_with(cx, |state, _| {
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        assert!(layout.gutter_bounds.size.width < one_digit_width);
        assert!(layout.rows.iter().all(|row| row.number.is_none()));
        assert_eq!(state.text().to_string(), text, "presentation cannot insert line numbers into the document");
    });
}

#[gpui::test]
fn source_gutter_stays_fixed_during_horizontal_scroll_and_clicks_target_line_start(cx: &mut TestAppContext) {
    let text = format!("{}\nsecond\nthird", "long_content_".repeat(100));
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    draw(cx);
    let before = state.read_with(cx, |state, _| {
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        (layout.gutter_bounds, layout.rows[0].origin)
    });
    state.update(cx, |state, cx| {
        state.scroll.set_offset(point(px(-100.), px(0.)));
        cx.notify();
    });
    draw(cx);
    let position = state.read_with(cx, |state, _| {
        assert_eq!(state.scroll.offset().x, px(-100.));
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        assert_eq!(layout.gutter_bounds, before.0, "gutter follows the viewport, not the document x offset");
        assert_eq!(layout.rows[0].origin.x, before.1.x - px(100.));
        assert!(layout.viewport.left() >= layout.gutter_bounds.right(), "text must be clipped outside the gutter");
        layout.geometry.to_window(gpui::Bounds::new(
            point(layout.gutter_bounds.center().x, layout.rows[1].origin.y + layout.line_height / 2.),
            gpui::size(px(0.), px(0.)),
        )).unwrap().origin
    });
    cx.simulate_mouse_move(position, None, gpui::Modifiers::default());
    cx.simulate_mouse_down(position, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.simulate_mouse_up(position, gpui::MouseButton::Left, gpui::Modifiers::default());
    draw(cx);
    state.read_with(cx, |state, _| {
        assert_eq!(state.document.selection().head, state.document.line_start(1));
        assert_eq!(state.document.selection().anchor, state.document.selection().head);
        assert_eq!(state.text().to_string(), text);
    });
}

#[gpui::test]
fn native_adjacent_typing_survives_unchanged_os_selection_and_undoes_as_one(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    for (text, caret) in [("a", 1), ("é", 2), ("🙂", 4)] {
        native_input_handler(cx, |handler| handler.replace_text_in_range(None, text));
        draw(cx);
        native_input_handler(cx, |handler| handler.set_selected_text_range(caret..caret));
        draw(cx);
    }
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "aé🙂");
    key(cx, &primary("z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "");
    key(cx, &primary("shift-z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "aé🙂");
    key(cx, "backspace");
    key(cx, "backspace");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "a");
    key(cx, &primary("z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "aé🙂");
}

#[test]
fn scroll_margin_policies_match_explicit_rows_and_saturate_small_viewports() {
    assert_eq!(empty_bottom_height(None, px(400.), px(20.)), px(200.));
    assert_eq!(empty_bottom_height(None, px(40.), px(20.)), px(60.));
    assert_eq!(empty_bottom_height(Some(0), px(400.), px(20.)), px(0.));
    assert_eq!(empty_bottom_height(Some(2), px(400.), px(20.)), px(40.));
    assert_eq!(cursor_surrounding_padding(None, px(400.), px(20.)), px(20.));
    assert_eq!(cursor_surrounding_padding(None, px(1000.), px(20.)), px(60.));
    assert_eq!(cursor_surrounding_padding(Some(99), px(400.), px(20.)), px(200.));
    assert_eq!(cursor_surrounding_padding(Some(0), px(400.), px(20.)), px(0.));
    assert_eq!(drag_axis_delta(px(200.), px(0.), px(400.)), px(0.));
    assert_eq!(drag_axis_delta(px(-100.), px(0.), px(400.)), px(-64.));
    assert_eq!(drag_axis_delta(px(500.), px(0.), px(400.)), px(64.));
}

#[gpui::test]
fn trailing_rows_resize_scroll_content_and_cursor_margin_is_independent(cx: &mut TestAppContext) {
    let text = (0..100).map(|row| format!("row{row:02}")).collect::<Vec<_>>().join("\n");
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    let default_height = state.read_with(cx, |state, _| state.layout.borrow().as_ref().unwrap().content_size.height);
    assert_eq!(default_height, px(2000.), "New editors must not reserve trailing rows");
    state.update_in(cx, |state, window, cx| state.set_scroll_beyond_last_line(None, window, cx));
    draw(cx);
    let adaptive_height = state.read_with(cx, |state, _| state.layout.borrow().as_ref().unwrap().content_size.height);
    state.update_in(cx, |state, window, cx| {
        state.set_scroll_beyond_last_line(Some(0), window, cx);
        state.set_cursor_surrounding_lines(Some(4), window, cx);
    });
    draw(cx);
    state.read_with(cx, |state, _| {
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        assert_eq!(layout.content_size.height, px(2000.));
        assert!(adaptive_height > layout.content_size.height);
    });
    state.update_in(cx, |state, window, cx| {
        let offset = state.document.byte_to_utf16(state.document.line_start(40));
        state.select(crate::InputSelection { range: offset..offset, reversed: false }, window, cx);
    });
    draw(cx);
    draw(cx);
    state.read_with(cx, |state, _| {
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        let row = layout.rows.iter().find(|row| row.row == 40).unwrap();
        assert!(row.origin.y >= layout.viewport.top() + px(80.));
        assert!(row.origin.y + layout.line_height <= layout.viewport.bottom() - px(80.));
    });
}

#[gpui::test]
fn stationary_selection_drag_keeps_scrolling_until_pointer_release(cx: &mut TestAppContext) {
    let text = (0..1000).map(|row| format!("row{row:04}")).collect::<Vec<_>>().join("\n");
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    let bounds = state.read_with(cx, |state, _| state.layout.borrow().as_ref().unwrap().viewport);
    let start = bounds.center();
    let outside = gpui::point(start.x, bounds.bottom() + px(80.));
    cx.simulate_mouse_down(start, MouseButton::Left, gpui::Modifiers::default());
    cx.simulate_mouse_move(outside, Some(MouseButton::Left), gpui::Modifiers::default());
    draw(cx);
    let before = state.read_with(cx, |state, _| (state.scroll.offset().y, state.document.selection().head));
    let handle = cx.update(|window, _| window.window_handle());
    let test_window = cx.cx.test_window(handle);
    for _ in 0..5 {
        cx.executor().advance_clock(std::time::Duration::from_millis(16));
        assert!(test_window.simulate_scheduled_frame());
        cx.run_until_parked();
    }
    let after = state.read_with(cx, |state, _| (state.scroll.offset().y, state.document.selection().head));
    assert!(after.0 < before.0, "stationary pointer must keep advancing scroll");
    assert!(after.1 > before.1, "selection must follow newly visible rows");
    cx.simulate_mouse_up(outside, MouseButton::Left, gpui::Modifiers::default());
    draw(cx);
    let stopped = state.read_with(cx, |state, _| (state.scroll.offset(), state.document.selection()));
    for _ in 0..3 { test_window.simulate_scheduled_frame(); cx.run_until_parked(); }
    assert_eq!(state.read_with(cx, |state, _| (state.scroll.offset(), state.document.selection())), stopped);
}

#[gpui::test]
fn drag_distance_depends_on_elapsed_time_not_frame_count(cx: &mut TestAppContext) {
    let text = (0..1000).map(|row| format!("row{row:04}")).collect::<Vec<_>>().join("\n");
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    state.update(cx, |state, _| {
        let viewport = state.layout.borrow().as_ref().unwrap().viewport;
        state.selecting = true;
        state.drag_position = Some(gpui::point(viewport.center().x, viewport.bottom() + px(80.)));
        let half = state.drag_scroll_target(std::time::Duration::from_millis(8)).unwrap();
        let whole = state.drag_scroll_target(std::time::Duration::from_millis(16)).unwrap();
        let slower = state.drag_scroll_target(std::time::Duration::from_millis(32)).unwrap();
        assert_eq!(half.y * 2., whole.y);
        assert_eq!(whole.y * 2., slower.y);
        state.selecting = false;
        state.drag_position = None;
    });
}


#[gpui::test]
fn search_navigation_selects_and_replacement_preserves_one_undo(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("foo FOO\nfoo", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    state.update(cx, |state, cx| state.set_search_query("foo", true, cx).unwrap());
    assert_eq!(state.read_with(cx, |state, _| state.search().matches().len()), 3);
    state.update_in(cx, |state, window, cx| {
        assert_eq!(state.next_search_match(window, cx), Some(4..7));
        assert_eq!(state.selection().range, 4..7);
        assert_eq!(state.previous_search_match(window, cx), Some(0..3));
        assert_eq!(state.previous_search_match(window, cx), Some(8..11));
        assert_eq!(state.next_search_match(window, cx), Some(0..3));
        state.set_search_replacement("bar", cx);
        assert!(state.replace_current_search_match(window, cx));
        assert_eq!(state.text().to_string(), "bar FOO\nfoo");
        assert_eq!(state.selection().range, 4..7);
        assert_eq!(state.replace_all_search_matches(window, cx), 2);
        assert_eq!(state.text().to_string(), "bar bar\nbar");
        state.undo(window, cx);
        assert_eq!(state.text().to_string(), "bar FOO\nfoo");
        assert_eq!(state.search().matches().len(), 2);
        state.undo(window, cx);
        assert_eq!(state.text().to_string(), "foo FOO\nfoo");
        assert_eq!(state.search().matches().len(), 3);
    });
}

#[gpui::test]
fn search_replacement_rejects_readonly_disabled_and_composing_documents(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("foo foo", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    state.update_in(cx, |state, window, cx| {
        state.set_search_query("foo", false, cx).unwrap();
        state.set_search_replacement("bar", cx);
        state.set_read_only(true, window, cx);
        let revision = state.revision();
        assert!(!state.replace_current_search_match(window, cx));
        assert_eq!(state.replace_all_search_matches(window, cx), 0);
        assert_eq!(state.revision(), revision);
        assert_eq!(state.next_search_match(window, cx), Some(4..7));
        state.set_read_only(false, window, cx);
        state.set_disabled(true, window, cx);
        assert_eq!(state.next_search_match(window, cx), None);
        assert_eq!(state.replace_all_search_matches(window, cx), 0);
        assert_eq!(state.revision(), revision);
        state.set_disabled(false, window, cx);
    });
    draw(cx);
    focus(&state, cx);
    native_input_handler(cx, |handler| handler.replace_and_mark_text_in_range(None, "に", Some(1..1)));
    state.update_in(cx, |state, window, cx| {
        let revision = state.revision();
        let marked = state.document.marked();
        assert!(!state.replace_current_search_match(window, cx));
        assert_eq!(state.replace_all_search_matches(window, cx), 0);
        assert_eq!(state.revision(), revision);
        assert_eq!(state.document.marked(), marked);
    });
}

#[gpui::test]
fn visible_search_highlights_supply_caller_styles_without_reparsing(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("foo bar foo baz foo", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    state.update_in(cx, |state, window, cx| {
        state.set_search_query("foo", false, cx).unwrap();
        let matched = gpui::HighlightStyle { background_color: Some(gpui::rgb(0x102030).into()), ..Default::default() };
        let current = gpui::HighlightStyle { background_color: Some(gpui::rgb(0x405060).into()), ..Default::default() };
        assert!(state.search_highlights(0..19, matched, current).is_empty());
        state.open_search(false, window, cx);
        assert_eq!(state.search_highlights(0..11, matched, current), vec![(0..3, current), (8..11, matched)]);
        assert_eq!(state.search_highlights(9..10, matched, current), vec![(9..10, matched)]);
        assert_eq!(state.search_highlights(12..15, matched, current), Vec::new());
        state.close_search(window, cx);
        assert!(state.search_highlights(0..19, matched, current).is_empty());
    });
}

#[gpui::test]
fn typed_search_panel_edits_the_query_and_restores_editor_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("foo foo", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    key(cx, &primary("f"));
    draw(cx);
    assert!(state.read_with(cx, |state, _| state.search().is_open()));
    cx.simulate_input("foo");
    draw(cx);
    state.read_with(cx, |state, _| {
        assert_eq!(state.search().query(), "foo");
        assert_eq!(&*state.search().matches(), &[0..3, 4..7]);
        assert_eq!(state.text().to_string(), "foo foo", "Query input must not edit the retained document");
    });
    key(cx, &primary("g"));
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 4..7);
    key(cx, "escape");
    draw(cx);
    assert!(!state.read_with(cx, |state, _| state.search().is_open()));
    cx.simulate_input("!");
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "foo !");
}

#[gpui::test]
fn search_selects_a_matching_scalar_inside_a_combining_grapheme(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("é é", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    state.update_in(cx, |state, window, cx| {
        state.set_search_query("e", false, cx).unwrap();
        assert_eq!(state.next_search_match(window, cx), Some(4..5));
        assert_eq!(state.selected_bytes(), 4..5);
        assert_eq!(state.selection().range, 3..4);
        state.set_search_replacement("a", cx);
        assert!(state.replace_current_search_match(window, cx));
        assert_eq!(state.text().to_string(), "é á");
        state.undo(window, cx);
        assert_eq!(state.text().to_string(), "é é");
    });
}

#[cfg(feature = "syntax-rust")]
#[gpui::test]
fn syntax_analysis_applies_only_latest_revision_and_theme_changes_do_not_reparse(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("fn main() {}", window, cx));
    let state = editor(&view, cx);
    let languages = crate::syntax::LanguageRegistry::with_rust().unwrap();
    let language = languages.language("rust").unwrap();
    state.update(cx, |state, cx| state.set_language(Some(language), cx));
    cx.run_until_parked(); draw(cx);
    state.read_with(cx, |state, _| assert_eq!(state.syntax_revision(), Some(state.revision())));
    state.update_in(cx, |state, window, cx| {
        state.set_text("fn first() { let x = 1; }", window, cx);
        state.set_text("fn latest() { let value = 2; }", window, cx);
    });
    cx.run_until_parked(); draw(cx);
    let revision = state.read_with(cx, |state, _| {
        assert_eq!(state.syntax_revision(), Some(state.revision()));
        let captures = state.syntax.captures(state.revision(), 0..state.text().len());
        assert!(captures.iter().any(|capture| capture.name.starts_with("keyword")));
        state.revision()
    });
    state.update(cx, |state, cx| state.set_syntax_theme(vec![("keyword".into(), gpui::HighlightStyle {
        color: Some(gpui::red()), ..Default::default()
    })], cx));
    cx.run_until_parked(); draw(cx);
    state.read_with(cx, |state, _| {
        assert_eq!(state.syntax_revision(), Some(revision));
        assert_eq!(state.syntax_style("keyword.function").color, Some(gpui::red()));
        assert_eq!(state.text().to_string(), "fn latest() { let value = 2; }");
    });
    state.update(cx, |state, cx| state.set_language(None, cx));
    draw(cx);
    state.read_with(cx, |state, _| assert!(state.syntax_revision().is_none()));
}

#[gpui::test]
fn soft_wrap_preserves_source_bytes_and_numbers_only_source_line_heads(cx: &mut TestAppContext) {
    let text = "日本語🙂 words for native wrapping ".repeat(80);
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    state.update(cx, |state, cx| state.set_soft_wrap(true, cx));
    draw(cx);
    state.read_with(cx, |state, _| {
        let display = state.display.borrow();
        assert!(display.row_count() > 3);
        let mut previous_end = 0;
        for index in 0..display.row_count() {
            let row = display.row(index).unwrap();
            assert_eq!(row.buffer_row, 0);
            assert_eq!(row.range.bytes.start, previous_end);
            assert!(text.is_char_boundary(row.range.bytes.start));
            assert!(text.is_char_boundary(row.range.bytes.end));
            previous_end = row.range.bytes.end;
        }
        assert_eq!(previous_end, text.len());
        let layout = state.layout.borrow(); let layout = layout.as_ref().unwrap();
        assert!(layout.rows.len() <= 21, "wrapping must not shape offscreen display rows");
        assert_eq!(layout.rows.iter().filter(|row| row.number.is_some()).count(), 1);
        assert!(layout.rows.iter().all(|row| row.buffer_row == 0));
        assert_eq!(state.text().to_string(), text);
    });
}

#[gpui::test]
fn clicking_a_soft_wrap_line_end_retains_its_caret_side_and_vertical_navigation(cx: &mut TestAppContext) {
    let text = "word ".repeat(100);
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    state.update(cx, |state, cx| state.set_soft_wrap(true, cx)); draw(cx); focus(&state, cx);
    let (position, expected_byte, expected_row) = state.read_with(cx, |state, _| {
        let layout = state.layout.borrow(); let layout = layout.as_ref().unwrap();
        let row = &layout.rows[0];
        let position = row.origin + point(row.width() + px(1.), layout.line_height / 2.);
        (layout.geometry.to_window(Bounds::new(position, gpui::size(px(0.), px(0.)))).unwrap().origin,
            row.start + row.byte_len, row.row)
    });
    cx.simulate_mouse_move(position, None, gpui::Modifiers::default());
    cx.simulate_mouse_down(position, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.simulate_mouse_up(position, gpui::MouseButton::Left, gpui::Modifiers::default()); draw(cx);
    state.read_with(cx, |state, _| {
        assert_eq!(state.document.selection().head, expected_byte);
        assert_eq!(state.display.borrow().display_row_for_offset_with_bias(expected_byte, state.affinity), expected_row);
        let layout = state.layout.borrow(); let layout = layout.as_ref().unwrap();
        let bounds = layout.bounds_for_byte_range(expected_byte..expected_byte).unwrap();
        let row = layout.rows.iter().find(|row| row.row == expected_row).unwrap();
        let actual = layout.geometry.to_element(bounds.origin).unwrap();
        assert_eq!(actual.y, row.origin.y);
    });
    key(cx, "down"); draw(cx);
    state.read_with(cx, |state, _| {
        let head = state.document.selection().head;
        assert_eq!(state.display.borrow().display_row_for_offset_with_bias(head, state.affinity), expected_row + 1);
    });
    key(cx, "pagedown"); draw(cx);
    state.read_with(cx, |state, _| {
        let head = state.document.selection().head;
        assert!(state.display.borrow().display_row_for_offset_with_bias(head, state.affinity) > expected_row + 1);
        assert_eq!(state.row_for_offset(head), 0, "Page Down must move visual rows inside a single source line");
    });
}

#[gpui::test]
fn hard_tabs_use_native_fixed_advance_and_round_trip_pointer_byte_boundaries(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("a\tb", window, cx));
    let state = editor(&view, cx); draw(cx);
    cx.update(|window, cx| {
        let state = state.read(cx);
        let layout = state.layout.borrow(); let layout = layout.as_ref().unwrap();
        let row = &layout.rows[0];
        let font = window.text_system().resolve_font(&layout.text_style.font());
        let space = cx.text_system().advance(font, layout.font_size, ' ').unwrap().width;
        let stop = space * state.tab_size.width.get() as f32;
        assert!((row.x_for_byte(2) - stop).abs() < px(0.01), "tab must reach the configured native stop");
        let start = row.x_for_byte(1); let end = row.x_for_byte(2);
        assert_eq!(row.byte_for_x(start + (end - start) * 0.25), 1);
        assert_eq!(row.byte_for_x(start + (end - start) * 0.75), 2);
        assert_eq!(state.text().to_string(), "a\tb", "rendering a tab must preserve its single source byte");
    });
}

#[gpui::test]
fn nested_folding_preserves_source_and_vertical_keys_skip_hidden_buffer_rows(cx: &mut TestAppContext) {
    let text = "outer {\n inner {\n  one\n  two\n }\n}\ntail";
    let (view, cx) = cx.add_window_view(|window, cx| harness(text, window, cx));
    let state = editor(&view, cx); draw(cx); focus(&state, cx);
    state.update(cx, |state, cx| state.set_fold_ranges(vec![
        EditorFoldRange { start_line: 0, end_line: 5 },
        EditorFoldRange { start_line: 1, end_line: 4 },
    ], cx));
    state.update_in(cx, |state, window, cx| state.toggle_fold(1, window, cx)); draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.display.borrow().row_count()), 5);
    state.update_in(cx, |state, window, cx| state.toggle_fold(0, window, cx)); draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.display.borrow().row_count()), 3);
    key(cx, "down"); draw(cx);
    state.read_with(cx, |state, _| assert_eq!(state.row_for_offset(state.document.selection().head), 5));
    state.update_in(cx, |state, window, cx| state.select(crate::InputSelection { range: 0..0, reversed: false }, window, cx));
    state.update_in(cx, |state, window, cx| state.toggle_fold(0, window, cx)); draw(cx);
    state.read_with(cx, |state, _| {
        let display = state.display.borrow();
        assert!(!display.folded(0));
        assert!(display.folded(1), "opening an outer fold must retain nested folded state");
        assert_eq!(display.row_count(), 5);
        assert_eq!(state.text().to_string(), text);
    });
}

#[gpui::test]
fn decoration_collections_are_independent_and_follow_undo_redo(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("prefix suffix", window, cx));
    let state = editor(&view, cx);
    let (first, second) = state.update(cx, |state, cx| (
        state.create_decorations_collection(vec![EditorTextDecoration::new(7..13, gpui::HighlightStyle::default())], cx),
        state.create_decorations_collection(vec![EditorTextDecoration::new(0..6, gpui::HighlightStyle { font_weight: Some(gpui::FontWeight::BOLD), ..Default::default() })], cx),
    ));
    focus(&state, cx);
    native_input_handler(cx, |handler| handler.replace_text_in_range(Some(0..0), "α"));
    draw(cx);
    native_input_handler(cx, |handler| handler.replace_text_in_range(None, "🙂"));
    draw(cx);
    assert_eq!(cx.update(|_, cx| first.get_ranges(cx).unwrap()), vec![13..19]);
    key(cx, &primary("z"));
    assert_eq!(cx.update(|_, cx| first.get_ranges(cx).unwrap()), vec![7..13]);
    key(cx, &primary("shift-z"));
    assert_eq!(cx.update(|_, cx| first.get_ranges(cx).unwrap()), vec![13..19]);
    cx.update(|_, cx| second.clear(cx).unwrap());
    assert!(cx.update(|_, cx| second.get_ranges(cx).unwrap()).is_empty());
    assert_eq!(cx.update(|_, cx| first.get_ranges(cx).unwrap()), vec![13..19]);
    let orphan = cx.update(|window, cx| {
        let transient = cx.new(|cx| EditorState::new("temporary", window, cx));
        transient.update(cx, |state, cx| state.create_decorations_collection(Vec::new(), cx))
    });
    assert_eq!(cx.update(|_, cx| orphan.clear(cx)), Err(EditorAnnotationError::OwnerDropped));
}

struct DiagnosticHarness { state: Entity<EditorState> }
impl Render for DiagnosticHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.state).w(px(400.)).h(px(180.)).text_size(px(14.)).line_height(px(20.))
            .diagnostic_content(|diagnostic, _, _| gpui::div().debug_selector(|| "diagnostic-editor-content".into()).w(px(180.)).h(px(40.)).child(diagnostic.message.clone()))
    }
}

#[gpui::test]
fn diagnostics_reject_stale_revisions_and_clear_on_source_change(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| DiagnosticHarness { state: cx.new(|cx| EditorState::new("one two three", window, cx)) });
    let state = view.read_with(cx, |view, _| view.state.clone());
    state.update(cx, |state, cx| {
        state.set_diagnostics(0, vec![EditorDiagnostic::new(4..7, "Message").with_severity(EditorDiagnosticSeverity::Error)], cx).unwrap();
        assert_eq!(state.diagnostic_styles(&(0..3)).len(), 0);
        let runs = state.diagnostic_styles(&(5..8));
        assert_eq!(runs[0].0, 5..7);
        assert!(runs[0].1.underline.unwrap().wavy);
        assert_eq!(state.set_diagnostics(1, Vec::new(), cx), Err(EditorAnnotationError::StaleRevision { expected: 0, received: 1 }));
    });
    draw(cx);
    state.update_in(cx, |state, window, cx| state.set_text("changed", window, cx));
    assert!(state.read_with(cx, |state, _| state.diagnostics().is_empty()));
}

#[gpui::test]
fn diagnostic_tooltip_reuses_native_owner_and_explicit_word_anchor(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| DiagnosticHarness { state: cx.new(|cx| EditorState::new("one two three", window, cx)) });
    let state = view.read_with(cx, |view, _| view.state.clone());
    state.update(cx, |state, cx| state.set_diagnostics(0, vec![EditorDiagnostic::new(4..7, "Diagnostic message")], cx).unwrap());
    draw(cx);
    let root = state.read_with(cx, |state, _| state.scroll_handle().bounds());
    assert_eq!(root.size, gpui::size(px(400.), px(180.)));
    let word = state.update_in(cx, |state, window, cx| state.bounds_for_range(4..7, root, window, cx)).unwrap();
    // Enter a non-diagnostic part first, then move to the diagnostic without
    // leaving the native editor. The shared Tooltip must reconsider open_when.
    let empty = gpui::point(word.center().x, root.bottom() - px(10.));
    cx.simulate_mouse_move(empty, None, gpui::Modifiers::default());
    draw(cx);
    assert!(state.read_with(cx, |state, _| state.diagnostic_hover().is_none()));
    cx.simulate_mouse_move(word.center(), None, gpui::Modifiers::default());
    draw(cx);
    assert!(state.read_with(cx, |state, _| state.diagnostic_hover().is_some()));
    cx.executor().advance_clock(std::time::Duration::from_millis(650));
    cx.run_until_parked();
    draw(cx);
    let popup = cx.debug_bounds("diagnostic-editor-content").expect("diagnostic tooltip opens inside an already hovered editor");
    assert_eq!(popup.top(), word.bottom() + px(4.));
    assert_eq!(state.read_with(cx, |state, _| state.scroll_handle().bounds()), root);
    // A source revision invalidates the message and closes its native tooltip.
    state.update_in(cx, |state, window, cx| state.set_text("updated", window, cx));
    draw(cx);
    assert!(state.read_with(cx, |state, _| state.diagnostic_hover().is_none()));
    assert!(cx.debug_bounds("diagnostic-editor-content").is_none());
}

const FOLDED_SOURCE: &str = "header {\n  inside_one\n  inside_two\n}\ntail";
fn folded_source_example(cx: &mut TestAppContext) -> (Entity<EditorState>, &mut VisualTestContext) {
    let (view, visual) = cx.add_window_view(|window, cx| harness(FOLDED_SOURCE, window, cx));
    let state = editor(&view, visual); draw(visual); focus(&state, visual);
    state.update(visual, |state, cx| state.set_fold_ranges(vec![EditorFoldRange { start_line: 0, end_line: 3 }], cx));
    state.update_in(visual, |state, window, cx| state.toggle_fold(0, window, cx)); draw(visual);
    (state, visual)
}
fn select_source_byte(state: &Entity<EditorState>, byte: usize, visual: &mut VisualTestContext) {
    state.update_in(visual, |state, window, cx| {
        let offset = state.document.byte_to_utf16(byte);
        state.select(crate::InputSelection { range: offset..offset, reversed: false }, window, cx);
    });
    draw(visual);
}
#[gpui::test]
fn folded_horizontal_word_and_shift_moves_cross_the_body_as_one_visible_boundary(cx: &mut TestAppContext) {
    let (state, visual) = folded_source_example(cx);
    let (header_end, closing_start) = state.read_with(visual, |state, _| (state.line_end(0), state.document.line_start(3)));
    select_source_byte(&state, header_end, visual);
    key(visual, "right"); draw(visual);
    state.read_with(visual, |state, _| {
        assert_eq!(state.document.selection().head, closing_start);
        assert!(state.display.borrow().folded(0), "horizontal movement preserves the collapsed body");
        assert!(state.layout.borrow().as_ref().unwrap().rows.iter().any(|row| row.buffer_row == 3), "closing source line remains visible");
    });
    key(visual, "left"); draw(visual);
    assert_eq!(state.read_with(visual, |state, _| state.document.selection().head), header_end);
    let word_right = if cfg!(target_os = "macos") { "alt-right" } else { "ctrl-right" };
    let word_left = if cfg!(target_os = "macos") { "alt-left" } else { "ctrl-left" };
    key(visual, word_right); draw(visual);
    assert_eq!(state.read_with(visual, |state, _| state.document.selection().head), closing_start);
    key(visual, word_left); draw(visual);
    assert_eq!(state.read_with(visual, |state, _| state.document.selection().head), header_end);
    key(visual, "shift-right"); draw(visual);
    state.read_with(visual, |state, _| {
        assert_eq!(state.document.selection(), document::Selection { anchor: header_end, head: closing_start });
        assert!(state.display.borrow().folded(0));
        assert_eq!(state.text().to_string(), FOLDED_SOURCE);
    });
}
#[gpui::test]
fn deleting_across_a_fold_uses_the_same_visible_boundaries_as_arrow_navigation(cx: &mut TestAppContext) {
    for forward in [true, false] {
        let (state, visual) = folded_source_example(cx);
        let position = state.read_with(visual, |state, _| if forward { state.line_end(0) } else { state.document.line_start(3) });
        select_source_byte(&state, position, visual);
        key(visual, if forward { "delete" } else { "backspace" }); draw(visual);
        state.read_with(visual, |state, _| {
            assert_eq!(state.text().to_string(), "header {}\ntail");
            assert!(!state.display.borrow().folded(0), "edited source invalidates the old folding coordinates");
        });
        key(visual, &primary("z")); draw(visual);
        assert_eq!(state.read_with(visual, |state, _| state.text().to_string()), FOLDED_SOURCE);
    }
}

#[gpui::test]
fn wrapped_display_map_applies_single_edit_deltas_and_rebuilds_skipped_revisions(cx: &mut TestAppContext) {
    let text = format!("{}\ntail", "native wrap words ".repeat(60));
    let (view, visual) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, visual);
    state.update(visual, |state, cx| state.set_soft_wrap(true, cx)); draw(visual);
    let original_rows = state.read_with(visual, |state, _| state.display.borrow().row_count());
    state.update(visual, |state, cx| {
        state.document.replace(0..0, "before\n");
        state.ensure_display(cx);
        assert_eq!(state.display.borrow().row_count(), original_rows + 1);
        assert_eq!(state.display.borrow().row(original_rows).unwrap().buffer_row, 2);
        state.document.replace(0..7, "");
        state.ensure_display(cx);
        assert_eq!(state.display.borrow().row_count(), original_rows);
        assert_eq!(state.display.borrow().row(original_rows - 1).unwrap().buffer_row, 1);
        let end = state.document.text().len();
        state.document.replace(end..end, "!");
        state.document.replace(0..0, "head\n");
        // Two edits precede layout; the last delta does not describe the whole revision gap.
        state.ensure_display(cx);
        let display = state.display.borrow();
        assert_eq!(display.revision(), Some(state.revision()));
        assert_eq!(display.row_count(), original_rows + 1);
        let tail = display.row(original_rows).unwrap();
        assert_eq!(tail.buffer_row, 2);
        assert_eq!(tail.range.bytes.end, 5);
        drop(display);
        assert!(state.document.undo());
        state.ensure_display(cx);
        assert_eq!(state.display.borrow().row_count(), original_rows);
        assert_eq!(state.document.text().to_string(), format!("{text}!"));
    });
}


struct TestLanguageProvider {
    calls: std::rc::Rc<std::cell::Cell<usize>>,
}
impl EditorCompletionProvider for TestLanguageProvider {
    fn completions(&self, _: &EditorProviderRequest, _: lsp_types::CompletionContext, _: &mut Window, _: &mut gpui::App) -> gpui::Task<gpui::Result<lsp_types::CompletionResponse>> {
        self.calls.set(self.calls.get() + 1);
        gpui::Task::ready(Ok(lsp_types::CompletionResponse::Array(vec![
            lsp_types::CompletionItem { label: "skip".into(), ..Default::default() },
            lsp_types::CompletionItem {
                label: "hello".into(),
                text_edit: Some(lsp_types::CompletionTextEdit::Edit(lsp_types::TextEdit {
                    range: lsp_types::Range::new(lsp_types::Position::new(0, 0), lsp_types::Position::new(0, 3)),
                    new_text: "hello".into(),
                })),
                additional_text_edits: Some(vec![lsp_types::TextEdit {
                    range: lsp_types::Range::new(lsp_types::Position::new(1, 0), lsp_types::Position::new(1, 4)),
                    new_text: "tail".into(),
                }]),
                ..Default::default()
            },
        ])))
    }
    fn is_completion_trigger(&self, _: usize, inserted: &str, _: &gpui::App) -> bool { inserted == "." }
}
impl EditorHoverProvider for TestLanguageProvider {
    fn hover(&self, _: &EditorProviderRequest, _: &mut Window, _: &mut gpui::App) -> gpui::Task<gpui::Result<Option<lsp_types::Hover>>> {
        gpui::Task::ready(Ok(Some(lsp_types::Hover {
            contents: lsp_types::HoverContents::Scalar(lsp_types::MarkedString::String("Native documentation".into())),
            range: Some(lsp_types::Range::new(lsp_types::Position::new(0, 0), lsp_types::Position::new(0, 2))),
        })))
    }
}
impl EditorDefinitionProvider for TestLanguageProvider {
    fn definitions(&self, _: &EditorProviderRequest, _: &mut Window, _: &mut gpui::App) -> gpui::Task<gpui::Result<Vec<lsp_types::LocationLink>>> {
        use std::str::FromStr as _;
        let range = lsp_types::Range::new(lsp_types::Position::new(2, 0), lsp_types::Position::new(2, 4));
        gpui::Task::ready(Ok(vec![lsp_types::LocationLink {
            origin_selection_range: None, target_uri: lsp_types::Uri::from_str("file:///native.rs").unwrap(),
            target_range: range, target_selection_range: range,
        }]))
    }
}

#[gpui::test]
fn typed_input_requests_completion_and_enter_applies_all_edits_in_one_undo(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("he\nlast", window, cx));
    let state = editor(&view, cx);
    let calls = Rc::new(std::cell::Cell::new(0));
    state.update(cx, |state, cx| state.set_language_providers("rust", EditorLanguageProviders {
        completion: Some(Rc::new(TestLanguageProvider { calls: calls.clone() })), ..Default::default()
    }, cx));
    focus(&state, cx);
    key(cx, "end");
    cx.simulate_input(".");
    draw(cx);
    assert_eq!(calls.get(), 1);
    assert_eq!(state.read_with(cx, |state, _| state.completion_state().unwrap().items.len()), 2);
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "hello\ntail");
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 5..5);
    key(cx, &primary("z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "he.\nlast");
}

#[gpui::test]
fn provider_results_are_invalidated_by_edits_language_generation_and_readonly(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("he.\nlast", window, cx));
    let state = editor(&view, cx);
    state.update(cx, |state, cx| state.set_language_providers("rust", EditorLanguageProviders {
        completion: Some(Rc::new(TestLanguageProvider { calls: Rc::new(std::cell::Cell::new(0)) })), ..Default::default()
    }, cx));
    focus(&state, cx);
    state.update_in(cx, |state, window, cx| {
        state.request_completion(window, cx);
        state.set_provider_language("other", cx);
    });
    draw(cx);
    assert!(state.read_with(cx, |state, _| state.completion_state().is_none()));
    state.update_in(cx, |state, window, cx| state.request_completion(window, cx));
    cx.run_until_parked();
    draw(cx);
    let facts = state.update_in(cx, |state, window, _| format!("focused={} failure={:?}",
        state.focus.is_focused(window), state.provider_failure()));
    assert!(state.read_with(cx, |state, _| state.completion_state().is_some()), "Provider completion state: {facts}");
    state.update_in(cx, |state, window, cx| state.set_text("changed", window, cx));
    assert!(state.read_with(cx, |state, _| state.completion_state().is_none()));
    state.update_in(cx, |state, window, cx| {
        state.set_read_only(true, window, cx);
        state.request_completion(window, cx);
        assert_eq!(state.accept_completion(window, cx).unwrap(), false);
    });
    draw(cx);
    assert!(state.read_with(cx, |state, _| state.completion_state().is_none()));
}

#[gpui::test]
fn mouse_hover_and_f12_use_provider_results_without_opening_files_in_the_primitive(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("he.\nlast", window, cx));
    let state = editor(&view, cx);
    let provider = Rc::new(TestLanguageProvider { calls: Rc::new(std::cell::Cell::new(0)) });
    state.update(cx, |state, cx| state.set_language_providers("rust", EditorLanguageProviders {
        hover: Some(provider.clone()), definition: Some(provider), ..Default::default()
    }, cx));
    let events = Rc::new(std::cell::RefCell::new(Vec::new()));
    let collected = events.clone();
    let _subscription = cx.update(|_, cx| cx.subscribe(&state, move |_, event: &EditorEvent, _| {
        if let EditorEvent::Provider(event) = event { collected.borrow_mut().push(event.clone()); }
    }));
    focus(&state, cx);
    let position = state.read_with(cx, |state, _| {
        let layout = state.layout.borrow();
        let layout = layout.as_ref().unwrap();
        layout.geometry.to_window(gpui::Bounds::new(layout.rows[0].origin + point(px(2.), px(8.)), gpui::size(px(1.), px(1.)))).unwrap().origin
    });
    cx.simulate_mouse_move(position, None, gpui::Modifiers::default());
    draw(cx);
    cx.executor().advance_clock(std::time::Duration::from_millis(150));
    draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.hover_state().unwrap().range.clone()), 0..2);
    key(cx, "f12");
    draw(cx);
    assert!(events.borrow().iter().any(|event| matches!(event, EditorProviderEvent::Definitions(locations) if locations.len() == 1 && locations[0].target_uri.as_str() == "file:///native.rs")));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "he.\nlast");
}


struct TestAnalysisProvider { calls: Rc<std::cell::Cell<usize>> }
impl EditorCodeActionProvider for TestAnalysisProvider {
    fn resolve_code_action(&self, _: &EditorProviderRequest, action: &protocol::CodeAction, _: &mut Window, _: &mut App) -> Task<gpui::Result<protocol::CodeAction>> { Task::ready(Ok(action.clone())) }
    fn id(&self) -> SharedString { "native-test".into() }
    fn code_actions(&self, request: &EditorProviderRequest, _: Range<usize>, _: &mut Window, _: &mut App) -> Task<gpui::Result<Vec<protocol::CodeAction>>> {
        self.calls.set(self.calls.get() + 1);
        let range = protocol::Range::new(protocol::Position::new(0, 0), protocol::Position::new(0, 3));
        let changes = [(request.uri.clone().unwrap(), vec![protocol::TextEdit { range, new_text: "new".into() }])].into_iter().collect();
        Task::ready(Ok(vec![protocol::CodeAction { title: "Rename local".into(), edit: Some(protocol::WorkspaceEdit { changes: Some(changes), ..Default::default() }), ..Default::default() }]))
    }
}
impl EditorSemanticTokensProvider for TestAnalysisProvider {
    fn legend(&self) -> protocol::SemanticTokensLegend { protocol::SemanticTokensLegend { token_types: vec![protocol::SemanticTokenType::VARIABLE], token_modifiers: vec![] } }
    fn semantic_tokens(&self, _: &EditorProviderRequest, _: Range<usize>, _: &mut Window, _: &mut App) -> Task<gpui::Result<protocol::SemanticTokens>> {
        self.calls.set(self.calls.get() + 1);
        Task::ready(Ok(protocol::SemanticTokens { result_id: None, data: vec![protocol::SemanticToken { delta_line: 0, delta_start: 0, length: 3, token_type: 0, token_modifiers_bitset: 0 }] }))
    }
}
impl EditorDocumentColorsProvider for TestAnalysisProvider {
    fn document_colors(&self, _: &EditorProviderRequest, _: &mut Window, _: &mut App) -> Task<gpui::Result<Vec<protocol::ColorInformation>>> {
        self.calls.set(self.calls.get() + 1);
        Task::ready(Ok(vec![protocol::ColorInformation { range: protocol::Range::new(protocol::Position::new(0, 0), protocol::Position::new(0, 3)), color: protocol::Color { red: 1., green: 0., blue: 0., alpha: 1. } }]))
    }
}
#[gpui::test]
fn code_action_key_applies_local_workspace_edit_and_undoes_once(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("old", window, cx));
    let state = editor(&view, cx);
    let calls = Rc::new(std::cell::Cell::new(0));
    state.update(cx, |state, cx| {
        state.set_document_uri(Some("file:///native.rs".parse().unwrap()), cx);
        state.set_language_providers("rust", EditorLanguageProviders { code_actions: vec![Rc::new(TestAnalysisProvider { calls: calls.clone() })], ..Default::default() }, cx);
    });
    focus(&state, cx);
    key(cx, "alt-enter"); draw(cx);
    assert_eq!(calls.get(), 1);
    assert_eq!(state.read_with(cx, |state, _| state.code_action_state().unwrap().items[0].provider.clone()).as_ref(), "native-test");
    key(cx, "enter"); draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "new");
    key(cx, &primary("z"));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "old");
    state.update_in(cx, |state, window, cx| state.set_read_only(true, window, cx));
    key(cx, "alt-enter"); draw(cx);
    assert_eq!(calls.get(), 1);
}
#[gpui::test]
fn provider_analysis_caches_results_until_document_or_generation_changes(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("old", window, cx));
    let state = editor(&view, cx);
    let calls = Rc::new(std::cell::Cell::new(0));
    let provider = Rc::new(TestAnalysisProvider { calls: calls.clone() });
    state.update(cx, |state, cx| state.set_language_providers("rust", EditorLanguageProviders { semantic_tokens: Some(provider.clone()), document_colors: Some(provider), ..Default::default() }, cx));
    draw(cx); cx.executor().advance_clock(std::time::Duration::from_millis(100)); draw(cx);
    assert_eq!(calls.get(), 2);
    assert_eq!(state.read_with(cx, |state, _| state.semantic_tokens()[0].range.clone()), 0..3);
    assert_eq!(state.read_with(cx, |state, _| state.document_colors()[0].range.clone()), 0..3);
    draw(cx); draw(cx);
    assert_eq!(calls.get(), 2, "Painting must reuse language-service caches");
    state.update(cx, |state, cx| state.set_provider_language("other", cx));
    assert!(state.read_with(cx, |state, _| state.semantic_tokens().is_empty()));
    draw(cx); cx.executor().advance_clock(std::time::Duration::from_millis(100)); draw(cx);
    assert_eq!(calls.get(), 4);
}

struct LargeCompletion;
impl EditorCompletionProvider for LargeCompletion {
    fn completions(&self, _: &EditorProviderRequest, _: protocol::CompletionContext, _: &mut Window, _: &mut App) -> Task<gpui::Result<protocol::CompletionResponse>> {
        Task::ready(Ok(protocol::CompletionResponse::Array((0..10_000).map(|index| protocol::CompletionItem { label: format!("item{index}"), ..Default::default() }).collect())))
    }
    fn is_completion_trigger(&self, _: usize, _: &str, _: &App) -> bool { false }
}
struct VirtualCompletionHarness { editor: Entity<EditorState>, rows: Rc<std::cell::Cell<usize>> }
impl Render for VirtualCompletionHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows.clone();
        Editor::new(&self.editor).w(px(600.)).h(px(400.))
            .completion_style(|_, _| { let mut style = StyleRefinement::default(); style.size.width = Some(px(240.).into()); style })
            .completion_content(move |item, _, _, _| { rows.set(rows.get() + 1); assert!(rows.get() < 100, "Completion layout repeatedly regenerated visible rows: {}", rows.get()); div().w(px(220.)).h(px(24.)).child(item.label.clone()) })
    }
}
#[gpui::test]
fn completion_creates_only_visible_rows_and_reveals_last_item_without_eager_build(cx: &mut TestAppContext) {
    let rows = Rc::new(std::cell::Cell::new(0));
    let (view, cx) = cx.add_window_view(|window, cx| VirtualCompletionHarness { editor: cx.new(|cx| EditorState::new("", window, cx)), rows: rows.clone() });
    let state = view.read_with(cx, |view, _| view.editor.clone());
    state.update(cx, |state, cx| state.set_language_providers("test", EditorLanguageProviders { completion: Some(Rc::new(LargeCompletion)), ..Default::default() }, cx));
    focus(&state, cx); key(cx, "ctrl-space"); draw(cx);
    assert!(rows.get() < 100, "10000 completions must not build all contents: {}", rows.get());
    rows.set(0); key(cx, "up"); draw(cx);
    assert_eq!(state.read_with(cx, |state, _| state.completion_state().unwrap().selected), 9999);
    assert!(rows.get() < 100, "Logical reveal must not build preceding rows: {}", rows.get());
    key(cx, "enter");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "item9999");
}


#[gpui::test]
fn whitespace_and_indent_affordances_use_visible_rows_and_runtime_settings(cx: &mut TestAppContext) {
    let text = format!("    a b\n\tc\n\nplain\n{}", "tail\n".repeat(1000));
    let (view, cx) = cx.add_window_view(|window, cx| harness(&text, window, cx));
    let state = editor(&view, cx);
    draw(cx);
    let counts = |state: &mut EditorState, window: &mut Window, _: &mut Context<EditorState>| {
        let layout = state.layout.borrow();
        affordances::layout_affordances(state, layout.as_ref().unwrap(), window).counts()
    };
    assert_eq!(state.update_in(cx, counts), (0, 0, 3));
    state.update_in(cx, |state, window, cx| state.set_show_whitespaces(true, window, cx));
    draw(cx);
    assert_eq!(state.update_in(cx, counts), (5, 1, 3));
    state.update_in(cx, |state, window, cx| state.set_indent_guides(false, window, cx));
    draw(cx);
    assert_eq!(state.update_in(cx, counts), (5, 1, 0));
    assert!(state.read_with(cx, |state, _| state.layout.borrow().as_ref().unwrap().rows.len()) <= 21);
}

fn press_editor_context_menu(cx: &mut VisualTestContext, position: Point<Pixels>) {
    cx.simulate_mouse_down(position, MouseButton::Right, gpui::Modifiers::default());
    cx.simulate_mouse_up(position, MouseButton::Right, gpui::Modifiers::default());
    draw(cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    draw(cx);
}
fn finish_editor_menu_action(cx: &mut VisualTestContext) {
    draw(cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    draw(cx);
}

#[gpui::test]
fn native_context_menu_preserves_selection_and_dispatches_copy_and_cut_to_editor(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("copy me", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    state.update_in(cx, |state, window, cx| state.select(crate::InputSelection { range: 0..4, reversed: false }, window, cx));
    draw(cx);
    let word = state.update_in(cx, |state, window, cx| state.bounds_for_range(1..2, Bounds::default(), window, cx)).unwrap();
    press_editor_context_menu(cx, word.center());
    assert!(state.read_with(cx, |state, _| state.context_menu_open));
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), 0..4);
    // Pointer opening has no active row. Disabled Undo and Redo remain focusable.
    for _ in 0..4 { key(cx, "down"); }
    key(cx, "enter");
    finish_editor_menu_action(cx);
    assert!(!state.read_with(cx, |state, _| state.context_menu_open));
    assert_eq!(cx.update(|_, cx| cx.read_from_clipboard().unwrap().text().unwrap()), "copy");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "copy me");
    assert_eq!(view.read_with(cx, |view, _| view.ancestor_commands), 0);
    press_editor_context_menu(cx, word.center());
    for _ in 0..3 { key(cx, "down"); }
    key(cx, "enter");
    finish_editor_menu_action(cx);
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), " me");
    assert!(state.read_with(cx, |state, _| state.context_menu_capabilities().undo));
}

#[gpui::test]
fn readonly_and_disabled_editor_context_commands_follow_native_capabilities(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("copy me", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    state.update_in(cx, |state, window, cx| {
        state.select(crate::InputSelection { range: 0..4, reversed: false }, window, cx);
        state.set_read_only(true, window, cx);
    });
    draw(cx);
    let capabilities = state.read_with(cx, |state, _| state.context_menu_capabilities());
    assert!(capabilities.copy && capabilities.select_all);
    assert!(!capabilities.cut && !capabilities.paste && !capabilities.undo && !capabilities.redo);
    let word = state.update_in(cx, |state, window, cx| state.bounds_for_range(1..2, Bounds::default(), window, cx)).unwrap();
    press_editor_context_menu(cx, word.center());
    // Disabled commands remain focusable but do not invoke or close the menu.
    key(cx, "down");
    key(cx, "enter");
    assert!(state.read_with(cx, |state, _| state.context_menu_open));
    assert!(cx.update(|_, cx| cx.read_from_clipboard().is_none()));
    for _ in 0..3 { key(cx, "down"); }
    key(cx, "enter");
    finish_editor_menu_action(cx);
    assert_eq!(cx.update(|_, cx| cx.read_from_clipboard().unwrap().text().unwrap()), "copy");
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "copy me");
    state.update_in(cx, |state, window, cx| state.set_disabled(true, window, cx));
    draw(cx);
    press_editor_context_menu(cx, word.center());
    assert!(!state.read_with(cx, |state, _| state.context_menu_open));
    state.update(cx, |state, cx| state.set_context_menu_enabled(false, cx));
    assert!(!state.read_with(cx, |state, _| state.context_menu_enabled()));
}

#[cfg(feature="syntax-rust")]
fn injected_registry_pair() -> (std::sync::Arc<crate::syntax::LanguageRegistry>, std::sync::Arc<crate::syntax::LanguageRegistry>) {
    use crate::syntax::{LanguageRegistry,SyntaxLanguage};
    let mut first=LanguageRegistry::default();
    first.register(SyntaxLanguage::with_queries("host",tree_sitter_rust::LANGUAGE.into(),"",
        "((source_file) @injection.content (#set! injection.language \"embedded\") (#set! injection.include-children))", "").unwrap(),&[]);
    first.register(SyntaxLanguage::new("embedded",tree_sitter_rust::LANGUAGE.into(),"(integer_literal) @number").unwrap(),&[]);
    let mut second=first.clone();
    second.register(SyntaxLanguage::new("embedded",tree_sitter_rust::LANGUAGE.into(),"(integer_literal) @string").unwrap(),&[]);
    (std::sync::Arc::new(first),std::sync::Arc::new(second))
}
#[cfg(feature="syntax-rust")]
#[gpui::test]
fn registry_language_selection_is_atomic_and_single_grammar_api_remains_compatible(cx: &mut TestAppContext) {
    let (view,cx)=cx.add_window_view(|window,cx|harness("42;",window,cx));
    let state=editor(&view,cx);let (registry,_)=injected_registry_pair();
    let language=registry.language("host").unwrap();
    state.update(cx,|state,cx|state.set_language_with_registry(registry.clone(),"host",cx).unwrap());
    cx.run_until_parked();draw(cx);
    state.update(cx,|state,cx|{
        assert_eq!(state.syntax_revision(),Some(state.revision()));
        let captures=state.syntax.captures(state.revision(),0..state.text().len());
        assert!(captures.iter().any(|capture|capture.name.as_ref()=="number"));
        assert!(matches!(state.set_language_with_registry(registry.clone(),"not-registered",cx),Err(crate::syntax::SyntaxError::UnknownLanguage(_))));
        assert_eq!(state.syntax_revision(),Some(state.revision()));
        assert_eq!(*captures,*state.syntax.captures(state.revision(),0..state.text().len()));
        state.set_language(Some(language),cx);
    });
    cx.run_until_parked();draw(cx);
    state.read_with(cx,|state,_|{
        assert_eq!(state.syntax_revision(),Some(state.revision()));
        assert!(state.syntax.captures(state.revision(),0..state.text().len()).is_empty(),"single-language API must not retain another registry's injection language");
    });
    state.update(cx,|state,cx|state.set_language(None,cx));draw(cx);
    assert!(state.read_with(cx,|state,_|state.syntax_revision()).is_none());
}
#[cfg(feature="syntax-rust")]
#[gpui::test]
fn registry_replacement_rejects_old_results_even_when_root_grammar_and_revision_match(cx: &mut TestAppContext) {
    let (view,cx)=cx.add_window_view(|window,cx|harness("42;",window,cx));
    let state=editor(&view,cx);let (first,second)=injected_registry_pair();
    assert!(std::sync::Arc::ptr_eq(&first.language("host").unwrap(),&second.language("host").unwrap()));
    state.update(cx,|state,cx|{
        state.set_language_with_registry(first,"host",cx).unwrap();
        state.set_language_with_registry(second,"host",cx).unwrap();
    });
    cx.run_until_parked();draw(cx);
    state.read_with(cx,|state,_|{
        assert_eq!(state.syntax_revision(),Some(state.revision()));
        let captures=state.syntax.captures(state.revision(),0..state.text().len());
        assert!(captures.iter().any(|capture|capture.name.as_ref()=="string"));
        assert!(!captures.iter().any(|capture|capture.name.as_ref()=="number"));
    });
}

#[gpui::test]
fn context_menu_outside_selection_places_native_caret_before_opening(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| harness("copy me", window, cx));
    let state = editor(&view, cx);
    focus(&state, cx);
    state.update_in(cx, |state, window, cx| state.select(crate::InputSelection { range: 0..4, reversed: false }, window, cx));
    draw(cx);
    let word = state.update_in(cx, |state, window, cx| state.bounds_for_range(5..6, Bounds::default(), window, cx)).unwrap();
    let expected = state.read_with(cx, |state, _| state.layout.borrow().as_ref().unwrap().byte_offset_for_position(word.center()).unwrap());
    press_editor_context_menu(cx, word.center());
    assert!(state.read_with(cx, |state, _| state.context_menu_open));
    assert_eq!(state.read_with(cx, |state, _| state.selection().range), expected..expected);
    key(cx, "escape");
    finish_editor_menu_action(cx);
    assert!(!state.read_with(cx, |state, _| state.context_menu_open));
    assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "copy me");
    cx.update(|window, cx| assert!(state.read(cx).focus.is_focused(window)));
}

struct IntrinsicEditorFixture {
    editor: Entity<EditorState>,
    observed: Rc<std::cell::Cell<bool>>,
}
impl Render for IntrinsicEditorFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let state=self.editor.clone();
        let observed=self.observed.clone();
        gpui::canvas(move |_,window,cx|{
            if observed.get() { return; }
            for width in [gpui::AvailableSpace::MinContent,gpui::AvailableSpace::MaxContent] {
                let mut element=NativeTextElement::new(state.clone(),EditorAppearance::default()).into_any_element();
                element.layout_as_root(gpui::size(width,gpui::AvailableSpace::MinContent),window,cx);
                assert_eq!(state.read(cx).display.borrow().revision(),None,
                    "An intrinsic probe must not construct a provisional soft-wrap projection");
            }
            let mut element=NativeTextElement::new(state.clone(),EditorAppearance::default()).into_any_element();
            element.layout_as_root(gpui::size(gpui::AvailableSpace::Definite(px(600.)),gpui::AvailableSpace::Definite(px(400.))),window,cx);
            let projection={
                let state=state.read(cx);let display=state.display.borrow();
                assert_eq!(display.revision(),Some(state.revision()));
                (display.row_count(),display.row(0).unwrap().range.bytes.clone(),display.revision())
            };
            for width in [gpui::AvailableSpace::MinContent,gpui::AvailableSpace::MaxContent,gpui::AvailableSpace::MinContent] {
                let mut element=NativeTextElement::new(state.clone(),EditorAppearance::default()).into_any_element();
                element.layout_as_root(gpui::size(width,gpui::AvailableSpace::MinContent),window,cx);
                let state=state.read(cx);let display=state.display.borrow();
                assert_eq!((display.row_count(),display.row(0).unwrap().range.bytes.clone(),display.revision()),projection);
            }
            observed.set(true);
        },|_,_,_,_|{}).size_full()
    }
}
#[gpui::test]
fn intrinsic_soft_wrap_queries_leave_cold_and_measured_document_projection_unchanged(cx: &mut TestAppContext) {
    let source="one two three four five six seven eight nine ten\n".repeat(1_000);
    let observed=Rc::new(std::cell::Cell::new(false));
    let captured=observed.clone();
    let (_,cx)=cx.add_window_view(|window,cx|IntrinsicEditorFixture {
        editor:cx.new(|cx|EditorState::new(&source,window,cx)),observed:captured,
    });
    draw(cx);
    assert!(observed.get(),"The cold/definite/warm measurements must execute in GPUI prepaint");
}
struct DefaultWrappedEditorFixture { editor: Entity<EditorState> }
impl Render for DefaultWrappedEditorFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.editor).w(px(600.)).h(px(400.)).text_size(px(14.)).line_height(px(20.))
    }
}
#[gpui::test]
fn default_soft_wrapped_large_editor_keeps_projection_and_visible_rows_across_interactions(cx: &mut TestAppContext) {
    let source="one two three four five six seven eight nine ten\n".repeat(100_000);
    let (view,cx)=cx.add_window_view(|window,cx|DefaultWrappedEditorFixture {editor:cx.new(|cx|EditorState::new(&source,window,cx))});
    let state=view.read_with(cx,|view,_|view.editor.clone());
    draw(cx);
    let projection=state.read_with(cx,|state,_|{
        assert!(state.soft_wrap,"The production default must be exercised");
        let display=state.display.borrow();assert_eq!(display.revision(),Some(state.revision()));
        assert!(state.layout.borrow().as_ref().unwrap().rows.len()<100);
        (display.row_count(),display.row(0).unwrap().range.bytes.clone())
    });
    for position in [point(px(120.),px(25.)),point(px(160.),px(45.)),point(px(200.),px(65.))] {
        cx.simulate_click(position,gpui::Modifiers::default());draw(cx);
        view.update(cx,|_,cx|cx.notify());draw(cx);
        state.read_with(cx,|state,_|{
            let display=state.display.borrow();assert_eq!((display.row_count(),display.row(0).unwrap().range.bytes.clone()),projection);
            assert!(state.layout.borrow().as_ref().unwrap().rows.len()<100);
        });
    }
}

struct FoldPointerFixture { editor: Entity<EditorState> }
impl Render for FoldPointerFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.editor).w(px(600.)).h(px(300.))
            .text_size(px(14.)).line_height(px(20.))
            .fold_indicator(|state, _, _| div()
                .debug_selector(move || format!("native-fold-control-{}", state.source_row))
                .child(if state.folded { ">" } else { "v" }).into_any_element())
    }
}
#[gpui::test]
fn native_fold_indicator_click_precedes_document_selection(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| FoldPointerFixture {
        editor: cx.new(|cx| EditorState::new(FOLDED_SOURCE, window, cx)),
    });
    let state = view.read_with(cx, |view, _| view.editor.clone());
    state.update(cx, |state, cx| state.set_fold_ranges(vec![EditorFoldRange { start_line: 0, end_line: 3 }], cx));
    focus(&state, cx);
    let control = cx.debug_bounds("native-fold-control-0").expect("Reference fold indicator is visible");
    cx.simulate_click(control.center(), gpui::Modifiers::default()); draw(cx);
    state.read_with(cx, |state, _| {
        assert!(state.display.borrow().folded(0), "The fold indicator owns its click before the text selection handler");
        assert_eq!(state.display.borrow().row_count(), 3);
        assert_eq!(state.text().to_string(), FOLDED_SOURCE);
    });
    let control = cx.debug_bounds("native-fold-control-0").unwrap();
    cx.simulate_click(control.center(), gpui::Modifiers::default()); draw(cx);
    assert!(!state.read_with(cx, |state, _| state.display.borrow().folded(0)));
}
