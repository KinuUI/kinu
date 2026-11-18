use super::projection::{
    BlockEditorError, BoundaryBias, DisplayByte, EditPlan, LeafKind, SourceByte,
};
use super::view::BlockEditorState;
use crate::document_host::DocumentHit;
use crate::editor_core::{EditIntent, EditorTransaction, Selection, TextEdit};
use crate::input::{TextBoundary, TextCommand, TextDirection, from_utf16, to_utf16};
use crate::{EditorDocumentHost, EditorSourceCommand};
use gpui::{
    App, Bounds, Context, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Point, RichTextAffinity,
    RichTextCaret, SharedString, Style, UTF16Selection, Window, px, relative, size,
};
use std::ops::Range;

impl BlockEditorState {
    pub fn execute_slash(
        &mut self,
        revision: u64,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if self.read_only || self.disabled {
            return Ok(());
        }
        self.ensure_command(revision)?;
        self.activate(cx)?;
        if revision != self.projection.revision {
            return Err(BlockEditorError::Command(format!(
                "Slash menu revision {revision} is stale; current revision is {}",
                self.projection.revision
            )));
        }
        let matched = self
            .current_slash()?
            .ok_or_else(|| BlockEditorError::Command("Slash trigger is no longer active".into()))?;
        let kind = self
            .slash_commands
            .iter()
            .find(|command| command.id.as_ref() == id)
            .map(|command| command.kind.clone())
            .ok_or_else(|| BlockEditorError::Command(format!("Unknown slash command {id:?}")))?;
        if let super::MarkdownBlockKind::Registered(id) = kind {
            self.ensure_command(revision)?;
            let command = self.commands.get(&id).ok_or_else(|| {
                BlockEditorError::Command(format!("Unknown slash command planner {id:?}"))
            })?;
            let transaction = (command.plan)(&self.command_context(matched.source.clone())?)?;
            self.slash_input.disconnect();
            return self.apply_command_transaction(transaction, window, cx);
        }
        let plan = self.projection.slash_plan(&matched, &kind)?;
        self.slash_input.disconnect();
        self.apply_plan(plan, EditIntent::Atomic, window, cx)
    }

    pub fn move_block(
        &mut self,
        revision: u64,
        from: usize,
        before: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if self.read_only || self.disabled {
            return Ok(());
        }
        self.activate(cx)?;
        if revision != self.projection.revision {
            return Err(BlockEditorError::Command(format!(
                "Block drag revision {revision} is stale; current revision is {}",
                self.projection.revision
            )));
        }
        if let Some(plan) = self
            .projection
            .move_block_plan(from, before, self.selection()?)?
        {
            self.apply_plan(plan, EditIntent::Atomic, window, cx)?;
        }
        Ok(())
    }

