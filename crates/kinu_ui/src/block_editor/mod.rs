//! Markdown source ownership and view-local source selections. Presentation,
//! parsing, native input and file operations are separate from this dispatcher.

use crate::editor_core::{
    DocumentEditSpan, EditIntent, EditorCompositionError, EditorCore, EditorCoreChange,
    EditorHistoryState, EditorSnapshot, EditorTransaction, EditorTransactionError, HistoryEntryId,
    Selection, TextEdit,
};
#[cfg(feature = "editor")]
use crate::{EditorDocumentHost, EditorSourceCommand};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

/// A view registered with one MarkdownDocument. Handles are document-local.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DocumentViewId(u64);

/// An immutable document revision paired with one view's selection and marked
/// range. Another view's composition is never exposed as this view's native mark.
#[derive(Clone)]
pub struct DocumentViewSnapshot {
    document: EditorSnapshot,
    selection: Selection,
    marked: Option<std::ops::Range<usize>>,
}
impl DocumentViewSnapshot {
    pub fn document(&self) -> &EditorSnapshot {
        &self.document
    }
    pub fn selection(&self) -> Selection {
        self.selection
    }
    pub fn marked(&self) -> Option<std::ops::Range<usize>> {
        self.marked.clone()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentError {
    UnknownView {
        view: DocumentViewId,
    },
    Transaction(EditorTransactionError),
    Composition(EditorCompositionError),
    CompositionOwned {
        owner: DocumentViewId,
        requested: DocumentViewId,
    },
}
impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownView { view } => {
                write!(f, "Markdown document view {view:?} is not registered")
            }
            Self::Transaction(error) => error.fmt(f),
            Self::Composition(error) => error.fmt(f),
            Self::CompositionOwned { owner, requested } => write!(
                f,
                "Markdown composition belongs to view {owner:?}; requested by {requested:?}"
            ),
        }
    }
}
impl std::error::Error for DocumentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transaction(error) => Some(error),
            Self::Composition(error) => Some(error),
            Self::UnknownView { .. } | Self::CompositionOwned { .. } => None,
        }
    }
}
impl From<EditorTransactionError> for DocumentError {
    fn from(error: EditorTransactionError) -> Self {
        Self::Transaction(error)
    }
}

struct SelectionBookmark {
    before: Selection,
    after: Selection,
}
struct CompositionOwner {
    view: DocumentViewId,
    before: Selection,
}

/// Owns the only editable source and text history. Views retain independent
/// selections; all changes enter through this serial dispatcher. The source is
/// never regenerated from a rendered tree. Immutable snapshots share Rope storage.
pub struct MarkdownDocument {
    core: EditorCore,
    views: BTreeMap<DocumentViewId, Selection>,
    next_view_id: u64,
    bookmarks: BTreeMap<HistoryEntryId, SelectionBookmark>,
    composition: Option<CompositionOwner>,
    last_editing_view: Option<DocumentViewId>,
}

impl MarkdownDocument {
    pub fn new(source: &str) -> Self {
        Self {
            core: EditorCore::new(source),
            views: BTreeMap::new(),
            next_view_id: 0,
            bookmarks: BTreeMap::new(),
            composition: None,
            last_editing_view: None,
        }
    }

    pub fn snapshot(&self) -> EditorSnapshot {
        self.core.snapshot()
    }
    pub fn history_state(&self) -> EditorHistoryState {
        self.core.history_state()
    }
    pub fn core(&self) -> &EditorCore {
        &self.core
    }
    pub fn composition_owner(&self) -> Option<DocumentViewId> {
        self.composition.as_ref().map(|owner| owner.view)
    }

    pub fn view_snapshot(
        &self,
        view: DocumentViewId,
    ) -> Result<DocumentViewSnapshot, DocumentError> {
        Ok(DocumentViewSnapshot {
            document: self.core.snapshot(),
            selection: self.selection(view)?,
            marked: if self.composition_owner() == Some(view) {
                self.core.marked()
            } else {
                None
            },
        })
    }

