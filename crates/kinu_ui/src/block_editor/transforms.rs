use super::projection::{
    BlockEditorError, BoundaryBias, DisplayByte, EditPlan, LeafKind, Projection, SourceByte,
    encode_literal, same_block_content, source_range,
};
use super::{
    CellPosition, DocumentCommand, DocumentSelection, InlineMark, ListItemEdge, TableCommand,
};
use crate::editor_core::{EditorCore, EditorTransaction, Selection, TextEdit};
use crate::{TextViewAlignment, TextViewDocument, TextViewFormat, TextViewNode, TextViewNodeKind};
use std::{ops::Range, sync::Arc};

fn reject(message: impl Into<String>) -> BlockEditorError {
    BlockEditorError::Command(message.into())
}
fn transaction(revision: u64, edits: Vec<TextEdit>, selection: Selection) -> EditorTransaction {
    EditorTransaction {
        revision,
        edits,
        selection: Some(selection),
    }
}
fn replace(revision: u64, range: Range<usize>, text: String) -> EditorTransaction {
    let end = range.start + text.len();
    transaction(
        revision,
        vec![TextEdit { range, text }],
        Selection {
            anchor: end,
            head: end,
        },
    )
}
impl Projection {
    pub(super) fn block_range(
        &self,
        range: Range<usize>,
    ) -> Result<Range<usize>, BlockEditorError> {
        let blocks = self.movable_blocks();
        if range.is_empty() || range.end > blocks.len() {
            return Err(reject(format!(
                "Block selection {range:?} is outside {} blocks",
                blocks.len()
            )));
        }
        Ok(source_range(&self.source, &blocks[range.start])?.start
            ..source_range(&self.source, &blocks[range.end - 1])?.end)
    }
    pub(super) fn command_transaction(
        &self,
        command: &DocumentCommand,
        selection: Selection,
        structural: &DocumentSelection,
        tab_size: crate::EditorTabSize,
    ) -> Result<EditorTransaction, BlockEditorError> {
        #[cfg(test)]
        self.command_plans.set(self.command_plans.get() + 1);
        let selected = selection.anchor.min(selection.head)..selection.anchor.max(selection.head);
        match command {
            DocumentCommand::MoveListItem {
                source,
                target,
                edge,
            } => self.move_list_item(source, target, *edge),
            DocumentCommand::MoveBlocks { before } => {
                let range = structural
                    .blocks()
                    .ok_or_else(|| reject("Moving blocks requires a block selection"))?;
                Ok(self
                    .move_blocks_plan(range, *before, selection)?
                    .map_or_else(
                        || transaction(self.revision, Vec::new(), selection),
                        |plan| plan.transaction,
                    ))
            }
            DocumentCommand::DuplicateBlocks
                if matches!(structural, DocumentSelection::ListItems { .. }) =>
            {
                let (parent, selected) = self.list_selection(structural)?;
                let mut order = (0..parent.children.len()).collect::<Vec<_>>();
                order.splice(selected.end..selected.end, selected.clone());
                self.replace_list_items(&parent, &order, Some(selected.end))
            }
            DocumentCommand::DuplicateBlocks => {
                let selected = structural
                    .blocks()
                    .ok_or_else(|| reject("Duplicating blocks requires a block selection"))?;
                let range = self.block_range(selected.clone())?;
                let separator = if self.source.contains("\r\n") {
                    "\r\n\r\n"
                } else {
                    "\n\n"
                };
                let text = format!("{separator}{}", &self.source[range.clone()]);
                let mut candidate = self.source.to_string();
                candidate.insert_str(range.end, &text);
                let mut expected = self.movable_blocks();
                let duplicated = expected[selected.clone()].to_vec();
                expected.splice(selected.end..selected.end, duplicated);
                validate_block_structure(&candidate, &expected, "Duplicating")?;
                Ok(replace(self.revision, range.end..range.end, text))
            }
            DocumentCommand::DeleteSelection
                if matches!(structural, DocumentSelection::ListItems { .. }) =>
            {
                let (parent, selected) = self.list_selection(structural)?;
                let order = (0..parent.children.len())
                    .filter(|index| !selected.contains(index))
                    .collect::<Vec<_>>();
                self.replace_list_items(
                    &parent,
                    &order,
                    (!order.is_empty())
                        .then_some(selected.start.min(order.len().saturating_sub(1))),
                )
            }
            DocumentCommand::DeleteSelection
                if matches!(structural, DocumentSelection::Cells { .. }) =>
            {
                self.paste_cells("", selection, structural)
            }
            DocumentCommand::DeleteSelection => {
                let range = if let Some(blocks) = structural.blocks() {
                    self.block_range(blocks)?
                } else {
                    selected
                };
                Ok(replace(self.revision, range, String::new()))
            }
            DocumentCommand::InsertMarkdown(markdown) => {
                self.insert_fragment(markdown, selection, structural)
            }
            DocumentCommand::Table(command) => {
                self.table_transaction(*command, selection, structural)
            }
            DocumentCommand::PasteCells(text) => self.paste_cells(text, selection, structural),
            DocumentCommand::ToggleMark(mark) => self.mark_transaction(*mark, selection),
            DocumentCommand::IndentList => self.change_list_depth(selection, structural, Indentation::Increase),
            DocumentCommand::OutdentList => self.change_list_depth(selection, structural, Indentation::Decrease),
            DocumentCommand::IndentCode => {
                self.indent_code(selection, Indentation::Increase, tab_size)
            }
            DocumentCommand::OutdentCode => {
                self.indent_code(selection, Indentation::Decrease, tab_size)
            }
            DocumentCommand::Registered(id) => Err(reject(format!(
                "Registered command {id:?} requires its application planner"
            ))),
        }
    }
    pub(super) fn move_blocks_plan(
        &self,
        selected: Range<usize>,
        before: usize,
        selection: Selection,
    ) -> Result<Option<EditPlan>, BlockEditorError> {
        let blocks = self.movable_blocks();
        let original = self.block_range(selected.clone())?;
        if before > blocks.len() {
            return Err(reject(format!(
                "Block destination {before} exceeds {}",
                blocks.len()
            )));
        }
        if selected.start <= before && before <= selected.end {
            return Ok(None);
        }
        let mut removal = original.clone();
        if let Some(next) = blocks.get(selected.end) {
            let next = source_range(&self.source, next)?.start;
            if self.source[original.end..next]
                .chars()
                .all(char::is_whitespace)
            {
                removal.end = next;
            }
        }
        let separator = if self.source.contains("\r\n") {
            "\r\n\r\n"
        } else {
            "\n\n"
        };
        let raw = &self.source[original.clone()];
        let (destination, inserted, prefix) = if let Some(target) = blocks.get(before) {
            (
                source_range(&self.source, target)?.start,
                format!("{raw}{separator}"),
                0,
            )
        } else {
            (
                source_range(&self.source, blocks.last().expect("Selected blocks exist"))?.end,
                format!("{separator}{raw}"),
                separator.len(),
            )
        };
        let start = destination
            - if destination >= removal.end {
                removal.len()
            } else {
                0
            }
            + prefix;
        let mapped =
            |position: usize| start + position.saturating_sub(original.start).min(original.len());
        let selection = Selection {
            anchor: mapped(selection.anchor),
            head: mapped(selection.head),
        };
        let mut edits = vec![
            TextEdit {
                range: removal,
                text: String::new(),
            },
            TextEdit {
                range: destination..destination,
                text: inserted,
            },
        ];
        edits.sort_by_key(|edit| edit.range.start);
        let mut source = self.source.to_string();
        for edit in edits.iter().rev() {
            source.replace_range(edit.range.clone(), &edit.text);
        }
        let mut expected = blocks.clone();
        let moved = expected.drain(selected.clone()).collect::<Vec<_>>();
        let target = before
            - if before > selected.end {
                selected.len()
            } else {
                0
            };
        expected.splice(target..target, moved);
        validate_block_structure(&source, &expected, "Moving")?;
        Ok(Some(EditPlan {
            transaction: transaction(self.revision, edits, selection),
            source,
            caret_source: selection.head,
        }))
    }
}

