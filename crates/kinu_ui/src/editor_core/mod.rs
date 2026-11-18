//! Presentation-independent text editing: source bytes, selection, composition,
//! transactions and history. Coordinates are UTF-8 bytes unless named UTF-16.
//! Layout, focus, native input registration and language services belong to hosts.

use std::{collections::VecDeque, fmt, ops::Range};

use ropey::{LineType, Rope};
use sum_tree::{Bias, Dimension, Item, SumTree, Summary};
use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete};

const HISTORY_LIMIT: usize = 1_000;

/// Editing intent determines whether adjacent ordinary edits share one undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditIntent { Typing, Backspace, DeleteForward, Atomic }

/// A single native document change, with UTF-8 byte offsets and byte columns.
/// Revision gaps and history restoration require consumers to rebuild their map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentEdit {
    Change {
        before_revision: u64, revision: u64,
        old_range: Range<usize>, new_range: Range<usize>,
        start_row: usize, old_end_row: usize, new_end_row: usize,
        start_column: usize, old_end_column: usize, new_end_column: usize,
    },
    Reset { before_revision: u64, revision: u64 },
}

/// Sequential byte replacements for consumers whose ranges follow history.
/// Both ranges are expressed at that edit's application point, not at the
/// final transaction's positions. Undo publishes the inverse list in reverse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentEditSpan {
    pub old_range: Range<usize>,
    pub new_range: Range<usize>,
}

/// A history group's identity within one editing core. Coalescing and movement
/// between undo and redo retain the identity; discarded identities are not reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HistoryEntryId(u64);

/// The retained history groups, in storage order (the next undo or redo is last).
/// Hosts can associate typed bookmarks with these identities without maintaining
/// another undo stack. A pending composition is not yet a committed undo group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorHistoryState {
    pub undo: Vec<HistoryEntryId>,
    pub redo: Vec<HistoryEntryId>,
    pub composition: Option<HistoryEntryId>,
}

struct CoalescingEdit {
    intent: EditIntent,
    old_range: Range<usize>,
    new_range: Range<usize>,
    selection_after: Selection,
    edits: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub head: usize,
}

/// One replacement in the original revision's UTF-8 byte coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEdit {
    pub range: Range<usize>,
    pub text: String,
}

/// An atomic batch of ordered, nonoverlapping replacements. The optional
/// selection uses resulting-document coordinates, not pre-edit coordinates.
/// Hosts may inspect or replace a transaction before submitting it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorTransaction {
    pub revision: u64,
    pub edits: Vec<TextEdit>,
    pub selection: Option<Selection>,
}

/// A persistent read snapshot; later edits never change its text or selection.
#[derive(Clone)]
pub struct EditorSnapshot {
    text: Rope,
    lines: SumTree<Line>,
    selection: Selection,
    marked: Option<Range<usize>>,
    revision: u64,
    last_edit: Option<DocumentEdit>,
    last_edits: Vec<DocumentEditSpan>,
    can_undo: bool,
    can_redo: bool,
}
impl EditorSnapshot {
    pub fn text(&self) -> &Rope { &self.text }
    pub fn selection(&self) -> Selection { self.selection }
    pub fn marked(&self) -> Option<Range<usize>> { self.marked.clone() }
    pub fn revision(&self) -> u64 { self.revision }
    pub fn can_undo(&self) -> bool { self.can_undo }
    pub fn can_redo(&self) -> bool { self.can_redo }

    /// Pair this immutable revision with a view-local scalar selection and mark.
    /// This changes neither the document nor its shared history.
    pub fn for_view(&self, selection: Selection, marked: Option<Range<usize>>)
        -> Result<Self, EditorCompositionError> {
        if !is_scalar_offset(&self.text, selection.anchor) || !is_scalar_offset(&self.text, selection.head) {
            return Err(EditorCompositionError::Transaction(EditorTransactionError::InvalidSelection {
                selection, length: self.text.len() }));
        }
        if let Some(range) = &marked
            && (range.start > range.end || !is_scalar_offset(&self.text, range.start) || !is_scalar_offset(&self.text, range.end)) {
            return Err(EditorCompositionError::InvalidMarkedRange { range: range.clone(), length: self.text.len() });
        }
        let mut snapshot = self.clone();
        snapshot.selection = selection;
        snapshot.marked = marked;
        Ok(snapshot)
    }
}