    pub fn attach_view(&mut self) -> DocumentViewId {
        let view = DocumentViewId(self.next_view_id);
        self.next_view_id = self
            .next_view_id
            .checked_add(1)
            .expect("Markdown document view identity exhausted");
        self.views.insert(view, Selection::default());
        view
    }

    pub fn detach_view(&mut self, view: DocumentViewId) -> Result<(), DocumentError> {
        self.selection(view)?;
        if self.composition_owner() == Some(view) {
            self.commit_composition(view)?;
        }
        self.views
            .remove(&view)
            .ok_or(DocumentError::UnknownView { view })?;
        Ok(())
    }

    pub fn selection(&self, view: DocumentViewId) -> Result<Selection, DocumentError> {
        self.views
            .get(&view)
            .copied()
            .ok_or(DocumentError::UnknownView { view })
    }

    /// Validate selection without changing the source, revision or undo history.
    pub fn select(
        &mut self,
        view: DocumentViewId,
        selection: Selection,
    ) -> Result<(), DocumentError> {
        let before = self.selection(view)?;
        let transaction = EditorTransaction {
            revision: self.core.revision(),
            edits: Vec::new(),
            selection: Some(selection),
        };
        self.core.validate_transaction(&transaction)?;
        let selection = self.core.normalize_selection(selection);
        if before != selection && self.last_editing_view == Some(view) {
            self.core.break_coalescing();
        }
        self.views.insert(view, selection);
        Ok(())
    }

    /// Ordered edits use the supplied revision's source coordinates. Validation
    /// precedes every mutation, including changes to the command's input selection.
    pub fn apply(
        &mut self,
        view: DocumentViewId,
        transaction: &EditorTransaction,
    ) -> Result<EditorCoreChange, DocumentError> {
        let before = self.selection(view)?;
        self.core.validate_transaction(transaction)?;
        self.prepare_view_edit(view);
        self.core.set_selection(before);
        let change = self.core.apply_transaction(transaction)?;
        self.finish_edit(view, before, &change);
        Ok(change)
    }

    /// Ordinary source input reuses the core's existing coalescing policy. A
    /// change of editing view is a group boundary even at the same caret offset.
    pub fn replace_input(
        &mut self,
        view: DocumentViewId,
        revision: u64,
        edit: &TextEdit,
        intent: EditIntent,
    ) -> Result<EditorCoreChange, DocumentError> {
        let before = self.selection(view)?;
        self.core.validate_transaction(&EditorTransaction {
            revision,
            edits: vec![edit.clone()],
            selection: None,
        })?;
        self.prepare_view_edit(view);
        self.core.set_selection(before);
        self.core
            .replace_with_intent(edit.range.clone(), &edit.text, intent);
        let change = EditorCoreChange {
            before_revision: revision,
            snapshot: self.core.snapshot(),
            edits: if revision == self.core.revision() {
                Vec::new()
            } else {
                self.core.last_edits().to_vec()
            },
        };
        self.finish_edit(view, before, &change);
        Ok(change)
    }

    /// Applies one mapped input edit with an explicit resulting selection while
    /// retaining the existing core's typing/deletion grouping policy.
    pub fn replace_input_selected(
        &mut self,
        view: DocumentViewId,
        revision: u64,
        edit: &TextEdit,
        selection: Selection,
        intent: EditIntent,
    ) -> Result<EditorCoreChange, DocumentError> {
        self.core.validate_transaction(&EditorTransaction {
            revision,
            edits: vec![edit.clone()],
            selection: Some(selection),
        })?;
        let mut change = self.replace_input(view, revision, edit, intent)?;
        self.core.set_selection(selection);
        self.views.insert(view, self.core.selection());
        if let Some(id) = self.core.history_state().undo.last()
            && let Some(bookmark) = self.bookmarks.get_mut(id)
        {
            bookmark.after = self.core.selection();
        }
        change.snapshot = self.core.snapshot();
        Ok(change)
    }

