use super::*;
use super::EditorCore as Document;
use unicode_segmentation::UnicodeSegmentation;

#[test]
fn source_read_projection_shares_metadata_without_copying_history() {
    let mut core = EditorCore::new("");
    core.insert_text_utf16(None, "e\u{301}🙂\nnext");
    let snapshot = core.snapshot().for_view(Selection { anchor: 1, head: 3 }, Some(0..7)).unwrap();
    assert!(snapshot.can_undo());
    let projection = EditorCore::read_projection(&snapshot);
    assert_eq!(projection.selection(), Selection { anchor: 1, head: 3 });
    assert_eq!(projection.marked(), Some(0..7));
    assert_eq!(projection.line_count(), core.line_count());
    assert_eq!(projection.line_text(1), "next");
    assert_eq!(projection.rebuilt_rows, 0);
    assert!(projection.undo.is_empty());
    assert!(projection.redo.is_empty());
    assert!(projection.composition.is_none());
    core.replace(0..1, "x");
    assert_eq!(snapshot.text().to_string(), "e\u{301}🙂\nnext");
}

#[test]
fn view_snapshots_reject_invalid_scalar_positions_without_changing_the_owner() {
    let core = EditorCore::new("🙂");
    let snapshot = core.snapshot();
    assert!(snapshot.for_view(Selection { anchor: 1, head: 4 }, None).is_err());
    assert!(snapshot.for_view(Selection::default(), Some(0..2)).is_err());
    assert_eq!(core.selection(), Selection::default());
    assert_eq!(core.marked(), None);
    assert_eq!(core.revision(), 0);
}

#[test]
fn composition_batches_keep_one_history_identity_and_restore_all_source_edits() {
    let mut core = EditorCore::new("**a** &amp;");
    core.set_selection(Selection { anchor: 2, head: 3 });
    core.apply_composition_transaction(&EditorTransaction {
        revision: 0, edits: vec![TextEdit { range: 2..3, text: "に".into() },
            TextEdit { range: 6..11, text: "&".into() }],
        selection: Some(Selection { anchor: 5, head: 5 }),
    }, 2..5).unwrap();
    let id = core.history_state().composition.unwrap();
    assert_eq!(core.text().to_string(), "**に** &");
    assert_eq!(core.last_edits().len(), 2);
    core.apply_composition_transaction(&EditorTransaction {
        revision: core.revision(), edits: vec![TextEdit { range: 2..5, text: "日本".into() }],
        selection: Some(Selection { anchor: 8, head: 8 }),
    }, 2..8).unwrap();
    assert_eq!(core.history_state().composition, Some(id));
    core.commit_composition();
    assert_eq!(core.history_state().undo, vec![id]);
    core.undo();
    assert_eq!(core.text().to_string(), "**a** &amp;");
    assert_eq!(core.selection(), Selection { anchor: 2, head: 3 });
    assert!(!core.can_undo());
    core.redo();
    assert_eq!(core.text().to_string(), "**日本** &");
}

#[test]
fn invalid_composition_batch_preserves_pending_text_selection_and_history() {
    let mut core = EditorCore::new("🙂");
    core.compose_utf16(Some(0..2), "漢", Some(1..1));
    let history = core.history_state();
    let snapshot = core.snapshot();
    assert!(core.apply_composition_transaction(&EditorTransaction {
        revision: core.revision(), edits: vec![TextEdit { range: 0..3, text: "🙂".into() }],
        selection: None,
    }, 1..2).is_err());
    assert_eq!(core.text().to_string(), snapshot.text().to_string());
    assert_eq!(core.marked(), snapshot.marked());
    assert_eq!(core.selection(), snapshot.selection());
    assert_eq!(core.history_state(), history);
}

#[test]
fn history_identity_survives_merge_undo_redo_and_discards_branches() {
    let mut core = EditorCore::new("");
    assert!(core.history_state().undo.is_empty());
    core.insert_text_utf16(None, "a");
    let first = core.history_state().undo[0];
    core.insert_text_utf16(None, "b");
    assert_eq!(core.history_state().undo, vec![first]);
    core.replace(2..2, "!");
    let second = core.history_state().undo[1];
    assert_ne!(first, second);
    assert!(core.undo());
    assert_eq!(core.history_state().redo, vec![second]);
    assert!(core.redo());
    assert_eq!(core.history_state().undo, vec![first, second]);
    core.undo();
    core.replace(2..2, "?");
    let branch = core.history_state();
    assert!(branch.redo.is_empty());
    assert_ne!(branch.undo[1], second);
}