/// Immutable notification payload. Spans use sequential application coordinates
/// as described by DocumentEditSpan; snapshot belongs to this exact change.
#[derive(Clone)]
pub struct EditorCoreChange {
    pub before_revision: u64,
    pub snapshot: EditorSnapshot,
    pub edits: Vec<DocumentEditSpan>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorTransactionError {
    StaleRevision { expected: u64, received: u64 },
    CompositionActive { marked: Range<usize> },
    InvalidRange { edit: usize, range: Range<usize>, length: usize },
    UnorderedEdits { edit: usize, previous_end: usize, start: usize },
    InvalidSelection { selection: Selection, length: usize },
    ReadOnly,
    Disabled,
}
impl fmt::Display for EditorTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StaleRevision { expected, received } => write!(f, "Editor transaction revision mismatch: current={expected}, supplied={received}"),
            Self::CompositionActive { marked } => write!(f, "Editor transaction conflicts with active composition at {marked:?}"),
            Self::InvalidRange { edit, range, length } => write!(f, "Editor transaction edit {edit} has invalid UTF-8 range {range:?}, document length={length}"),
            Self::UnorderedEdits { edit, previous_end, start } => write!(f, "Editor transaction edit {edit} overlaps or precedes the previous edit: previous_end={previous_end}, start={start}"),
            Self::InvalidSelection { selection, length } => write!(f, "Editor transaction has invalid UTF-8 selection {selection:?}, resulting document length={length}"),
            Self::ReadOnly => write!(f, "Editor transaction rejected: editor is read-only"),
            Self::Disabled => write!(f, "Editor transaction rejected: editor is disabled"),
        }
    }
}
impl std::error::Error for EditorTransactionError {}

/// A projected composition rejected before changing text, selection or history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorCompositionError {
    Transaction(EditorTransactionError),
    InvalidMarkedRange { range: Range<usize>, length: usize },
}
impl fmt::Display for EditorCompositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(error) => error.fmt(f),
            Self::InvalidMarkedRange { range, length } => write!(f,
                "Editor composition has invalid resulting UTF-8 marked range {range:?}, document length={length}"),
        }
    }
}
impl std::error::Error for EditorCompositionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self { Self::Transaction(error) => Some(error), Self::InvalidMarkedRange { .. } => None }
    }
}

#[derive(Clone)]
struct Line {
    content_bytes: usize,
}

#[derive(Clone, Default)]
struct LineSummary {
    rows: usize,
    longest_bytes: usize,
    longest_row: usize,
}

impl Summary for LineSummary {
    type Context<'a> = ();

    fn zero(_: ()) -> Self {
        Self::default()
    }

    fn add_summary(&mut self, other: &Self, _: ()) {
        if other.longest_bytes > self.longest_bytes {
            self.longest_bytes = other.longest_bytes;
            self.longest_row = self.rows + other.longest_row;
        }
        self.rows += other.rows;
    }
}

impl Item for Line {
    type Summary = LineSummary;

