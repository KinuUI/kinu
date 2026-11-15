//! Document-relative annotations. Range tracking follows GPUI Kit 14359a0's
//! never-grow-at-edges decoration policy; parsing and visual themes stay separate.
use std::{fmt, ops::Range};
use gpui::{App, Bounds, Context, HighlightStyle, Hsla, Pixels, SharedString, WeakEntity, px};
use ropey::Rope;
use super::{EditorState, document::{EditorCore as Document, DocumentEdit, DocumentEditSpan}};

/// A presentation style over UTF-8 bytes in the current document.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorTextDecoration {
    pub range: Range<usize>,
    pub style: HighlightStyle,
}
impl EditorTextDecoration {
    pub fn new(range: Range<usize>, style: HighlightStyle) -> Self { Self { range, style } }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorAnnotationError {
    OwnerDropped,
    UnknownCollection { id: usize },
    StaleRevision { expected: u64, received: u64 },
}
impl fmt::Display for EditorAnnotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OwnerDropped => write!(f, "Editor annotation owner has been dropped"),
            Self::UnknownCollection { id } => write!(f, "Editor decoration collection {id} does not exist"),
            Self::StaleRevision { expected, received } => write!(f, "Editor diagnostics revision mismatch: current={expected}, supplied={received}"),
        }
    }
}
impl std::error::Error for EditorAnnotationError {}

/// An independently owned decoration collection; its document owns the ranges.
#[derive(Clone)]
pub struct EditorDecorationCollection {
    owner: WeakEntity<EditorState>,
    id: usize,
}
impl EditorDecorationCollection {
    pub fn set(&self, decorations: Vec<EditorTextDecoration>, cx: &mut App) -> Result<(), EditorAnnotationError> {
        self.update(cx, move |_| decorations)
    }
    pub fn append(&self, decorations: Vec<EditorTextDecoration>, cx: &mut App) -> Result<(), EditorAnnotationError> {
        self.update(cx, move |current| current.iter().cloned().chain(decorations).collect())
    }
    pub fn clear(&self, cx: &mut App) -> Result<(), EditorAnnotationError> { self.set(Vec::new(), cx) }
    pub fn get_ranges(&self, cx: &App) -> Result<Vec<Range<usize>>, EditorAnnotationError> {
        self.owner.read_with(cx, |state, _| {
            let collection = state.annotations.collections.get(self.id)
                .ok_or(EditorAnnotationError::UnknownCollection { id: self.id })?;
            Ok(collection.values.iter().map(|decoration| decoration.range.clone()).collect())
        }).map_err(|_| EditorAnnotationError::OwnerDropped)?
    }
    fn update(&self, cx: &mut App, transform: impl FnOnce(&[EditorTextDecoration]) -> Vec<EditorTextDecoration>) -> Result<(), EditorAnnotationError> {
        self.owner.update(cx, |state, cx| {
            let collection = state.annotations.collections.get_mut(self.id)
                .ok_or(EditorAnnotationError::UnknownCollection { id: self.id })?;
            let values = normalize_decorations(state.document.text(), transform(&collection.values));
            if collection.values != values {
                *collection = DecorationSet::new(values);
                cx.notify();
            }
            Ok(())
        }).map_err(|_| EditorAnnotationError::OwnerDropped)?
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorDiagnosticSeverity { Error, Warning, Info, #[default] Hint }

/// A diagnostic against UTF-8 bytes of a specific document revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorDiagnostic {
    pub range: Range<usize>,
    pub severity: EditorDiagnosticSeverity,
    pub message: SharedString,
    pub code: Option<SharedString>,
    pub source: Option<SharedString>,
}
impl EditorDiagnostic {
    pub fn new(range: Range<usize>, message: impl Into<SharedString>) -> Self {
        Self { range, severity: EditorDiagnosticSeverity::Hint, message: message.into(), code: None, source: None }
    }
    pub fn with_severity(mut self, severity: EditorDiagnosticSeverity) -> Self { self.severity = severity; self }
    pub fn with_code(mut self, code: impl Into<SharedString>) -> Self { self.code = Some(code.into()); self }
    pub fn with_source(mut self, source: impl Into<SharedString>) -> Self { self.source = Some(source.into()); self }
}

/// Optional severity colors; omitted values inherit the text's foreground.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EditorDiagnosticColors {
    pub error: Option<Hsla>, pub warning: Option<Hsla>, pub info: Option<Hsla>, pub hint: Option<Hsla>,
}
impl EditorDiagnosticColors {
    fn color(self, severity: EditorDiagnosticSeverity) -> Option<Hsla> {
        match severity { EditorDiagnosticSeverity::Error => self.error, EditorDiagnosticSeverity::Warning => self.warning,
            EditorDiagnosticSeverity::Info => self.info, EditorDiagnosticSeverity::Hint => self.hint }
    }
}

/// Native hover facts used by a diagnostic content presentation slot.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorDiagnosticHover {
    pub diagnostic: EditorDiagnostic,
    pub bounds: Bounds<Pixels>,
}