#[test]
fn history_identity_tracks_pending_composition_and_retention() {
    let mut core = EditorCore::new("");
    core.compose_utf16(None, "に", None);
    let id = core.history_state().composition.unwrap();
    core.compose_utf16(None, "日本", None);
    assert_eq!(core.history_state().composition, Some(id));
    core.commit_composition();
    assert_eq!(core.history_state().undo, vec![id]);
    assert_eq!(core.history_state().composition, None);
    core.undo();
    assert_eq!(core.history_state().redo, vec![id]);
    for _ in 0..=HISTORY_LIMIT { core.replace(0..0, "x"); }
    let state = core.history_state();
    assert_eq!(state.undo.len(), HISTORY_LIMIT);
    assert!(!state.undo.contains(&id));
    assert!(state.redo.is_empty());
}

#[test]
fn transaction_batch_preserves_original_coordinates_and_one_history_entry() {
    let mut core = EditorCore::new("one\n日本\nthree");
    core.set_selection(Selection { anchor: 4, head: 10 });
    let change = core.apply_transaction(&EditorTransaction {
        revision: 0,
        edits: vec![TextEdit { range: 0..3, text: "first".into() },
            TextEdit { range: 11..16, text: "last".into() }],
        selection: Some(Selection { anchor: 6, head: 12 }),
    }).unwrap();
    assert_eq!(core.text().to_string(), "first\n日本\nlast");
    assert_eq!(core.selection(), Selection { anchor: 6, head: 12 });
    assert_eq!(change.edits.len(), 2);
    assert_eq!(change.before_revision, 0);
    assert_eq!(change.snapshot.text().to_string(), "first\n日本\nlast");
    assert!(core.undo());
    assert_eq!(core.text().to_string(), "one\n日本\nthree");
    assert_eq!(core.selection(), Selection { anchor: 4, head: 10 });
    assert!(!core.can_undo());
    assert!(core.redo());
    assert_eq!(core.selection(), Selection { anchor: 6, head: 12 });
    assert_eq!(change.snapshot.revision(), 2);
    assert_eq!(change.snapshot.text().to_string(), "first\n日本\nlast");
}

#[test]
fn invalid_transactions_leave_text_selection_composition_and_history_unchanged() {
    let mut core = EditorCore::new("a🙂z");
    for transaction in [
        EditorTransaction { revision: 1, edits: Vec::new(), selection: None },
        EditorTransaction { revision: 0, edits: vec![TextEdit { range: 2..3, text: "x".into() }], selection: None },
        EditorTransaction { revision: 0, edits: vec![TextEdit { range: 0..1, text: "ok".into() }, TextEdit { range: 5..9, text: "bad".into() }], selection: None },
        EditorTransaction { revision: 0, edits: vec![TextEdit { range: 1..5, text: "x".into() }, TextEdit { range: 0..1, text: "y".into() }], selection: None },
        EditorTransaction { revision: 0, edits: vec![TextEdit { range: 0..1, text: "🙂".into() }], selection: Some(Selection { anchor: 1, head: 1 }) },
    ] {
        assert!(core.apply_transaction(&transaction).is_err(), "{transaction:?}");
        assert_eq!(core.text().to_string(), "a🙂z");
        assert_eq!(core.revision(), 0);
        assert_eq!(core.selection(), Selection::default());
        assert_eq!(core.marked(), None);
        assert!(!core.can_undo());
    }
    core.compose_utf16(Some(1..3), "漢", Some(1..1));
    let snapshot = core.snapshot();
    assert!(matches!(core.apply_transaction(&EditorTransaction {
        revision: core.revision(), edits: Vec::new(), selection: None,
    }), Err(EditorTransactionError::CompositionActive { .. })));
    assert_eq!(core.marked(), snapshot.marked());
    assert_eq!(core.selection(), snapshot.selection());
    core.commit_composition();
    core.undo();
    assert_eq!(core.text().to_string(), "a🙂z");
}