    fn prepare_view_edit(&mut self, view: DocumentViewId) {
        if self.last_editing_view != Some(view) {
            self.core.break_coalescing();
        }
        self.last_editing_view = Some(view);
    }

    fn finish_edit(&mut self, view: DocumentViewId, before: Selection, change: &EditorCoreChange) {
        if change.before_revision != self.core.revision() {
            self.map_views(&change.edits);
            let history = self.core.history_state();
            let id = *history
                .undo
                .last()
                .expect("Text transaction must retain a history group");
            let after = self.core.selection();
            self.bookmarks
                .entry(id)
                .and_modify(|bookmark| bookmark.after = after)
                .or_insert(SelectionBookmark { before, after });
            self.prune_bookmarks();
        }
        self.views.insert(view, self.core.selection());
    }

    /// Submit already source-mapped native composition edits. The native host
    /// translates leaf-local UTF-16 positions; this dispatcher accepts raw bytes.
    pub fn compose(
        &mut self,
        view: DocumentViewId,
        transaction: &EditorTransaction,
        marked: std::ops::Range<usize>,
    ) -> Result<EditorCoreChange, DocumentError> {
        let before = self.selection(view)?;
        self.check_composition_owner(view)?;
        self.core
            .validate_composition_transaction(transaction, marked.clone())
            .map_err(DocumentError::Composition)?;
        if self.composition.is_none() {
            self.prepare_view_edit(view);
            self.core.set_selection(before);
            self.composition = Some(CompositionOwner { view, before });
        }
        let change = self
            .core
            .apply_composition_transaction(transaction, marked)
            .map_err(DocumentError::Composition)?;
        self.map_views(&change.edits);
        self.views.insert(view, self.core.selection());
        self.prune_bookmarks();
        Ok(change)
    }

    pub fn commit_composition(&mut self, view: DocumentViewId) -> Result<(), DocumentError> {
        self.selection(view)?;
        self.check_composition_owner(view)?;
        if let Some(owner) = self.composition.take() {
            let id = self
                .core
                .history_state()
                .composition
                .expect("Composition owner requires a core group");
            self.core.commit_composition();
            if self.core.history_state().undo.contains(&id) {
                self.bookmarks.insert(
                    id,
                    SelectionBookmark {
                        before: owner.before,
                        after: self.core.selection(),
                    },
                );
            }
            self.prune_bookmarks();
        }
        Ok(())
    }

    fn check_composition_owner(&self, view: DocumentViewId) -> Result<(), DocumentError> {
        if let Some(owner) = self.composition_owner()
            && owner != view
        {
            return Err(DocumentError::CompositionOwned {
                owner,
                requested: view,
            });
        }
        Ok(())
    }

    fn prune_bookmarks(&mut self) {
        let history = self.core.history_state();
        let retained: BTreeSet<_> = history.undo.iter().chain(&history.redo).copied().collect();
        self.bookmarks.retain(|id, _| retained.contains(id));
    }

    /// Undo the common timeline from any view, restoring that group's input
    /// selection in the invoking view. Other views are mapped through the change.
    pub fn undo(
        &mut self,
        view: DocumentViewId,
    ) -> Result<Option<EditorCoreChange>, DocumentError> {
        self.commit_composition(view)?;
        let Some(id) = self.core.history_state().undo.last().copied() else {
            return Ok(None);
        };
        let selection = self.bookmarks[&id].before;
        let revision = self.core.revision();
        assert!(self.core.undo(), "Retained history group must be undoable");
        let change = self.finish_history(view, selection, revision);
        Ok(Some(change))
    }

    pub fn redo(
        &mut self,
        view: DocumentViewId,
    ) -> Result<Option<EditorCoreChange>, DocumentError> {
        self.commit_composition(view)?;
        let Some(id) = self.core.history_state().redo.last().copied() else {
            return Ok(None);
        };
        let selection = self.bookmarks[&id].after;
        let revision = self.core.revision();
        assert!(self.core.redo(), "Retained history group must be redoable");
        let change = self.finish_history(view, selection, revision);
        Ok(Some(change))
    }