    fn summary(&self, _: ()) -> LineSummary {
        LineSummary {
            rows: 1,
            longest_bytes: self.content_bytes,
            longest_row: 0,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Rows(usize);

impl<'a> Dimension<'a, LineSummary> for Rows {
    fn zero(_: ()) -> Self {
        Self(0)
    }

    fn add_summary(&mut self, summary: &'a LineSummary, _: ()) {
        self.0 += summary.rows;
    }
}

/// Cloning a snapshot shares Rope and SumTree storage; it does not copy text or
/// enumerate lines. The live revision is deliberately not restored by history.
#[derive(Clone)]
struct HistorySnapshot {
    id: HistoryEntryId,
    text: Rope,
    lines: SumTree<Line>,
    selection: Selection,
    edits: Vec<DocumentEditSpan>,
}

/// Stateful editing engine without GPUI entities, windows, parsers or themes.
/// Hosts own this value and route mutations through it; views do not own a
/// second authoritative text buffer. Rope snapshots share persistent storage.
pub struct EditorCore {
    text: Rope,
    lines: SumTree<Line>,
    selection: Selection,
    marked: Option<Range<usize>>,
    revision: u64,
    undo: VecDeque<HistorySnapshot>,
    redo: Vec<HistorySnapshot>,
    next_history_id: u64,
    composition: Option<HistorySnapshot>,
    coalescing: Option<CoalescingEdit>,
    last_edit: Option<DocumentEdit>,
    last_edits: Vec<DocumentEditSpan>,
    #[cfg(test)]
    rebuilt_rows: usize,
}

impl EditorCore {
    /// Inspect identities only; text snapshots and renderer state stay private.
    /// Comparing successive states reveals newly retained or discarded groups.
    pub fn history_state(&self) -> EditorHistoryState {
        EditorHistoryState {
            undo: self.undo.iter().map(|entry| entry.id).collect(),
            redo: self.redo.iter().map(|entry| entry.id).collect(),
            composition: self.composition.as_ref().map(|entry| entry.id),
        }
    }

    /// Capture the current revision without copying the document's text.
    pub fn snapshot(&self) -> EditorSnapshot {
        EditorSnapshot { text: self.text.clone(), lines: self.lines.clone(), selection: self.selection,
            marked: self.marked.clone(), revision: self.revision, last_edit: self.last_edit.clone(),
            last_edits: self.last_edits.clone(), can_undo: self.can_undo(), can_redo: self.can_redo() }
    }

    /// A source view's read cache. Its commands are dispatched to the owner;
    /// no retained undo, redo or composition history is copied into the view.
    pub(crate) fn read_projection(snapshot: &EditorSnapshot) -> Self {
        Self { text: snapshot.text.clone(), lines: snapshot.lines.clone(),
            selection: snapshot.selection, marked: snapshot.marked.clone(), revision: snapshot.revision,
            undo: VecDeque::new(), redo: Vec::new(), next_history_id: 0,
            composition: None, coalescing: None, last_edit: snapshot.last_edit.clone(),
            last_edits: snapshot.last_edits.clone(), #[cfg(test)] rebuilt_rows: 0 }
    }

    /// Validate the entire batch before changing text, composition or history.
    /// External commands cannot silently interrupt native composition. Selection
    /// endpoints must be scalar boundaries and are then normalized to graphemes.
    pub fn validate_transaction(&self, transaction: &EditorTransaction) -> Result<(), EditorTransactionError> {
        self.validate_revision(transaction.revision)?;
        if let Some(marked) = &self.marked {
            return Err(EditorTransactionError::CompositionActive { marked: marked.clone() });
        }
        self.validate_transaction_content(transaction)
    }

    fn validate_transaction_content(&self, transaction: &EditorTransaction) -> Result<(), EditorTransactionError> {
        self.validate_revision(transaction.revision)?;
        let mut previous_end = 0;
        for (edit, replacement) in transaction.edits.iter().enumerate() {
            let range = &replacement.range;
            if range.start > range.end || range.end > self.text.len()
                || self.scalar_range(range.clone()) != *range {
                return Err(EditorTransactionError::InvalidRange { edit, range: range.clone(), length: self.text.len() });
            }
            if range.start < previous_end {
                return Err(EditorTransactionError::UnorderedEdits { edit, previous_end, start: range.start });
            }
            previous_end = range.end;
        }
        if let Some(selection) = transaction.selection {
            let text = self.text_after_edits(&transaction.edits);
            if !is_scalar_offset(&text, selection.anchor) || !is_scalar_offset(&text, selection.head) {
                return Err(EditorTransactionError::InvalidSelection { selection, length: text.len() });
            }
        }
        Ok(())
    }

    /// Validate source edits before a host explicitly commits its own composition.
    /// Composition ownership and the decision to commit remain host policy.
    pub fn validate_source_transaction(&self, transaction: &EditorTransaction) -> Result<(), EditorTransactionError> {
        self.validate_transaction_content(transaction)
    }

    /// Apply source-mapped marked text, including multiple disjoint raw edits,
    /// to one pending composition group. Marked and selected ranges use resulting
    /// source-byte coordinates. Validation leaves an existing composition intact
    /// on failure; the caller owns the native input context and composition owner.
    pub fn apply_composition_transaction(&mut self, transaction: &EditorTransaction,
        marked: Range<usize>) -> Result<EditorCoreChange, EditorCompositionError> {
        self.validate_composition_transaction(transaction, marked.clone())?;
        let before_revision = self.revision;
        self.break_coalescing();
        if self.composition.is_none() { self.composition = Some(self.history_snapshot()); }
        let edits = self.apply_edit_batch(transaction.edits.iter().map(|edit| (edit.range.clone(), edit.text.as_str())));
        if !edits.is_empty() {
            self.composition.as_mut().expect("Composition group must exist").edits.extend(edits.clone());
            self.last_edits = edits;
            self.redo.clear();
            self.last_edit = Some(DocumentEdit::Reset { before_revision, revision: self.revision });
        }
        self.marked = Some(marked);
        if let Some(selection) = transaction.selection { self.set_composition_selection(selection); }
        Ok(self.change_since(before_revision))
    }

    /// Validate a projected composition before a host changes its active view.
    pub fn validate_composition_transaction(&self, transaction: &EditorTransaction,
        marked: Range<usize>) -> Result<(), EditorCompositionError> {
        self.validate_transaction_content(transaction).map_err(EditorCompositionError::Transaction)?;
        let result = self.text_after_edits(&transaction.edits);
        if marked.start > marked.end || !is_scalar_offset(&result, marked.start) || !is_scalar_offset(&result, marked.end) {
            return Err(EditorCompositionError::InvalidMarkedRange { range: marked, length: result.len() });
        }
        Ok(())
    }

    fn validate_revision(&self, received: u64) -> Result<(), EditorTransactionError> {
        if received != self.revision {
            return Err(EditorTransactionError::StaleRevision { expected: self.revision, received });
        }
        Ok(())
    }

    fn text_after_edits(&self, edits: &[TextEdit]) -> Rope {
        let mut text = self.text.clone();
        for edit in edits.iter().rev() {
            text.remove(edit.range.clone());
            text.insert(edit.range.start, &edit.text);
        }
        text
    }

    /// Apply one command as one history entry. A selection-only transaction
    /// changes neither the text revision nor undo history. Empty batches do not
    /// commit composition or break ordinary typing coalescence.
    pub fn apply_transaction(&mut self, transaction: &EditorTransaction) -> Result<EditorCoreChange, EditorTransactionError> {
        self.validate_transaction(transaction)?;
        let before_revision = self.revision;
        if !transaction.edits.is_empty() {
            self.replace_edits(transaction.edits.iter().map(|edit| (edit.range.clone(), edit.text.as_str())));
        }
        if let Some(selection) = transaction.selection { self.set_selection(selection); }
        Ok(self.change_since(before_revision))
    }

    /// Describes the last editing operation. Hosts call this immediately after
    /// an operation, before another edit can overwrite the sequential spans.
    pub(crate) fn change_since(&self, before_revision: u64) -> EditorCoreChange {
        EditorCoreChange { before_revision, snapshot: self.snapshot(),
            edits: if before_revision == self.revision { Vec::new() } else { self.last_edits.clone() } }
    }

    /// Resolve native UTF-16 replacement ranges against composition or selection.
    /// Returns the insertion's source-byte start for host completion policies.
    pub fn insert_text_utf16(&mut self, range: Option<Range<usize>>, text: &str) -> usize {
        let range = self.input_range(range);
        let start = range.start;
        if self.marked.is_some() {
            self.replace_marked(range, text);
            self.commit_composition();
        } else {
            let intent = if range.is_empty() { EditIntent::Typing } else { EditIntent::Atomic };
            self.replace_with_intent(range, text, intent);
        }
        start
    }

    /// Update marked text while retaining one composition history entry. The
    /// native selection is UTF-16 relative to the inserted composition text.
    pub fn compose_utf16(&mut self, range: Option<Range<usize>>, text: &str, selected: Option<Range<usize>>) {
        let range = self.input_range(range);
        let start = range.start;
        self.replace_marked(range, text);
        if let Some(selected) = selected {
            let base = self.byte_to_utf16(start);
            self.set_composition_selection(Selection {
                anchor: self.utf16_to_byte(base + selected.start),
                head: self.utf16_to_byte(base + selected.end),
            });
        }
    }

    pub fn word_start(&self, mut offset: usize) -> usize {
        while offset > 0 {
            let previous = self.previous_grapheme(offset);
            if self.character_class(previous, offset) != CharacterClass::Space { break; }
            offset = previous;
        }
        if offset == 0 { return 0; }
        let previous = self.previous_grapheme(offset);
        let class = self.character_class(previous, offset);
        offset = previous;
        while offset > 0 {
            let previous = self.previous_grapheme(offset);
            if self.character_class(previous, offset) != class { break; }
            offset = previous;
        }
        offset
    }
    pub fn word_end(&self, mut offset: usize) -> usize {
        let length = self.text().len();
        if offset == length { return offset; }
        let next = self.next_grapheme(offset);
        let class = self.character_class(offset, next);
        offset = next;
        while offset < length {
            let next = self.next_grapheme(offset);
            if self.character_class(offset, next) != class { break; }
            offset = next;
        }
        if class != CharacterClass::Space {
            while offset < length {
                let next = self.next_grapheme(offset);
                if self.character_class(offset, next) != CharacterClass::Space { break; }
                offset = next;
            }
        }
        offset
    }
    fn character_class(&self, start: usize, end: usize) -> CharacterClass {
        let character = self.text().slice(start..end).chars().next();
        match character {
            Some(c) if c.is_whitespace() => CharacterClass::Space,
            Some(c) if c.is_alphanumeric() || c == '_' => CharacterClass::Word,
            _ => CharacterClass::Punctuation,
        }
    }
    fn input_range(&self, range: Option<Range<usize>>) -> Range<usize> {
        range.map(|range| self.utf16_to_byte(range.start)..self.utf16_to_byte(range.end))
            .or_else(|| self.marked()).unwrap_or_else(|| self.selected_bytes())
    }

    pub fn selected_bytes(&self) -> Range<usize> {
        self.selection.anchor.min(self.selection.head)..self.selection.anchor.max(self.selection.head)
    }

    pub fn new(value: &str) -> Self {
        let text = Rope::from(value);
        let count = text.len_lines(LineType::LF);
        let lines = line_metadata(&text, 0..count);
        Self {
            text,
            lines,
            selection: Selection::default(),
            marked: None,
            revision: 0,
            undo: VecDeque::new(),
            redo: Vec::new(),
            next_history_id: 0,
            composition: None,
            coalescing: None,
            last_edit: None,
            last_edits: Vec::new(),
            #[cfg(test)]
            rebuilt_rows: count,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.composition.as_ref().is_some_and(|before| before.text != self.text)
    }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }

    pub fn text(&self) -> &Rope {
        &self.text
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn last_edit(&self) -> Option<&DocumentEdit> { self.last_edit.as_ref() }
    pub fn last_edits(&self) -> &[DocumentEditSpan] { &self.last_edits }

    pub fn break_coalescing(&mut self) { self.coalescing = None; }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Clamp both endpoints to preceding extended grapheme boundaries. Selection
    /// direction is retained; offsets inside a UTF-8 code point never escape.
    pub fn set_selection(&mut self, selection: Selection) {
        let selection = self.normalize_selection(selection);
        if self.selection != selection { self.break_coalescing(); }
        self.selection = selection;
    }

    /// Align view-local selections after mapping edits without changing the
    /// active selection or interrupting another view's typing group.
    pub fn normalize_selection(&self, selection: Selection) -> Selection {
        Selection {
            anchor: self.floor_grapheme(selection.anchor),
            head: self.floor_grapheme(selection.head),
        }
    }

    /// IME selection offsets may lie between scalars in a combining grapheme.
    /// Preserve that position while still rejecting offsets inside UTF-8 scalars.
    pub(crate) fn set_composition_selection(&mut self, selection: Selection) {
        self.set_scalar_selection(selection);
    }

    /// Search and IME may intentionally select individual scalars inside an
    /// extended grapheme. Keyboard navigation uses set_selection instead.
    pub fn set_scalar_selection(&mut self, selection: Selection) {
        self.selection = Selection {
            anchor: self.floor_scalar(selection.anchor),
            head: self.floor_scalar(selection.head),
        };
    }

    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    /// Composition ranges use scalar boundaries, since intermediate IME text may
    /// place the marked range inside a newly formed extended grapheme.
    pub(crate) fn set_marked(&mut self, marked: Option<Range<usize>>) {
        self.marked = marked.map(|range| self.scalar_range(range));
    }

    /// Programmatic replacements, paste, indentation and selection replacement
    /// are atomic; native character insertion can supply an explicit intent.
    pub fn replace(&mut self, range: Range<usize>, value: &str) {
        self.replace_with_intent(range, value, EditIntent::Atomic);
    }

    pub fn replace_with_intent(&mut self, range: Range<usize>, value: &str, intent: EditIntent) {
        self.commit_composition();
        let range = self.scalar_range(range);
        if self.text.slice(range.clone()).chars().eq(value.chars()) {
            self.break_coalescing();
            return;
        }
        let eligible = match intent {
            EditIntent::Typing => range.is_empty() && !value.contains(['\n', '\r']),
            EditIntent::Backspace | EditIntent::DeleteForward => value.is_empty(),
            EditIntent::Atomic => false,
        };
        let previous = self.coalescing.as_ref().filter(|previous| {
            eligible && previous.intent == intent && previous.edits < HISTORY_LIMIT
                && previous.selection_after == self.selection
                && match intent {
                    EditIntent::Typing => previous.new_range.end == range.start,
                    EditIntent::Backspace => range.end == previous.old_range.start,
                    EditIntent::DeleteForward => range.start == previous.old_range.start,
                    EditIntent::Atomic => false,
                }
        });
        let edits = previous.map_or(1, |previous| previous.edits + 1);
        let before = (edits == 1).then(|| self.history_snapshot());
        self.apply_replace(range.clone(), value);
        let span = self.last_edits[0].clone();
        if let Some(mut before) = before {
            before.edits.push(span);
            self.push_undo(before);
        } else {
            self.undo.back_mut().expect("Coalescing requires a retained transaction").edits.push(span);
        }
        self.redo.clear();
        self.coalescing = eligible.then_some(CoalescingEdit {
            intent, old_range: range.clone(), new_range: range.start..range.start + value.len(),
            selection_after: self.selection, edits,
        });
    }

    /// Replace ordered literal matches using the same atomic batch path as
    /// language-service edits, without cloning the replacement for every match.
    pub(crate) fn replace_ranges(&mut self, ranges: &[Range<usize>], replacement: &str) {
        self.replace_edits(ranges.iter().map(|range| (range.clone(), replacement)));
    }

    /// Apply ordered, nonoverlapping edits as one undo transaction. Every edit
    /// uses the original document coordinates; descending application keeps them
    /// valid and updates only the rows touched by each individual edit.
    pub(crate) fn replace_edits<'a>(
        &mut self,
        edits: impl DoubleEndedIterator<Item = (Range<usize>, &'a str)> + Clone,
    ) {
        self.commit_composition();
        self.break_coalescing();
        let mut previous_end = 0;
        for (range, _) in edits.clone() {
            assert!(range.start >= previous_end, "Editor edit ranges must be ordered and nonoverlapping");
            assert_eq!(self.scalar_range(range.clone()), range, "Editor edit range must use valid UTF-8 scalar boundaries");
            previous_end = range.end;
        }
        let before_revision = self.revision;
        let mut before = self.history_snapshot();
        before.edits = self.apply_edit_batch(edits);
        if !before.edits.is_empty() {
            self.last_edits = before.edits.clone();
            self.push_undo(before);
            self.redo.clear();
            self.last_edit = Some(DocumentEdit::Reset { before_revision, revision: self.revision });
        }
    }

    fn apply_edit_batch<'a>(&mut self, edits: impl DoubleEndedIterator<Item = (Range<usize>, &'a str)>)
        -> Vec<DocumentEditSpan> {
        let mut spans = Vec::new();
        for (range, replacement) in edits.rev() {
            if !self.text.slice(range.clone()).chars().eq(replacement.chars()) {
                self.apply_replace(range, replacement);
                spans.push(self.last_edits[0].clone());
            }
        }
        spans
    }

    /// Repeated marked replacements belong to one history entry until committed.
    pub fn replace_marked(&mut self, range: Range<usize>, value: &str) {
        self.break_coalescing();
        let range = self.scalar_range(range);
        if self.composition.is_none() {
            self.composition = Some(self.history_snapshot());
        }
        let marked = range.start..range.start + value.len();
        if !self.text.slice(range.clone()).chars().eq(value.chars()) {
            self.apply_replace(range, value);
            let span = self.last_edits[0].clone();
            self.composition.as_mut().expect("Marked edits require a composition transaction").edits.push(span);
            self.redo.clear();
        }
        self.marked = Some(marked);
    }

    pub fn commit_composition(&mut self) {
        if self.composition.is_some() { self.break_coalescing(); }
        self.marked = None;
        if let Some(before) = self.composition.take()
            && before.text != self.text
        {
            self.push_undo(before);
        }
    }

    pub fn undo(&mut self) -> bool {
        self.commit_composition();
        self.break_coalescing();
        let Some(previous) = self.undo.pop_back() else {
            return false;
        };
        let mut next = self.snapshot_for_history(previous.id);
        next.edits = previous.edits.clone();
        let inverse = previous.edits.iter().rev().map(|edit| DocumentEditSpan {
            old_range: edit.new_range.clone(), new_range: edit.old_range.clone(),
        }).collect();
        self.redo.push(next);
        self.restore(previous);
        self.last_edits = inverse;
        true
    }

    pub fn redo(&mut self) -> bool {
        self.commit_composition();
        self.break_coalescing();
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let mut previous = self.snapshot_for_history(next.id);
        previous.edits = next.edits.clone();
        let edits = next.edits.clone();
        self.push_undo(previous);
        self.restore(next);
        self.last_edits = edits;
        true
    }

    pub fn line_count(&self) -> usize {
        self.lines.summary().rows
    }

    /// The byte start of a row, or the document end for an out-of-range row.
    pub fn line_start(&self, row: usize) -> usize {
        if row >= self.line_count() {
            self.text.len()
        } else {
            self.text.line_to_byte_idx(row, LineType::LF)
        }
    }

    /// Return only the requested row, without its LF or CRLF terminator.
    pub fn line_text(&self, row: usize) -> String {
        let mut cursor = self.lines.cursor::<Rows>(());
        cursor.seek(&Rows(row), Bias::Right);
        let Some(line) = cursor.item() else {
            return String::new();
        };
        let start = self.line_start(row);
        self.text.slice(start..start + line.content_bytes).to_string()
    }

    /// The first row with the greatest UTF-8 content length, as in Kit's line
    /// summary. This is a logical candidate, not a measured pixel width.
    pub fn longest_row(&self) -> usize {
        self.lines.summary().longest_row
    }

    pub fn byte_to_utf16(&self, offset: usize) -> usize {
        self.text.byte_to_utf16_idx(self.floor_scalar(offset))
    }

    /// An offset inside a surrogate pair resolves to the scalar's first byte.
    pub fn utf16_to_byte(&self, offset: usize) -> usize {
        self.text.utf16_to_byte_idx(offset.min(self.text.len_utf16()))
    }

    pub fn previous_grapheme(&self, offset: usize) -> usize {
        let offset = self.floor_scalar(offset);
        let mut cursor = GraphemeCursor::new(offset, self.text.len(), true);
        resolve_grapheme(&self.text, &mut cursor, |cursor, chunk, start| {
            cursor.prev_boundary(chunk, start)
        }).unwrap_or(0)
    }

    pub fn next_grapheme(&self, offset: usize) -> usize {
        let offset = self.floor_scalar(offset);
        let mut cursor = GraphemeCursor::new(offset, self.text.len(), true);
        resolve_grapheme(&self.text, &mut cursor, |cursor, chunk, start| {
            cursor.next_boundary(chunk, start)
        }).unwrap_or(self.text.len())
    }

    fn floor_scalar(&self, offset: usize) -> usize {
        let offset = offset.min(self.text.len());
        self.text.char_to_byte_idx(self.text.byte_to_char_idx(offset))
    }

    fn floor_grapheme(&self, offset: usize) -> usize {
        let offset = self.floor_scalar(offset);
        let mut cursor = GraphemeCursor::new(offset, self.text.len(), true);
        if resolve_grapheme(&self.text, &mut cursor, |cursor, chunk, start| {
            cursor.is_boundary(chunk, start)
        }) {
            offset
        } else {
            self.previous_grapheme(offset)
        }
    }

    fn scalar_range(&self, range: Range<usize>) -> Range<usize> {
        let start = self.floor_scalar(range.start);
        start..self.floor_scalar(range.end).max(start)
    }

    fn history_snapshot(&mut self) -> HistorySnapshot {
        let id = HistoryEntryId(self.next_history_id);
        self.next_history_id = self.next_history_id.checked_add(1)
            .expect("Editor history identity exhausted");
        self.snapshot_for_history(id)
    }

    fn snapshot_for_history(&self, id: HistoryEntryId) -> HistorySnapshot {
        HistorySnapshot {
            id,
            text: self.text.clone(),
            lines: self.lines.clone(),
            selection: self.selection,
            edits: Vec::new(),
        }
    }

    fn restore(&mut self, snapshot: HistorySnapshot) {
        let before_revision = self.revision;
        self.text = snapshot.text;
        self.lines = snapshot.lines;
        self.selection = snapshot.selection;
        self.marked = None;
        self.revision += 1;
        self.last_edit = Some(DocumentEdit::Reset { before_revision, revision: self.revision });
        #[cfg(test)]
        { self.rebuilt_rows = 0; }
    }

    fn push_undo(&mut self, snapshot: HistorySnapshot) {
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(snapshot);
    }

    fn apply_replace(&mut self, range: Range<usize>, value: &str) {
        let first = self.text.byte_to_line_idx(range.start, LineType::LF);
        let last = self.text.byte_to_line_idx(range.end, LineType::LF);
        let before_revision = self.revision;
        let start_column = range.start - self.line_start(first);
        let old_end_column = range.end - self.line_start(last);
        let removed_breaks = self.text.slice(range.clone()).len_lines(LineType::LF) - 1;
        let inserted_breaks = value.bytes().filter(|byte| *byte == b'\n').count();
        let new_rows = last - first + 1 + inserted_breaks - removed_breaks;
        let caret = range.start + value.len();
        self.text.remove(range.clone());
        self.text.insert(range.start, value);

        let mut cursor = self.lines.cursor::<Rows>(());
        let mut lines = cursor.slice(&Rows(first), Bias::Right);
        cursor.seek(&Rows(last + 1), Bias::Right);
        lines.append(line_metadata(&self.text, first..first + new_rows), ());
        lines.append(cursor.suffix(), ());
        drop(cursor);
        self.lines = lines;
        self.selection = Selection { anchor: caret, head: caret };
        let aligned = self.floor_grapheme(caret);
        if aligned != caret {
            let next = self.next_grapheme(caret);
            self.selection = Selection { anchor: next, head: next };
        }
        self.marked = None;
        self.revision += 1;
        let new_end_row = self.text.byte_to_line_idx(caret, LineType::LF);
        let new_end_column = caret - self.line_start(new_end_row);
        self.last_edits.clear();
        self.last_edits.push(DocumentEditSpan { old_range: range.clone(), new_range: range.start..caret });
        self.last_edit = Some(DocumentEdit::Change {
            before_revision, revision: self.revision,
            old_range: range.clone(), new_range: range.start..caret,
            start_row: first, old_end_row: last, new_end_row,
            start_column, old_end_column, new_end_column,
        });
        #[cfg(test)]
        { self.rebuilt_rows = new_rows; }
    }
}

fn is_scalar_offset(text: &Rope, offset: usize) -> bool {
    offset <= text.len() && text.char_to_byte_idx(text.byte_to_char_idx(offset)) == offset
}

fn line_metadata(text: &Rope, rows: Range<usize>) -> SumTree<Line> {
    let count = text.len_lines(LineType::LF);
    SumTree::from_iter(rows.map(|row| {
        let start = text.line_to_byte_idx(row, LineType::LF);
        let mut end = if row + 1 < count {
            text.line_to_byte_idx(row + 1, LineType::LF)
        } else {
            text.len()
        };
        if end > start && text.byte(end - 1) == b'\n' {
            end -= 1;
            if end > start && text.byte(end - 1) == b'\r' {
                end -= 1;
            }
        }
        Line { content_bytes: end - start }
    }), ())
}

/// Drive the Unicode segmentation cursor across Rope chunks without flattening
/// a line or document. Pre-context may span several chunks (e.g. regional flags).
fn resolve_grapheme<T>(
    text: &Rope,
    cursor: &mut GraphemeCursor,
    mut operation: impl FnMut(&mut GraphemeCursor, &str, usize) -> Result<T, GraphemeIncomplete>,
) -> T {
    let (mut chunk, mut start) = text.chunk(cursor.cur_cursor());
    loop {
        match operation(cursor, chunk, start) {
            Ok(result) => return result,
            Err(GraphemeIncomplete::PreContext(end)) => {
                let (context, context_start) = text.chunk(end - 1);
                cursor.provide_context(&context[..end - context_start], context_start);
            }
            Err(GraphemeIncomplete::PrevChunk) => {
                (chunk, start) = text.chunk(start - 1);
            }
            Err(GraphemeIncomplete::NextChunk) => {
                (chunk, start) = text.chunk(start + chunk.len());
            }
            Err(GraphemeIncomplete::InvalidOffset) => {
                panic!("Grapheme cursor {} is outside Rope chunk {start}..{}", cursor.cur_cursor(), start + chunk.len());
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CharacterClass { Space, Word, Punctuation }

#[cfg(test)]
mod tests;