#[derive(Default)]
struct DecorationSet {
    values: Vec<EditorTextDecoration>,
    prefix_max_end: Vec<usize>,
}
impl DecorationSet {
    fn new(mut values: Vec<EditorTextDecoration>) -> Self {
        values.sort_by_key(|value| value.range.start);
        let mut maximum = 0;
        let prefix_max_end = values.iter().map(|value| { maximum = maximum.max(value.range.end); maximum }).collect();
        Self { values, prefix_max_end }
    }
    fn visible<'a>(&'a self, range: &'a Range<usize>) -> impl Iterator<Item = &'a EditorTextDecoration> + 'a {
        let first = self.prefix_max_end.partition_point(|end| *end <= range.start);
        self.values[first..].iter().take_while(move |value| value.range.start < range.end)
            .filter(move |value| value.range.end > range.start)
    }
}

#[derive(Clone, PartialEq, Eq)]
struct HoveredDiagnostic {
    index: usize,
    anchor: Range<usize>,
}

#[derive(Default)]
pub(super) struct AnnotationState {
    collections: Vec<DecorationSet>,
    diagnostics: Vec<EditorDiagnostic>,
    diagnostic_prefix_max_end: Vec<usize>,
    revision: u64,
    hovered: Option<HoveredDiagnostic>,
    colors: EditorDiagnosticColors,
    open: bool,
}
impl AnnotationState {
    pub(super) fn for_document(document: &Document) -> Self {
        Self { revision: document.revision(), ..Self::default() }
    }

    pub(super) fn sync_document(&mut self, document: &Document) {
        if self.revision == document.revision() { return; }
        let before = match document.last_edit().expect("Changed editor document must expose its edit revision") {
            DocumentEdit::Change { before_revision, .. } | DocumentEdit::Reset { before_revision, .. } => *before_revision,
        };
        assert_eq!(self.revision, before, "Editor annotations missed a document edit: annotations={}, before={}, current={}", self.revision, before, document.revision());
        for collection in &mut self.collections {
            let values = collection.values.iter().filter_map(|decoration| {
                let mut range = decoration.range.clone();
                for edit in document.last_edits() {
                    range = adjust_range(&range, edit);
                    if range.is_empty() { return None; }
                }
                Some(EditorTextDecoration { range, style: decoration.style })
            }).collect();
            *collection = DecorationSet::new(values);
        }
        // Diagnostics describe a particular source revision; edits invalidate
        // their messages even when a corresponding decoration could be shifted.
        self.diagnostics.clear();
        self.diagnostic_prefix_max_end.clear();
        self.hovered = None;
        self.open = false;
        self.revision = document.revision();
    }
    fn diagnostic_index(&self, offset: usize) -> Option<usize> {
        let first = self.diagnostic_prefix_max_end.partition_point(|end| *end < offset);
        self.diagnostics.iter().enumerate().skip(first).take_while(|(_, value)| value.range.start <= offset)
            .find(|(_, value)| value.range.contains(&offset) || value.range.is_empty() && value.range.start == offset)
            .map(|(index, _)| index)
    }
    pub(super) fn clear_hover(&mut self) -> bool {
        self.open = false;
        self.hovered.take().is_some()
    }
}