#[test]
fn selection_only_and_empty_transactions_do_not_add_history_or_repeat_spans() {
    let mut core = EditorCore::new("");
    core.insert_text_utf16(None, "a");
    let empty = core.apply_transaction(&EditorTransaction {
        revision: core.revision(), edits: Vec::new(), selection: None,
    }).unwrap();
    assert!(empty.edits.is_empty());
    core.insert_text_utf16(None, "b");
    let selected = core.apply_transaction(&EditorTransaction {
        revision: core.revision(), edits: Vec::new(), selection: Some(Selection { anchor: 0, head: 1 }),
    }).unwrap();
    assert!(selected.edits.is_empty());
    assert_eq!(core.revision(), 2);
    assert!(core.undo());
    assert_eq!(core.text().to_string(), "");
    assert!(!core.can_undo());
}

#[test]
fn core_native_input_keeps_utf16_composition_and_snapshot_independent_of_views() {
    let mut core = EditorCore::new("A🙂Z");
    core.set_selection(Selection { anchor: 1, head: 5 });
    let initial = core.snapshot();
    core.compose_utf16(None, "é🙂", Some(1..3));
    assert_eq!(core.marked(), Some(1..7));
    assert_eq!(core.selection(), Selection { anchor: 3, head: 7 });
    core.compose_utf16(None, "漢", Some(1..1));
    let start = core.insert_text_utf16(None, "漢字");
    assert_eq!(start, 1);
    assert_eq!(core.text().to_string(), "A漢字Z");
    assert_eq!(core.marked(), None);
    assert!(core.undo());
    assert_eq!(core.text().to_string(), initial.text().to_string());
    assert_eq!(core.selection(), initial.selection());
    assert!(!core.can_undo());
}

fn assert_document(document: &Document, expected: &str) {
    assert_eq!(document.text().to_string(), expected);
    let rows: Vec<_> = expected.split('\n').collect();
    assert_eq!(document.line_count(), rows.len());
    let mut offset = 0;
    let mut longest = 0;
    let mut longest_bytes = 0;
    for (row, text) in rows.iter().enumerate() {
        let content = if row + 1 < rows.len() {
            text.strip_suffix('\r').unwrap_or(text)
        } else {
            text
        };
        assert_eq!(document.line_start(row), offset, "row {row}: {expected:?}");
        assert_eq!(document.line_text(row), content, "row {row}: {expected:?}");
        if content.len() > longest_bytes {
            longest = row;
            longest_bytes = content.len();
        }
        offset += text.len() + 1;
    }
    assert_eq!(document.longest_row(), longest, "{expected:?}");
    assert_eq!(document.line_start(rows.len() + 1), expected.len());
    assert_eq!(document.line_text(rows.len() + 1), "");
}

#[test]
fn lf_crlf_empty_and_terminal_rows_preserve_source_bytes() {
    for text in ["", "\n", "\r\n", "a\r\nb\n", "a\rb", "a\r", "é\nlongest\n尾"] {
        assert_document(&Document::new(text), text);
    }
}

#[test]
fn utf16_conversion_respects_surrogates_and_clamps_external_offsets() {
    let document = Document::new("a🍣é\r\n尾");
    for (byte, utf16) in [(0, 0), (1, 1), (5, 3), (7, 4), (8, 5), (9, 6), (12, 7)] {
        assert_eq!(document.byte_to_utf16(byte), utf16);
        assert_eq!(document.utf16_to_byte(utf16), byte);
    }
    assert_eq!(document.byte_to_utf16(3), 1);
    assert_eq!(document.utf16_to_byte(2), 1);
    assert_eq!(document.byte_to_utf16(usize::MAX), 7);
    assert_eq!(document.utf16_to_byte(usize::MAX), 12);
}

#[test]
fn grapheme_navigation_and_selection_cross_rope_chunks() {
    let text = format!("{}{}{}", "a".repeat(2_000), "🇯🇵👨‍👩‍👧‍👦e\u{301}\r\n".repeat(300), "尾");
    let mut document = Document::new(&text);
    let mut boundaries: Vec<_> = text.grapheme_indices(true).map(|(offset, _)| offset).collect();
    boundaries.push(text.len());
    for pair in boundaries.windows(2) {
        assert_eq!(document.next_grapheme(pair[0]), pair[1]);
        assert_eq!(document.previous_grapheme(pair[1]), pair[0]);
        for offset in pair[0]..pair[1] {
            document.set_selection(Selection { anchor: offset, head: offset });
            assert_eq!(document.selection().head, pair[0], "byte {offset}");
        }
    }
    assert_eq!(document.previous_grapheme(0), 0);
    assert_eq!(document.next_grapheme(text.len()), text.len());
    document.set_selection(Selection { anchor: text.len(), head: 1 });
    assert_eq!(document.selection(), Selection { anchor: text.len(), head: 1 });
}