    fn finish_history(
        &mut self,
        view: DocumentViewId,
        selection: Selection,
        before_revision: u64,
    ) -> EditorCoreChange {
        let edits = self.core.last_edits().to_vec();
        self.map_views(&edits);
        self.core.set_selection(selection);
        self.views.insert(view, self.core.selection());
        EditorCoreChange {
            before_revision,
            snapshot: self.core.snapshot(),
            edits,
        }
    }

    fn map_views(&mut self, edits: &[DocumentEditSpan]) {
        for selection in self.views.values_mut() {
            for edit in edits {
                *selection = Selection {
                    anchor: map_position(selection.anchor, edit),
                    head: map_position(selection.head, edit),
                };
            }
            *selection = self.core.normalize_selection(*selection);
        }
    }
}

#[cfg(feature = "editor")]
impl EditorDocumentHost for MarkdownDocument {
    type View = DocumentViewId;
    type Error = DocumentError;

    fn attach_source_view(&mut self) -> DocumentViewId {
        self.attach_view()
    }
    fn release_source_view(&mut self, view: DocumentViewId) -> Result<(), DocumentError> {
        self.detach_view(view)
    }
    fn source_snapshot(&self, view: DocumentViewId) -> Result<EditorSnapshot, DocumentError> {
        let snapshot = self.view_snapshot(view)?;
        snapshot
            .document()
            .for_view(snapshot.selection(), snapshot.marked())
            .map_err(DocumentError::Composition)
    }
    fn source_command(
        &mut self,
        view: DocumentViewId,
        revision: u64,
        command: &EditorSourceCommand,
    ) -> Result<EditorSnapshot, DocumentError> {
        self.selection(view)?;
        if revision != self.core.revision() {
            return Err(DocumentError::Transaction(
                EditorTransactionError::StaleRevision {
                    expected: self.core.revision(),
                    received: revision,
                },
            ));
        }
        match command {
            EditorSourceCommand::Activate => {
                if let Some(owner) = self.composition_owner()
                    && owner != view
                {
                    self.commit_composition(owner)?;
                }
            }
            EditorSourceCommand::Select(selection) => {
                self.source_select_scalar(view, self.core.normalize_selection(*selection))?;
            }
            EditorSourceCommand::SelectScalar(selection) => {
                self.source_select_scalar(view, *selection)?
            }
            EditorSourceCommand::Replace { edit, intent } => {
                self.validate_source_edits(view, revision, std::slice::from_ref(edit))?;
                self.commit_composition(view)?;
                self.replace_input(view, revision, edit, *intent)?;
            }
            EditorSourceCommand::ReplaceBatch(edits) => {
                self.validate_source_edits(view, revision, edits)?;
                self.commit_composition(view)?;
                self.apply(
                    view,
                    &EditorTransaction {
                        revision,
                        edits: edits.clone(),
                        selection: None,
                    },
                )?;
            }
            EditorSourceCommand::InsertUtf16 { range, text } => {
                self.check_composition_owner(view)?;
                let range = self.source_input_range(view, range.clone())?;
                let edit = TextEdit {
                    range: range.clone(),
                    text: text.clone(),
                };
                if self.composition_owner() == Some(view) {
                    self.compose(
                        view,
                        &EditorTransaction {
                            revision,
                            edits: vec![edit],
                            selection: None,
                        },
                        range.start..range.start + text.len(),
                    )?;
                    self.commit_composition(view)?;
                } else {
                    let intent = if range.is_empty() {
                        EditIntent::Typing
                    } else {
                        EditIntent::Atomic
                    };
                    self.replace_input(view, revision, &edit, intent)?;
                }
            }
            EditorSourceCommand::ComposeUtf16 {
                range,
                text,
                selected,
            } => {
                self.check_composition_owner(view)?;
                let range = self.source_input_range(view, range.clone())?;
                let start = range.start;
                self.compose(
                    view,
                    &EditorTransaction {
                        revision,
                        edits: vec![TextEdit {
                            range,
                            text: text.clone(),
                        }],
                        selection: None,
                    },
                    start..start + text.len(),
                )?;
                if let Some(selected) = selected {
                    let base = self.core.byte_to_utf16(start);
                    let selection = Selection {
                        anchor: self.core.utf16_to_byte(base.saturating_add(selected.start)),
                        head: self.core.utf16_to_byte(base.saturating_add(selected.end)),
                    };
                    self.source_select_scalar(view, selection)?;
                }
            }
            EditorSourceCommand::CommitComposition => {
                if self.composition_owner() == Some(view) {
                    self.commit_composition(view)?;
                }
            }
            EditorSourceCommand::BreakCoalescing => self.core.break_coalescing(),
            EditorSourceCommand::Undo => {
                self.commit_composition(view)?;
                if let Some(id) = self.core.history_state().undo.last()
                    && let Some(bookmark) = self.bookmarks.get_mut(id)
                {
                    bookmark.after = self.views[&view];
                }
                self.undo(view)?;
            }
            EditorSourceCommand::Redo => {
                self.redo(view)?;
            }
        }
        self.source_snapshot(view)
    }
}

