use std::ops::Range;

/// A rectangular table selection. Rows include the header; columns are zero based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellPosition {
    pub row: usize,
    pub column: usize,
}

/// View-local structural selection, expressed in the current document revision.
/// Text positions and history remain owned by the shared Markdown document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentSelection {
    Text,
    Blocks {
        anchor: usize,
        head: usize,
    },
    ListItems {
        parent: Range<usize>,
        anchor: usize,
        head: usize,
    },
    Cells {
        table: usize,
        anchor: CellPosition,
        head: CellPosition,
    },
}
impl DocumentSelection {
    pub fn blocks(&self) -> Option<Range<usize>> {
        match *self {
            Self::Blocks { anchor, head } => anchor
                .max(head)
                .checked_add(1)
                .map(|end| anchor.min(head)..end),
            _ => None,
        }
    }
}

impl super::BlockEditorState {
    pub fn select_blocks(
        &mut self,
        revision: u64,
        anchor: usize,
        head: usize,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> Result<(), super::BlockEditorError> {
        self.check_selection_revision(revision)?;
        self.refresh(cx)?;
        let end = anchor.max(head).checked_add(1).ok_or_else(|| {
            super::BlockEditorError::Command(format!(
                "Block selection indices overflow: anchor={anchor}, head={head}"
            ))
        })?;
        let range = self.projection.block_range(anchor.min(head)..end)?;
        let selection = if anchor <= head {
            crate::editor_core::Selection {
                anchor: range.start,
                head: range.end,
            }
        } else {
            crate::editor_core::Selection {
                anchor: range.end,
                head: range.start,
            }
        };
        self.active = None;
        self.select_source(selection, window, cx)?;
        self.document_selection = DocumentSelection::Blocks { anchor, head };
        window.focus(&self.focus, cx);
        cx.notify();
        Ok(())
    }
    /// Selects sibling list items, including their descendants, in one revision.
    pub fn select_list_items(
        &mut self,
        revision: u64,
        anchor: Range<usize>,
        head: Range<usize>,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> Result<(), super::BlockEditorError> {
        self.check_selection_revision(revision)?;
        self.refresh(cx)?;
        let items = self.projection.list_items();
        let first = items
            .iter()
            .find(|item| item.source == anchor)
            .ok_or_else(|| {
                super::BlockEditorError::Command(format!(
                    "List selection anchor {anchor:?} no longer exists"
                ))
            })?;
        let last = items
            .iter()
            .find(|item| item.source == head)
            .ok_or_else(|| {
                super::BlockEditorError::Command(format!(
                    "List selection head {head:?} no longer exists"
                ))
            })?;
        if !std::sync::Arc::ptr_eq(&first.parent, &last.parent) {
            return Err(super::BlockEditorError::Command(
                "List selection must stay within one parent list".into(),
            ));
        }
        let parent = first.parent.source_range.clone().ok_or_else(|| {
            super::BlockEditorError::Command("Selected list has no source range".into())
        })?;
        let structural = DocumentSelection::ListItems {
            parent,
            anchor: first.index,
            head: last.index,
        };
        let range = self.projection.list_selection_source(&structural)?;
        self.active = None;
        self.select_source(
            crate::editor_core::Selection {
                anchor: range.start,
                head: range.end,
            },
            window,
            cx,
        )?;
        self.document_selection = structural;
        window.focus(&self.focus, cx);
        cx.notify();
        Ok(())
    }
    pub fn select_cells(
        &mut self,
        revision: u64,
        table: usize,
        anchor: CellPosition,
        head: CellPosition,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> Result<(), super::BlockEditorError> {
        self.check_selection_revision(revision)?;
        self.refresh(cx)?;
        let selection = self.projection.cell_source_selection(table, anchor, head)?;
        self.active = None;
        self.select_source(selection, window, cx)?;
        self.document_selection = DocumentSelection::Cells {
            table,
            anchor,
            head,
        };
        window.focus(&self.focus, cx);
        cx.notify();
        Ok(())
    }
    fn check_selection_revision(&self, revision: u64) -> Result<(), super::BlockEditorError> {
        let current = self.snapshot()?.revision();
        if self.disabled
            || current != revision
            || self
                .session
                .read(|document| document.composition_owner())?
                .is_some()
        {
            return Err(super::BlockEditorError::Command(format!(
                "Selection rejected: requested revision={revision}, current={current}, disabled={}",
                self.disabled
            )));
        }
        Ok(())
    }
}

impl super::BlockEditorState {
    pub(super) fn extend_blocks(
        &mut self,
        direction: isize,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> Result<(), super::BlockEditorError> {
        self.refresh(cx)?;
        if let DocumentSelection::ListItems { anchor, head, .. } = self.document_selection.clone() {
            let (parent, _) = self.projection.list_selection(&self.document_selection)?;
            let next = head
                .saturating_add_signed(direction)
                .min(parent.children.len() - 1);
            let source = |index: usize| {
                parent.children[index].source_range.clone().ok_or_else(|| {
                    super::BlockEditorError::Command("Selected list item has no source".into())
                })
            };
            return self.select_list_items(
                self.projection.revision,
                source(anchor)?,
                source(next)?,
                window,
                cx,
            );
        }

        let blocks = self.projection.movable_blocks();
        if blocks.is_empty() {
            return Ok(());
        }
        let at = self.selection()?.head;
        let active = blocks
            .iter()
            .position(|node| {
                node.source_range
                    .as_ref()
                    .is_some_and(|range| range.start <= at && at <= range.end)
            })
            .unwrap_or(blocks.len() - 1);
        let (anchor, head) = match self.document_selection {
            DocumentSelection::Blocks { anchor, head } => (anchor, head),
            _ => (active, active),
        };
        let head = head.saturating_add_signed(direction).min(blocks.len() - 1);
        self.select_blocks(self.projection.revision, anchor, head, window, cx)
    }
}

#[derive(Clone, Copy)]
pub(super) enum CellMovement {
    PreviousColumn,
    NextColumn,
    PreviousRow,
    NextRow,
}
impl super::BlockEditorState {
    pub(super) fn extend_cells(
        &mut self,
        movement: CellMovement,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> Result<bool, super::BlockEditorError> {
        let selection = self.selection()?;
        let leaf = self.active_leaf()?;
        if leaf.kind != super::projection::LeafKind::Cell {
            return Ok(false);
        }
        let existing = matches!(self.document_selection, DocumentSelection::Cells { .. });
        if !existing {
            if selection.anchor != selection.head {
                return Ok(false);
            }
            let local = leaf
                .map
                .display_position(
                    super::SourceByte(selection.head),
                    super::BoundaryBias::After,
                )?
                .0;
            let edge = match movement {
                CellMovement::PreviousColumn | CellMovement::PreviousRow => 0,
                CellMovement::NextColumn | CellMovement::NextRow => leaf.map.text().len(),
            };
            if local != edge {
                return Ok(false);
            }
        }
        let blocks = self.projection.movable_blocks();
        let current = blocks
            .iter()
            .enumerate()
            .find_map(|(table, node)| {
                if !matches!(node.kind, crate::TextViewNodeKind::Table { .. }) {
                    return None;
                }
                node.children.iter().enumerate().find_map(|(row, line)| {
                    line.children
                        .iter()
                        .enumerate()
                        .find(|(_, cell)| std::sync::Arc::ptr_eq(cell, &leaf.node))
                        .map(|(column, _)| (table, CellPosition { row, column }))
                })
            })
            .ok_or_else(|| {
                super::BlockEditorError::Command("Active cell is outside its table".into())
            })?;
        let (table, anchor, head) = match self.document_selection {
            DocumentSelection::Cells {
                table,
                anchor,
                head,
            } => (table, anchor, head),
            _ => (current.0, current.1, current.1),
        };
        let rows = blocks[table].children.len();
        let columns = blocks[table].children[0].children.len();
        let next = match movement {
            CellMovement::PreviousColumn => CellPosition {
                column: head.column.saturating_sub(1),
                ..head
            },
            CellMovement::NextColumn => CellPosition {
                column: (head.column + 1).min(columns - 1),
                ..head
            },
            CellMovement::PreviousRow => CellPosition {
                row: head.row.saturating_sub(1),
                ..head
            },
            CellMovement::NextRow => CellPosition {
                row: (head.row + 1).min(rows - 1),
                ..head
            },
        };
        self.select_cells(self.projection.revision, table, anchor, next, window, cx)?;
        Ok(true)
    }
}

pub(super) enum BlockMovement {
    Previous,
    Next,
}
impl super::BlockEditorState {
    pub(super) fn move_active_blocks(
        &mut self,
        direction: BlockMovement,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> Result<(), super::BlockEditorError> {
        self.refresh(cx)?;
        if matches!(self.document_selection, DocumentSelection::ListItems { .. }) {
            let (parent, selected) = self.projection.list_selection(&self.document_selection)?;
            let source = parent.children[selected.start]
                .source_range
                .clone()
                .ok_or_else(|| {
                    super::BlockEditorError::Command("Selected list item has no source".into())
                })?;
            return self.move_item_adjacent(
                &source,
                direction,
                self.projection.revision,
                window,
                cx,
            );
        }

        let blocks = self.projection.movable_blocks();
        let at = self.selection()?.head;
        let range = match self.document_selection.blocks() {
            Some(range) => range,
            None => {
                let index = blocks
                    .iter()
                    .position(|node| {
                        node.source_range
                            .as_ref()
                            .is_some_and(|range| range.start <= at && at <= range.end)
                    })
                    .ok_or_else(|| {
                        super::BlockEditorError::Command("Caret is outside a movable block".into())
                    })?;
                self.select_blocks(self.projection.revision, index, index, window, cx)?;
                index..index + 1
            }
        };
        let before = match direction {
            BlockMovement::Previous => range.start.checked_sub(1),
            BlockMovement::Next => (range.end < blocks.len()).then_some(range.end + 1),
        };
        if let Some(before) = before {
            self.execute(
                self.projection.revision,
                super::DocumentCommand::MoveBlocks { before },
                window,
                cx,
            )?;
        }
        Ok(())
    }
}