#[test]
fn combining_sequence_longer_than_a_chunk_stays_one_grapheme() {
    let text = format!("x{}y", "\u{301}".repeat(3_000));
    let document = Document::new(&text);
    assert_eq!(document.next_grapheme(0), text.len() - 1);
    assert_eq!(document.previous_grapheme(text.len() - 1), 0);
}

#[test]
fn ordinary_edit_history_restores_selection_and_invalidates_redo() {
    let mut document = Document::new("a🍣b");
    let selected = Selection { anchor: 5, head: 1 };
    document.set_selection(selected);
    document.replace(1..5, "é");
    assert_document(&document, "aéb");
    assert_eq!(document.selection(), Selection { anchor: 3, head: 3 });
    assert_eq!(document.revision(), 1);
    assert!(document.undo());
    assert_document(&document, "a🍣b");
    assert_eq!(document.selection(), selected);
    assert!(document.redo());
    assert_document(&document, "aéb");
    assert_eq!(document.revision(), 3);
    assert!(document.undo());
    document.replace(1..5, "z");
    assert!(!document.redo());
    assert_document(&document, "azb");
}

#[test]
fn marked_text_is_one_undo_and_preserves_utf8_during_updates() {
    let mut document = Document::new("before after");
    document.set_selection(Selection { anchor: 7, head: 7 });
    document.replace_marked(7..7, "に");
    assert_eq!(document.marked(), Some(7..10));
    document.replace_marked(7..10, "にほ");
    document.replace_marked(7..13, "日本");
    assert_eq!(document.marked(), Some(7..13));
    document.commit_composition();
    assert_eq!(document.marked(), None);
    assert_document(&document, "before 日本after");
    assert!(document.undo());
    assert_document(&document, "before after");
    assert_eq!(document.selection(), Selection { anchor: 7, head: 7 });
    assert!(!document.undo());
    assert!(document.redo());
    assert_document(&document, "before 日本after");
    assert_eq!(document.marked(), None);
}

#[test]
fn composition_cancelled_back_to_original_does_not_create_history() {
    let mut document = Document::new("abc");
    document.replace_marked(1..1, "候補");
    document.replace_marked(1..7, "");
    document.commit_composition();
    assert_document(&document, "abc");
    assert!(!document.undo());
}

#[test]
fn undo_commits_pending_composition_without_a_separate_unmark() {
    let mut document = Document::new("");
    document.replace_marked(0..0, "e");
    document.replace_marked(0..1, "e\u{301}");
    assert!(document.undo());
    assert_document(&document, "");
    assert!(document.redo());
    assert_document(&document, "e\u{301}");
}

#[test]
fn replacement_updates_joined_split_and_longest_rows_incrementally() {
    let mut document = Document::new("one\r\nlongest\nlast\n");
    document.replace(3..5, "");
    assert_document(&document, "onelongest\nlast\n");
    assert_eq!(document.rebuilt_rows, 1);
    document.replace(3..3, "\r\nx\n");
    assert_document(&document, "one\r\nx\nlongest\nlast\n");
    assert_eq!(document.rebuilt_rows, 3);
    document.replace(7..14, "q");
    assert_document(&document, "one\r\nx\nq\nlast\n");
    assert!(document.undo());
    assert_document(&document, "one\r\nx\nlongest\nlast\n");
    assert_eq!(document.rebuilt_rows, 0);
}

#[test]
fn deterministic_edits_match_a_string_model_and_full_line_oracle() {
    let mut model = String::from("α\r\n🍣text\ne\u{301}\n");
    let mut document = Document::new(&model);
    let replacements = ["", "\n", "\r\n", "日本", "🇯🇵", "\u{301}", "a\nb\n"];
    let mut seed = 0x1234_u64;
    for index in 0..250 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut boundaries: Vec<_> = model.char_indices().map(|(offset, _)| offset).collect();
        boundaries.push(model.len());
        let a = boundaries[(seed as usize) % boundaries.len()];
        let b = boundaries[((seed >> 17) as usize) % boundaries.len()];
        let range = a.min(b)..a.max(b);
        let replacement = replacements[index % replacements.len()];
        model.replace_range(range.clone(), replacement);
        document.replace(range, replacement);
        assert_document(&document, &model);
        let selected = document.selection().head;
        assert!(selected == model.len() || model.grapheme_indices(true).any(|(offset, _)| offset == selected));
    }
}

