// Copyright 2024-2026 Longbridge. Licensed under Apache-2.0.
// Buffer/wrap/display projection is adapted from GPUI Kit 14359a0cdd00657eb68fa946bfd99cd83c26e002.
use std::ops::Range;
use gpui::{App, Font, IndentAdjustment, LineFragment, Pixels, TextStyle, TextTransform, px};
use ropey::Rope;
use sum_tree::{Bias, Dimension, Dimensions, Item, SumTree, Summary};
use super::document::{EditorCore as Document, DocumentEdit};

/// A folding candidate, including its visible heading and visible closing source line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorFoldRange {
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Clone, Debug)]
pub(super) struct TabStop {
    pub(super) byte: usize,
    pub(super) width: Pixels,
}
#[derive(Clone, Debug)]
pub(super) struct RowRange {
    pub(super) bytes: Range<usize>,
    pub(super) indent: Pixels,
}
#[derive(Clone)]
struct BufferLine {
    bytes: usize,
    wraps: Vec<RowRange>,
    tabs: Vec<TabStop>,
    hidden: bool,
}
#[derive(Clone, Default)]
struct LineSummary { buffer_rows: usize, display_rows: usize }
impl Summary for LineSummary {
    type Context<'a> = ();
    fn zero(_: ()) -> Self { Self::default() }
    fn add_summary(&mut self, other: &Self, _: ()) {
        self.buffer_rows += other.buffer_rows;
        self.display_rows += other.display_rows;
    }
}
impl Item for BufferLine {
    type Summary = LineSummary;
    fn summary(&self, _: ()) -> LineSummary {
        LineSummary { buffer_rows: 1, display_rows: if self.hidden { 0 } else { self.wraps.len() } }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct BufferRows(usize);
impl<'a> Dimension<'a, LineSummary> for BufferRows {
    fn zero(_: ()) -> Self { Self(0) }
    fn add_summary(&mut self, summary: &'a LineSummary, _: ()) { self.0 += summary.buffer_rows; }
}
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct DisplayRows(usize);
impl<'a> Dimension<'a, LineSummary> for DisplayRows {
    fn zero(_: ()) -> Self { Self(0) }
    fn add_summary(&mut self, summary: &'a LineSummary, _: ()) { self.0 += summary.display_rows; }
}
#[derive(Clone, PartialEq)]
struct Metrics {
    font: Font, font_size: Pixels, letter_spacing: Pixels, transform: TextTransform,
    wrap_width: Option<Pixels>, tab_width: usize,
}

#[derive(Clone)]
pub(super) struct DisplayRow {
    pub(super) buffer_row: usize,
    pub(super) local_row: usize,
    pub(super) range: RowRange,
    pub(super) tabs: Vec<TabStop>,
    pub(super) folded: bool,
}

pub(super) struct DisplayMap {
    revision: Option<u64>,
    metrics: Option<Metrics>,
    text: Rope,
    lines: SumTree<BufferLine>,
    candidates: Vec<EditorFoldRange>,
    folded: Vec<EditorFoldRange>,
    folding_enabled: bool,
}
impl Default for DisplayMap {
    fn default() -> Self {
        Self { revision: None, metrics: None, text: Rope::new(), lines: SumTree::new(()),
            candidates: Vec::new(), folded: Vec::new(), folding_enabled: true }
    }
}
impl DisplayMap {
    pub(super) fn row_count(&self) -> usize { self.lines.summary().display_rows }
    pub(super) fn revision(&self) -> Option<u64> { self.revision }
    pub(super) fn candidates(&self) -> &[EditorFoldRange] { &self.candidates }
    pub(super) fn folded_ranges(&self) -> &[EditorFoldRange] { &self.folded }
    pub(super) fn folded(&self, row: usize) -> bool { self.folded.iter().any(|fold| fold.start_line == row) }
    pub(super) fn set_folding(&mut self, enabled: bool) {
        if self.folding_enabled == enabled { return; }
        self.folding_enabled = enabled;
        self.reproject();
    }
    pub(super) fn set_candidates(&mut self, mut ranges: Vec<EditorFoldRange>, line_count: usize) {
        assert!(ranges.iter().all(|range| range.start_line <= range.end_line && range.end_line < line_count),
            "Editor folding ranges must be ordered source-line ranges within the document");
        ranges.sort_by_key(|range| range.start_line);
        ranges.dedup_by_key(|range| range.start_line);
        if self.candidates == ranges { return; }
        self.folded = ranges.iter().copied().filter(|range| self.folded(range.start_line)).collect();
        self.candidates = ranges;
        self.reproject();
    }
    pub(super) fn toggle_fold(&mut self, source_row: usize) -> bool {
        if !self.folding_enabled { return false; }
        let Some(range) = self.candidates.iter().copied().find(|range| range.start_line == source_row) else { return false; };
        if self.folded(source_row) { self.folded.retain(|range| range.start_line != source_row); }
        else { self.folded.push(range); self.folded.sort_by_key(|range| range.start_line); }
        self.reproject();
        true
    }
    pub(super) fn unfold_containing(&mut self, source_row: usize) -> bool {
        let before = self.folded.len();
        self.folded.retain(|range| !(range.start_line < source_row && source_row < range.end_line));
        if self.folded.len() == before { return false; }
        self.reproject(); true
    }
    fn hidden(&self, row: usize) -> bool {
        self.folding_enabled && self.folded.iter().any(|fold| fold.start_line < row && row < fold.end_line)
    }
    fn reproject(&mut self) {
        self.lines = SumTree::from_iter(self.lines.iter().enumerate().map(|(row, line)| {
            let mut line = line.clone(); line.hidden = self.hidden(row); line
        }), ());
    }

    /// Horizontal navigation treats a collapsed body as one visible boundary.
    pub(super) fn visible_offset(&self, offset: usize, bias: Bias) -> usize {
        if !self.folding_enabled { return offset; }
        let row = self.text.byte_to_line_idx(offset.min(self.text.len()), ropey::LineType::LF);
        let ranges = self.folded.iter().filter(|range| range.start_line < row && row < range.end_line);
        let fold = if bias == Bias::Left { ranges.min_by_key(|range| range.start_line) }
            else { ranges.max_by_key(|range| range.end_line) };
        let Some(fold) = fold else { return offset; };
        if bias == Bias::Right { self.text.line_to_byte_idx(fold.end_line, ropey::LineType::LF) }
        else {
            let start = self.text.line_to_byte_idx(fold.start_line, ropey::LineType::LF);
            let end = self.text.line_to_byte_idx(fold.start_line + 1, ropey::LineType::LF);
            let line = self.text.slice(start..end).to_string();
            start + line.trim_end_matches(['\r', '\n']).len()
        }
    }

    pub(super) fn row(&self, display_row: usize) -> Option<DisplayRow> {
        let mut cursor = self.lines.cursor::<Dimensions<DisplayRows, BufferRows>>(());
        cursor.seek(&DisplayRows(display_row), Bias::Right);
        let line = cursor.item()?;
        let start = cursor.start();
        let local_row = display_row.checked_sub(start.0.0)?;
        let range = line.wraps.get(local_row)?.clone();
        let first_tab = line.tabs.partition_point(|tab| tab.byte < range.bytes.start);
        let last_tab = line.tabs.partition_point(|tab| tab.byte < range.bytes.end);
        let tabs = line.tabs[first_tab..last_tab].to_vec();
        Some(DisplayRow { buffer_row: start.1.0, local_row, range,
            tabs, folded: self.folded(start.1.0) && self.folding_enabled })
    }
    pub(super) fn display_row_for_offset(&self, offset: usize) -> usize {
        self.display_row_for_offset_with_bias(offset, Bias::Right)
    }
    pub(super) fn display_row_for_offset_with_bias(&self, offset: usize, bias: Bias) -> usize {
        let buffer_row = self.text.byte_to_line_idx(offset.min(self.text.len()), ropey::LineType::LF);
        let start_byte = self.text.line_to_byte_idx(buffer_row, ropey::LineType::LF);
        let mut cursor = self.lines.cursor::<Dimensions<BufferRows, DisplayRows>>(());
        cursor.seek(&BufferRows(buffer_row), Bias::Right);
        let Some(line) = cursor.item() else { return self.row_count().saturating_sub(1); };
        let display_start = cursor.start().1.0;
        if line.hidden { return display_start.saturating_sub(1); }
        let local = offset.saturating_sub(start_byte).min(line.bytes);
        let local_row = line.wraps.iter().position(|range| range.bytes.contains(&local)
            || (bias == Bias::Left && range.bytes.end == local && !range.bytes.is_empty()))
            .unwrap_or(line.wraps.len().saturating_sub(1));
        display_start + local_row
    }

    /// Rebuild only when font/width changes, a revision was skipped, or history reports Reset.
    /// A single ordinary edit replaces its affected buffer rows in the persistent SumTree.
    pub(super) fn prepare(&mut self, document: &Document, style: &TextStyle, font_size: Pixels,
        wrap_width: Option<Pixels>, tab_width: usize, cx: &App) {
        assert!(tab_width > 0, "Editor tab width must be positive");
        let metrics = Metrics { font: style.font(), font_size, letter_spacing: style.letter_spacing,
            transform: style.text_transform, wrap_width, tab_width };
        if self.revision == Some(document.revision()) && self.metrics.as_ref() == Some(&metrics) { return; }
        let delta = if self.metrics.as_ref() == Some(&metrics) {
            match document.last_edit() {
                Some(DocumentEdit::Change { before_revision, revision, start_row, old_end_row, new_end_row, .. })
                    if self.revision == Some(*before_revision) && *revision == document.revision() => Some((*start_row, *old_end_row, *new_end_row)),
                _ => None,
            }
        } else { None };
        if self.revision.is_some() && self.revision != Some(document.revision()) {
            if let Some((start, old_end, new_end)) = delta {
                self.adjust_folds(start, old_end, new_end);
            } else {
                // A reset has no exact edit span. Drop stale fold coordinates instead of hiding unrelated text.
                self.candidates.clear(); self.folded.clear();
            }
        }
        let rows = delta.map_or(0..document.line_count(), |(start, _, end)| start..end + 1);
        let font_id = cx.text_system().resolve_font(&metrics.font);
        let space = cx.text_system().advance(font_id, font_size, ' ').expect("Editor space advance").width;
        let mut wrapper = cx.text_system().line_wrapper(metrics.font.clone(), font_size);
        let mut replacements = Vec::with_capacity(rows.len());
        for row in rows {
            let text = document.line_text(row);
            let tabs = if text.contains('\t') { tab_stops(&text, tab_width, space, |character| {
                cx.text_system().advance(font_id, font_size, character).expect("Editor character advance").width
            }) } else { Vec::new() };
            let fragments = fragments_for_range(&text, 0..text.len(), &tabs);
            let mut wraps = Vec::new();
            let mut start = 0;
            let mut indent = px(0.);
            if let Some(width) = wrap_width {
                // LineFragment::Element keeps a hard tab indivisible and preserves source byte indices.
                // ExtraColumns accounts for leading hard tabs that native SameIndent sees as elements.
                let first_tab = tabs.first().filter(|tab| text[..tab.byte].chars().all(char::is_whitespace));
                let extra = first_tab.map_or(0, |first| {
                    let mut total = px(0.);
                    for (byte, character) in text.char_indices().take_while(|(_, c)| c.is_whitespace()) {
                        total += if character == '\t' { tabs.iter().find(|tab| tab.byte == byte).unwrap().width }
                            else { cx.text_system().advance(font_id, font_size, character).expect("Editor indent advance").width };
                    }
                    ((total / space).round() as u32).saturating_sub(first.byte as u32)
                });
                let adjustment = if extra == 0 { IndentAdjustment::SameIndent } else { IndentAdjustment::ExtraColumns(extra) };
                for boundary in wrapper.wrap_line(&fragments, width.max(space), adjustment) {
                    wraps.push(RowRange { bytes: start..boundary.ix, indent });
                    start = boundary.ix; indent = space * boundary.next_indent as f32;
                }
            }
            wraps.push(RowRange { bytes: start..text.len(), indent });
            replacements.push(BufferLine { bytes: text.len(), wraps, tabs, hidden: self.hidden(row) });
        }
        if let Some((start, old_end, _)) = delta {
            let mut cursor = self.lines.cursor::<BufferRows>(());
            let mut next = cursor.slice(&BufferRows(start), Bias::Right);
            cursor.seek_forward(&BufferRows(old_end + 1), Bias::Right);
            next.extend(replacements, ()); next.append(cursor.suffix(), ());
            drop(cursor); self.lines = next;
            // Folds outside an edit may have shifted; update visibility only when folds exist.
            if !self.folded.is_empty() { self.reproject(); }
        } else { self.lines = SumTree::from_iter(replacements, ()); }
        self.text = document.text().clone(); self.revision = Some(document.revision()); self.metrics = Some(metrics);
    }
    fn adjust_folds(&mut self, start: usize, old_end: usize, new_end: usize) {
        let shift = new_end as isize - old_end as isize;
        for ranges in [&mut self.candidates, &mut self.folded] {
            ranges.retain(|range| range.end_line < start || range.start_line > old_end);
            for range in ranges.iter_mut().filter(|range| range.start_line > old_end) {
                range.start_line = range.start_line.checked_add_signed(shift).expect("Editor adjusted fold start");
                range.end_line = range.end_line.checked_add_signed(shift).expect("Editor adjusted fold end");
            }
        }
    }
}

fn tab_stops(text: &str, columns: usize, space: Pixels, mut advance: impl FnMut(char) -> Pixels) -> Vec<TabStop> {
    let stop = space * columns as f32;
    assert!(stop > px(0.), "Editor font must have a positive space advance");
    let mut x = px(0.); let mut tabs = Vec::new();
    for (byte, character) in text.char_indices() {
        if character == '\t' {
            let width = px(stop.as_f32() - x.as_f32().rem_euclid(stop.as_f32()));
            tabs.push(TabStop { byte, width }); x += width;
        } else { x += advance(character); }
    }
    tabs
}

pub(super) fn fragments_for_range<'a>(text: &'a str, range: Range<usize>, tabs: &[TabStop]) -> Vec<LineFragment<'a>> {
    let mut fragments = Vec::new(); let mut start = range.start;
    for tab in tabs.iter().filter(|tab| range.contains(&tab.byte)) {
        if start < tab.byte { fragments.push(LineFragment::text(&text[start..tab.byte])); }
        fragments.push(LineFragment::element(tab.width, 1)); start = tab.byte + 1;
    }
    if start < range.end { fragments.push(LineFragment::text(&text[start..range.end])); }
    fragments
}

impl DisplayMap {
    pub(super) fn full_source_row(&self, row: usize) -> Option<DisplayRow> {
        let mut cursor = self.lines.cursor::<BufferRows>(());
        cursor.seek(&BufferRows(row), Bias::Right);
        let line = cursor.item()?;
        Some(DisplayRow { buffer_row: row, local_row: 0, range: RowRange { bytes: 0..line.bytes, indent: px(0.) },
            tabs: line.tabs.clone(), folded: self.folded(row) && self.folding_enabled })
    }
}

pub(super) fn tabs_for_text(text: &str, columns: usize, style: &TextStyle, font_size: Pixels, cx: &App) -> Vec<TabStop> {
    if !text.contains('\t') { return Vec::new(); }
    let font = cx.text_system().resolve_font(&style.font());
    let space = cx.text_system().advance(font, font_size, ' ').expect("Editor space advance").width;
    tab_stops(text, columns, space, |character| cx.text_system().advance(font, font_size, character)
        .expect("Editor character advance").width)
}
