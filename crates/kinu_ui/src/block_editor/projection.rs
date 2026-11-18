use crate::editor_core::TextEdit;
use crate::{TextViewNode, TextViewNodeKind};
use std::{fmt, ops::Range};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceByte(pub usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayByte(pub usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryBias {
    Before,
    After,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceUnitKind {
    Literal,
    Escape,
    Entity,
    LineEnding,
    InlineCode,
    Atomic,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceUnit {
    pub source: Range<usize>,
    pub displayed: Range<usize>,
    pub kind: SourceUnitKind,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceMapError {
    MissingSource {
        kind: String,
    },
    InvalidSource {
        range: Range<usize>,
    },
    InvalidDisplay {
        range: Range<usize>,
        length: usize,
    },
    TextMismatch {
        range: Range<usize>,
        expected: String,
        decoded: String,
    },
    RequiresCodeCommand {
        range: Range<usize>,
    },
    UnsupportedNode {
        range: Option<Range<usize>>,
        kind: String,
    },
}
impl fmt::Display for SourceMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingSource { kind } => {
                write!(f, "Markdown {kind} has no exact source coordinates")
            }
            Self::InvalidSource { range } => write!(
                f,
                "Markdown source range {range:?} is not an ordered UTF-8 range"
            ),
            Self::InvalidDisplay { range, length } => write!(
                f,
                "Display range {range:?} is not an ordered UTF-8 range within {length} bytes"
            ),
            Self::TextMismatch {
                range,
                expected,
                decoded,
            } => write!(
                f,
                "Markdown source {range:?} decodes to {decoded:?}, expected parser value {expected:?}"
            ),
            Self::RequiresCodeCommand { range } => write!(
                f,
                "Inline code at {range:?} requires the code command codec to protect its delimiters"
            ),
            Self::UnsupportedNode { range, kind } => write!(
                f,
                "Markdown {kind} at {range:?} requires an explicit source projection"
            ),
        }
    }
}
impl std::error::Error for SourceMapError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineSourceMap {
    source: Range<usize>,
    text: String,
    units: Vec<SourceUnit>,
}
impl InlineSourceMap {
    pub fn from_node(source: &str, node: &TextViewNode) -> Result<Self, SourceMapError> {
        let range = source_range(source, node)?;
        let mut map = Self {
            source: range,
            text: String::new(),
            units: Vec::new(),
        };
        map.collect(source, node)?;
        if let Some(range) = node.editable_trailing_whitespace(source) {
            for (index, ch) in source[range.clone()].char_indices() {
                map.append(
                    range.start + index..range.start + index + ch.len_utf8(),
                    &ch.to_string(),
                    SourceUnitKind::Literal,
                );
            }
        }
        Ok(map)
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn units(&self) -> &[SourceUnit] {
        &self.units
    }
    pub fn source_range(&self) -> Range<usize> {
        self.source.clone()
    }
    pub fn source_position(
        &self,
        position: DisplayByte,
        bias: BoundaryBias,
    ) -> Result<SourceByte, SourceMapError> {
        self.validate(position.0..position.0)?;
        if self.units.is_empty() {
            return Ok(SourceByte(self.source.start));
        }
        let left = self
            .units
            .iter()
            .rev()
            .find(|unit| unit.displayed.end <= position.0);
        let right = self
            .units
            .iter()
            .find(|unit| unit.displayed.start >= position.0);
        if let Some(unit) = self
            .units
            .iter()
            .find(|unit| unit.displayed.start < position.0 && position.0 < unit.displayed.end)
        {
            return Ok(SourceByte(match bias {
                BoundaryBias::Before => unit.source.start,
                BoundaryBias::After => unit.source.end,
            }));
        }
        Ok(SourceByte(
            match bias {
                BoundaryBias::Before => left
                    .map(|unit| unit.source.end)
                    .or_else(|| right.map(|unit| unit.source.start)),
                BoundaryBias::After => right
                    .map(|unit| unit.source.start)
                    .or_else(|| left.map(|unit| unit.source.end)),
            }
            .expect("Nonempty source maps have an adjacent unit"),
        ))
    }
    pub fn display_position(
        &self,
        position: SourceByte,
        bias: BoundaryBias,
    ) -> Result<DisplayByte, SourceMapError> {
        if position.0 < self.source.start || position.0 > self.source.end {
            return Err(SourceMapError::InvalidSource {
                range: position.0..position.0,
            });
        }
        for unit in &self.units {
            if unit.source.start <= position.0 && position.0 <= unit.source.end {
                return Ok(DisplayByte(if position.0 == unit.source.start {
                    unit.displayed.start
                } else if position.0 == unit.source.end {
                    unit.displayed.end
                } else {
                    match bias {
                        BoundaryBias::Before => unit.displayed.start,
                        BoundaryBias::After => unit.displayed.end,
                    }
                }));
            }
        }
        let left = self
            .units
            .iter()
            .rev()
            .find(|unit| unit.source.end <= position.0);
        let right = self
            .units
            .iter()
            .find(|unit| unit.source.start >= position.0);
        Ok(DisplayByte(match bias {
            BoundaryBias::Before => left.map_or(0, |unit| unit.displayed.end),
            BoundaryBias::After => right.map_or(self.text.len(), |unit| unit.displayed.start),
        }))
    }
    /// The returned edits only touch mapped source units. Hidden formatting
    /// remains owned by the structural command layer. Partial decoded
    /// entities are replaced as a whole, preserving the unedited characters.
    pub fn replacement(
        &self,
        range: Range<usize>,
        text: &str,
        bias: BoundaryBias,
    ) -> Result<Vec<TextEdit>, SourceMapError> {
        self.validate(range.clone())?;
        if let Some(unit) = self.units.iter().find(|unit| {
            unit.kind == SourceUnitKind::InlineCode
                && (if range.is_empty() {
                    unit.displayed.contains(&range.start)
                } else {
                    unit.displayed.start < range.end && unit.displayed.end > range.start
                })
        }) {
            return Err(SourceMapError::RequiresCodeCommand {
                range: unit.source.clone(),
            });
        }
        if range.is_empty() {
            let position = self.source_position(DisplayByte(range.start), bias)?.0;
            if let Some(unit) = self
                .units
                .iter()
                .find(|unit| unit.displayed.start < range.start && range.start < unit.displayed.end)
            {
                let value = format!(
                    "{}{}{}",
                    &self.text[unit.displayed.start..range.start],
                    text,
                    &self.text[range.start..unit.displayed.end]
                );
                return Ok(vec![TextEdit {
                    range: unit.source.clone(),
                    text: encode_inline(&value),
                }]);
            }
            return Ok(vec![TextEdit {
                range: position..position,
                text: encode_inline(text),
            }]);
        }
        let selected = self
            .units
            .iter()
            .filter(|unit| unit.displayed.start < range.end && unit.displayed.end > range.start)
            .collect::<Vec<_>>();
        let mut edits = Vec::<TextEdit>::new();
        for (index, unit) in selected.iter().enumerate() {
            let start = range.start.max(unit.displayed.start);
            let end = range.end.min(unit.displayed.end);
            let value = format!(
                "{}{}{}",
                &self.text[unit.displayed.start..start],
                if index == 0 { text } else { "" },
                &self.text[end..unit.displayed.end]
            );
            let text = encode_inline(&value);
            if let Some(previous) = edits.last_mut()
                && previous.range.end == unit.source.start
            {
                previous.range.end = unit.source.end;
                previous.text.push_str(&text);
            } else {
                edits.push(TextEdit {
                    range: unit.source.clone(),
                    text,
                });
            }
        }
        Ok(edits)
    }
    fn validate(&self, range: Range<usize>) -> Result<(), SourceMapError> {
        if range.start > range.end
            || range.end > self.text.len()
            || !self.text.is_char_boundary(range.start)
            || !self.text.is_char_boundary(range.end)
        {
            return Err(SourceMapError::InvalidDisplay {
                range,
                length: self.text.len(),
            });
        }
        Ok(())
    }
    fn append(&mut self, source: Range<usize>, text: &str, kind: SourceUnitKind) {
        let start = self.text.len();
        self.text.push_str(text);
        if !text.is_empty() {
            self.units.push(SourceUnit {
                source,
                displayed: start..self.text.len(),
                kind,
            });
        }
    }
    fn collect(&mut self, source: &str, node: &TextViewNode) -> Result<(), SourceMapError> {
        match &node.kind {
            TextViewNodeKind::Text(text) => {
                let mut range = source_range(source, node)?;
                if range.start > self.source.start
                    && source
                        .as_bytes()
                        .get(range.start)
                        .is_some_and(u8::is_ascii_punctuation)
                {
                    let escapes = source[self.source.start..range.start]
                        .bytes()
                        .rev()
                        .take_while(|byte| *byte == b'\\')
                        .count();
                    if escapes % 2 == 1 {
                        range.start -= 1;
                    }
                }
                self.text_node(source, range, text)
            }
            TextViewNodeKind::InlineCode(text) => {
                let range = source_range(source, node)?;
                let raw = &source[range.clone()];
                let fence = raw.bytes().take_while(|byte| *byte == b'`').count();
                if fence == 0 || raw.len() < fence * 2 {
                    return Err(SourceMapError::InvalidSource { range });
                }
                let mut body = range.start + fence..range.end - fence;
                let raw = &source[body.clone()];
                if raw.starts_with(' ') && raw.ends_with(' ') && raw.chars().any(|ch| ch != ' ') {
                    body.start += 1;
                    body.end -= 1;
                }
                let decoded = source[body.clone()].to_owned();
                if decoded != text.as_ref() {
                    return Err(SourceMapError::TextMismatch {
                        range: body,
                        expected: text.to_string(),
                        decoded,
                    });
                }
                for (offset, ch) in text.char_indices() {
                    self.append(
                        body.start + offset..body.start + offset + ch.len_utf8(),
                        &ch.to_string(),
                        SourceUnitKind::InlineCode,
                    );
                }
                Ok(())
            }
            TextViewNodeKind::Image { .. } => {
                self.append(
                    source_range(source, node)?,
                    "\u{fffc}",
                    SourceUnitKind::Atomic,
                );
                Ok(())
            }
            TextViewNodeKind::HardBreak => {
                self.append(
                    source_range(source, node)?,
                    "\n",
                    SourceUnitKind::LineEnding,
                );
                Ok(())
            }
            TextViewNodeKind::Paragraph
            | TextViewNodeKind::Heading(_)
            | TextViewNodeKind::TableCell { .. }
            | TextViewNodeKind::Strong
            | TextViewNodeKind::Emphasis
            | TextViewNodeKind::Strikethrough
            | TextViewNodeKind::Link(_) => {
                for child in node.children.iter() {
                    self.collect(source, child)?;
                }
                Ok(())
            }
            _ => Err(SourceMapError::UnsupportedNode {
                range: node.source_range.clone(),
                kind: format!("{:?}", node.kind),
            }),
        }
    }
    fn text_node(
        &mut self,
        source: &str,
        range: Range<usize>,
        expected: &str,
    ) -> Result<(), SourceMapError> {
        let raw = &source[range.clone()];
        let displayed_start = self.text.len();
        let mut raw_offset = range.start;
        let mut expected_lines = expected.split('\n');
        for (line_index, raw_line) in raw.split_inclusive('\n').enumerate() {
            let line = raw_line.strip_suffix('\n').unwrap_or(raw_line);
            let Some(target) = expected_lines.next() else {
                return Err(SourceMapError::TextMismatch {
                    range,
                    expected: expected.to_owned(),
                    decoded: raw.to_owned(),
                });
            };
            let candidates = std::iter::once(0).chain(
                line.char_indices()
                    .filter(|(_, ch)| matches!(ch, ' ' | '\t' | '>'))
                    .map(|(index, ch)| index + ch.len_utf8())
                    .take_while(|end| {
                        line[..*end]
                            .chars()
                            .all(|ch| matches!(ch, ' ' | '\t' | '>'))
                    }),
            );
            let mut chosen = None;
            for prefix in candidates {
                if line_index == 0 && prefix != 0 {
                    break;
                }
                let pieces = decode_text(&line[prefix..], raw_offset + prefix);
                if pieces
                    .iter()
                    .map(|(_, text, _)| text.as_str())
                    .collect::<String>()
                    == target
                {
                    chosen = Some(pieces);
                    break;
                }
            }
            let Some(pieces) = chosen else {
                return Err(SourceMapError::TextMismatch {
                    range: raw_offset..raw_offset + line.len(),
                    expected: target.to_owned(),
                    decoded: decode_text(line, raw_offset)
                        .iter()
                        .map(|(_, text, _)| text.as_str())
                        .collect(),
                });
            };
            for (range, text, kind) in pieces {
                self.append(range, &text, kind);
            }
            if raw_line.len() > line.len() {
                self.append(
                    raw_offset + line.len()..raw_offset + raw_line.len(),
                    "\n",
                    SourceUnitKind::LineEnding,
                );
            }
            raw_offset += raw_line.len();
        }
        let decoded = self.text[displayed_start..].to_owned();
        if decoded != expected {
            return Err(SourceMapError::TextMismatch {
                range,
                expected: expected.to_owned(),
                decoded,
            });
        }
        Ok(())
    }
}
pub(super) fn source_range(
    source: &str,
    node: &TextViewNode,
) -> Result<Range<usize>, SourceMapError> {
    let range = node
        .source_range
        .clone()
        .ok_or_else(|| SourceMapError::MissingSource {
            kind: format!("{:?}", node.kind),
        })?;
    if range.start > range.end
        || range.end > source.len()
        || !source.is_char_boundary(range.start)
        || !source.is_char_boundary(range.end)
    {
        return Err(SourceMapError::InvalidSource { range });
    }
    Ok(range)
}
fn decode_text(raw: &str, start: usize) -> Vec<(Range<usize>, String, SourceUnitKind)> {
    let mut output = Vec::new();
    let mut offset = 0;
    while offset < raw.len() {
        let tail = &raw[offset..];
        let ch = tail.chars().next().expect("Nonempty UTF-8 suffix");
        let (length, text, kind) =
            if ch == '\\' && tail.as_bytes().get(1).is_some_and(u8::is_ascii_punctuation) {
                (2, tail[1..2].to_owned(), SourceUnitKind::Escape)
            } else if ch == '&'
                && let Some((length, value)) = character_reference(tail)
            {
                (length, value, SourceUnitKind::Entity)
            } else if ch == '\0' {
                (1, "\u{fffd}".to_owned(), SourceUnitKind::Literal)
            } else {
                (ch.len_utf8(), ch.to_string(), SourceUnitKind::Literal)
            };
        output.push((start + offset..start + offset + length, text, kind));
        offset += length;
    }
    output
}
fn character_reference(raw: &str) -> Option<(usize, String)> {
    let end = raw.find(';')?;
    let value = &raw[1..end];
    let decoded = if let Some(hex) = value
        .strip_prefix("#x")
        .or_else(|| value.strip_prefix("#X"))
    {
        if hex.is_empty() || hex.len() > 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        Some(markdown::decode_numeric(hex, 16))
    } else if let Some(decimal) = value.strip_prefix('#') {
        if decimal.is_empty()
            || decimal.len() > 7
            || !decimal.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        Some(markdown::decode_numeric(decimal, 10))
    } else {
        markdown::decode_named(value, true)
    }?;
    Some((end + 1, decoded))
}
fn encode_inline(text: &str) -> String {
    let mut output = String::new();
    for ch in text.chars() {
        if ch.is_ascii_punctuation() {
            output.push('\\');
        }
        output.push(ch);
    }
    output
}

use super::DocumentError;
use crate::document_host::DocumentLeafId;
use crate::editor_core::{EditorSnapshot, EditorTransaction, Selection};
use crate::{EditorBindingError, TextViewDocument, TextViewFormat};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockEditorError {
    Parse(crate::TextViewParseError),
    Mapping(SourceMapError),
    Document(DocumentError),
    Binding(EditorBindingError),
    Command(String),
}
impl fmt::Display for BlockEditorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(error) => error.fmt(f),
            Self::Mapping(error) => error.fmt(f),
            Self::Document(error) => error.fmt(f),
            Self::Binding(error) => error.fmt(f),
            Self::Command(message) => write!(f, "Markdown edit rejected: {message}"),
        }
    }
}
impl std::error::Error for BlockEditorError {}
impl From<SourceMapError> for BlockEditorError {
    fn from(error: SourceMapError) -> Self {
        Self::Mapping(error)
    }
}
impl From<DocumentError> for BlockEditorError {
    fn from(error: DocumentError) -> Self {
        Self::Document(error)
    }
}
impl From<EditorBindingError> for BlockEditorError {
    fn from(error: EditorBindingError) -> Self {
        Self::Binding(error)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum LeafKind {
    Paragraph,
    Heading(u8),
    Cell,
    Code,
    Tail,
}
#[derive(Clone)]
pub(super) struct EditableLeaf {
    pub id: DocumentLeafId,
    pub source: Range<usize>,
    pub map: InlineSourceMap,
    pub kind: LeafKind,
    pub node: Arc<TextViewNode>,
    pub content: Range<usize>,
}
pub(super) struct Projection {
    pub revision: u64,
    pub document: Arc<TextViewDocument>,
    pub source: Arc<str>,
    pub leaves: Vec<EditableLeaf>,
    pub next_id: u64,
    #[cfg(test)]
    pub command_plans: std::cell::Cell<usize>,
}
impl Projection {
    pub fn parse(
        snapshot: &EditorSnapshot,
        previous: Option<&Self>,
    ) -> Result<Self, BlockEditorError> {
        Self::parse_at(snapshot, previous, snapshot.selection().head)
    }
    pub fn parse_at(
        snapshot: &EditorSnapshot,
        previous: Option<&Self>,
        position: usize,
    ) -> Result<Self, BlockEditorError> {
        let source: Arc<str> = snapshot.text().to_string().into();
        let document = TextViewDocument::parse(source.clone(), TextViewFormat::Markdown)
            .map_err(BlockEditorError::Parse)?
            .with_editing_slots(position).map_err(BlockEditorError::Parse)?;
        let document = match previous {
            Some(previous) => document.reconciled(&previous.document),
            None => document,
        };
        let mut leaves = Vec::new();
        let mut next_id = previous.map_or(0, |old| old.next_id);
        collect_leaves(document.root(), &source, &mut leaves, &mut next_id)?;
        if let Some(previous) = previous {
            let old = previous.source.as_bytes();
            let new = source.as_bytes();
            let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
            let suffix = old[prefix..]
                .iter()
                .rev()
                .zip(new[prefix..].iter().rev())
                .take_while(|(a, b)| a == b)
                .count();
            let mut used = std::collections::BTreeSet::new();
            for leaf in &mut leaves {
                let matching = previous
                    .leaves
                    .iter()
                    .filter(|old| !used.contains(&old.id))
                    .find(|old| {
                        let mapped = if old.source.end <= prefix {
                            Some(old.source.clone())
                        } else if old.source.start >= previous.source.len() - suffix {
                            Some(
                                source.len() - suffix + old.source.start
                                    - (previous.source.len() - suffix)
                                    ..source.len() - suffix + old.source.end
                                        - (previous.source.len() - suffix),
                            )
                        } else {
                            None
                        };
                        old.kind == leaf.kind
                            && (mapped.as_ref() == Some(&leaf.source)
                                || old.source.start == leaf.source.start)
                    });
                if let Some(old) = matching {
                    leaf.id = old.id;
                    used.insert(old.id);
                }
            }
        }
        Ok(Self {
            revision: snapshot.revision(),
            document: Arc::new(document),
            source,
            leaves,
            next_id,
            #[cfg(test)]
            command_plans: std::cell::Cell::new(0),
        })
    }
    pub fn leaf(&self, id: DocumentLeafId) -> Result<&EditableLeaf, BlockEditorError> {
        self.leaves
            .iter()
            .find(|leaf| leaf.id == id)
            .ok_or_else(|| {
                BlockEditorError::Command(format!(
                    "Unknown leaf {id:?} at revision {}",
                    self.revision
                ))
            })
    }
    pub fn at_source(&self, offset: usize) -> Option<&EditableLeaf> {
        self.leaves
            .iter()
            .filter(|leaf| leaf.kind != LeafKind::Tail)
            .find(|leaf| {
                leaf.source.start <= offset
                    && offset <= leaf.source.end.max(leaf.map.source_range().end)
            })
            .or_else(|| {
                self.leaves.iter().min_by_key(|leaf| {
                    if offset < leaf.source.start {
                        leaf.source.start - offset
                    } else {
                        offset.saturating_sub(leaf.source.end)
                    }
                })
            })
    }
}
fn collect_leaves(
    node: &Arc<TextViewNode>,
    source: &str,
    leaves: &mut Vec<EditableLeaf>,
    next_id: &mut u64,
) -> Result<(), BlockEditorError> {
    let kind = match node.kind {
        TextViewNodeKind::Paragraph => Some(LeafKind::Paragraph),
        TextViewNodeKind::Heading(level) => Some(LeafKind::Heading(level)),
        TextViewNodeKind::TableCell { .. } => Some(LeafKind::Cell),
        TextViewNodeKind::Code { .. } => Some(LeafKind::Code),
        _ => None,
    };
    if let Some(kind) = kind {
        let range = source_range(source, node)?;
        let mut map = if kind == LeafKind::Code {
            code_map(source, node)?
        } else {
            InlineSourceMap::from_node(source, node)?
        };
        let mut content = if let (Some(first), Some(last)) = (
            node.children
                .first()
                .and_then(|node| node.source_range.as_ref()),
            node.children
                .last()
                .and_then(|node| node.source_range.as_ref()),
        ) {
            first.start..last.end
        } else {
            range.clone()
        };
        if let Some(first) = map.units.first() {
            content.start = content.start.min(first.source.start);
        }
        if let Some(last) = map.units.last() {
            content.end = content.end.max(last.source.end);
        }
        if let Some(trailing) = node.editable_trailing_whitespace(source) {
            content.end = trailing.end;
        }
        if map.text.is_empty() && kind != LeafKind::Code {
            let mut anchor = range.end;
            if kind == LeafKind::Cell && source[..anchor].ends_with('|') {
                anchor -= 1;
            } else if matches!(kind, LeafKind::Heading(_)) {
                while source
                    .as_bytes()
                    .get(anchor)
                    .is_some_and(|byte| matches!(byte, b' ' | b'\t'))
                {
                    anchor += 1;
                }
            }
            map.source = anchor..anchor;
        }
        let id = DocumentLeafId(*next_id);
        *next_id = next_id
            .checked_add(1)
            .expect("Document leaf identity exhausted");
        leaves.push(EditableLeaf {
            id,
            source: range,
            map,
            kind,
            node: node.clone(),
            content,
        });
    } else {
        for child in node.children.iter() {
            collect_leaves(child, source, leaves, next_id)?;
        }
    }
    if matches!(node.kind, TextViewNodeKind::Document)
        && let Some(last) = node.children.last()
        && matches!(last.kind, TextViewNodeKind::Paragraph)
        && last.children.is_empty()
        && last.source_range.as_ref() == Some(&(source.len()..source.len()))
        && let Some(leaf) = leaves.iter_mut().find(|leaf| Arc::ptr_eq(&leaf.node, last))
    {
        leaf.kind = LeafKind::Tail;
    }
    Ok(())
}
pub(super) fn code_map(
    source: &str,
    node: &TextViewNode,
) -> Result<InlineSourceMap, SourceMapError> {
    let range = source_range(source, node)?;
    let TextViewNodeKind::Code { text, .. } = &node.kind else {
        unreachable!()
    };
    let mut map = InlineSourceMap {
        source: range.clone(),
        text: String::new(),
        units: Vec::new(),
    };
    let raw = &source[range.clone()];
    let first = raw.split('\n').next().expect("A source range has one line");
    let fenced = first.trim_start().starts_with("```") || first.trim_start().starts_with("~~~");
    let start = if fenced {
        range.start + raw.find('\n').map_or(raw.len(), |offset| offset + 1)
    } else {
        range.start
    };
    if text.is_empty() {
        let prefix = source[start..range.end]
            .chars()
            .take_while(|ch| matches!(ch, ' ' | '\t' | '>'))
            .map(char::len_utf8)
            .sum::<usize>();
        map.source = start + prefix..start + prefix;
        return Ok(map);
    }
    let mut raw_offset = start;
    for (line_index, target) in text.split('\n').enumerate() {
        let line = &source[raw_offset..range.end]
            .split('\n')
            .next()
            .unwrap_or("")
            .trim_end_matches('\r');
        let prefix = line
            .char_indices()
            .map(|(offset, _)| offset)
            .chain(std::iter::once(line.len()))
            .find(|offset| {
                line[..*offset]
                    .chars()
                    .all(|ch| matches!(ch, ' ' | '\t' | '>'))
                    && &line[*offset..] == target
            })
            .ok_or_else(|| SourceMapError::TextMismatch {
                range: raw_offset..raw_offset + line.len(),
                expected: target.to_owned(),
                decoded: line.to_string(),
            })?;
        if line_index > 0 {
            map.append(raw_offset - 1..raw_offset, "\n", SourceUnitKind::LineEnding);
        }
        for (offset, ch) in target.char_indices() {
            map.append(
                raw_offset + prefix + offset..raw_offset + prefix + offset + ch.len_utf8(),
                &ch.to_string(),
                SourceUnitKind::InlineCode,
            );
        }
        if target.is_empty() && text.is_empty() {
            map.source = raw_offset + prefix..raw_offset + prefix;
        }
        raw_offset += source[raw_offset..range.end]
            .find('\n')
            .map_or(range.end - raw_offset, |offset| offset + 1);
    }
    Ok(map)
}
pub(super) struct EditPlan {
    pub transaction: EditorTransaction,
    pub source: String,
    pub caret_source: usize,
}
/// A trailing hard break remains an inline continuation when its next line is typed.
/// Markdown parsers omit that unfilled line; the EOF caret slot must not add a paragraph.
fn pending_inline_break(projection: &Projection) -> bool {
    let Some(previous) = projection
        .leaves
        .iter()
        .rev()
        .find(|leaf| leaf.kind != LeafKind::Tail)
    else {
        return false;
    };
    if previous.kind != LeafKind::Paragraph {
        return false;
    }
    let Some((before, line)) = projection.source.rsplit_once('\n') else {
        return false;
    };
    if !line.chars().all(|ch| matches!(ch, ' ' | '\t')) {
        return false;
    }
    let before = before.trim_end_matches('\r');
    before.ends_with("  ") || before.chars().rev().take_while(|ch| *ch == '\\').count() % 2 == 1
}
impl EditableLeaf {
    pub fn replacement(
        &self,
        projection: &Projection,
        range: Range<usize>,
        text: &str,
    ) -> Result<EditPlan, BlockEditorError> {
        self.map.validate(range.clone())?;
        let edits = if self.kind == LeafKind::Code {
            vec![TextEdit {
                range: self.source.clone(),
                text: serialize_code(&projection.source, self, range.clone(), text)?,
            }]
        } else if self.kind == LeafKind::Tail {
            let separator = if projection.document.blocks().len() == 1
                || projection.source.is_empty()
                || projection.source.ends_with("\n\n")
                || pending_inline_break(projection)
            {
                String::new()
            } else if projection.source.ends_with('\n') {
                "\n".to_owned()
            } else {
                "\n\n".to_owned()
            };
            vec![TextEdit {
                range: self.source.clone(),
                text: separator + &encode_inline(text),
            }]
        } else if range.start == 0 && range.end == self.map.text.len() && !range.is_empty() {
            vec![TextEdit {
                range: self.content.clone(),
                text: encode_inline(text),
            }]
        } else {
            inline_replacement(self, projection, range.clone(), text)?
        };
        let mut source = projection.source.to_string();
        for edit in edits.iter().rev() {
            source.replace_range(edit.range.clone(), &edit.text);
        }
        let temporary =
            TextViewDocument::parse(Arc::<str>::from(source.as_str()), TextViewFormat::Markdown)
                .map_err(BlockEditorError::Parse)?
                .with_editing_slots(
                    edits
                        .first()
                        .map_or(source.len(), |edit| edit.range.start + edit.text.len()),
                ).map_err(BlockEditorError::Parse)?;
        let desired = range.start + text.len();
        let mut candidates = Vec::new();
        let mut next = 0;
        collect_leaves(temporary.root(), &source, &mut candidates, &mut next)?;
        let candidate = candidates
            .iter()
            .find(|leaf| leaf.source.start == self.source.start && leaf.kind == self.kind)
            .or_else(|| {
                candidates
                    .iter()
                    .find(|leaf| leaf.source.start >= self.source.start)
            })
            .ok_or_else(|| {
                BlockEditorError::Command("Edit produced no editable leaf".to_owned())
            })?;
        let caret_source = if text.contains('\n') && self.kind != LeafKind::Code {
            let encoded = encode_inline(text);
            let (index, edit, offset) = edits
                .iter()
                .enumerate()
                .find_map(|(index, edit)| {
                    edit.text.find(&encoded).map(|offset| (index, edit, offset))
                })
                .ok_or_else(|| {
                    BlockEditorError::Command(
                        "Multiline replacement lost its encoded insertion payload".into(),
                    )
                })?;
            let delta = edits[..index]
                .iter()
                .map(|edit| edit.text.len() as isize - (edit.range.end - edit.range.start) as isize)
                .sum::<isize>();
            (edit.range.start as isize + delta) as usize + offset + encoded.len()
        } else if desired <= candidate.map.text.len()
            && candidate.map.text.is_char_boundary(desired)
        {
            candidate
                .map
                .source_position(DisplayByte(desired), BoundaryBias::Before)?
                .0
        } else {
            candidate
                .map
                .source_position(DisplayByte(candidate.map.text.len()), BoundaryBias::Before)?
                .0
        };
        Ok(EditPlan {
            transaction: EditorTransaction {
                revision: projection.revision,
                edits,
                selection: Some(Selection {
                    anchor: caret_source,
                    head: caret_source,
                }),
            },
            source,
            caret_source,
        })
    }
}
fn serialize_code(
    source: &str,
    leaf: &EditableLeaf,
    range: Range<usize>,
    text: &str,
) -> Result<String, BlockEditorError> {
    let mut value = leaf.map.text.clone();
    value.replace_range(range, text);
    let raw = &source[leaf.source.clone()];
    let first = raw
        .split('\n')
        .next()
        .expect("A code block has an opening line");
    let fence = first
        .bytes()
        .take_while(|byte| matches!(byte, b'`' | b'~'))
        .count();
    if fence < 3 {
        let content_start = leaf
            .map
            .units
            .first()
            .map_or(leaf.map.source_range().start, |unit| unit.source.start);
        let indent = &source[leaf.source.start..content_start];
        let row_start = source[..leaf.source.start]
            .rfind('\n')
            .map_or(0, |index| index + 1);
        let container = &source[row_start..leaf.source.start];
        let mut lines = value.split('\n');
        let mut encoded = format!(
            "{indent}{}",
            lines.next().expect("Code has at least one line")
        );
        for line in lines {
            encoded.push('\n');
            encoded.push_str(container);
            encoded.push_str(indent);
            encoded.push_str(line);
        }
        return Ok(encoded);
    }
    let marker = first.as_bytes()[0] as char;
    let largest = value
        .split('\n')
        .map(|line| {
            line.trim_start()
                .chars()
                .take_while(|ch| *ch == marker)
                .count()
        })
        .max()
        .unwrap_or(0);
    let new_fence = marker.to_string().repeat(fence.max(largest + 1));
    let first_value = leaf.map.units.first().map(|unit| unit.source.start);
    let after_open = leaf.source.start + raw.find('\n').map_or(raw.len(), |offset| offset + 1);
    let prefix = &source[after_open..first_value.unwrap_or(leaf.map.source_range().start)];
    if prefix.contains('\n') {
        return Err(BlockEditorError::Command(
            "Code content prefix spans multiple lines".into(),
        ));
    }
    let ending = if first.ends_with('\r') { "\r\n" } else { "\n" };
    let info = first[fence..].trim_end_matches('\r');
    let body = value
        .split('\n')
        .map(|line| format!("{prefix}{line}"))
        .collect::<Vec<_>>()
        .join(ending);
    Ok(format!(
        "{new_fence}{info}{ending}{body}{ending}{prefix}{new_fence}"
    ))
}

pub(super) fn encode_literal(text: &str) -> String {
    encode_inline(text)
}

fn inline_replacement(
    leaf: &EditableLeaf,
    projection: &Projection,
    range: Range<usize>,
    text: &str,
) -> Result<Vec<TextEdit>, BlockEditorError> {
    let mut codes = Vec::new();
    collect_code_nodes(&leaf.node, &mut codes);
    for node in codes {
        let span = visible_range(node, &leaf.map);
        let Some(span) = span else {
            continue;
        };
        if span.start <= range.start && range.end <= span.end {
            let TextViewNodeKind::InlineCode(value) = &node.kind else {
                unreachable!()
            };
            let mut value = value.to_string();
            value.replace_range(range.start - span.start..range.end - span.start, text);
            let node_range = source_range(&projection.source, node)?;
            let mut fence = projection.source[node_range.clone()]
                .chars()
                .take_while(|ch| *ch == '`')
                .count();
            let largest = value.split(|ch| ch != '`').map(str::len).max().unwrap_or(0);
            fence = fence.max(largest + 1);
            let padding = if value.starts_with('`')
                || value.ends_with('`')
                || value.starts_with(' ')
                    && value.ends_with(' ')
                    && value.chars().any(|ch| ch != ' ')
            {
                " "
            } else {
                ""
            };
            let encoded = if value.is_empty() {
                String::new()
            } else {
                format!(
                    "{}{padding}{value}{padding}{}",
                    "`".repeat(fence),
                    "`".repeat(fence)
                )
            };
            return Ok(vec![TextEdit {
                range: node_range,
                text: encoded,
            }]);
        }
    }
    let mut edits = leaf
        .map
        .replacement(range.clone(), text, BoundaryBias::After)?;
    remove_empty_marks(&leaf.node, &leaf.map, &range, text, &mut edits);
    edits.sort_by_key(|edit| edit.range.start);
    Ok(edits)
}
fn collect_code_nodes<'a>(node: &'a TextViewNode, output: &mut Vec<&'a TextViewNode>) {
    if matches!(node.kind, TextViewNodeKind::InlineCode(_)) {
        output.push(node);
    }
    for child in node.children.iter() {
        collect_code_nodes(child, output);
    }
}
fn visible_range(node: &TextViewNode, map: &InlineSourceMap) -> Option<Range<usize>> {
    let range = node.source_range.as_ref()?;
    let units = map
        .units
        .iter()
        .filter(|unit| range.start <= unit.source.start && unit.source.end <= range.end)
        .collect::<Vec<_>>();
    Some(units.first()?.displayed.start..units.last()?.displayed.end)
}
fn remove_empty_marks(
    node: &TextViewNode,
    map: &InlineSourceMap,
    range: &Range<usize>,
    text: &str,
    edits: &mut Vec<TextEdit>,
) {
    if matches!(
        node.kind,
        TextViewNodeKind::Strong
            | TextViewNodeKind::Emphasis
            | TextViewNodeKind::Strikethrough
            | TextViewNodeKind::Link(_)
            | TextViewNodeKind::InlineCode(_)
    ) && let (Some(visible), Some(source)) =
        (visible_range(node, map), node.source_range.as_ref())
    {
        if range.start <= visible.start
            && visible.end <= range.end
            && (text.is_empty() || range.start < visible.start)
        {
            edits.retain(|edit| edit.range.end <= source.start || edit.range.start >= source.end);
            edits.push(TextEdit {
                range: source.clone(),
                text: String::new(),
            });
            return;
        }
    }
    for child in node.children.iter() {
        remove_empty_marks(child, map, range, text, edits);
    }
}
pub(super) fn split_marks(
    node: &TextViewNode,
    source: &str,
    position: usize,
) -> Vec<(String, String)> {
    let mut result = Vec::new();
    if matches!(
        node.kind,
        TextViewNodeKind::Strong
            | TextViewNodeKind::Emphasis
            | TextViewNodeKind::Strikethrough
            | TextViewNodeKind::Link(_)
    ) && let (Some(range), Some(first), Some(last)) = (
        node.source_range.as_ref(),
        node.children
            .first()
            .and_then(|child| child.source_range.as_ref()),
        node.children
            .last()
            .and_then(|child| child.source_range.as_ref()),
    ) {
        if first.start < position && position < last.end {
            result.push((
                source[range.start..first.start].to_owned(),
                source[last.end..range.end].to_owned(),
            ));
        }
    }
    for child in node.children.iter() {
        if child
            .source_range
            .as_ref()
            .is_some_and(|range| range.start <= position && position <= range.end)
        {
            result.extend(split_marks(child, source, position));
        }
    }
    result
}

impl Projection {
    pub(super) fn movable_blocks(&self) -> Vec<Arc<TextViewNode>> {
        self.document
            .blocks()
            .iter()
            .filter(|node| !is_editing_slot(node))
            .cloned()
            .collect()
    }
    /// Moves original source bytes, preserving inline syntax and applying one atomic transaction.
    pub(super) fn move_block_plan(
        &self,
        from: usize,
        before: usize,
        selection: Selection,
    ) -> Result<Option<EditPlan>, BlockEditorError> {
        self.move_blocks_plan(from..from + 1, before, selection)
    }
}
fn is_editing_slot(node: &TextViewNode) -> bool {
    matches!(node.kind, TextViewNodeKind::Paragraph)
        && node.children.is_empty()
        && node
            .source_range
            .as_ref()
            .is_some_and(|range| range.is_empty())
}
pub(super) fn same_block_content(left: &TextViewNode, right: &TextViewNode) -> bool {
    let structural = |node: &&Arc<TextViewNode>| !is_editing_slot(node);
    let left_children = left.children.iter().filter(structural).collect::<Vec<_>>();
    let right_children = right.children.iter().filter(structural).collect::<Vec<_>>();
    left.kind == right.kind
        && left_children.len() == right_children.len()
        && left_children
            .into_iter()
            .zip(right_children)
            .all(|(left, right)| same_block_content(left, right))
}

/// Markdown block shapes available to a slash command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkdownBlockKind {
    Paragraph,
    Heading(u8),
    BulletList,
    NumberedList,
    TaskList,
    Quote,
    Code,
    Table,
    Divider,
    Registered(gpui::SharedString),
}
/// An application-owned command label and keywords with a typed Markdown operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlashCommand {
    pub id: gpui::SharedString,
    pub label: gpui::SharedString,
    pub keywords: Vec<gpui::SharedString>,
    pub kind: MarkdownBlockKind,
}
impl SlashCommand {
    pub fn new(
        id: impl Into<gpui::SharedString>,
        label: impl Into<gpui::SharedString>,
        kind: MarkdownBlockKind,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            keywords: Vec::new(),
            kind,
        }
    }
    pub fn keywords(mut self, keywords: Vec<gpui::SharedString>) -> Self {
        self.keywords = keywords;
        self
    }
    pub fn standard() -> Vec<Self> {
        vec![
            Self::new("paragraph", "Text", MarkdownBlockKind::Paragraph)
                .keywords(vec!["paragraph".into()]),
            Self::new("heading-1", "Heading 1", MarkdownBlockKind::Heading(1)),
            Self::new("heading-2", "Heading 2", MarkdownBlockKind::Heading(2)),
            Self::new("heading-3", "Heading 3", MarkdownBlockKind::Heading(3)),
            Self::new(
                "bullet-list",
                "Bulleted list",
                MarkdownBlockKind::BulletList,
            ),
            Self::new(
                "numbered-list",
                "Numbered list",
                MarkdownBlockKind::NumberedList,
            ),
            Self::new("task-list", "To-do list", MarkdownBlockKind::TaskList)
                .keywords(vec!["task".into(), "checkbox".into()]),
            Self::new("quote", "Quote", MarkdownBlockKind::Quote),
            Self::new("code", "Code block", MarkdownBlockKind::Code),
            Self::new("table", "Table", MarkdownBlockKind::Table),
            Self::new("divider", "Divider", MarkdownBlockKind::Divider),
        ]
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SlashMatch {
    pub leaf: DocumentLeafId,
    pub revision: u64,
    pub source: Range<usize>,
    pub query: gpui::SharedString,
}
impl Projection {
    pub(super) fn slash_match(
        &self,
        leaf: &EditableLeaf,
        selection: Selection,
    ) -> Result<Option<SlashMatch>, BlockEditorError> {
        if selection.anchor != selection.head
            || !matches!(leaf.kind, LeafKind::Paragraph | LeafKind::Tail)
            || !self
                .document
                .blocks()
                .iter()
                .any(|block| Arc::ptr_eq(block, &leaf.node))
        {
            return Ok(None);
        }
        let at = leaf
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
        let text = leaf.map.text();
        if at != text.len() || !text.starts_with('/') || text.contains(['\n', '\r']) {
            return Ok(None);
        }
        Ok(Some(SlashMatch {
            leaf: leaf.id,
            revision: self.revision,
            source: leaf.source.clone(),
            query: text[1..].into(),
        }))
    }
    pub(super) fn slash_plan(
        &self,
        matched: &SlashMatch,
        kind: &MarkdownBlockKind,
    ) -> Result<EditPlan, BlockEditorError> {
        if matched.revision != self.revision {
            return Err(BlockEditorError::Command(format!(
                "Slash revision {} is stale; current revision is {}",
                matched.revision, self.revision
            )));
        }
        let (text, caret) = match kind {
            MarkdownBlockKind::Paragraph => (String::new(), 0),
            MarkdownBlockKind::Heading(level) if (1..=6).contains(level) => {
                let prefix = format!("{} ", "#".repeat(*level as usize));
                let caret = prefix.len();
                (prefix, caret)
            }
            MarkdownBlockKind::Heading(level) => {
                return Err(BlockEditorError::Command(format!(
                    "Heading level {level} is outside 1..=6"
                )));
            }
            MarkdownBlockKind::BulletList => ("- ".into(), 2),
            MarkdownBlockKind::NumberedList => ("1. ".into(), 3),
            MarkdownBlockKind::TaskList => ("- [ ] ".into(), 6),
            MarkdownBlockKind::Quote => ("> ".into(), 2),
            MarkdownBlockKind::Code => ("```\n\n```".into(), 4),
            MarkdownBlockKind::Table => {
                ("| Column 1 | Column 2 |\n| --- | --- |\n|  |  |".into(), 2)
            }
            MarkdownBlockKind::Divider => ("---\n\n".into(), 5),
            MarkdownBlockKind::Registered(id) => {
                return Err(BlockEditorError::Command(format!(
                    "Registered slash command {id:?} requires its planner"
                )));
            }
        };
        let caret = matched.source.start + caret;
        let mut source = self.source.to_string();
        source.replace_range(matched.source.clone(), &text);
        // Validate before the canonical document is changed.
        let parsed =
            TextViewDocument::parse(Arc::<str>::from(source.as_str()), TextViewFormat::Markdown)
                .map_err(BlockEditorError::Parse)?;
        if matches!(kind, MarkdownBlockKind::Table)
            && !parsed
                .blocks()
                .iter()
                .any(|node| matches!(node.kind, TextViewNodeKind::Table { .. }))
        {
            return Err(BlockEditorError::Command(
                "Table command did not produce a Markdown table".into(),
            ));
        }
        Ok(EditPlan {
            transaction: EditorTransaction {
                revision: self.revision,
                edits: vec![TextEdit {
                    range: matched.source.clone(),
                    text,
                }],
                selection: Some(Selection {
                    anchor: caret,
                    head: caret,
                }),
            },
            source,
            caret_source: caret,
        })
    }
}