#[test]
fn hundred_thousand_rows_share_snapshots_and_only_rebuild_affected_metadata() {
    let source = "line\n".repeat(100_000);
    let mut document = Document::new(&source);
    let snapshot = document.history_snapshot();
    assert!(std::ptr::eq(snapshot.lines.summary(), document.lines.summary()));
    assert_eq!(snapshot.text.chunk(0).0.as_ptr(), document.text.chunk(0).0.as_ptr());
    let start = document.line_start(50_000);
    document.replace(start..start + 4, "the longest edited row");
    assert_eq!(document.rebuilt_rows, 1);
    assert_eq!(document.line_count(), 100_001);
    assert_eq!(document.longest_row(), 50_000);
    assert_eq!(snapshot.text.slice(start..start + 4).to_string(), "line");
    assert_eq!(document.line_text(49_999), "line");
    assert_eq!(document.line_text(50_001), "line");
    assert!(document.undo());
    assert_eq!(document.rebuilt_rows, 0);
    assert_eq!(document.longest_row(), 0);
    assert_eq!(document.line_text(50_000), "line");
}

#[test]
fn composition_selection_preserves_scalar_positions_inside_marked_graphemes() {
    let mut document = Document::new("prefix ");
    document.replace_marked(7..7, "e\u{301}🍣");
    let marked = document.marked();
    // A platform UTF-16 selection between e and its combining accent is legal
    // during composition, even though it is not an extended grapheme boundary.
    let head = document.utf16_to_byte(8);
    assert_eq!(head, 8);
    document.set_composition_selection(Selection { anchor: head, head });
    assert_eq!(document.selection(), Selection { anchor: 8, head: 8 });
    assert_eq!(document.marked(), marked);
    // An endpoint inside the accent's UTF-8 representation still clips safely.
    document.set_composition_selection(Selection { anchor: 9, head: 9 });
    assert_eq!(document.selection(), Selection { anchor: 8, head: 8 });
    document.set_selection(Selection { anchor: head, head });
    assert_eq!(document.selection(), Selection { anchor: 7, head: 7 });
    assert_eq!(document.marked(), marked);
    document.commit_composition();
    assert!(document.undo());
    assert_document(&document, "prefix ");
    assert!(!document.undo());
}

#[test]
fn ordinary_typing_coalesces_until_selection_atomic_edit_or_history_boundary() {
    let mut doc = Document::new("");
    doc.replace_with_intent(0..0, "a", EditIntent::Typing);
    doc.replace_with_intent(1..1, "é", EditIntent::Typing);
    doc.replace_with_intent(3..3, "🙂", EditIntent::Typing);
    assert_eq!(doc.text().to_string(), "aé🙂");
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "");
    assert!(doc.redo());
    assert_eq!(doc.text().to_string(), "aé🙂");
    doc.replace_with_intent(7..7, "z", EditIntent::Typing);
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "aé🙂");
    doc.set_selection(Selection { anchor: 7, head: 7 });
    doc.replace_with_intent(7..7, "x", EditIntent::Typing);
    doc.replace(8..8, " pasted");
    doc.replace_with_intent(15..15, "!", EditIntent::Typing);
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "aé🙂x pasted");
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "aé🙂x");
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "aé🙂");
}

#[test]
fn backward_and_forward_deletion_coalesce_without_crossing_intent() {
    let mut doc = Document::new("abcde");
    doc.set_selection(Selection { anchor: 5, head: 5 });
    doc.replace_with_intent(4..5, "", EditIntent::Backspace);
    doc.replace_with_intent(3..4, "", EditIntent::Backspace);
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "abcde");
    doc.set_selection(Selection { anchor: 0, head: 0 });
    doc.replace_with_intent(0..1, "", EditIntent::DeleteForward);
    doc.replace_with_intent(0..1, "", EditIntent::DeleteForward);
    doc.replace_with_intent(0..0, "X", EditIntent::Typing);
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "cde");
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "abcde");
}