/// Reject Markdown normalization that would invalidate block identities or selection.
fn validate_block_structure(
    source: &str,
    expected: &[Arc<TextViewNode>],
    operation: &str,
) -> Result<(), BlockEditorError> {
    let parsed = TextViewDocument::parse(Arc::<str>::from(source), TextViewFormat::Markdown)
        .map_err(BlockEditorError::Parse)?;
    if parsed.blocks().len() != expected.len()
        || !parsed
            .blocks()
            .iter()
            .zip(expected)
            .all(|(a, b)| same_block_content(a, b))
    {
        return Err(reject(format!(
            "{operation} these Markdown blocks would change their neighboring structure"
        )));
    }
    Ok(())
}

enum Indentation {
    Increase,
    Decrease,
}

struct TableData {
    range: Range<usize>,
    rows: Vec<Vec<String>>,
    alignments: Vec<TextViewAlignment>,
}
impl TableData {
    fn render(&self) -> String {
        let row = |cells: &[String]| format!("| {} |", cells.join(" | "));
        let mut lines = vec![
            row(&self.rows[0]),
            row(&self
                .alignments
                .iter()
                .map(|alignment| {
                    match alignment {
                        TextViewAlignment::Start => "---",
                        TextViewAlignment::Center => ":---:",
                        TextViewAlignment::End => "---:",
                    }
                    .to_owned()
                })
                .collect::<Vec<_>>()),
        ];
        lines.extend(self.rows[1..].iter().map(|cells| row(cells)));
        lines.join("\n")
    }
}
impl Projection {
    fn table_data(
        &self,
        selection: Selection,
        structural: &DocumentSelection,
    ) -> Result<(TableData, CellPosition, CellPosition), BlockEditorError> {
        let blocks = self.movable_blocks();
        let index = match structural {
            DocumentSelection::Cells { table, .. } => *table,
            _ => blocks
                .iter()
                .position(|node| {
                    matches!(node.kind, TextViewNodeKind::Table { .. })
                        && node
                            .source_range
                            .as_ref()
                            .is_some_and(|range| range.contains(&selection.head))
                })
                .ok_or_else(|| reject("Table command requires a table cell selection"))?,
        };
        let node = blocks
            .get(index)
            .ok_or_else(|| reject(format!("Unknown table block {index}")))?;
        let TextViewNodeKind::Table { alignments } = &node.kind else {
            return Err(reject(format!("Block {index} is not a table")));
        };
        let rows = node
            .children
            .iter()
            .map(|row| {
                row.children
                    .iter()
                    .map(|cell| {
                        let leaf = self
                            .leaves
                            .iter()
                            .find(|leaf| Arc::ptr_eq(&leaf.node, cell))
                            .ok_or_else(|| reject("Table cell has no editable projection"))?;
                        Ok::<_, BlockEditorError>(if leaf.map.text().is_empty() {
                            String::new()
                        } else {
                            self.source[leaf.content.clone()].trim().to_owned()
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?;
        let table = TableData {
            range: source_range(&self.source, node)?,
            rows,
            alignments: alignments.to_vec(),
        };
        let (anchor, head) = match structural {
            DocumentSelection::Cells { anchor, head, .. } => (*anchor, *head),
            _ => {
                let position = node
                    .children
                    .iter()
                    .enumerate()
                    .find_map(|(row, line)| {
                        line.children
                            .iter()
                            .enumerate()
                            .find(|(_, cell)| {
                                cell.source_range.as_ref().is_some_and(|range| {
                                    range.start <= selection.head && selection.head <= range.end
                                })
                            })
                            .map(|(column, _)| CellPosition { row, column })
                    })
                    .ok_or_else(|| reject("Caret is not inside an editable table cell"))?;
                (position, position)
            }
        };
        if [anchor, head]
            .iter()
            .any(|p| p.row >= table.rows.len() || p.column >= table.alignments.len())
        {
            return Err(reject(format!(
                "Cell selection {anchor:?}..{head:?} is outside this table"
            )));
        }
        Ok((table, anchor, head))
    }
    pub(super) fn cell_source_selection(
        &self,
        table: usize,
        anchor: CellPosition,
        head: CellPosition,
    ) -> Result<Selection, BlockEditorError> {
        let structural = DocumentSelection::Cells {
            table,
            anchor,
            head,
        };
        self.table_data(Selection::default(), &structural)?;
        let blocks = self.movable_blocks();
        let cell = |p: CellPosition| &blocks[table].children[p.row].children[p.column];
        Ok(Selection {
            anchor: source_range(&self.source, cell(anchor))?.start,
            head: source_range(&self.source, cell(head))?.end,
        })
    }
    fn table_transaction(
        &self,
        command: TableCommand,
        selection: Selection,
        structural: &DocumentSelection,
    ) -> Result<EditorTransaction, BlockEditorError> {
        let (mut table, anchor, head) = self.table_data(selection, structural)?;
        let rows = anchor.row.min(head.row)..anchor.row.max(head.row) + 1;
        let cols = anchor.column.min(head.column)..anchor.column.max(head.column) + 1;
        match command {
            TableCommand::InsertRowBefore | TableCommand::InsertRowAfter => {
                let index = if command == TableCommand::InsertRowBefore {
                    rows.start
                } else {
                    rows.end
                };
                table
                    .rows
                    .insert(index, vec![String::new(); table.alignments.len()]);
            }
            TableCommand::DeleteRows => {
                table.rows.drain(rows);
            }
            TableCommand::InsertColumnBefore | TableCommand::InsertColumnAfter => {
                let index = if command == TableCommand::InsertColumnBefore {
                    cols.start
                } else {
                    cols.end
                };
                table.alignments.insert(index, TextViewAlignment::Start);
                for row in &mut table.rows {
                    row.insert(index, String::new());
                }
            }
            TableCommand::DeleteColumns => {
                table.alignments.drain(cols.clone());
                for row in &mut table.rows {
                    row.drain(cols.clone());
                }
            }
        }
        let rendered = if table.rows.is_empty() || table.alignments.is_empty() {
            String::new()
        } else {
            table.render()
        };
        let start = table.range.start;
        let mut result = replace(self.revision, table.range, rendered);
        result.selection = Some(Selection {
            anchor: start,
            head: start,
        });
        Ok(result)
    }
    fn paste_cells(
        &self,
        text: &str,
        selection: Selection,
        structural: &DocumentSelection,
    ) -> Result<EditorTransaction, BlockEditorError> {
        let values = parse_tabular_text(text)?;
        let (mut table, anchor, head) = self.table_data(selection, structural)?;
        let start = CellPosition {
            row: anchor.row.min(head.row),
            column: anchor.column.min(head.column),
        };
        let height = values.len();
        let width = values.iter().map(Vec::len).max().unwrap_or(0);
        let selected_rows = anchor.row.abs_diff(head.row) + 1;
        let selected_columns = anchor.column.abs_diff(head.column) + 1;
        let (height, width) = if height == 1 && width == 1 {
            (selected_rows, selected_columns)
        } else {
            (height, width)
        };
        let columns = table.alignments.len().max(start.column + width);
        table.alignments.resize(columns, TextViewAlignment::Start);
        for row in &mut table.rows {
            row.resize(columns, String::new());
        }
        table
            .rows
            .resize_with(table.rows.len().max(start.row + height), || {
                vec![String::new(); columns]
            });
        for row in 0..height {
            for column in 0..width {
                let value = if values.len() == 1 && values[0].len() == 1 {
                    &values[0][0]
                } else {
                    values
                        .get(row)
                        .and_then(|row| row.get(column))
                        .map(String::as_str)
                        .unwrap_or("")
                };
                table.rows[start.row + row][start.column + column] = encode_literal(value);
            }
        }
        let rendered = table.render();
        let start = table.range.start;
        let mut result = replace(self.revision, table.range, rendered);
        result.selection = Some(Selection {
            anchor: start,
            head: start,
        });
        Ok(result)
    }
    pub(super) fn selected_cells_text(
        &self,
        selection: Selection,
        structural: &DocumentSelection,
    ) -> Result<String, BlockEditorError> {
        let (table, anchor, head) = self.table_data(selection, structural)?;
        let parsed =
            TextViewDocument::parse(Arc::<str>::from(table.render()), TextViewFormat::Markdown)
                .map_err(BlockEditorError::Parse)?;
        Ok(
            parsed.blocks()[0].children[anchor.row.min(head.row)..=anchor.row.max(head.row)]
                .iter()
                .map(|row| {
                    row.children[anchor.column.min(head.column)..=anchor.column.max(head.column)]
                        .iter()
                        .map(|cell| parsed.text()[cell.text_range.clone()].to_owned())
                        .collect::<Vec<_>>()
                        .join("\t")
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }
}
/// Quoted TSV accepts escaped quotes and rejects unrepresentable multiline cells.
fn parse_tabular_text(text: &str) -> Result<Vec<Vec<String>>, BlockEditorError> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            '\t' if !quoted => {
                row.push(std::mem::take(&mut field));
            }
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            '\r' if !quoted && chars.peek() == Some(&'\n') => {}
            ch => field.push(ch),
        }
    }
    if quoted {
        return Err(reject("Unterminated quoted TSV cell"));
    }
    if !field.is_empty() || !row.is_empty() || rows.is_empty() {
        row.push(field);
        rows.push(row);
    }
    if rows
        .iter()
        .flatten()
        .any(|cell| cell.contains(['\n', '\r']))
    {
        return Err(reject(
            "Standard Markdown tables cannot store multiline TSV cells",
        ));
    }
    Ok(rows)
}

impl Projection {
    fn selected_leaf(
        &self,
        selection: Selection,
    ) -> Result<&super::projection::EditableLeaf, BlockEditorError> {
        self.at_source(selection.head)
            .ok_or_else(|| reject("Selection has no editable text leaf"))
    }
    fn indent_code(
        &self,
        selection: Selection,
        direction: Indentation,
        tab_size: crate::EditorTabSize,
    ) -> Result<EditorTransaction, BlockEditorError> {
        let leaf = self.selected_leaf(selection)?;
        if leaf.kind != LeafKind::Code {
            return Err(reject("Indentation requires a code block"));
        }
        let local = |position| {
            leaf.map
                .display_position(SourceByte(position), BoundaryBias::After)
                .map(|offset| offset.0)
        };
        let anchor = local(selection.anchor)?;
        let head = local(selection.head)?;
        let text = leaf.map.text();
        let start = anchor.min(head);
        let end = anchor.max(head);
        let first = text[..start].rfind('\n').map_or(0, |offset| offset + 1);
        let mut edits = Vec::new();
        for offset in std::iter::once(first).chain(
            text[first..]
                .match_indices('\n')
                .map(|(offset, _)| first + offset + 1),
        ) {
            if offset > end || (offset == end && end > start) {
                break;
            }
            if matches!(direction, Indentation::Increase) {
                edits.push(TextEdit {
                    range: offset..offset,
                    text: tab_size.indent(),
                });
            } else {
                let remove = if text[offset..].starts_with('\t') {
                    1
                } else {
                    text[offset..]
                        .bytes()
                        .take_while(|byte| *byte == b' ')
                        .count()
                        .min(tab_size.width.get())
                };
                if remove > 0 {
                    edits.push(TextEdit {
                        range: offset..offset + remove,
                        text: String::new(),
                    });
                }
            }
        }
        let mapped = |position: usize| {
            let mut value = position;
            for edit in &edits {
                if position >= edit.range.end {
                    value = value + edit.text.len() - edit.range.len();
                } else if position > edit.range.start {
                    value = edit.range.start;
                }
            }
            value
        };
        let mut value = text.to_owned();
        for edit in edits.iter().rev() {
            value.replace_range(edit.range.clone(), &edit.text);
        }
        let plan = leaf.replacement(self, 0..text.len(), &value)?;
        self.map_result_selection(
            plan.transaction,
            leaf.source.start,
            Selection {
                anchor: mapped(anchor),
                head: mapped(head),
            },
        )
    }
    fn map_result_selection(
        &self,
        mut result: EditorTransaction,
        source_start: usize,
        local: Selection,
    ) -> Result<EditorTransaction, BlockEditorError> {
        let mut source = self.source.to_string();
        for edit in result.edits.iter().rev() {
            source.replace_range(edit.range.clone(), &edit.text);
        }
        let parsed = Projection::parse(&EditorCore::new(&source).snapshot(), None)?;
        let leaf = parsed
            .leaves
            .iter()
            .find(|leaf| leaf.source.start == source_start)
            .ok_or_else(|| reject("Command changed its target leaf structure"))?;
        result.selection = Some(Selection {
            anchor: leaf
                .map
                .source_position(DisplayByte(local.anchor), BoundaryBias::After)?
                .0,
            head: leaf
                .map
                .source_position(DisplayByte(local.head), BoundaryBias::Before)?
                .0,
        });
        Ok(result)
    }
}
#[derive(Clone, PartialEq, Eq)]
struct InlineStyle {
    marks: u8,
    link: Option<crate::TextViewLink>,
}
#[derive(Clone)]
struct InlinePiece {
    text: String,
    style: InlineStyle,
    source: Range<usize>,
    atomic: bool,
}
fn mark_bit(mark: InlineMark) -> u8 {
    match mark {
        InlineMark::Bold => 1,
        InlineMark::Italic => 2,
        InlineMark::Strikethrough => 4,
        InlineMark::Code => 8,
    }
}
fn style_at(node: &TextViewNode, at: usize, inherited: InlineStyle) -> InlineStyle {
    let mut style = inherited;
    match &node.kind {
        TextViewNodeKind::Strong => style.marks |= 1,
        TextViewNodeKind::Emphasis => style.marks |= 2,
        TextViewNodeKind::Strikethrough => style.marks |= 4,
        TextViewNodeKind::InlineCode(_) => style.marks |= 8,
        TextViewNodeKind::Link(link) => style.link = Some(link.clone()),
        _ => {}
    }
    for child in node.children.iter() {
        if child
            .source_range
            .as_ref()
            .is_some_and(|range| range.contains(&at))
        {
            return style_at(child, at, style);
        }
    }
    style
}
fn pieces(leaf: &super::projection::EditableLeaf) -> Vec<InlinePiece> {
    let mut result = Vec::new();
    for unit in leaf.map.units() {
        let style = style_at(
            &leaf.node,
            unit.source.start,
            InlineStyle {
                marks: 0,
                link: None,
            },
        );
        for ch in leaf.map.text()[unit.displayed.clone()].chars() {
            result.push(InlinePiece {
                text: ch.to_string(),
                style: style.clone(),
                source: unit.source.clone(),
                atomic: unit.kind == super::projection::SourceUnitKind::Atomic,
            });
        }
    }
    result
}
fn render_pieces(pieces: &[InlinePiece], source: &str) -> String {
    let mut output = String::new();
    let mut index = 0;
    while index < pieces.len() {
        let first = &pieces[index];
        let mut end = index + 1;
        while end < pieces.len()
            && !first.atomic
            && !pieces[end].atomic
            && pieces[end].style == first.style
        {
            end += 1;
        }
        let raw = pieces[index..end]
            .iter()
            .map(|part| part.text.as_str())
            .collect::<String>();
        let leading = raw.len() - raw.trim_start_matches(char::is_whitespace).len();
        let trailing = raw.trim_end_matches(char::is_whitespace).len().max(leading);
        let body = &raw[leading..trailing];
        output.push_str(&raw[..leading]);
        if !body.is_empty() {
            let mut value = if first.atomic {
                source[first.source.clone()].to_owned()
            } else if first.style.marks & 8 != 0 {
                let fence =
                    "`".repeat(body.split(|ch| ch != '`').map(str::len).max().unwrap_or(0) + 1);
                let pad = if body.starts_with('`') || body.ends_with('`') {
                    " "
                } else {
                    ""
                };
                format!("{fence}{pad}{body}{pad}{fence}")
            } else {
                encode_literal(body)
            };
            for (bit, delimiter) in [(4, "~~"), (2, "*"), (1, "**")] {
                if first.style.marks & bit != 0 {
                    value = format!("{delimiter}{value}{delimiter}");
                }
            }
            if let Some(link) = &first.style.link {
                let url = link.url.replace('\\', "\\\\").replace(')', "\\)");
                let title = link
                    .title
                    .as_ref()
                    .map(|title| format!(" \"{}\"", title.replace('"', "\\\"")))
                    .unwrap_or_default();
                value = format!("[{value}]({url}{title})");
            }
            output.push_str(&value);
        }
        output.push_str(&raw[trailing..]);
        index = end;
    }
    output
}
impl Projection {
    fn mark_transaction(
        &self,
        mark: InlineMark,
        selection: Selection,
    ) -> Result<EditorTransaction, BlockEditorError> {
        let selected = selection.anchor.min(selection.head)..selection.anchor.max(selection.head);
        if selected.is_empty() {
            return Err(reject("Select text before toggling an inline mark"));
        }
        let affected = self
            .leaves
            .iter()
            .enumerate()
            .filter(|(_, leaf)| {
                leaf.source.start < selected.end && selected.start < leaf.source.end
            })
            .collect::<Vec<_>>();
        if affected.iter().any(|(_, leaf)| leaf.kind == LeafKind::Code) {
            return Err(reject("Inline marks cannot be applied to fenced code"));
        }
        let bit = mark_bit(mark);
        let mut remove = true;
        let mut count = 0;
        for (_, leaf) in affected {
            let parts = pieces(leaf);
            for part in &parts {
                if part.source.start < selected.end
                    && selected.start < part.source.end
                    && !part.text.trim().is_empty()
                {
                    if mark == InlineMark::Code && part.atomic {
                        return Err(reject("Inline code cannot contain an image"));
                    }
                    remove &= part.style.marks & bit != 0;
                    count += 1;
                }
            }
        }
        if count == 0 {
            return Err(reject("Selection contains no formattable text"));
        }
        let mut edits = Vec::new();
        for (_, leaf) in self.leaves.iter().enumerate().filter(|(_, leaf)| {
            leaf.source.start < selected.end && selected.start < leaf.source.end
        }) {
            let mut parts = pieces(leaf);
            for part in &mut parts {
                if part.source.start < selected.end && selected.start < part.source.end {
                    if remove {
                        part.style.marks &= !bit;
                    } else {
                        part.style.marks |= bit;
                    }
                }
            }
            let range = leaf.content.clone();
            edits.push(TextEdit {
                range,
                text: render_pieces(&parts, &self.source),
            });
        }
        let endpoints = [selection.anchor, selection.head].map(|at| {
            let (index, leaf) = self
                .leaves
                .iter()
                .enumerate()
                .find(|(_, leaf)| leaf.source.start <= at && at <= leaf.source.end)
                .ok_or_else(|| reject("Mark selection is outside an editable leaf"))?;
            let local = leaf
                .map
                .display_position(
                    SourceByte(
                        at.clamp(leaf.map.source_range().start, leaf.map.source_range().end),
                    ),
                    BoundaryBias::After,
                )?
                .0;
            Ok::<_, BlockEditorError>((index, local))
        });
        let [anchor, head] = endpoints;
        let anchor = anchor?;
        let head = head?;
        let mut source = self.source.to_string();
        for edit in edits.iter().rev() {
            source.replace_range(edit.range.clone(), &edit.text);
        }
        let parsed = Projection::parse(&EditorCore::new(&source).snapshot(), None)?;
        if parsed.leaves.len() != self.leaves.len()
            || !parsed
                .leaves
                .iter()
                .zip(&self.leaves)
                .all(|(a, b)| a.map.text() == b.map.text())
        {
            return Err(reject(
                "Formatting would change the displayed document text",
            ));
        }
        let position = |endpoint: (usize, usize)| {
            parsed.leaves[endpoint.0]
                .map
                .source_position(DisplayByte(endpoint.1), BoundaryBias::After)
                .map(|position| position.0)
        };
        Ok(transaction(
            self.revision,
            edits,
            Selection {
                anchor: position(anchor)?,
                head: position(head)?,
            },
        ))
    }
}

impl Projection {
    pub(super) fn selection_markdown(
        &self,
        selection: Selection,
        structural: &DocumentSelection,
    ) -> Result<String, BlockEditorError> {
        if matches!(structural, DocumentSelection::ListItems { .. }) {
            let (parent, _) = self.list_selection(structural)?;
            let parent_source = source_range(&self.source, &parent)?;
            let start = self.source[..parent_source.start]
                .rfind('\n')
                .map_or(0, |at| at + 1);
            let indent = &self.source[start..parent_source.start];
            let range = self.list_selection_source(structural)?;
            let mut output = String::new();
            for (index, line) in self.source[range].split_inclusive('\n').enumerate() {
                if index > 0 && line.starts_with(indent) {
                    output.push_str(&line[indent.len()..]);
                } else {
                    output.push_str(line);
                }
            }
            return Ok(output);
        }
        if let Some(blocks) = structural.blocks() {
            return Ok(self.source[self.block_range(blocks)?].to_owned());
        }
        let selected = selection.anchor.min(selection.head)..selection.anchor.max(selection.head);
        let mut fragments = Vec::new();
        for leaf in &self.leaves {
            if leaf.source.start >= selected.end || selected.start >= leaf.source.end {
                continue;
            }
            if leaf.kind == LeafKind::Code {
                let start = leaf
                    .map
                    .display_position(
                        SourceByte(selected.start.max(leaf.map.source_range().start)),
                        BoundaryBias::After,
                    )?
                    .0;
                let end = leaf
                    .map
                    .display_position(
                        SourceByte(selected.end.min(leaf.map.source_range().end)),
                        BoundaryBias::Before,
                    )?
                    .0;
                fragments.push(encode_literal(&leaf.map.text()[start..end]));
            } else {
                let parts = pieces(leaf)
                    .into_iter()
                    .filter(|part| {
                        part.source.start < selected.end && selected.start < part.source.end
                    })
                    .collect::<Vec<_>>();
                fragments.push(render_pieces(&parts, &self.source));
            }
        }
        Ok(fragments.join("\n\n"))
    }
}

impl Projection {
    pub(super) fn cell_at_source(&self, source: &Range<usize>) -> Option<(usize, CellPosition)> {
        self.movable_blocks()
            .iter()
            .enumerate()
            .find_map(|(table, node)| {
                if !matches!(node.kind, TextViewNodeKind::Table { .. }) {
                    return None;
                }
                node.children.iter().enumerate().find_map(|(row, line)| {
                    line.children
                        .iter()
                        .enumerate()
                        .find(|(_, cell)| cell.source_range.as_ref() == Some(source))
                        .map(|(column, _)| (table, CellPosition { row, column }))
                })
            })
    }
}

impl Projection {
    fn insert_fragment(
        &self,
        markdown: &str,
        selection: Selection,
        structural: &DocumentSelection,
    ) -> Result<EditorTransaction, BlockEditorError> {
        if matches!(structural, DocumentSelection::Cells { .. }) {
            return Err(reject("Use PasteCells for a rectangular table selection"));
        }
        let range = selection.anchor.min(selection.head)..selection.anchor.max(selection.head);
        if let Some(blocks) = structural.blocks() {
            return Ok(replace(
                self.revision,
                self.block_range(blocks)?,
                markdown.to_owned(),
            ));
        }
        let leaf = self.selected_leaf(selection)?;
        let local = |at: usize, bias| {
            leaf.map
                .display_position(
                    SourceByte(
                        at.clamp(leaf.map.source_range().start, leaf.map.source_range().end),
                    ),
                    bias,
                )
                .map(|position| position.0)
        };
        let selected =
            local(range.start, BoundaryBias::After)?..local(range.end, BoundaryBias::Before)?;
        if leaf.kind == LeafKind::Code {
            return Ok(leaf.replacement(self, selected, markdown)?.transaction);
        }
        let fragment = Projection::parse(&EditorCore::new(markdown).snapshot(), None)?;
        let fragment_leaves = fragment
            .leaves
            .iter()
            .filter(|leaf| !matches!(leaf.kind, LeafKind::Tail))
            .collect::<Vec<_>>();
        if fragment.movable_blocks().len() == 1
            && fragment_leaves.len() == 1
            && fragment_leaves[0].kind == LeafKind::Paragraph
            && range.start >= leaf.source.start
            && range.end <= leaf.source.end
        {
            let before = pieces(leaf)
                .into_iter()
                .filter(|part| part.source.end <= range.start)
                .collect::<Vec<_>>();
            let after = pieces(leaf)
                .into_iter()
                .filter(|part| part.source.start >= range.end)
                .collect::<Vec<_>>();
            let offset = self.source.len();
            let combined = format!("{}{markdown}", self.source);
            let mut inserted = pieces(fragment_leaves[0]);
            for part in &mut inserted {
                part.source.start += offset;
                part.source.end += offset;
            }
            let body = before
                .into_iter()
                .chain(inserted)
                .chain(after)
                .collect::<Vec<_>>();
            let rendered = render_pieces(&body, &combined);
            let caret = selected.start + fragment_leaves[0].map.text().len();
            return self.map_result_selection(
                transaction(
                    self.revision,
                    vec![TextEdit {
                        range: leaf.content.clone(),
                        text: rendered,
                    }],
                    selection,
                ),
                leaf.source.start,
                Selection {
                    anchor: caret,
                    head: caret,
                },
            );
        }
        if leaf.kind == LeafKind::Cell {
            return Err(reject(
                "Block Markdown cannot be pasted into a table cell; use tabular text",
            ));
        }
        if range.start <= leaf.content.start && range.end >= leaf.content.end
            || leaf.map.text().is_empty()
        {
            return Ok(replace(self.revision, range, markdown.to_owned()));
        }
        if leaf.kind != LeafKind::Paragraph
            || !self
                .document
                .blocks()
                .iter()
                .any(|node| Arc::ptr_eq(node, &leaf.node))
        {
            return Err(reject(
                "Pasting block Markdown requires a top-level paragraph or block selection",
            ));
        }
        let left = pieces(leaf)
            .into_iter()
            .filter(|part| part.source.end <= range.start)
            .collect::<Vec<_>>();
        let right = pieces(leaf)
            .into_iter()
            .filter(|part| part.source.start >= range.end)
            .collect::<Vec<_>>();
        let left = render_pieces(&left, &self.source);
        let right = render_pieces(&right, &self.source);
        let prefix = if left.is_empty() {
            String::new()
        } else {
            format!("{left}\n\n")
        };
        let suffix = if right.is_empty() {
            String::new()
        } else {
            format!("\n\n{right}")
        };
        let caret = leaf.content.start + prefix.len() + markdown.len();
        Ok(transaction(
            self.revision,
            vec![TextEdit {
                range: leaf.content.clone(),
                text: format!("{prefix}{markdown}{suffix}"),
            }],
            Selection {
                anchor: caret,
                head: caret,
            },
        ))
    }
}

pub(super) struct ListContinuation {
    pub separator: &'static str,
    pub next_item: String,
    pub same_item: String,
    pub parent_item: Option<String>,
}
impl Projection {
    /// Derives list commands from AST ancestry rather than repeating a source marker.
    pub(super) fn list_continuation(
        &self,
        leaf: &super::projection::EditableLeaf,
    ) -> Result<Option<ListContinuation>, BlockEditorError> {
        let Some(path) = list_ancestry(self.document.root(), &leaf.node) else {
            return Ok(None);
        };
        let Some((list, index)) = path.last() else {
            return Ok(None);
        };
        let prefix = item_prefix(&self.source, &list.children[*index])?;
        let next_item = next_item_prefix(&prefix, list, *index)?;
        let separator = if self.source.contains("\r\n") { "\r\n" } else { "\n" };
        let same_item = prefix
            .chars()
            .map(|ch| if matches!(ch, '>' | '\t') { ch } else { ' ' })
            .collect();
        let parent_item = if path.len() > 1 {
            let (parent, at) = &path[path.len() - 2];
            Some(next_item_prefix(
                &item_prefix(&self.source, &parent.children[*at])?,
                parent,
                *at,
            )?)
        } else {
            None
        };
        Ok(Some(ListContinuation {
            separator,
            next_item,
            same_item,
            parent_item,
        }))
    }
}
fn list_ancestry(
    node: &Arc<TextViewNode>,
    target: &Arc<TextViewNode>,
) -> Option<Vec<(Arc<TextViewNode>, usize)>> {
    if Arc::ptr_eq(node, target) {
        return Some(Vec::new());
    }
    for (index, child) in node.children.iter().enumerate() {
        if let Some(mut path) = list_ancestry(child, target) {
            if matches!(node.kind, TextViewNodeKind::List { .. }) {
                path.insert(0, (node.clone(), index));
            }
            return Some(path);
        }
    }
    None
}
fn first_list_text_block(node: &TextViewNode) -> Option<&TextViewNode> {
    if matches!(
        node.kind,
        TextViewNodeKind::Paragraph | TextViewNodeKind::Heading(_)
    ) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| first_list_text_block(child))
}
fn item_prefix(source: &str, item: &TextViewNode) -> Result<String, BlockEditorError> {
    let paragraph =
        first_list_text_block(item).ok_or_else(|| reject("List item has no editable paragraph"))?;
    let at = source_range(source, paragraph)?.start;
    let start = source[..at].rfind('\n').map_or(0, |offset| offset + 1);
    Ok(source[start..at].to_owned())
}
fn next_item_prefix(
    prefix: &str,
    list: &TextViewNode,
    index: usize,
) -> Result<String, BlockEditorError> {
    let TextViewNodeKind::List { start } = list.kind else {
        return Err(reject("Expected a list container"));
    };
    let mut prefix = prefix.to_owned();
    if let Some(start) = start {
        let value = u64::from(start) + index as u64 + 1;
        if value > 999_999_999 {
            return Err(reject(
                "Ordered list marker exceeds the Markdown nine-digit limit",
            ));
        }
        let marker = prefix.rfind('>').map_or(0, |at| at + 1);
        let marker = marker
            + prefix[marker..]
                .bytes()
                .take_while(u8::is_ascii_whitespace)
                .count();
        let end = marker
            + prefix[marker..]
                .bytes()
                .take_while(u8::is_ascii_digit)
                .count();
        if marker == end {
            return Err(reject(format!(
                "Ordered list prefix has no number: {prefix:?}"
            )));
        }
        prefix.replace_range(marker..end, &value.to_string());
    }
    if let Some(at) = prefix.find("[x]").or_else(|| prefix.find("[X]")) {
        prefix.replace_range(at..at + 3, "[ ]");
    }
    Ok(prefix)
}

#[derive(Clone)]
pub(super) struct ListItemInfo {
    pub source: Range<usize>,
    pub parent: Arc<TextViewNode>,
    pub index: usize,
    pub top_level: usize,
}
impl Projection {
    pub(super) fn list_items(&self) -> Vec<ListItemInfo> {
        fn collect(node: &Arc<TextViewNode>, top_level: usize, output: &mut Vec<ListItemInfo>) {
            for (index, child) in node.children.iter().enumerate() {
                if matches!(child.kind, TextViewNodeKind::ListItem { .. }) {
                    if let Some(source) = &child.source_range {
                        output.push(ListItemInfo {
                            source: source.clone(),
                            parent: node.clone(),
                            index,
                            top_level,
                        });
                    }
                }
                collect(child, top_level, output);
            }
        }
        let mut output = Vec::new();
        for (index, block) in self.movable_blocks().iter().enumerate() {
            collect(block, index, &mut output);
        }
        output
    }
    pub(super) fn list_selection(
        &self,
        selection: &DocumentSelection,
    ) -> Result<(Arc<TextViewNode>, Range<usize>), BlockEditorError> {
        let DocumentSelection::ListItems {
            parent,
            anchor,
            head,
        } = selection
        else {
            return Err(reject("Operation requires a list-item selection"));
        };
        let node = self
            .list_items()
            .into_iter()
            .find(|item| item.parent.source_range.as_ref() == Some(parent))
            .map(|item| item.parent)
            .ok_or_else(|| reject(format!("List selection parent {parent:?} no longer exists")))?;
        let end = anchor
            .max(head)
            .checked_add(1)
            .ok_or_else(|| reject("List selection index overflow"))?;
        if end > node.children.len() {
            return Err(reject("List selection exceeds its parent"));
        }
        Ok((node, *anchor.min(head)..end))
    }
    pub(super) fn list_selection_source(
        &self,
        selection: &DocumentSelection,
    ) -> Result<Range<usize>, BlockEditorError> {
        let (parent, selected) = self.list_selection(selection)?;
        Ok(
            source_range(&self.source, &parent.children[selected.start])?.start
                ..source_range(&self.source, &parent.children[selected.end - 1])?.end,
        )
    }

    fn change_list_depth(
        &self,
        selection: Selection,
        structural: &DocumentSelection,
        direction: Indentation,
    ) -> Result<EditorTransaction, BlockEditorError> {
        let items = self.list_items();
        let (parent, selected) = if matches!(structural, DocumentSelection::ListItems { .. }) {
            self.list_selection(structural)?
        } else {
            let find = |at: usize| items.iter()
                .filter(|item| item.source.start <= at && at <= item.source.end)
                .min_by_key(|item| item.source.len());
            let first = find(selection.anchor.min(selection.head))
                .ok_or_else(|| reject("List indentation requires a list item"))?;
            let end = selection.anchor.max(selection.head);
            let last = find(if selection.anchor == selection.head { end } else { end.saturating_sub(1) })
                .ok_or_else(|| reject("List indentation selection ends outside a list"))?;
            if !Arc::ptr_eq(&first.parent, &last.parent) {
                return Err(reject("List indentation requires complete sibling items"));
            }
            (first.parent.clone(), first.index..last.index + 1)
        };
        let first = source_range(&self.source, &parent.children[selected.start])?;
        let last = source_range(&self.source, &parent.children[selected.end - 1])?;
        let line_start = |at: usize| self.source[..at].rfind('\n').map_or(0, |index| index + 1);
        let column = |at: usize| -> Result<usize, BlockEditorError> {
            let prefix = &self.source[line_start(at)..at];
            if !prefix.bytes().all(|byte| byte == b' ') {
                return Err(reject("Structural list indentation requires a space-indented item on its own line"));
            }
            Ok(prefix.len())
        };
        let current = column(first.start)?;
        let owner = items.iter().filter(|item| item.source.start < first.start && last.end <= item.source.end)
            .min_by_key(|item| item.source.len());
        let desired = match direction {
            Indentation::Increase => {
                if selected.start == 0 { return Ok(transaction(self.revision, Vec::new(), selection)); }
                let previous = source_range(&self.source, &parent.children[selected.start - 1])?;
                let raw = &self.source[previous.start..previous.end];
                let marker = raw.bytes().take_while(u8::is_ascii_digit).count();
                let marker_end = if marker == 0 { 1 } else { marker + 1 };
                let spacing = raw[marker_end..].bytes().take_while(|byte| *byte == b' ').count();
                if spacing == 0 || spacing > 4 {
                    return Err(reject("List marker spacing cannot be structurally indented"));
                }
                column(previous.start)? + marker_end + spacing
            }
            Indentation::Decrease => {
                let Some(owner) = owner else { return Ok(transaction(self.revision, Vec::new(), selection)); };
                if matches!(parent.kind, TextViewNodeKind::List { start: Some(_) }) != matches!(owner.parent.kind, TextViewNodeKind::List { start: Some(_) }) {
                    return Err(reject("Outdenting between different list marker types requires explicit block conversion"));
                }
                column(owner.source.start)?
            }
        };
        let increase = desired > current;
        let width = desired.abs_diff(current);
        if width == 0 { return Ok(transaction(self.revision, Vec::new(), selection)); }
        let range = line_start(first.start)..last.end;
        let mut edits = Vec::new();
        let mut offset = range.start;
        for line in self.source[range.clone()].split_inclusive('\n') {
            if !line.trim().is_empty() {
                if !increase && !line.starts_with(&" ".repeat(width)) {
                    return Err(reject("List continuation is less indented than its item"));
                }
                let root = parent.children[selected.clone()].iter().position(|item| item.source_range.as_ref().is_some_and(|range| line_start(range.start) == offset));
                let ordinal = if matches!(parent.kind, TextViewNodeKind::List { start: Some(_) }) {
                    root.map(|index| {
                        let start = if increase {
                            let previous = &parent.children[selected.start - 1];
                            previous.children.iter().rev().find_map(|child| match child.kind {
                                TextViewNodeKind::List { start: Some(start) } => Some(u64::from(start) + child.children.len() as u64),
                                _ => None,
                            }).unwrap_or(1)
                        } else {
                            let owner = owner.expect("Outdent requires an enclosing list item");
                            let TextViewNodeKind::List { start: Some(start) } = owner.parent.kind else {
                                unreachable!("Ordered promotion was validated against its parent list");
                            };
                            u64::from(start) + owner.index as u64 + 1
                        };
                        start + index as u64
                    })
                } else { None };
                if let Some(ordinal) = ordinal {
                    let digits = line[current..].bytes().take_while(u8::is_ascii_digit).count();
                    edits.push(TextEdit { range: offset..offset + current + digits, text: format!("{}{ordinal}", " ".repeat(desired)) });
                } else {
                    edits.push(TextEdit {
                        range: offset..offset + if increase { 0 } else { width },
                        text: if increase { " ".repeat(width) } else { String::new() },
                    });
                }
            }
            offset += line.len();
        }
        let mut candidate = self.source.to_string();
        for edit in edits.iter().rev() { candidate.replace_range(edit.range.clone(), &edit.text); }
        fn content(nodes: &[Arc<TextViewNode>]) -> Vec<TextViewNodeKind> {
            nodes.iter().flat_map(|node| {
                let include = !matches!(node.kind, TextViewNodeKind::List { .. }) &&
                    !(node.kind == TextViewNodeKind::Paragraph && node.children.is_empty());
                include.then(|| node.kind.clone()).into_iter().chain(content(&node.children)).collect::<Vec<_>>()
            }).collect()
        }
        let map = |at: usize| {
            let mut mapped = at;
            for edit in &edits {
                if edit.range.start <= at {
                    mapped = mapped + edit.text.len() - (at.min(edit.range.end) - edit.range.start);
                }
            }
            mapped
        };
        let revised = Projection::parse_at(&EditorCore::new(&candidate).snapshot(), None, map(selection.head))?;
        if content(self.document.blocks()) != content(revised.document.blocks()) {
            return Err(reject("List indentation would alter document content"));
        }
        let actual = revised.list_items();
        if actual.len() != items.len() { return Err(reject("List indentation would change the item count")); }
        fn depths(items: &[ListItemInfo]) -> Vec<usize> {
            let mut ancestors: Vec<Range<usize>> = Vec::new();
            items.iter().map(|item| {
                while ancestors.last().is_some_and(|parent| !(parent.start < item.source.start && item.source.end <= parent.end)) { ancestors.pop(); }
                let depth = ancestors.len();
                ancestors.push(item.source.clone());
                depth
            }).collect()
        }
        for ((old, old_depth), new_depth) in items.iter().zip(depths(&items)).zip(depths(&actual)) {
            let expected = if first.start <= old.source.start && old.source.end <= last.end {
                if increase { old_depth + 1 } else { old_depth.saturating_sub(1) }
            } else { old_depth };
            if new_depth != expected {
                return Err(reject("List indentation would change an unintended parent relationship"));
            }
        }
        let target = Selection { anchor: map(selection.anchor), head: map(selection.head) };
        Ok(transaction(self.revision, edits, target))
    }

    fn move_list_item(
        &self,
        source: &Range<usize>,
        target: &Range<usize>,
        edge: ListItemEdge,
    ) -> Result<EditorTransaction, BlockEditorError> {
        let items = self.list_items();
        let from = items
            .iter()
            .find(|item| item.source.start == source.start)
            .ok_or_else(|| reject(format!("List item source {source:?} no longer exists")))?;
        let end = from
            .parent
            .children
            .iter()
            .position(|item| {
                item.source_range
                    .as_ref()
                    .is_some_and(|range| range.end == source.end)
            })
            .filter(|end| *end >= from.index)
            .map(|end| end + 1)
            .ok_or_else(|| reject("List move must contain complete sibling items"))?;
        let selected = from.index..end;
        let to = items
            .iter()
            .find(|item| item.source == *target)
            .ok_or_else(|| reject(format!("List item target {target:?} no longer exists")))?;
        if !Arc::ptr_eq(&from.parent, &to.parent) {
            return Err(reject(
                "List item reordering requires a destination in the same list",
            ));
        }
        let before = to.index + usize::from(edge == ListItemEdge::After);
        if selected.start <= before && before <= selected.end {
            return Ok(transaction(
                self.revision,
                Vec::new(),
                Selection {
                    anchor: source.start,
                    head: source.start,
                },
            ));
        }
        let mut order = (0..from.parent.children.len()).collect::<Vec<_>>();
        let moved = order.drain(selected.clone()).collect::<Vec<_>>();
        let destination = before
            - if before > selected.end {
                selected.len()
            } else {
                0
            };
        order.splice(destination..destination, moved);
        self.replace_list_items(&from.parent, &order, Some(destination))
    }
    fn replace_list_items(
        &self,
        parent: &Arc<TextViewNode>,
        order: &[usize],
        focus: Option<usize>,
    ) -> Result<EditorTransaction, BlockEditorError> {
        let parent_range = source_range(&self.source, parent)?;
        let line_start = self.source[..parent_range.start]
            .rfind('\n')
            .map_or(0, |at| at + 1);
        let indent = &self.source[line_start..parent_range.start];
        if !indent.chars().all(|ch| ch == ' ') {
            return Err(reject(
                "List indentation must be spaces for structural operations",
            ));
        }
        let separator = if self.source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let mut replacement = String::new();
        let mut caret = parent_range.start;
        for (position, index) in order.iter().copied().enumerate() {
            if position > 0 {
                replacement.push_str(separator);
                replacement.push_str(indent);
            }
            if Some(position) == focus {
                caret += replacement.len();
            }
            let item = parent.children.get(index).ok_or_else(|| {
                reject(format!(
                    "List operation item {index} exceeds {}",
                    parent.children.len()
                ))
            })?;
            let raw = self.source[source_range(&self.source, item)?].trim_end_matches(['\r', '\n']);
            if let TextViewNodeKind::List { start: Some(start) } = parent.kind {
                let digits = raw.bytes().take_while(u8::is_ascii_digit).count();
                replacement.push_str(&(u64::from(start) + position as u64).to_string());
                replacement.push_str(&raw[digits..]);
            } else {
                replacement.push_str(raw);
            }
        }
        let mut edit_range = parent_range.clone();
        if order.is_empty() {
            edit_range.start = line_start;
            if self.source[edit_range.end..].starts_with("\r\n") {
                edit_range.end += 2;
            } else if self.source[edit_range.end..].starts_with('\n') {
                edit_range.end += 1;
            }
        }
        let mut candidate = self.source.to_string();
        candidate.replace_range(edit_range.clone(), &replacement);
        caret = caret.min(candidate.len());
        fn reordered(
            node: &Arc<TextViewNode>,
            parent: &Arc<TextViewNode>,
            order: &[usize],
        ) -> Option<Arc<TextViewNode>> {
            if Arc::ptr_eq(node, parent) && order.is_empty() {
                return None;
            }
            let children = if Arc::ptr_eq(node, parent) {
                order
                    .iter()
                    .map(|index| node.children[*index].clone())
                    .collect::<Vec<_>>()
            } else {
                node.children
                    .iter()
                    .filter_map(|child| reordered(child, parent, order))
                    .collect()
            };
            Some(Arc::new(TextViewNode {
                children: children.into(),
                ..node.as_ref().clone()
            }))
        }
        let expected = self
            .movable_blocks()
            .iter()
            .filter_map(|node| reordered(node, parent, order))
            .collect::<Vec<_>>();
        validate_block_structure(&candidate, &expected, "Editing list items")?;
        Ok(transaction(
            self.revision,
            vec![TextEdit {
                range: edit_range,
                text: replacement,
            }],
            Selection {
                anchor: caret,
                head: caret,
            },
        ))
    }
}
