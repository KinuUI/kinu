use super::{BlockEditorError, BlockEditorState, DocumentSelection};
use crate::editor_core::{EditorSnapshot, EditorTransaction, Selection};
use gpui::{Context, SharedString, Window};
use std::{ops::Range, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineMark {
    Bold,
    Italic,
    Strikethrough,
    Code,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableCommand {
    InsertRowBefore,
    InsertRowAfter,
    DeleteRows,
    InsertColumnBefore,
    InsertColumnAfter,
    DeleteColumns,
}
/// Semantic operations shared by shortcuts, menus, toolbars and application code.
/// Boundary of a list item used as a structural drop destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListItemEdge {
    Before,
    After,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentCommand {
    ToggleMark(InlineMark),
    MoveBlocks {
        before: usize,
    },
    MoveListItem {
        source: Range<usize>,
        target: Range<usize>,
        edge: ListItemEdge,
    },
    DeleteSelection,
    DuplicateBlocks,
    Table(TableCommand),
    PasteCells(String),
    InsertMarkdown(String),
    IndentList,
    OutdentList,
    IndentCode,
    OutdentCode,
    Registered(SharedString),
}
/// An immutable command input. Extension callbacks return one atomic transaction;
/// they do not receive a mutable editor, renderer or an independent history stack.
#[derive(Clone)]
pub struct CommandContext {
    pub snapshot: EditorSnapshot,
    pub selection: Selection,
    pub document_selection: DocumentSelection,
    /// The active slash trigger replaces this range when invoked from that menu.
    pub replacement_range: Range<usize>,
}
type CommandPlanner = Rc<dyn Fn(&CommandContext) -> Result<EditorTransaction, BlockEditorError>>;
#[derive(Clone)]
pub struct RegisteredCommand {
    pub id: SharedString,
    pub(super) plan: CommandPlanner,
}
impl RegisteredCommand {
    pub fn new(
        id: impl Into<SharedString>,
        plan: impl Fn(&CommandContext) -> Result<EditorTransaction, BlockEditorError> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            plan: Rc::new(plan),
        }
    }
}
#[derive(Clone, PartialEq, Eq)]
struct CommandCheckContext {
    revision: u64,
    selection: Selection,
    structural: DocumentSelection,
    tab_size: crate::EditorTabSize,
}
/// Derived availability for the finite standard toolbar commands in one edit context.
/// Source/selection/settings changes replace it; guards and extension IDs stay live.
pub(super) struct CommandChecks {
    context: CommandCheckContext,
    results: Vec<(DocumentCommand, Result<(), BlockEditorError>)>,
}
impl BlockEditorState {
    pub fn tab_size(&self) -> crate::EditorTabSize {
        self.tab_size
    }
    pub fn set_tab_size(&mut self, tab_size: crate::EditorTabSize, cx: &mut Context<Self>) {
        self.tab_size = tab_size;
        cx.notify();
    }
    pub fn register_command(&mut self, command: RegisteredCommand) -> Result<(), BlockEditorError> {
        if command.id.is_empty() || self.commands.contains_key(&command.id) {
            return Err(BlockEditorError::Command(format!(
                "Command ID must be nonempty and unique: {:?}",
                command.id
            )));
        }
        self.commands.insert(command.id.clone(), command);
        Ok(())
    }
    pub fn document_selection(&self) -> &DocumentSelection {
        &self.document_selection
    }
    /// Commands reject stale revisions, disabled/read-only views and active IME
    /// composition before calling any application extension or changing history.
    pub fn execute(
        &mut self,
        revision: u64,
        command: DocumentCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        self.ensure_command(revision)?;
        self.refresh(cx)?;
        let selection = self.selection()?;
        let before_selection = self.document_selection.clone();
        if command == DocumentCommand::DeleteSelection
            && matches!(self.document_selection, DocumentSelection::Text)
        {
            return self.insert_text("", window, cx);
        }
        let transaction = match &command {
            DocumentCommand::Registered(id) => {
                let registered = self
                    .commands
                    .get(id)
                    .ok_or_else(|| BlockEditorError::Command(format!("Unknown command {id:?}")))?;
                (registered.plan)(&self.command_context(
                    selection.anchor.min(selection.head)..selection.anchor.max(selection.head),
                )?)?
            }
            _ => self.projection.command_transaction(
                &command,
                selection,
                &self.document_selection,
                self.tab_size,
            )?,
        };
        if transaction.edits.is_empty() {
            self.session
                .read(|document| document.core().validate_transaction(&transaction))?
                .map_err(super::DocumentError::Transaction)?;
            let target = transaction.selection.ok_or_else(|| {
                BlockEditorError::Command(
                    "Command transaction requires a resulting selection".into(),
                )
            })?;
            if target != selection {
                self.document_selection = DocumentSelection::Text;
                self.select_source(target, window, cx)?;
            }
            return Ok(());
        }
        self.apply_command_transaction(transaction, window, cx)?;
        let list_after =
            if let DocumentSelection::ListItems { anchor, head, .. } = &before_selection {
                if matches!(
                    command,
                    DocumentCommand::MoveListItem { .. } | DocumentCommand::DuplicateBlocks | DocumentCommand::IndentList | DocumentCommand::OutdentList
                ) {
                    let selection = self.selection()?;
                    let hierarchy = matches!(command, DocumentCommand::IndentList | DocumentCommand::OutdentList);
                    let caret = if hierarchy { selection.anchor.min(selection.head) } else { selection.head };
                    self.projection
                        .list_items()
                        .into_iter()
                        .filter(|item| {
                            if hierarchy { item.source.start <= caret && caret <= item.source.end }
                            else { item.source.start == caret }
                        })
                        .min_by_key(|item| if hierarchy { item.source.len() } else { item.source.start })
                        .and_then(|item| {
                            item.parent.source_range.clone().map(|parent| {
                                DocumentSelection::ListItems {
                                    parent,
                                    anchor: item.index,
                                    head: item.index + anchor.abs_diff(*head),
                                }
                            })
                        })
                } else {
                    None
                }
            } else {
                None
            };
        let after_selection = list_after.unwrap_or_else(|| match (&command, &before_selection) {
            (
                DocumentCommand::MoveBlocks { before },
                DocumentSelection::Blocks { anchor, head },
            ) => {
                let range = (*anchor).min(*head)..(*anchor).max(*head) + 1;
                let start = if *before > range.end {
                    *before - range.len()
                } else if *before < range.start {
                    *before
                } else {
                    range.start
                };
                DocumentSelection::Blocks {
                    anchor: start,
                    head: start + range.len() - 1,
                }
            }
            (DocumentCommand::DuplicateBlocks, DocumentSelection::Blocks { anchor, head }) => {
                let start = anchor.max(head) + 1;
                DocumentSelection::Blocks {
                    anchor: start,
                    head: start + anchor.abs_diff(*head),
                }
            }
            _ => DocumentSelection::Text,
        });
        if !matches!(before_selection, DocumentSelection::Text) {
            window.focus(&self.focus, cx);
        }
        self.document_selection = after_selection.clone();
        let history = self.session.read(|document| document.history_state())?;
        if let Some(id) = history.undo.last() {
            self.selection_bookmarks
                .insert(*id, (before_selection, after_selection));
        }
        self.selection_bookmarks
            .retain(|id, _| history.undo.contains(id) || history.redo.contains(id));
        cx.notify();
        Ok(())
    }
    /// Checks standard command targets without invoking an application planner.
    pub fn check_command(
        &self,
        revision: u64,
        command: &DocumentCommand,
    ) -> Result<(), BlockEditorError> {
        self.ensure_command(revision)?;
        if self.projection.revision != revision {
            return Err(BlockEditorError::Command(
                "Command projection has not observed the current document revision".into(),
            ));
        }
        if let DocumentCommand::Registered(id) = command {
            return if self.commands.contains_key(id) {
                Ok(())
            } else {
                Err(BlockEditorError::Command(format!("Unknown command {id:?}")))
            };
        }
        let selection = self.selection()?;
        // Payloads and arbitrary destinations are not retained by render-time queries.
        let cacheable = matches!(command,
            DocumentCommand::ToggleMark(_) | DocumentCommand::Table(_)
                | DocumentCommand::DeleteSelection | DocumentCommand::DuplicateBlocks
                | DocumentCommand::IndentList | DocumentCommand::OutdentList
                | DocumentCommand::IndentCode | DocumentCommand::OutdentCode);
        let context = CommandCheckContext {
            revision,
            selection,
            structural: self.document_selection.clone(),
            tab_size: self.tab_size,
        };
        if cacheable {
            let cached = self.command_checks.borrow();
            if let Some(cached) = cached.as_ref().filter(|cached| cached.context == context)
                && let Some((_, result)) = cached.results.iter().find(|(candidate, _)| candidate == command)
            {
                return result.clone();
            }
        }
        let result = self.projection.command_transaction(
            command, selection, &self.document_selection, self.tab_size,
        ).map(|_| ());
        if cacheable {
            let mut cached = self.command_checks.borrow_mut();
            if cached.as_ref().is_none_or(|cached| cached.context != context) {
                *cached = Some(CommandChecks { context, results: Vec::new() });
            }
            cached.as_mut().expect("Current command context is initialized")
                .results.push((command.clone(), result.clone()));
        }
        result
    }
    pub(super) fn command_context(
        &self,
        replacement_range: Range<usize>,
    ) -> Result<CommandContext, BlockEditorError> {
        let selection = self.selection()?;
        let snapshot = self
            .snapshot()?
            .for_view(selection, None)
            .map_err(super::DocumentError::Composition)?;
        Ok(CommandContext {
            snapshot,
            selection,
            document_selection: self.document_selection.clone(),
            replacement_range,
        })
    }
    pub fn unregister_command(&mut self, id: &str) -> Option<RegisteredCommand> {
        self.commands.remove(id)
    }
    pub(super) fn ensure_command(&self, revision: u64) -> Result<(), BlockEditorError> {
        let snapshot = self.snapshot()?;
        if revision != snapshot.revision() {
            return Err(BlockEditorError::Command(format!(
                "Command revision {revision} is stale; current revision is {}",
                snapshot.revision()
            )));
        }
        if self.read_only || self.disabled {
            return Err(BlockEditorError::Command(format!(
                "Command rejected: read_only={}, disabled={}",
                self.read_only, self.disabled
            )));
        }
        if self
            .session
            .read(|document| document.composition_owner())?
            .is_some()
        {
            return Err(BlockEditorError::Command(
                "Command rejected during active IME composition".into(),
            ));
        }
        Ok(())
    }
    pub(super) fn apply_command_transaction(
        &mut self,
        transaction: EditorTransaction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        self.session
            .read(|document| document.core().validate_transaction(&transaction))?
            .map_err(super::DocumentError::Transaction)?;
        let mut source = self.projection.source.to_string();
        for edit in transaction.edits.iter().rev() {
            source.replace_range(edit.range.clone(), &edit.text);
        }
        super::projection::Projection::parse(
            &crate::editor_core::EditorCore::new(&source).snapshot(),
            None,
        )?;
        let caret_source = transaction
            .selection
            .ok_or_else(|| {
                BlockEditorError::Command(
                    "Command transaction requires a resulting selection".into(),
                )
            })?
            .head;
        self.apply_plan(
            super::projection::EditPlan {
                transaction,
                source,
                caret_source,
            },
            crate::editor_core::EditIntent::Atomic,
            window,
            cx,
        )
    }
}

impl BlockEditorState {
    pub(super) fn copy_selection(&self, cx: &mut Context<Self>) -> Result<(), BlockEditorError> {
        let selection = self.selection()?;
        if matches!(self.document_selection, DocumentSelection::Cells { .. }) {
            let text = self
                .projection
                .selected_cells_text(selection, &self.document_selection)?;
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        } else {
            let markdown = self
                .projection
                .selection_markdown(selection, &self.document_selection)?;
            let text = self.selected_text()?;
            cx.write_to_clipboard(gpui::ClipboardItem::new_string_with_metadata(
                text,
                format!("kinu-markdown-fragment-v1\n{markdown}"),
            ));
        }
        Ok(())
    }
}