    pub(super) fn toggle_task(
        &mut self,
        node: &crate::TextViewNode,
        checked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        self.activate(cx)?;
        if self.read_only || self.disabled {
            return Ok(());
        }
        let range = node
            .source_range
            .clone()
            .ok_or_else(|| BlockEditorError::Command("Task has no Markdown source range".into()))?;
        let raw = &self.projection.source[range.clone()];
        let line = raw.lines().next().unwrap_or("");
        let marker = line
            .find("[ ]")
            .or_else(|| line.find("[x]"))
            .or_else(|| line.find("[X]"))
            .ok_or_else(|| {
                BlockEditorError::Command("Task marker was not found in its source line".into())
            })?;
        let at = range.start + marker + 1;
        let mut source = self.projection.source.to_string();
        let text = if checked { "x" } else { " " };
        source.replace_range(at..at + 1, text);
        let selection = self.selection()?;
        self.apply_plan(
            EditPlan {
                transaction: EditorTransaction {
                    revision: self.projection.revision,
                    edits: vec![TextEdit {
                        range: at..at + 1,
                        text: text.into(),
                    }],
                    selection: Some(selection),
                },
                source,
                caret_source: selection.head,
            },
            EditIntent::Atomic,
            window,
            cx,
        )
    }
    fn activate(&mut self, cx: &mut Context<Self>) -> Result<(), BlockEditorError> {
        let revision = self.snapshot()?.revision();
        self.session.update(cx, |document| {
            document.source_command(self.view, revision, &EditorSourceCommand::Activate)?;
            Ok(())
        })?;
        self.refresh(cx)
    }
    pub(super) fn select_source(
        &mut self,
        selection: Selection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        self.preferred_x = None;
        self.session
            .update(cx, |document| document.select(self.view, selection))?;
        self.reveal_source_selection(cx)?;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
        Ok(())
    }
    pub(super) fn pointer(
        &mut self,
        position: Point<Pixels>,
        extend: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        self.refresh(cx)?;
        self.document_selection = super::DocumentSelection::Text;
        let Some(frame) = &self.frame else {
            return Ok(());
        };
        if frame.revision() != self.projection.revision {
            return Ok(());
        }
        let Some(hit) = frame.hit_test(position) else {
            return Ok(());
        };
        let leaf = self.projection.leaf(hit.leaf)?;
        let source = leaf
            .map
            .source_position(DisplayByte(hit.caret.index), BoundaryBias::After)?
            .0;
        self.activate(cx)?;
        let before = self.selection()?;
        self.active = Some(hit.leaf);
        self.affinity = hit.caret.affinity;
        window.focus(&self.focus, cx);
        self.select_source(
            Selection {
                anchor: if extend { before.anchor } else { source },
                head: source,
            },
            window,
            cx,
        )
    }
    fn local_range(&self) -> Result<Range<usize>, BlockEditorError> {
        self.local_selection(self.active_leaf()?)
    }
    fn marked_range(&self) -> Result<Option<Range<usize>>, BlockEditorError> {
        let snapshot = self
            .session
            .read(|document| document.view_snapshot(self.view))??;
        let Some(range) = snapshot.marked() else {
            return Ok(None);
        };
        let leaf = self.active_leaf()?;
        Ok(Some(
            leaf.map
                .display_position(SourceByte(range.start), BoundaryBias::After)?
                .0
                ..leaf
                    .map
                    .display_position(SourceByte(range.end), BoundaryBias::Before)?
                    .0,
        ))
    }
    pub(super) fn apply_plan(
        &mut self,
        plan: EditPlan,
        intent: EditIntent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        self.session.update(cx, |document| {
            document.commit_composition(self.view)?;
            if plan.transaction.edits.len() == 1 {
                document.replace_input_selected(
                    self.view,
                    plan.transaction.revision,
                    &plan.transaction.edits[0],
                    plan.transaction.selection.expect("Edit plan selection"),
                    intent,
                )?;
            } else {
                document.apply(self.view, &plan.transaction)?;
            }
            Ok(())
        })?;
        self.active = None;
        self.preferred_x = None;
        self.affinity = RichTextAffinity::Downstream;
        self.refresh(cx)?;
        self.reveal_selection(cx)?;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
        Ok(())
    }
    pub fn insert_text(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        self.activate(cx)?;
        if self.read_only || self.disabled {
            return Ok(());
        }
        if !matches!(self.document_selection, super::DocumentSelection::Text) {
            let command = if matches!(
                self.document_selection,
                super::DocumentSelection::Cells { .. }
            ) {
                super::DocumentCommand::PasteCells(text.to_owned())
            } else if text.is_empty() {
                super::DocumentCommand::DeleteSelection
            } else {
                super::DocumentCommand::InsertMarkdown(super::projection::encode_literal(text))
            };
            return self.execute(self.projection.revision, command, window, cx);
        }
        let selection = self.selection()?;
        let leaf = self.active_leaf()?;
        if selection.anchor.min(selection.head) < leaf.source.start
            || selection.anchor.max(selection.head) > leaf.source.end
        {
            let range = selection.anchor.min(selection.head)..selection.anchor.max(selection.head);
            if self.projection.leaves.iter().any(|leaf| {
                leaf.kind == LeafKind::Cell
                    && range.start < leaf.source.end
                    && range.end > leaf.source.start
            }) {
                let mut edits = Vec::new();
                let mut caret = None;
                for selected in &self.projection.leaves {
                    let local = self.local_selection(selected)?;
                    if local.is_empty() {
                        continue;
                    }
                    let plan = selected.replacement(
                        &self.projection,
                        local,
                        if caret.is_none() { text } else { "" },
                    )?;
                    if caret.is_none() {
                        caret = Some(plan.caret_source);
                    }
                    edits.extend(plan.transaction.edits);
                }
                edits.sort_by_key(|edit| edit.range.start);
                let caret = caret.ok_or_else(|| {
                    BlockEditorError::Command(
                        "Selected table range contains no editable text".into(),
                    )
                })?;
                let mut source = self.projection.source.to_string();
                for edit in edits.iter().rev() {
                    source.replace_range(edit.range.clone(), &edit.text);
                }
                return self.apply_plan(
                    EditPlan {
                        transaction: EditorTransaction {
                            revision: self.projection.revision,
                            edits,
                            selection: Some(Selection {
                                anchor: caret,
                                head: caret,
                            }),
                        },
                        source,
                        caret_source: caret,
                    },
                    EditIntent::Atomic,
                    window,
                    cx,
                );
            }
            let encoded = super::projection::encode_literal(text);
            let caret = range.start + encoded.len();
            let transaction = EditorTransaction {
                revision: self.projection.revision,
                edits: vec![TextEdit {
                    range,
                    text: encoded,
                }],
                selection: Some(Selection {
                    anchor: caret,
                    head: caret,
                }),
            };
            let mut source = self.projection.source.to_string();
            for edit in transaction.edits.iter().rev() {
                source.replace_range(edit.range.clone(), &edit.text);
            }
            return self.apply_plan(
                EditPlan {
                    transaction,
                    source,
                    caret_source: caret,
                },
                EditIntent::Atomic,
                window,
                cx,
            );
        }
        let range = self.marked_range()?.unwrap_or(self.local_range()?);
        let plan = leaf.replacement(&self.projection, range, text)?;
        let intent = if text.is_empty() || text.contains('\n') {
            EditIntent::Atomic
        } else {
            EditIntent::Typing
        };
        self.apply_plan(plan, intent, window, cx)
    }
    fn replace_native(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        self.activate(cx)?;
        if self.read_only || self.disabled {
            return Ok(());
        }
        if range.is_none() {
            return self.insert_text(text, window, cx);
        }
        let leaf = self.active_leaf()?;
        let range = from_utf16(
            leaf.map.text(),
            range.expect("Explicit native replacement range"),
        );
        let plan = leaf.replacement(&self.projection, range, text)?;
        if self.session.read(|document| document.composition_owner())? == Some(self.view) {
            let marked = plan
                .transaction
                .selection
                .expect("Edit plan has a caret")
                .head;
            self.session.update(cx, |document| {
                document.compose(self.view, &plan.transaction, marked..marked)?;
                document.commit_composition(self.view)
            })?;
            self.active = None;
            self.refresh(cx)?;
            self.reveal_selection(cx)?;
            window.notify_text_input_changed(&self.focus);
            cx.notify();
            Ok(())
        } else {
            self.apply_plan(plan, EditIntent::Atomic, window, cx)
        }
    }
    fn compose_native(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        self.activate(cx)?;
        if self.read_only || self.disabled {
            return Ok(());
        }
        let leaf = self.active_leaf()?;
        let range = match range {
            Some(range) => from_utf16(leaf.map.text(), range),
            None => self.marked_range()?.unwrap_or(self.local_range()?),
        };
        let inserted_start = range.start;
        let mut plan = leaf.replacement(&self.projection, range, text)?;
        let parsed = crate::TextViewDocument::parse(
            std::sync::Arc::<str>::from(plan.source.as_str()),
            crate::TextViewFormat::Markdown,
        )
        .map_err(BlockEditorError::Parse)?;
        let candidate = find_node(parsed.root(), plan.caret_source).ok_or_else(|| {
            BlockEditorError::Command(
                "Composition must remain inside one rendered text leaf".into(),
            )
        })?;
        let map = if matches!(candidate.kind, crate::TextViewNodeKind::Code { .. }) {
            super::projection::code_map(&plan.source, candidate)?
        } else {
            super::projection::InlineSourceMap::from_node(&plan.source, candidate)?
        };
        let end = (inserted_start + text.len()).min(map.text().len());
        let marked = map
            .source_position(DisplayByte(inserted_start), BoundaryBias::After)?
            .0
            ..map
                .source_position(DisplayByte(end), BoundaryBias::Before)?
                .0;
        if let Some(selected) = selected {
            let local = from_utf16(text, selected);
            let anchor = map
                .source_position(
                    DisplayByte(inserted_start + local.start),
                    BoundaryBias::After,
                )?
                .0;
            let head = map
                .source_position(
                    DisplayByte(inserted_start + local.end),
                    BoundaryBias::Before,
                )?
                .0;
            plan.transaction.selection = Some(Selection { anchor, head });
        }
        self.session.update(cx, |document| {
            document.compose(self.view, &plan.transaction, marked)
        })?;
        self.refresh(cx)?;
        self.reveal_selection(cx)?;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
        Ok(())
    }
    pub fn undo(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if self.read_only || self.disabled {
            return Ok(());
        }
        self.activate(cx)?;
        let entry = self
            .session
            .read(|document| document.history_state().undo.last().copied())?;
        self.session.update(cx, |document| {
            document.undo(self.view)?;
            Ok(())
        })?;
        self.active = None;
        self.refresh(cx)?;
        if let Some(bookmark) = entry.and_then(|id| self.selection_bookmarks.get(&id)) {
            self.document_selection = bookmark.0.clone();
        }
        self.reveal_selection(cx)?;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
        Ok(())
    }
    pub fn redo(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if self.read_only || self.disabled {
            return Ok(());
        }
        self.activate(cx)?;
        let entry = self
            .session
            .read(|document| document.history_state().redo.last().copied())?;
        self.session.update(cx, |document| {
            document.redo(self.view)?;
            Ok(())
        })?;
        self.active = None;
        self.refresh(cx)?;
        if let Some(bookmark) = entry.and_then(|id| self.selection_bookmarks.get(&id)) {
            self.document_selection = bookmark.1.clone();
        }
        self.reveal_selection(cx)?;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
        Ok(())
    }
    pub(super) fn command(
        &mut self,
        command: TextCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if self.disabled {
            return Ok(());
        }
        self.refresh(cx)?;
        if matches!(command, TextCommand::Cancel { .. }) && self.cancel_drag(window, cx) {
            return Ok(());
        }
        if self.session.read(|document| document.composition_owner())? == Some(self.view) {
            return Ok(());
        }
        if self.current_slash()?.is_some() {
            let action = match command {
                TextCommand::MoveVertical {
                    direction: TextDirection::Previous,
                    modifiers,
                } if !modifiers.shift => Some(crate::CommandInputAction::Previous),
                TextCommand::MoveVertical {
                    direction: TextDirection::Next,
                    modifiers,
                } if !modifiers.shift => Some(crate::CommandInputAction::Next),
                TextCommand::Submit { .. } => Some(crate::CommandInputAction::Activate),
                TextCommand::Cancel { .. } => {
                    self.dismiss_slash(cx)?;
                    return Ok(());
                }
                _ => None,
            };
            if let Some(action) = action
                && self.slash_input.request(action, window, cx)
            {
                return Ok(());
            }
        }
        let cell_movement = match command {
            TextCommand::MoveHorizontal {
                direction,
                modifiers,
                ..
            } if modifiers.shift => Some(if direction == TextDirection::Previous {
                super::selection::CellMovement::PreviousColumn
            } else {
                super::selection::CellMovement::NextColumn
            }),
            TextCommand::MoveVertical {
                direction,
                modifiers,
            } if modifiers.shift => Some(if direction == TextDirection::Previous {
                super::selection::CellMovement::PreviousRow
            } else {
                super::selection::CellMovement::NextRow
            }),
            _ => None,
        };
        if let Some(movement) = cell_movement
            && self.extend_cells(movement, window, cx)?
        {
            return Ok(());
        }
        if matches!(command, TextCommand::Cancel { .. }) {
            self.document_selection = super::DocumentSelection::Text;
        }
        match command {
            TextCommand::Undo => self.undo(window, cx),
            TextCommand::Redo => self.redo(window, cx),
            TextCommand::SelectAll => {
                self.active = None;
                self.select_source(
                    Selection {
                        anchor: 0,
                        head: self.projection.source.len(),
                    },
                    window,
                    cx,
                )
            }
            TextCommand::Copy => self.copy_selection(cx),
            TextCommand::Cut => {
                if self.read_only {
                    return Ok(());
                }
                self.copy_selection(cx)?;
                self.insert_text("", window, cx)
            }
            TextCommand::Paste => {
                if let Some(item) = cx.read_from_clipboard() {
                    if let Some(markdown) = item
                        .metadata()
                        .and_then(|metadata| metadata.strip_prefix("kinu-markdown-fragment-v1\n"))
                    {
                        return self.execute(
                            self.projection.revision,
                            super::DocumentCommand::InsertMarkdown(markdown.to_owned()),
                            window,
                            cx,
                        );
                    }
                    if let Some(text) = item.text() {
                        if matches!(
                            self.document_selection,
                            super::DocumentSelection::Cells { .. }
                        ) || (self.active_leaf()?.kind == LeafKind::Cell
                            && text.contains(['\t', '\n']))
                        {
                            return self.execute(
                                self.projection.revision,
                                super::DocumentCommand::PasteCells(text),
                                window,
                                cx,
                            );
                        }
                        self.insert_text(&text, window, cx)?;
                    }
                }
                Ok(())
            }
            TextCommand::Submit { modifiers } if modifiers.shift => self.line_break(window, cx),
            TextCommand::Submit { .. } => self.enter(window, cx),
            TextCommand::Delete { direction, .. } => self.delete(direction, window, cx),
            TextCommand::MoveHorizontal {
                direction,
                modifiers,
            } => self.horizontal(
                direction,
                modifiers.shift,
                modifiers.alt || modifiers.control,
                window,
                cx,
            ),
            TextCommand::MoveVertical {
                direction,
                modifiers,
            } => self.vertical(direction, modifiers.shift, window, cx),
            TextCommand::MoveToBoundary {
                boundary,
                modifiers,
            } => {
                let leaf = self.active_leaf()?;
                let display = if matches!(boundary, TextBoundary::Start) {
                    0
                } else {
                    leaf.map.text().len()
                };
                let source = leaf
                    .map
                    .source_position(DisplayByte(display), BoundaryBias::Before)?
                    .0;
                let before = self.selection()?;
                self.select_source(
                    Selection {
                        anchor: if modifiers.shift {
                            before.anchor
                        } else {
                            source
                        },
                        head: source,
                    },
                    window,
                    cx,
                )
            }
            TextCommand::Cancel { .. } => {
                let selection = self.selection()?;
                self.select_source(
                    Selection {
                        anchor: selection.head,
                        head: selection.head,
                    },
                    window,
                    cx,
                )
            }
        }
    }
    pub fn selected_text(&self) -> Result<String, BlockEditorError> {
        let mut values = Vec::new();
        for leaf in &self.projection.leaves {
            let range = self.local_selection(leaf)?;
            if !range.is_empty() {
                values.push(leaf.map.text()[range].to_owned());
            }
        }
        Ok(values.join("\n"))
    }
    fn horizontal(
        &mut self,
        direction: TextDirection,
        extend: bool,
        word: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        let leaf = self.active_leaf()?;
        let selection = self.selection()?;
        if !extend && selection.anchor != selection.head {
            let target = if direction == TextDirection::Previous {
                selection.anchor.min(selection.head)
            } else {
                selection.anchor.max(selection.head)
            };
            return self.select_source(
                Selection {
                    anchor: target,
                    head: target,
                },
                window,
                cx,
            );
        }
        let position = leaf
            .map
            .display_position(
                SourceByte(
                    selection
                        .head
                        .clamp(leaf.map.source_range().start, leaf.map.source_range().end),
                ),
                BoundaryBias::Before,
            )?
            .0;
        let next = match (direction, word) {
            (TextDirection::Previous, false) => crate::input::previous(leaf.map.text(), position),
            (TextDirection::Next, false) => crate::input::next(leaf.map.text(), position),
            (TextDirection::Previous, true) => {
                crate::input::previous_word(leaf.map.text(), position)
            }
            (TextDirection::Next, true) => crate::input::next_word(leaf.map.text(), position),
        };
        let (id, source) = if next == position {
            if let Some(leaf) = self.adjacent_leaf(leaf.id, direction) {
                let offset = if direction == TextDirection::Previous {
                    leaf.map.text().len()
                } else {
                    0
                };
                (
                    leaf.id,
                    leaf.map
                        .source_position(DisplayByte(offset), BoundaryBias::Before)?
                        .0,
                )
            } else {
                (leaf.id, selection.head)
            }
        } else {
            (
                leaf.id,
                leaf.map
                    .source_position(DisplayByte(next), BoundaryBias::Before)?
                    .0,
            )
        };
        self.active = Some(id);
        self.affinity = if direction == TextDirection::Previous {
            RichTextAffinity::Upstream
        } else {
            RichTextAffinity::Downstream
        };
        self.select_source(
            Selection {
                anchor: if extend { selection.anchor } else { source },
                head: source,
            },
            window,
            cx,
        )
    }
    fn vertical(
        &mut self,
        direction: TextDirection,
        extend: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        let leaf = self.active_leaf()?;
        let selection = self.selection()?;
        let offset = leaf.map.display_position(SourceByte(selection.head.clamp(
            leaf.map.source_range().start, leaf.map.source_range().end)), BoundaryBias::Before)?.0;
        let Some(frame) = &self.frame else { return Ok(()); };
        let (target, x) = frame.vertical_target(DocumentHit {
            leaf: leaf.id, caret: RichTextCaret { index: offset, affinity: self.affinity },
        }, direction, self.preferred_x);
        let hit = match target {
            crate::document_host::DocumentVerticalTarget::Hit(hit) => hit,
            crate::document_host::DocumentVerticalTarget::Unmeasured => return Ok(()),
            crate::document_host::DocumentVerticalTarget::Boundary => {
                let Some(next) = self.adjacent_leaf(leaf.id, direction) else { return Ok(()); };
                DocumentHit { leaf: next.id, caret: RichTextCaret {
                    index: if direction == TextDirection::Previous { next.map.text().len() } else { 0 },
                    affinity: if direction == TextDirection::Previous { RichTextAffinity::Upstream } else { RichTextAffinity::Downstream },
                }}
            }
        };
        let leaf = self.projection.leaf(hit.leaf)?;
        let source = leaf.map.source_position(DisplayByte(hit.caret.index), BoundaryBias::After)?.0;
        self.active = Some(hit.leaf);
        self.affinity = hit.caret.affinity;
        self.document_selection = super::DocumentSelection::Text;
        self.select_source(Selection { anchor: if extend { selection.anchor } else { source }, head: source }, window, cx)?;
        self.preferred_x = x;
        Ok(())
    }
    fn adjacent_leaf(&self, id: crate::document_host::DocumentLeafId, direction: TextDirection) -> Option<&super::projection::EditableLeaf> {
        let index = self.projection.leaves.iter().position(|leaf| leaf.id == id)?;
        let next = if direction == TextDirection::Previous { index.checked_sub(1)? } else { index + 1 };
        self.projection.leaves.get(next)
    }
    fn delete(
        &mut self,
        direction: TextDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if self.read_only {
            return Ok(());
        }
        let selection = self.selection()?;
        if selection.anchor != selection.head {
            return self.insert_text("", window, cx);
        }
        let leaf = self.active_leaf()?;
        let position = self.local_range()?.start;
        if leaf.kind == LeafKind::Code && direction == TextDirection::Previous {
            let line_start = leaf.map.text()[..position]
                .rfind('\n')
                .map_or(0, |offset| offset + 1);
            let prefix = &leaf.map.text()[line_start..position];
            if !prefix.is_empty() && prefix.chars().all(|ch| matches!(ch, ' ' | '\t')) {
                let remove = if prefix.ends_with('\t') {
                    1
                } else {
                    let spaces = prefix
                        .bytes()
                        .rev()
                        .take_while(|byte| *byte == b' ')
                        .count();
                    spaces.min(if prefix.len() % self.tab_size.width.get() == 0 {
                        self.tab_size.width.get()
                    } else {
                        prefix.len() % self.tab_size.width.get()
                    })
                };
                let plan = leaf.replacement(&self.projection, position - remove..position, "")?;
                return self.apply_plan(plan, EditIntent::Backspace, window, cx);
            }
        }
        let next = if direction == TextDirection::Previous {
            crate::input::previous(leaf.map.text(), position)
        } else {
            crate::input::next(leaf.map.text(), position)
        };
        if next != position {
            let plan =
                leaf.replacement(&self.projection, next.min(position)..next.max(position), "")?;
            return self.apply_plan(plan, EditIntent::Atomic, window, cx);
        }
        if matches!(leaf.kind, LeafKind::Cell | LeafKind::Code) {
            return Ok(());
        }
        let index = self
            .projection
            .leaves
            .iter()
            .position(|item| item.id == leaf.id)
            .expect("Active leaf");
        let other = if direction == TextDirection::Previous {
            index.checked_sub(1)
        } else {
            (index + 1 < self.projection.leaves.len()).then_some(index + 1)
        };
        let Some(other) = other else {
            return Ok(());
        };
        let (left, right) = if other < index {
            (&self.projection.leaves[other], leaf)
        } else {
            (leaf, &self.projection.leaves[other])
        };
        if matches!(left.kind, LeafKind::Code | LeafKind::Cell)
            || matches!(right.kind, LeafKind::Code | LeafKind::Cell)
        {
            return Ok(());
        }
        let range = left.source.end..right.content.start;
        let caret = range.start;
        let mut source = self.projection.source.to_string();
        source.replace_range(range.clone(), "");
        self.apply_plan(
            EditPlan {
                transaction: EditorTransaction {
                    revision: self.projection.revision,
                    edits: vec![TextEdit {
                        range,
                        text: String::new(),
                    }],
                    selection: Some(Selection {
                        anchor: caret,
                        head: caret,
                    }),
                },
                source,
                caret_source: caret,
            },
            EditIntent::Atomic,
            window,
            cx,
        )
    }
    fn line_break(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if self.read_only {
            return Ok(());
        }
        let leaf = self.active_leaf()?;
        if leaf.kind == LeafKind::Code {
            return self.enter(window, cx);
        }
        if matches!(leaf.kind, LeafKind::Heading(_)) {
            return Err(BlockEditorError::Command(
                "Markdown headings do not support multiline breaks".into(),
            ));
        }
        if leaf.kind == LeafKind::Cell {
            return Err(BlockEditorError::Command(
                "Markdown table cells do not support multiline breaks".into(),
            ));
        }
        let range = self.local_range()?;
        let first = leaf
            .map
            .source_position(DisplayByte(range.start), BoundaryBias::After)?
            .0;
        let last = leaf
            .map
            .source_position(DisplayByte(range.end), BoundaryBias::Before)?
            .0;
        let prefix = self
            .projection
            .list_continuation(leaf)?
            .map_or_else(String::new, |list| list.same_item);
        let insertion = format!("  \n{prefix}");
        let caret = first + insertion.len();
        let mut source = self.projection.source.to_string();
        source.replace_range(first..last, &insertion);
        self.apply_plan(
            EditPlan {
                transaction: EditorTransaction {
                    revision: self.projection.revision,
                    edits: vec![TextEdit {
                        range: first..last,
                        text: insertion,
                    }],
                    selection: Some(Selection {
                        anchor: caret,
                        head: caret,
                    }),
                },
                source,
                caret_source: caret,
            },
            EditIntent::Atomic,
            window,
            cx,
        )
    }
    fn enter(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        if self.read_only {
            return Ok(());
        }
        let leaf = self.active_leaf()?;
        if leaf.kind == LeafKind::Code {
            let at = self.local_range()?.start;
            let line = leaf.map.text()[..at]
                .rsplit('\n')
                .next()
                .expect("Code line");
            let indent = line
                .chars()
                .take_while(|ch| matches!(ch, ' ' | '\t'))
                .collect::<String>();
            return self.insert_text(&format!("\n{indent}"), window, cx);
        }
        if leaf.kind == LeafKind::Cell {
            return self.next_cell(false, window, cx);
        }
        let range = self.local_range()?;
        let first = if range.start == 0 {
            leaf.content.start
        } else {
            leaf.map
                .source_position(DisplayByte(range.start), BoundaryBias::After)?
                .0
        };
        let last = if range.end == leaf.map.text().len() {
            leaf.content.end
        } else {
            leaf.map
                .source_position(DisplayByte(range.end), BoundaryBias::Before)?
                .0
        };
        let left = super::projection::split_marks(&leaf.node, &self.projection.source, first);
        let right = super::projection::split_marks(&leaf.node, &self.projection.source, last);
        let close = left
            .iter()
            .rev()
            .map(|(_, close)| close.as_str())
            .collect::<String>();
        let open = right
            .iter()
            .map(|(open, _)| open.as_str())
            .collect::<String>();
        let row_start = self.projection.source[..leaf.source.start]
            .rfind('\n')
            .map_or(0, |offset| offset + 1);
        let prefix = &self.projection.source[row_start..leaf.source.start];
        let continuation = self.projection.list_continuation(leaf)?;
        if leaf.map.text().is_empty() && !prefix.trim().is_empty() {
            let edit = TextEdit {
                range: row_start..leaf.source.start,
                text: continuation
                    .as_ref()
                    .and_then(|list| list.parent_item.clone())
                    .unwrap_or_else(|| "\n".to_owned()),
            };
            let mut source = self.projection.source.to_string();
            source.replace_range(edit.range.clone(), &edit.text);
            let caret = row_start + edit.text.len();
            return self.apply_plan(
                EditPlan {
                    transaction: EditorTransaction {
                        revision: self.projection.revision,
                        edits: vec![edit],
                        selection: Some(Selection {
                            anchor: caret,
                            head: caret,
                        }),
                    },
                    source,
                    caret_source: caret,
                },
                EditIntent::Atomic,
                window,
                cx,
            );
        }

        let quote = prefix
            .chars()
            .take_while(|ch| matches!(ch, '>' | ' ' | '\t'))
            .collect::<String>();
        let separator = if let Some(continuation) = &continuation {
            continuation.separator.to_owned()
        } else if quote.contains('>') {
            format!("\n{}\n", quote.trim_end())
        } else {
            "\n\n".to_owned()
        };
        let prefix = continuation
            .as_ref()
            .map_or(prefix, |list| list.next_item.as_str());
        let (edit_range, insertion, caret) = if matches!(leaf.kind, LeafKind::Heading(_))
            && range.is_empty()
            && range.start == 0
            && !leaf.map.text().is_empty()
        {
            let insertion = format!("{separator}{prefix}");
            let caret = first + insertion.len();
            (leaf.source.start..leaf.source.start, insertion, caret)
        } else {
            let insertion = format!("{close}{separator}{prefix}{open}");
            let caret = first + insertion.len();
            (first..last, insertion, caret)
        };
        let mut source = self.projection.source.to_string();
        source.replace_range(edit_range.clone(), &insertion);
        self.apply_plan(
            EditPlan {
                transaction: EditorTransaction {
                    revision: self.projection.revision,
                    edits: vec![TextEdit {
                        range: edit_range,
                        text: insertion,
                    }],
                    selection: Some(Selection {
                        anchor: caret,
                        head: caret,
                    }),
                },
                source,
                caret_source: caret,
            },
            EditIntent::Atomic,
            window,
            cx,
        )
    }
    pub(super) fn next_cell(
        &mut self,
        previous: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), BlockEditorError> {
        let active = self.active_leaf()?;
        if active.kind != LeafKind::Cell {
            return Ok(());
        }
        let cells = self
            .projection
            .leaves
            .iter()
            .filter(|leaf| leaf.kind == LeafKind::Cell)
            .collect::<Vec<_>>();
        let index = cells
            .iter()
            .position(|leaf| leaf.id == active.id)
            .expect("Active table cell");
        let next = if previous {
            index.checked_sub(1)
        } else {
            (index + 1 < cells.len()).then_some(index + 1)
        };
        let Some(next) = next else {
            return Ok(());
        };
        let leaf = cells[next];
        let id = leaf.id;
        let source = leaf
            .map
            .source_position(DisplayByte(0), BoundaryBias::After)?
            .0;
        self.active = Some(id);
        self.select_source(
            Selection {
                anchor: source,
                head: source,
            },
            window,
            cx,
        )
    }
}
fn find_node(node: &crate::TextViewNode, position: usize) -> Option<&crate::TextViewNode> {
    if matches!(
        node.kind,
        crate::TextViewNodeKind::Paragraph
            | crate::TextViewNodeKind::Heading(_)
            | crate::TextViewNodeKind::TableCell { .. }
            | crate::TextViewNodeKind::Code { .. }
    ) && node
        .source_range
        .as_ref()
        .is_some_and(|range| range.start <= position && position <= range.end)
    {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| find_node(child, position))
}
impl EntityInputHandler for BlockEditorState {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        if let Err(error) = self.refresh(cx) {
            self.record_error(error, cx);
            return None;
        }
        let leaf = self.active_leaf().ok()?;
        let range = from_utf16(leaf.map.text(), range);
        *adjusted = Some(to_utf16(leaf.map.text(), range.clone()));
        Some(leaf.map.text()[range].to_owned())
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.active_leaf().ok()?.map.text().encode_utf16().count())
    }
    fn selected_text_range(
        &mut self,
        ignore_disabled: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        if self.disabled && !ignore_disabled {
            return None;
        }
        let leaf = self.active_leaf().ok()?;
        let range = self.local_selection(leaf).ok()?;
        let selection = self.selection().ok()?;
        Some(UTF16Selection {
            range: to_utf16(leaf.map.text(), range),
            reversed: selection.head < selection.anchor,
        })
    }
    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = (|| {
            let leaf = self.active_leaf()?;
            let range = from_utf16(leaf.map.text(), range);
            let anchor = leaf
                .map
                .source_position(DisplayByte(range.start), BoundaryBias::After)?
                .0;
            let head = leaf
                .map
                .source_position(DisplayByte(range.end), BoundaryBias::Before)?
                .0;
            self.select_source(Selection { anchor, head }, window, cx)
        })();
        if let Err(error) = result {
            self.record_error(error, cx);
        }
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_range().ok().flatten().and_then(|range| {
            self.active_leaf()
                .ok()
                .map(|leaf| to_utf16(leaf.map.text(), range))
        })
    }
    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = self
            .session
            .update(cx, |document| document.commit_composition(self.view))
            .map_err(BlockEditorError::Binding);
        if let Err(error) = result {
            self.record_error(error, cx);
        }
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = self.replace_native(range, text, window, cx) {
            self.record_error(error, cx);
        }
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = self.compose_native(range, text, selected, window, cx) {
            self.record_error(error, cx);
        }
    }
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let frame = self.frame.as_ref()?;
        if frame.revision() != self.snapshot().ok()?.revision() {
            return None;
        }
        let leaf = self.active_leaf().ok()?;
        let range = from_utf16(leaf.map.text(), range);
        frame.caret_bounds(
            DocumentHit {
                leaf: leaf.id,
                caret: RichTextCaret {
                    index: range.start,
                    affinity: self.affinity,
                },
            },
            px(1.5),
        )
    }
    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        let Some(frame) = &self.frame else {
            return Vec::new();
        };
        if !self
            .snapshot()
            .is_ok_and(|snapshot| snapshot.revision() == frame.revision())
        {
            return Vec::new();
        }
        let Ok(leaf) = self.active_leaf() else {
            return Vec::new();
        };
        frame.selection_bounds(leaf.id, from_utf16(leaf.map.text(), range))
    }
    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let frame = self.frame.as_ref()?;
        if frame.revision() != self.snapshot().ok()?.revision() {
            return None;
        }
        let hit = frame.hit_test(position)?;
        let leaf = self.active_leaf().ok()?;
        if hit.leaf != leaf.id {
            return None;
        }
        Some(to_utf16(leaf.map.text(), 0..hit.caret.index).end)
    }
}

pub(super) struct NativeBlockInput {
    state: Entity<BlockEditorState>,
    value: SharedString,
    label: SharedString,
    read_only: bool,
    disabled: bool,
}
impl NativeBlockInput {
    pub fn new(
        state: Entity<BlockEditorState>,
        value: SharedString,
        label: SharedString,
        read_only: bool,
        disabled: bool,
    ) -> Self {
        Self {
            state,
            value,
            label,
            read_only,
            disabled,
        }
    }
}
impl IntoElement for NativeBlockInput {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for NativeBlockInput {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        Some(("block-editor-native", self.state.entity_id()).into())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn a11y_role(&self) -> Option<gpui::accesskit::Role> {
        Some(gpui::accesskit::Role::MultilineTextInput)
    }
    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        if self.disabled {
            node.set_disabled();
        }
        node.set_value(self.value.to_string());
        node.set_label(self.label.to_string());
        if self.read_only {
            node.set_read_only();
        }
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: gpui::Position::Absolute,
            inset: gpui::Edges::<gpui::Length>::zero(),
            size: size(relative(1.).into(), relative(1.).into()),
            ..Default::default()
        };
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.state.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.state.clone()),
            cx,
        );
    }
}