#[cfg(feature = "editor")]
impl MarkdownDocument {
    fn validate_source_edits(
        &self,
        view: DocumentViewId,
        revision: u64,
        edits: &[TextEdit],
    ) -> Result<(), DocumentError> {
        self.check_composition_owner(view)?;
        self.core.validate_source_transaction(&EditorTransaction {
            revision,
            edits: edits.to_vec(),
            selection: None,
        })?;
        Ok(())
    }

    fn source_select_scalar(
        &mut self,
        view: DocumentViewId,
        selection: Selection,
    ) -> Result<(), DocumentError> {
        self.check_composition_owner(view)?;
        self.core
            .snapshot()
            .for_view(selection, self.core.marked())
            .map_err(DocumentError::Composition)?;
        let before = self.selection(view)?;
        if before != selection && self.last_editing_view == Some(view) {
            self.core.break_coalescing();
        }
        self.core.set_scalar_selection(selection);
        self.views.insert(view, self.core.selection());
        Ok(())
    }

    fn source_input_range(
        &self,
        view: DocumentViewId,
        range: Option<std::ops::Range<usize>>,
    ) -> Result<std::ops::Range<usize>, DocumentError> {
        if let Some(range) = range {
            let start = self.core.utf16_to_byte(range.start);
            return Ok(start..self.core.utf16_to_byte(range.end).max(start));
        }
        if self.composition_owner() == Some(view)
            && let Some(marked) = self.core.marked()
        {
            return Ok(marked);
        }
        let selection = self.selection(view)?;
        Ok(selection.anchor.min(selection.head)..selection.anchor.max(selection.head))
    }
}

/// Source selections associate with following text at insertion boundaries.
/// Spans are sequential application coordinates, including inverse history edits.
fn map_position(position: usize, edit: &DocumentEditSpan) -> usize {
    if position < edit.old_range.start {
        position
    } else if position <= edit.old_range.end {
        edit.new_range.end
    } else {
        edit.new_range.end + (position - edit.old_range.end)
    }
}

#[cfg(feature = "text-view")]
mod projection;
#[cfg(feature = "text-view")]
pub use projection::{
    BoundaryBias, DisplayByte, InlineSourceMap, SourceByte, SourceMapError, SourceUnit,
    SourceUnitKind,
};

#[cfg(test)]
mod tests;

mod input;
mod view;
pub use projection::{BlockEditorError, MarkdownBlockKind, SlashCommand};
pub use view::{BlockEditor, BlockEditorState, BlockHandleFacts, SlashMenuFacts};

mod commands;
mod selection;
mod transforms;
pub use commands::{CommandContext, DocumentCommand, ListItemEdge, InlineMark, RegisteredCommand, TableCommand};
pub use selection::{CellPosition, DocumentSelection};