impl EditorState {
    pub fn create_decorations_collection(&mut self, decorations: Vec<EditorTextDecoration>, cx: &mut Context<Self>) -> EditorDecorationCollection {
        let id = self.annotations.collections.len();
        self.annotations.collections.push(DecorationSet::new(normalize_decorations(self.document.text(), decorations)));
        cx.notify();
        EditorDecorationCollection { owner: cx.entity().downgrade(), id }
    }
    /// Returns visible byte ranges in collection priority order: earlier
    /// collections win conflicts. Composition and syntax are layered separately.
    pub(super) fn decoration_styles(&self, visible: &Range<usize>) -> Vec<(Range<usize>, HighlightStyle)> {
        self.annotations.collections.iter().flat_map(|collection| collection.visible(visible))
            .map(|value| (value.range.start.max(visible.start)..value.range.end.min(visible.end), value.style)).collect()
    }
    pub fn diagnostics(&self) -> &[EditorDiagnostic] { &self.annotations.diagnostics }
    pub fn set_diagnostics(&mut self, revision: u64, diagnostics: Vec<EditorDiagnostic>, cx: &mut Context<Self>) -> Result<(), EditorAnnotationError> {
        if revision != self.revision() { return Err(EditorAnnotationError::StaleRevision { expected: self.revision(), received: revision }); }
        let mut diagnostics: Vec<_> = diagnostics.into_iter().map(|mut diagnostic| {
            diagnostic.range = normalize_range(self.document.text(), diagnostic.range);
            diagnostic
        }).collect();
        diagnostics.sort_by_key(|value| value.range.start);
        if self.annotations.diagnostics == diagnostics { return Ok(()); }
        let mut maximum = 0;
        self.annotations.diagnostic_prefix_max_end = diagnostics.iter().map(|value| {
            maximum = maximum.max(value.range.end); maximum
        }).collect();
        self.annotations.diagnostics = diagnostics;
        self.annotations.clear_hover();
        cx.notify();
        Ok(())
    }
    pub fn set_diagnostic_colors(&mut self, colors: EditorDiagnosticColors, cx: &mut Context<Self>) {
        if self.annotations.colors != colors { self.annotations.colors = colors; cx.notify(); }
    }
    pub(super) fn diagnostic_styles(&self, visible: &Range<usize>) -> Vec<(Range<usize>, HighlightStyle)> {
        let first = self.annotations.diagnostic_prefix_max_end.partition_point(|end| *end <= visible.start);
        self.annotations.diagnostics[first..].iter().take_while(|value| value.range.start < visible.end)
            .filter_map(|value| {
                let range = value.range.start.max(visible.start)..value.range.end.min(visible.end);
                (!range.is_empty()).then(|| (range, HighlightStyle {
                    underline: Some(gpui::UnderlineStyle { thickness: px(1.), color: self.annotations.colors.color(value.severity), wavy: true }),
                    ..Default::default()
                }))
            }).collect()
    }
    pub fn diagnostic_hover(&self) -> Option<EditorDiagnosticHover> {
        let hovered = self.annotations.hovered.as_ref()?;
        let diagnostic = self.annotations.diagnostics.get(hovered.index)?.clone();
        let bounds = self.layout.borrow().as_ref()?.bounds_for_byte_range(hovered.anchor.clone())?;
        Some(EditorDiagnosticHover { diagnostic, bounds })
    }
    pub(super) fn pointer_diagnostic_hover(&mut self, position: gpui::Point<Pixels>, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let hovered = if self.disabled || self.selecting { None } else {
            let layout = self.layout.borrow();
            layout.as_ref().and_then(|layout| {
                let point = layout.geometry.to_element(position)?;
                if !layout.viewport.contains(&point) { return None; }
                let row = layout.rows.iter().find(|row| point.y >= row.origin.y && point.y < row.origin.y + layout.line_height)?;
                let offset = layout.byte_offset_for_position(position)?;
                let index = self.annotations.diagnostic_index(offset)?;
                let diagnostic = &self.annotations.diagnostics[index];
                let anchor = diagnostic.range.start.max(row.start)..diagnostic.range.end.min(row.start + row.byte_len);
                let bounds = layout.bounds_for_byte_range(anchor.clone())?;
                bounds.contains(&position).then_some(HoveredDiagnostic { index, anchor })
            })
        };
        if self.annotations.hovered != hovered {
            let diagnostic = hovered.as_ref().map(|hovered| self.annotations.diagnostics[hovered.index].clone());
            self.annotations.hovered = hovered;
            if self.annotations.hovered.is_none() && self.hover_state().is_none() { self.annotations.open = false; }
            cx.emit(super::EditorEvent::DiagnosticHover(diagnostic));
            cx.notify();
        }
        let _ = window;
    }
    pub(super) fn clear_diagnostic_hover(&mut self, cx: &mut Context<Self>) {
        if self.annotations.clear_hover() {
            cx.emit(super::EditorEvent::DiagnosticHover(None));
            cx.notify();
        }
    }
    pub(super) fn pointer_presence(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let hovered = hovered && !self.disabled;
        let cleared = if !hovered { self.annotations.clear_hover() } else { false };
        if !hovered { self.clear_provider_hover(); }
        if cleared { cx.emit(super::EditorEvent::DiagnosticHover(None)); }
        if self.hovered != hovered || cleared {
            self.hovered = hovered;
            cx.notify();
        }
    }
    pub(super) fn diagnostic_popup(
        &self,
        root: gpui::Stateful<gpui::Div>,
        content: Option<super::EditorDiagnosticContent>,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        use gpui::{IntoElement as _, StatefulInteractiveElement as _};
        let provider_content = window.element_context::<super::EditorPresentation>()
            .and_then(|presentation| presentation.hover_content.clone());
        if content.is_none() && provider_content.is_none() { return root.into_any_element(); }
        let hover = self.diagnostic_hover();
        let provider = self.hover_state();
        let diagnostic = hover.as_ref().zip(content.as_ref());
        let (contents, anchor, description) = if let Some((hover, content)) = diagnostic {
            (content(&hover.diagnostic, window, cx), Some(hover.bounds), Some(hover.diagnostic.message.clone()))
        } else if let Some((hover, content)) = provider.zip(provider_content.as_ref()) {
            let bounds = self.layout.borrow().as_ref().and_then(|layout| layout.bounds_for_byte_range(hover.range.clone()));
            (content(&hover.hover, window, cx), bounds, None)
        } else { (gpui::div(), None, None) };
        let owner = cx.entity().downgrade();
        let changed = owner.clone();
        let presence = owner.clone();
        let owner_id = self.ax_id.clone();
        let mut tooltip = crate::Tooltip::new(format!("editor-diagnostic-{:?}", cx.entity_id()), self.annotations.open)
            .native_owner_trigger(root, &self.focus, owner_id)
            .disabled(self.disabled)
            .side(crate::popup::PopupSide::Bottom)
            .align(crate::popup::PopupAlign::Start)
            .side_offset(px(4.))
            .content(contents)
            .open_when(move |_, cx| owner.upgrade().is_some_and(|owner| {
                let state = owner.read(cx);
                !state.disabled && !state.selecting && (state.diagnostic_hover().is_some() || state.hover_state().is_some())
            }))
            .on_trigger_hover(move |hovered, _, cx| {
                if let Some(owner) = presence.upgrade() {
                    owner.update(cx, |state, cx| state.pointer_presence(hovered, cx));
                }
            })
            .on_open_change(move |open, _, _, cx| {
                if let Some(owner) = changed.upgrade() {
                    owner.update(cx, |state, cx| {
                        if state.annotations.open != open { state.annotations.open = open; cx.notify(); }
                    });
                }
            });
        // The Tooltip runtime owns the hover delay, Escape handling, AX and presence.
        if diagnostic.is_none() { tooltip = tooltip.open_delay(std::time::Duration::from_millis(150)); }
        if let Some(anchor) = anchor { tooltip = tooltip.window_anchor(anchor); }
        if let Some(description) = description { tooltip = tooltip.description(description); }
        tooltip.into_any_element()
    }
}

