use super::*;
use std::num::NonZeroUsize;

/// How Tab inserts indentation. A nonzero width keeps indentation and display
/// tab stops valid. Hard tabs retain a single tab byte in the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorTabSize {
    pub width: NonZeroUsize,
    pub soft_tabs: bool,
}
impl Default for EditorTabSize {
    fn default() -> Self {
        Self { width: NonZeroUsize::new(4).expect("Nonzero editor tab width"), soft_tabs: true }
    }
}
impl EditorTabSize {
    pub(crate) fn indent(self) -> String {
        if self.soft_tabs { " ".repeat(self.width.get()) } else { "\t".into() }
    }
}

impl EditorState {
    pub fn tab_size(&self) -> EditorTabSize { self.tab_size }
    pub fn set_tab_size(&mut self, tab_size: EditorTabSize, cx: &mut Context<Self>) {
        if self.tab_size == tab_size { return; }
        self.tab_size = tab_size;
        self.preferred_x = None;
        self.layout.borrow_mut().take();
        cx.notify();
    }
    pub fn auto_indent(&self) -> bool { self.auto_indent }
    pub fn set_auto_indent(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.auto_indent == enabled { return; }
        self.auto_indent = enabled;
        cx.notify();
    }
    pub(super) fn on_command(&mut self, action: &InputCommand, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        // A search Input owns the nearest text context. Its unhandled Cancel
        // bubbles here, while ordinary document commands still require editor focus.
        if matches!(action.command, TextCommand::Cancel { .. }) && self.search.is_open()
            && !self.disabled && self.owns_search_focus(window, cx) {
            self.close_search(window, cx);
            cx.stop_propagation();
            return;
        }
        if self.disabled || !self.focus.is_focused(window) { cx.propagate(); return; }
        if self.document.marked().is_some() { cx.stop_propagation(); return; }
        if self.provider_command(action, window, cx) { cx.stop_propagation(); return; }
        let selection = self.document.selection();
        let range = self.selected_bytes();
        match action.command {
            TextCommand::MoveHorizontal { direction, modifiers } => {
                self.preferred_x = None;
                let previous = direction == TextDirection::Previous;
                self.affinity = if previous { sum_tree::Bias::Left } else { sum_tree::Bias::Right };
                let words = if cfg!(target_os = "macos") { modifiers.alt } else { modifiers.control };
                let target = if cfg!(target_os = "macos") && modifiers.platform {
                    self.visual_boundary(!previous, window, cx)
                } else if !modifiers.shift && !range.is_empty() && !words {
                    if previous { range.start } else { range.end }
                } else if words {
                    if previous { self.document.word_start(selection.head) } else { self.document.word_end(selection.head) }
                } else if previous { self.document.previous_grapheme(selection.head) }
                else { self.document.next_grapheme(selection.head) };
                let target = self.visible_offset(target, if previous { sum_tree::Bias::Left } else { sum_tree::Bias::Right }, cx);
                self.navigate(target, modifiers.shift, window, cx);
            }
            TextCommand::MoveVertical { direction, modifiers } => {
                let target = self.vertical_target(direction == TextDirection::Previous, modifiers.platform || modifiers.control, window, cx);
                self.navigate(target, modifiers.shift, window, cx);
            }
            TextCommand::MoveToBoundary { boundary, modifiers } => {
                self.preferred_x = None;
                let first = boundary == TextBoundary::Start;
                let target = if modifiers.platform || modifiers.control {
                    if first { 0 } else { self.document.text().len() }
                } else {
                    self.visual_boundary(!first, window, cx)
                };
                self.navigate(target, modifiers.shift, window, cx);
            }
            TextCommand::SelectAll => {
                self.document.set_selection(Selection { anchor: 0, head: self.document.text().len() });
                self.selection_changed(window, cx);
            },
            TextCommand::Copy | TextCommand::Cut => {
                self.document.break_coalescing();
                if !range.is_empty() { cx.write_to_clipboard(ClipboardItem::new_string(self.document.text().slice(range.clone()).to_string())); }
                if matches!(action.command, TextCommand::Cut) && self.editable() {
                    let revision = self.revision(); self.document.replace(range, ""); self.changed(revision, window, cx);
                }
            }
            TextCommand::Paste => if self.editable() {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let revision = self.revision(); self.document.replace(range, &text); self.changed(revision, window, cx);
                }
            },
            TextCommand::Undo => self.undo(window, cx),
            TextCommand::Redo => self.redo(window, cx),
            TextCommand::Delete { direction, modifiers } => if self.editable() {
                let previous = direction == TextDirection::Previous;
                let words = if cfg!(target_os = "macos") { modifiers.alt } else { modifiers.control };
                let range = if !range.is_empty() { range } else if cfg!(target_os = "macos") && modifiers.platform {
                    let row = self.row_for_offset(selection.head);
                    if previous { self.document.line_start(row)..selection.head } else { selection.head..self.line_end(row) }
                } else if previous {
                    (if words { self.document.word_start(selection.head) } else { self.document.previous_grapheme(selection.head) })..selection.head
                } else {
                    selection.head..(if words { self.document.word_end(selection.head) } else { self.document.next_grapheme(selection.head) })
                };
                let range = if selection.anchor == selection.head {
                    self.visible_offset(range.start, sum_tree::Bias::Left, cx)
                        ..self.visible_offset(range.end, sum_tree::Bias::Right, cx)
                } else { range };
                let intent = if selection.anchor != selection.head { document::EditIntent::Atomic }
                    else if previous { document::EditIntent::Backspace } else { document::EditIntent::DeleteForward };
                let revision = self.revision(); self.document.replace_with_intent(range, "", intent); self.changed(revision, window, cx);
            },
            TextCommand::Submit { .. } => if self.editable() {
                let indent = if self.auto_indent { self.next_line_indent(range.start) } else { String::new() };
                let replacement = format!("\n{indent}");
                let revision = self.revision();
                self.document.replace(range, &replacement);
                self.changed(revision, window, cx);
            },
            TextCommand::Cancel { .. } => { cx.propagate(); return; }
        }
        cx.stop_propagation();
    }
    pub(super) fn on_indent(&mut self, action: &actions::EditorIndentAction, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if self.disabled || !self.focus.is_focused(window) { cx.propagate(); return; }
        if self.document.marked().is_some() { cx.stop_propagation(); return; }
        if !action.outdent && self.accept_provider_item(window, cx) { cx.stop_propagation(); return; }
        if self.editable() {
            if action.outdent {
                self.outdent_lines(window, cx);
            } else if self.selected_bytes().is_empty() {
                let indent = self.tab_size.indent();
                let revision = self.revision();
                self.document.replace(self.selected_bytes(), &indent);
                self.changed(revision, window, cx);
            } else {
                self.indent_lines(window, cx);
            }
        }
        cx.stop_propagation();
    }
    pub(super) fn on_block_indent(&mut self, action: &actions::EditorBlockIndentAction, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if self.disabled || !self.focus.is_focused(window) { cx.propagate(); return; }
        if self.document.marked().is_some() { cx.stop_propagation(); return; }
        if self.editable() {
            if action.outdent { self.outdent_lines(window, cx); }
            else { self.indent_lines(window, cx); }
        }
        cx.stop_propagation();
    }
    fn indent_lines(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let indent = self.tab_size.indent();
        self.change_line_prefix(|_| 0, &indent, window, cx);
    }
    fn outdent_lines(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let indent = self.tab_size.indent();
        self.change_line_prefix(|line| if line.starts_with(&indent) { indent.len() } else { 0 }, "", window, cx);
    }
    fn change_line_prefix(&mut self, remove_prefix: impl Fn(&str) -> usize, insert: &str, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.document.selection();
        let range = self.selected_bytes();
        let first = self.row_for_offset(range.start);
        let mut last = self.row_for_offset(range.end);
        if last > first && range.end == self.document.line_start(last) { last -= 1; }
        let start = self.document.line_start(first);
        let end = self.document.line_start(last + 1);
        let original = self.document.text().slice(start..end).to_string();
        let mut replacement = String::new();
        let mut source_position = start;
        let mut mapped = selected;
        for line in original.split_inclusive('\n') {
            let remove = remove_prefix(line);
            let output_position = start + replacement.len();
            for (old, new) in [(selected.anchor, &mut mapped.anchor), (selected.head, &mut mapped.head)] {
                if old >= source_position && old < source_position + line.len()
                    || old == end && source_position + line.len() == end
                {
                    *new = output_position + insert.len() + old.saturating_sub(source_position + remove);
                }
            }
            replacement.push_str(insert);
            replacement.push_str(&line[remove..]);
            source_position += line.len();
        }
        if original.is_empty() {
            replacement.push_str(insert);
            mapped = Selection { anchor: start + insert.len(), head: start + insert.len() };
        }
        let revision = self.revision();
        self.document.replace(start..end, &replacement);
        self.document.set_selection(mapped);
        self.changed(revision, window, cx);
    }

    pub(super) fn on_page(&mut self, action: &actions::EditorPageAction, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if self.disabled || !self.focus.is_focused(window) { cx.propagate(); return; }
        if self.document.marked().is_some() { cx.stop_propagation(); return; }
        let rows = self.layout.borrow().as_ref().map(|layout| {
            (layout.viewport.size.height / layout.line_height).floor().max(1.) as usize
        });
        let Some(rows) = rows else { cx.stop_propagation(); return; };
        let selection = self.document.selection();
        let mut target = selection.head;
        // Reuse visual vertical movement, including the display map's wrap rules.
        // Only the final position emits a selection event or requests reveal.
        for _ in 0..rows {
            let next = self.vertical_target(action.previous, false, window, cx);
            if next == target { break; }
            target = next;
            self.document.set_selection(Selection { anchor: target, head: target });
        }
        self.document.set_selection(selection);
        self.navigate(target, action.extend, window, cx);
        cx.stop_propagation();
    }
    pub(super) fn on_kill_line(&mut self, action: &actions::EditorKillLineAction, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if self.disabled || !self.focus.is_focused(window) { cx.propagate(); return; }
        if self.document.marked().is_some() { cx.stop_propagation(); return; }
        if self.editable() {
            let mut range = self.selected_bytes();
            if range.is_empty() {
                let head = self.document.selection().head;
                let row = self.row_for_offset(head);
                range = if action.previous {
                    self.document.line_start(row)..head
                } else {
                    let end = self.line_end(row);
                    head..if head == end { self.document.next_grapheme(head) } else { end }
                };
            }
            let revision = self.revision();
            self.document.replace(range, "");
            self.changed(revision, window, cx);
        }
        cx.stop_propagation();
    }
    fn next_line_indent(&self, offset: usize) -> String {
        let row = self.row_for_offset(offset);
        self.document.text().slice(self.document.line_start(row)..self.line_end(row))
            .chars().take_while(|character| character.is_whitespace()).collect()
    }
}