#[test]
fn newline_composition_and_transaction_limit_are_coalescing_boundaries() {
    let mut doc = Document::new("");
    doc.replace_with_intent(0..0, "a", EditIntent::Typing);
    doc.replace_with_intent(1..1, "\n", EditIntent::Typing);
    doc.replace_with_intent(2..2, "b", EditIntent::Typing);
    doc.replace_marked(3..3, "漢");
    doc.replace_marked(3..6, "漢字");
    doc.commit_composition();
    doc.replace_with_intent(9..9, "c", EditIntent::Typing);
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "a\nb漢字");
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "a\nb");
    assert!(doc.undo());
    assert_eq!(doc.text().to_string(), "a\n");
    let mut doc = Document::new("");
    for offset in 0..=HISTORY_LIMIT {
        doc.replace_with_intent(offset..offset, "x", EditIntent::Typing);
    }
    assert!(doc.undo());
    assert_eq!(doc.text().len(), HISTORY_LIMIT);
    assert!(doc.undo());
    assert_eq!(doc.text().len(), 0);
}

#[test]
fn document_edit_delta_reports_utf8_positions_and_history_reset() {
    let mut doc = Document::new("α🙂\nold\nend");
    doc.replace(2..10, "é\nx\ny");
    assert_eq!(doc.text().to_string(), "αé\nx\ny\nend");
    assert_eq!(doc.last_edit(), Some(&DocumentEdit::Change {
        before_revision: 0, revision: 1,
        old_range: 2..10, new_range: 2..8,
        start_row: 0, old_end_row: 1, new_end_row: 2,
        start_column: 2, old_end_column: 3, new_end_column: 1,
    }));
    doc.undo();
    assert_eq!(doc.last_edit(), Some(&DocumentEdit::Reset { before_revision: 1, revision: 2 }));
    assert_eq!(doc.text().to_string(), "α🙂\nold\nend");
    doc.redo();
    assert_eq!(doc.last_edit(), Some(&DocumentEdit::Reset { before_revision: 2, revision: 3 }));
    let previous = doc.last_edit().cloned();
    doc.replace(0..2, "α");
    assert_eq!(doc.last_edit(), previous.as_ref());
    assert_eq!(doc.revision(), 3);
}

#[test]
fn history_publishes_sequential_forward_and_reverse_spans_without_text_diff() {
    let mut doc = Document::new("prefix suffix");
    doc.set_selection(Selection { anchor: 7, head: 7 });
    doc.replace_with_intent(7..7, "α", EditIntent::Typing);
    doc.replace_with_intent(9..9, "🙂", EditIntent::Typing);
    assert_eq!(doc.last_edits(), &[DocumentEditSpan { old_range: 9..9, new_range: 9..13 }]);
    doc.undo();
    assert_eq!(doc.text().to_string(), "prefix suffix");
    assert_eq!(doc.last_edits(), &[
        DocumentEditSpan { old_range: 9..13, new_range: 9..9 },
        DocumentEditSpan { old_range: 7..9, new_range: 7..7 },
    ]);
    assert!(matches!(doc.last_edit(), Some(DocumentEdit::Reset { .. })));
    doc.redo();
    assert_eq!(doc.last_edits(), &[
        DocumentEditSpan { old_range: 7..7, new_range: 7..9 },
        DocumentEditSpan { old_range: 9..9, new_range: 9..13 },
    ]);
    doc.replace(0..doc.text().len(), "new");
    assert_eq!(doc.last_edits(), &[DocumentEditSpan { old_range: 0..19, new_range: 0..3 }]);
}

#[test]
fn composition_history_keeps_every_replacement_span() {
    let mut doc = Document::new("A🙂Z");
    doc.set_selection(Selection { anchor: 1, head: 5 });
    doc.replace_marked(1..5, "漢");
    doc.replace_marked(1..4, "漢字");
    doc.commit_composition();
    doc.undo();
    assert_eq!(doc.last_edits(), &[
        DocumentEditSpan { old_range: 1..7, new_range: 1..4 },
        DocumentEditSpan { old_range: 1..4, new_range: 1..5 },
    ]);
    assert_eq!(doc.text().to_string(), "A🙂Z");
    doc.redo();
    assert_eq!(doc.text().to_string(), "A漢字Z");
}