fn normalize_decorations(text: &Rope, decorations: Vec<EditorTextDecoration>) -> Vec<EditorTextDecoration> {
    decorations.into_iter().filter_map(|mut decoration| {
        decoration.range = normalize_range(text, decoration.range);
        (!decoration.range.is_empty()).then_some(decoration)
    }).collect()
}
fn normalize_range(text: &Rope, range: Range<usize>) -> Range<usize> {
    let lower = range.start.min(text.len());
    let upper = range.end.min(text.len()).max(lower);
    let start = text.char_to_byte_idx(text.byte_to_char_idx(lower));
    let end_floor = text.char_to_byte_idx(text.byte_to_char_idx(upper));
    let end = if end_floor < upper { text.char_to_byte_idx(text.byte_to_char_idx(upper) + 1) } else { upper };
    start..end
}
fn adjust_range(range: &Range<usize>, edit: &DocumentEditSpan) -> Range<usize> {
    let removed = edit.old_range.len();
    let inserted = edit.new_range.len();
    let shift = |offset: usize| {
        if inserted >= removed { offset.saturating_add(inserted - removed) }
        else { offset.saturating_sub(removed - inserted) }
    };
    if edit.old_range.is_empty() {
        let start = if range.start < edit.old_range.start { range.start } else { shift(range.start) };
        let end = if range.end <= edit.old_range.start { range.end } else { shift(range.end) };
        return start..end;
    }
    let start = if range.start <= edit.old_range.start { range.start }
        else if range.start >= edit.old_range.end { shift(range.start) } else { edit.old_range.start };
    let end = if range.end <= edit.old_range.start { range.end }
        else if range.end >= edit.old_range.end { shift(range.end) } else { edit.new_range.end };
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::document::{EditIntent, Selection};

    #[test]
    fn unicode_clipping_and_never_grow_at_edges_follow_history_edit_lists() {
        let text = Rope::from("A🙂Z");
        assert_eq!(normalize_range(&text, 2..4), 1..5);
        let mut document = Document::new("prefix suffix");
        let mut annotations = AnnotationState::default();
        annotations.collections.push(DecorationSet::new(vec![EditorTextDecoration::new(7..13, HighlightStyle::default())]));
        document.set_selection(Selection { anchor: 0, head: 0 });
        document.replace_with_intent(0..0, "α", EditIntent::Typing);
        annotations.sync_document(&document);
        document.replace_with_intent(2..2, "🙂", EditIntent::Typing);
        annotations.sync_document(&document);
        assert_eq!(annotations.collections[0].values[0].range, 13..19);
        document.undo(); annotations.sync_document(&document);
        assert_eq!(annotations.collections[0].values[0].range, 7..13);
        document.redo(); annotations.sync_document(&document);
        assert_eq!(annotations.collections[0].values[0].range, 13..19);
        document.replace(19..19, "!"); annotations.sync_document(&document);
        assert_eq!(annotations.collections[0].values[0].range, 13..19);
        document.replace(13..13, "!"); annotations.sync_document(&document);
        assert_eq!(annotations.collections[0].values[0].range, 14..20);
    }

    #[test]
    fn visible_queries_keep_spanning_ranges_and_exclude_unrelated_entries() {
        let set = DecorationSet::new(vec![
            EditorTextDecoration::new(0..100, HighlightStyle::default()),
            EditorTextDecoration::new(1..2, HighlightStyle::default()),
            EditorTextDecoration::new(70..75, HighlightStyle::default()),
            EditorTextDecoration::new(120..130, HighlightStyle::default()),
        ]);
        let range = 90..95;
        assert_eq!(set.visible(&range).map(|value| value.range.clone()).collect::<Vec<_>>(), vec![0..100]);
        let edit = DocumentEditSpan { old_range: 10..20, new_range: 10..12 };
        assert_eq!(adjust_range(&(5..25), &edit), 5..17);
        assert_eq!(adjust_range(&(11..18), &edit), 10..12);
    }

    #[test]
    fn diagnostic_messages_are_invalidated_by_document_edits() {
        let mut document = Document::new("abc");
        let mut annotations = AnnotationState::default();
        annotations.diagnostics.push(EditorDiagnostic::new(0..1, "Message"));
        document.replace(3..3, "d"); annotations.sync_document(&document);
        assert!(annotations.diagnostics.is_empty());
        document.undo(); annotations.sync_document(&document);
        assert!(annotations.diagnostics.is_empty());
    }
}
