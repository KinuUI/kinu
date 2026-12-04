//! Native editing with a Rope document and viewport-bounded text layout.
//! Editing and layout ownership follow GPUI Kit's editor architecture;
//! language parsers, application file operations, and visual themes stay separate.
mod actions;
mod affordances;
mod context_menu;
pub use affordances::EditorAffordanceAppearance;
pub use context_menu::{EditorContextMenu, EditorContextMenuCapabilities};
mod annotations;
pub use annotations::{EditorTextDecoration, EditorDecorationCollection, EditorAnnotationError,
    EditorDiagnostic, EditorDiagnosticSeverity, EditorDiagnosticColors, EditorDiagnosticHover};
mod commands;
mod binding;
pub use binding::{BoundEditorState, EditorBindingError, EditorDocumentHost, EditorSession, EditorSourceCommand};
use binding::EditorBuffer;
pub use commands::EditorTabSize;
use crate::editor_core as document;
mod element;
mod display;
pub use display::EditorFoldRange;
mod search;
mod providers;
pub use providers::{EditorCompletionProvider, EditorCompletionState, EditorDefinitionProvider, EditorHoverProvider, EditorHoverState, EditorLanguageProviders, EditorProviderEvent, EditorProviderFailure, EditorProviderRequest, protocol, EditorCodeActionProvider, EditorCodeActionItem, EditorCodeActionState, EditorSemanticTokensProvider, EditorSemanticToken, EditorDocumentColorsProvider, EditorDocumentColor};
pub use search::{EditorSearchError, EditorSearchState};
#[cfg(feature = "syntax")]
mod syntax;

use std::{cell::RefCell, ops::Range, rc::Rc};
use gpui::{
    App, Bounds, ClipboardItem, Context,
    Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, Point, Render, RenderOnce, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Task,
    UTF16Selection, Window, div, px,
};
use ropey::{LineType, Rope};
use unicode_segmentation::UnicodeSegmentation as _;
use gpui::Refineable as _;
use crate::input::{InputCommand, TextBoundary, TextCommand, TextDirection};
use document::{EditorCore as Document, Selection};
use element::{EditorLayout, NativeTextElement};

/// Selection and caret colors independent of any visual theme.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EditorAppearance {
    pub selection: Option<Hsla>,
    pub caret: Option<Hsla>,
}

/// Changes to application-owned editor state. Read a cheap Rope snapshot from
/// the state when receiving a document revision; no full text is sent per edit.
#[derive(Clone, Debug, PartialEq)]
pub enum EditorEvent {
    Change { revision: u64 },
    Provider(EditorProviderEvent),
    AnalysisFailed { revision: u64, message: SharedString },
    SelectionChange(crate::InputSelection),
    Focus,
    Blur,
    DiagnosticHover(Option<EditorDiagnostic>),
}

/// Application-owned editable document. Construct it once with `cx.new` and
/// retain the Entity between renders; the Editor element only presents it.
pub struct EditorState {
    document: EditorBuffer,
    binding_input_changed: bool,
    providers: providers::EditorProviders,
    annotations: annotations::AnnotationState,
    display: RefCell<display::DisplayMap>,
    soft_wrap: bool,
    folding: bool,
    affinity: sum_tree::Bias,
    search: EditorSearchState,
    #[cfg(feature = "syntax")]
    syntax: syntax::EditorSyntax,
    focus: FocusHandle,
    scroll: ScrollHandle,
    layout: Rc<RefCell<Option<EditorLayout>>>,
    appearance: EditorAppearance,
    syntax_theme: Vec<(String, gpui::HighlightStyle)>,
    read_only: bool,
    tab_size: EditorTabSize,
    auto_indent: bool,
    line_number: bool,
    show_whitespaces: bool,
    indent_guides: bool,
    affordance_appearance: EditorAffordanceAppearance,
    context_menu_enabled: bool,
    context_menu_open: bool,
    pending_context_action: Option<Box<dyn gpui::Action>>,
    scroll_beyond_last_line: Option<usize>,
    cursor_surrounding_lines: Option<usize>,
    disabled: bool,
    selecting: bool,
    drag_position: Option<Point<Pixels>>,
    drag_scroll_pending: bool,
    drag_scroll_at: Option<std::time::Instant>,
    drag_selection_pending: bool,
    hovered: bool,
    caret_visible: bool,
    reveal_caret: bool,
    preferred_x: Option<Pixels>,
    label: SharedString,
    blink: Option<Task<()>>,
    ax_text: Option<(u64, SharedString)>,
    ax_id: SharedString,
    ax_provider_list_id: SharedString,
    _subscriptions: Vec<Subscription>,
}
impl EventEmitter<EditorEvent> for EditorState {}
impl EventEmitter<document::EditorCoreChange> for EditorState {}
impl Focusable for EditorState {
    fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() }
}
impl EditorState {
    pub fn new(text: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::from_core(document::EditorCore::new(text), window, cx)
    }

    /// Take ownership of an existing core, retaining its source, selection and
    /// history. Shared document views are constructed through EditorSession.
    pub fn from_core(core: document::EditorCore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        actions::ensure_bindings(cx);
        let focus = cx.focus_handle();
        let enter = cx.on_focus(&focus, window, |state: &mut Self, window, cx| {
            state.synchronize_binding(cx);
            state.document.activate();
            state.flush_binding(cx);
            state.caret_visible = true;
            state.start_blink(window, cx);
            cx.emit(EditorEvent::Focus);
            window.notify_text_input_changed(&state.focus);
            cx.notify();
        });
        let exit = cx.on_blur(&focus, window, |state: &mut Self, window, cx| {
            state.synchronize_binding(cx);
            state.document.commit_composition();
            state.clear_diagnostic_hover(cx);
            state.invalidate_provider_results();
            state.blink = None;
            state.selecting = false;
            state.drag_position = None;
            state.drag_scroll_at = None;
            state.drag_selection_pending = false;
            state.document.break_coalescing();
            state.flush_binding(cx);
            state.caret_visible = false;
            window.notify_text_input_changed(&state.focus);
            cx.emit(EditorEvent::Blur);
            cx.notify();
        });
        Self {
            #[cfg(feature = "syntax")]
            syntax: syntax::EditorSyntax::default(),
            search: EditorSearchState::new(cx),
            providers: providers::EditorProviders::default(),
            annotations: annotations::AnnotationState::for_document(&core),
            document: EditorBuffer::owned(core), binding_input_changed: false, display: RefCell::new(display::DisplayMap::default()),
            soft_wrap: true, folding: true, affinity: sum_tree::Bias::Right, focus, scroll: ScrollHandle::new(),
            layout: Rc::new(RefCell::new(None)), appearance: EditorAppearance::default(), syntax_theme: Vec::new(),
            tab_size: EditorTabSize::default(), auto_indent: true,
            scroll_beyond_last_line: Some(0), cursor_surrounding_lines: None,
            drag_position: None, drag_scroll_pending: false, drag_scroll_at: None, drag_selection_pending: false,
            show_whitespaces: false, indent_guides: true, affordance_appearance: EditorAffordanceAppearance::default(),
            context_menu_enabled: true, context_menu_open: false, pending_context_action: None,
            read_only: false, line_number: true, disabled: false, selecting: false, hovered: false, caret_visible: true,
            reveal_caret: false, preferred_x: None, label: "Editor".into(), blink: None,
            ax_id: format!("editor-native-{:?}", cx.entity_id()).into(),
            ax_provider_list_id: format!("kinu-editor-{:?}-provider-list", cx.entity_id()).into(),
            ax_text: None, _subscriptions: vec![enter, exit],
        }
    }
    /// The persistent document; clone the Rope for an inexpensive shared snapshot.
    pub fn text(&self) -> &Rope { self.document.text() }
    /// Read the presentation-independent engine. Submit external edits through
    /// apply_transaction so native notifications and language caches stay valid.
    pub fn core(&self) -> &document::EditorCore { &self.document }

    /// Apply an external command through the same history, annotations, search,
    /// syntax and native selection notifications as ordinary input.
    pub fn apply_transaction(&mut self, transaction: &document::EditorTransaction,
        window: &mut Window, cx: &mut Context<Self>) -> Result<document::EditorCoreChange, document::EditorTransactionError> {
        if self.disabled { return Err(document::EditorTransactionError::Disabled); }
        if self.read_only { return Err(document::EditorTransactionError::ReadOnly); }
        let change = self.document.standalone().apply_transaction(transaction)?;
        if change.before_revision != self.revision() || transaction.selection.is_some() {
            self.changed(change.before_revision, window, cx);
        }
        Ok(change)
    }
    pub fn revision(&self) -> u64 { self.document.revision() }
    pub fn line_count(&self) -> usize { self.document.line_count() }
    pub fn selection(&self) -> crate::InputSelection {
        let selection = self.document.selection();
        crate::InputSelection {
            range: self.document.byte_to_utf16(selection.anchor.min(selection.head))
                ..self.document.byte_to_utf16(selection.anchor.max(selection.head)),
            reversed: selection.head < selection.anchor,
        }
    }
    pub fn scroll_handle(&self) -> ScrollHandle { self.scroll.clone() }
    /// Empty rows after the document, disabled by default. Explicit None reserves
    /// half the viewport with a three-line minimum; Some(n) reserves n rows.
    pub fn scroll_beyond_last_line(mut self, rows: Option<usize>) -> Self {
        self.scroll_beyond_last_line = rows;
        self
    }
    pub fn set_scroll_beyond_last_line(&mut self, rows: Option<usize>, _: &mut Window, cx: &mut Context<Self>) {
        if self.scroll_beyond_last_line == rows { return; }
        self.scroll_beyond_last_line = rows;
        cx.notify();
    }
    /// Cursor clearance in visible rows, clamped to half the viewport. None
    /// uses three rows, or one row in viewports shorter than twenty-four rows.
    pub fn cursor_surrounding_lines(mut self, rows: Option<usize>) -> Self {
        self.cursor_surrounding_lines = rows;
        self
    }
    pub fn set_cursor_surrounding_lines(&mut self, rows: Option<usize>, _: &mut Window, cx: &mut Context<Self>) {
        if self.cursor_surrounding_lines == rows { return; }
        self.cursor_surrounding_lines = rows;
        self.reveal_caret = true;
        cx.notify();
    }
    /// Shows source line numbers without changing document text or accessibility values.
    /// Wrap source text using the inherited font and the native viewport width.
    pub fn set_soft_wrap(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.soft_wrap == enabled { return; }
        self.soft_wrap = enabled; self.reveal_caret = true; self.preferred_x = None; cx.notify();
    }
    pub fn set_folding(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.folding == enabled { return; }
        self.folding = enabled; self.display.borrow_mut().set_folding(enabled);
        self.reveal_caret = true; cx.notify();
    }
    /// Replaces parser- or application-supplied folding candidates in source-line coordinates.
    pub fn set_fold_ranges(&mut self, ranges: Vec<EditorFoldRange>, cx: &mut Context<Self>) {
        self.ensure_display(cx);
        self.display.borrow_mut().set_candidates(ranges, self.line_count()); cx.notify();
    }
    pub fn toggle_fold(&mut self, source_row: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if self.disabled || !self.folding { return; }
        self.document.commit_composition();
        self.flush_binding(cx);
        self.ensure_display(cx);
        let changed = self.display.borrow_mut().toggle_fold(source_row);
        if !changed { return; }
        let hidden_head = {
            let display = self.display.borrow();
            display.folded_ranges().iter().find(|range| range.start_line == source_row)
                .is_some_and(|range| self.row_for_offset(self.document.selection().head) > range.start_line
                    && self.row_for_offset(self.document.selection().head) < range.end_line)
        };
        if hidden_head {
            let head = self.line_end(source_row);
            self.document.set_selection(Selection { anchor: head, head });
            self.affinity = sum_tree::Bias::Left;
            self.selection_changed(window, cx);
        }
        cx.notify();
    }
    pub fn set_line_number(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.line_number == enabled { return; }
        self.line_number = enabled;
        self.reveal_caret = true;
        cx.notify();
    }
    pub fn set_accessibility_label(&mut self, label: impl Into<SharedString>, cx: &mut Context<Self>) {
        let label = label.into();
        if self.label != label { self.label = label; cx.notify(); }
    }
    /// Changes presentation only; language trees and semantic captures stay valid.
    pub fn set_syntax_theme(&mut self, theme: Vec<(String, gpui::HighlightStyle)>, cx: &mut Context<Self>) {
        if self.syntax_theme == theme { return; }
        self.syntax_theme = theme;
        cx.notify();
    }
    pub(super) fn syntax_style(&self, name: &str) -> gpui::HighlightStyle {
        let mut name = name;
        loop {
            if let Some((_, style)) = self.syntax_theme.iter().find(|(key, _)| key == name) { return *style; }
            let Some((prefix, _)) = name.rsplit_once('.') else { return gpui::HighlightStyle::default(); };
            name = prefix;
        }
    }
    pub fn set_appearance(&mut self, appearance: EditorAppearance, cx: &mut Context<Self>) {
        if self.appearance != appearance { self.appearance = appearance; cx.notify(); }
    }
    pub fn set_read_only(&mut self, value: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if self.read_only == value { return; }
        self.read_only = value;
        self.document.commit_composition();
        self.flush_binding(cx);
        self.invalidate_provider_results();
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    pub fn set_disabled(&mut self, value: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if self.disabled == value { return; }
        self.disabled = value;
        self.invalidate_provider_results();
        self.clear_diagnostic_hover(cx);
        self.document.commit_composition();
        self.selecting = false;
        self.drag_position = None;
        self.drag_scroll_at = None;
        self.drag_selection_pending = false;
        self.document.break_coalescing();
        self.flush_binding(cx);
        if value { self.blink = None; self.caret_visible = false; self.hovered = false; }
        else if self.focus.is_focused(window) { self.caret_visible = true; self.start_blink(window, cx); }
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    /// Replace the document through the same editing/history contract as input.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        let revision = self.revision();
        self.document.replace(0..self.document.text().len(), text);
        self.changed(revision, window, cx);
    }
    pub fn select(&mut self, selection: crate::InputSelection, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        let lower = self.document.utf16_to_byte(selection.range.start);
        let upper = self.document.utf16_to_byte(selection.range.end);
        self.document.set_selection(if selection.reversed {
            Selection { anchor: upper, head: lower }
        } else { Selection { anchor: lower, head: upper } });
        self.selection_changed(window, cx);
    }
    pub fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if !self.editable() { return; }
        let revision = self.revision(); self.document.undo(); self.changed(revision, window, cx);
    }
    pub fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if !self.editable() { return; }
        let revision = self.revision(); self.document.redo(); self.changed(revision, window, cx);
    }
    fn start_blink(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.blink = Some(crate::input::spawn_cursor_blink(window, cx, |state, window, cx| {
            if state.disabled || !state.focus.is_focused(window) { return false; }
            state.caret_visible = !state.caret_visible;
            cx.notify();
            true
        }));
    }
    fn editable(&self) -> bool { !self.disabled && !self.read_only }
    fn selected_bytes(&self) -> Range<usize> {
        self.document.selected_bytes()
    }
    fn selection_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_binding(cx);
        self.provider_selection_changed();
        let selection = self.document.selection();
        if selection.anchor == selection.head {
            self.display.borrow_mut().unfold_containing(self.row_for_offset(selection.head));
        }
        self.caret_visible = true;
        self.reveal_caret = true;
        window.notify_text_selection_changed(&self.focus);
        cx.emit(EditorEvent::SelectionChange(self.selection()));
        cx.notify();
    }
    fn changed(&mut self, previous_revision: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_binding(cx);
        self.preferred_x = None;
        if self.revision() != previous_revision {
            self.invalidate_provider_results();
            self.clear_diagnostic_hover(cx);
            self.annotations.sync_document(&self.document);
            self.affinity = sum_tree::Bias::Right;
            self.refresh_search();
            self.ax_text = None;
            #[cfg(feature = "syntax")]
            self.schedule_syntax(cx);
            window.notify_text_input_changed(&self.focus);
            cx.emit(EditorEvent::Change { revision: self.revision() });
            cx.emit(self.document.change_since(previous_revision));
        }
        self.selection_changed(window, cx);
    }
    fn navigate(&mut self, offset: usize, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.document.break_coalescing();
        let anchor = if extend { self.document.selection().anchor } else { offset };
        self.document.set_selection(Selection { anchor, head: offset });
        self.selection_changed(window, cx);
    }
    fn row_for_offset(&self, offset: usize) -> usize {
        self.document.text().byte_to_line_idx(offset.min(self.document.text().len()), LineType::LF)
    }
    fn line_end(&self, row: usize) -> usize {
        self.document.line_start(row) + self.document.line_text(row).len()
    }
    fn ensure_display(&self, cx: &App) {
        let layout = self.layout.borrow();
        let Some(layout) = layout.as_ref() else { return; };
        self.display.borrow_mut().prepare(&self.document, &layout.text_style, layout.font_size,
            self.soft_wrap.then_some(layout.content_size.width), self.tab_size.width.get(), cx);
    }
    fn shape_display_row(&self, row: usize, window: &mut Window) -> Option<element::EditorRow> {
        let descriptor = self.display.borrow().row(row)?;
        let layout = self.layout.borrow();
        let layout = layout.as_ref()?;
        Some(element::shape_display_row(self, &descriptor, row, gpui::point(px(0.), px(0.)),
            &layout.text_style, layout.font_size, window))
    }
    fn visible_offset(&self, offset: usize, bias: sum_tree::Bias, cx: &App) -> usize {
        self.ensure_display(cx);
        self.display.borrow().visible_offset(offset, bias)
    }
    fn visual_boundary(&mut self, end: bool, window: &mut Window, cx: &App) -> usize {
        self.ensure_display(cx);
        let head = self.document.selection().head;
        let index = self.display.borrow().display_row_for_offset_with_bias(head, self.affinity);
        let Some(row) = self.shape_display_row(index, window) else { return head; };
        self.affinity = if end { sum_tree::Bias::Left } else { sum_tree::Bias::Right };
        if end { row.start + row.byte_len } else { row.start }
    }
    fn vertical_target(&mut self, previous: bool, document: bool, window: &mut Window, cx: &App) -> usize {
        if document { self.affinity = sum_tree::Bias::Right; return if previous { 0 } else { self.document.text().len() }; }
        self.ensure_display(cx);
        let head = self.document.selection().head;
        let row = self.display.borrow().display_row_for_offset_with_bias(head, self.affinity);
        let next = if previous { row.saturating_sub(1) } else { (row + 1).min(self.display.borrow().row_count().saturating_sub(1)) };
        let Some(current) = self.shape_display_row(row, window) else { return head; };
        let x = self.preferred_x.unwrap_or(current.origin.x + current.x_for_byte(head));
        self.preferred_x = Some(x);
        let Some(target) = self.shape_display_row(next, window) else { return head; };
        let offset = target.byte_for_x(x - target.origin.x);
        self.affinity = if offset == target.start + target.byte_len && target.byte_len > 0 { sum_tree::Bias::Left } else { sum_tree::Bias::Right };
        offset
    }
    fn affinity_for_position(&self, position: Point<Pixels>, offset: usize) -> sum_tree::Bias {
        self.layout.borrow().as_ref().and_then(|layout| {
            let position = layout.geometry.to_element(position)?;
            layout.rows.iter().find(|row| position.y >= row.origin.y && position.y < row.origin.y + layout.line_height)
                .map(|row| if offset == row.start + row.byte_len && row.byte_len > 0 { sum_tree::Bias::Left } else { sum_tree::Bias::Right })
        }).unwrap_or(sum_tree::Bias::Right)
    }
    pub(super) fn pointer_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if self.disabled || event.button != MouseButton::Left { return; }
        self.document.activate();
        self.flush_binding(cx);
        if self.provider_pointer_down(event, window, cx) { return; }
        let offset = self.layout.borrow().as_ref().and_then(|layout| layout.byte_offset_for_position(event.position));
        let Some(offset) = offset else { return; };
        self.document.commit_composition();
        self.document.break_coalescing();
        self.drag_position = None;
        self.drag_scroll_at = None;
        self.drag_selection_pending = false;
        window.focus(&self.focus, cx);
        self.preferred_x = None;
        self.selecting = true;
        self.clear_diagnostic_hover(cx);
        self.affinity = self.affinity_for_position(event.position, offset);
        self.navigate(offset, event.modifiers.shift, window, cx);
        if event.click_count == 2 {
            let row = self.row_for_offset(offset);
            let row_start = self.document.line_start(row);
            let text = self.document.line_text(row);
            let column = offset.saturating_sub(row_start).min(text.len().saturating_sub(1));
            let selected = text.split_word_bound_indices().find(|(start, part)| column >= *start && column < *start + part.len());
            let (start, end) = selected.map_or((offset, offset), |(start, part)| (row_start + start, row_start + start + part.len()));
            self.document.set_selection(Selection { anchor: start, head: end });
            self.selection_changed(window, cx);
        } else if event.click_count >= 3 {
            let row = self.row_for_offset(offset);
            self.document.set_selection(Selection { anchor: self.document.line_start(row), head: self.document.line_start(row + 1) });
            self.selection_changed(window, cx);
        }
    }
    pub(super) fn pointer_drag(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selecting || self.disabled { return; }
        if event.pressed_button != Some(MouseButton::Left) {
            self.selecting = false;
            self.drag_position = None;
        self.drag_scroll_at = None;
            return;
        }
        self.drag_position = Some(event.position);
        self.update_drag_selection(window, cx);
        // A stationary pointer must still request the next scroll frame.
        cx.notify();
    }
    pub(super) fn pointer_up(&mut self, event: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        if event.button == MouseButton::Left {
            self.selecting = false;
            self.drag_position = None;
        self.drag_scroll_at = None;
            self.drag_selection_pending = false;
        }
    }
    fn update_drag_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        let offset = self.drag_position.and_then(|position| {
            self.layout.borrow().as_ref()?.byte_offset_for_position(position)
        });
        if let Some(offset) = offset {
            if let Some(position) = self.drag_position { self.affinity = self.affinity_for_position(position, offset); }
            if offset != self.document.selection().head {
                self.navigate(offset, true, window, cx);
            }
            // Drag scroll owns viewport movement; caret reveal must not undo it.
            self.reveal_caret = false;
        }
    }
    fn drag_scroll_delta(&self) -> Option<Point<Pixels>> {
        if !self.selecting || self.disabled { return None; }
        let layout = self.layout.borrow();
        let layout = layout.as_ref()?;
        let position = layout.geometry.to_element(self.drag_position?)?;
        let delta = gpui::point(
            drag_axis_delta(position.x, layout.viewport.left(), layout.viewport.right()),
            drag_axis_delta(position.y, layout.viewport.top(), layout.viewport.bottom()),
        );
        (delta != gpui::point(px(0.), px(0.))).then_some(delta)
    }
    fn drag_scroll_target(&self, elapsed: std::time::Duration) -> Option<Point<Pixels>> {
        let delta = self.drag_scroll_delta()? * (elapsed.as_secs_f32() / 0.016);
        let before = self.scroll.offset();
        let maximum = self.scroll.max_offset();
        let next = gpui::point(
            (before.x - delta.x).clamp(-maximum.x, px(0.)),
            (before.y - delta.y).clamp(-maximum.y, px(0.)),
        );
        (next != before).then_some(next)
    }
    /// Called only by the painted editor. Each scroll step requires another
    /// painted frame, so a virtualized-away editor cannot keep scrolling.
    pub(super) fn schedule_drag_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.drag_selection_pending {
            self.drag_selection_pending = false;
            self.update_drag_selection(window, cx);
        }
        if self.drag_scroll_pending { return; }
        if self.drag_scroll_target(std::time::Duration::from_millis(16)).is_none() {
            self.drag_scroll_at = None;
            return;
        }
        self.drag_scroll_at.get_or_insert_with(|| cx.background_executor().now());
        self.drag_scroll_pending = true;
        let state = cx.entity().downgrade();
        window.on_next_frame(move |window, cx| {
            let _ = state.update(cx, |state, cx| {
                state.drag_scroll_pending = false;
                if !state.focus.is_focused(window) {
                    state.drag_scroll_at = None;
                    return;
                }
                let now = cx.background_executor().now();
                let Some(previous) = state.drag_scroll_at.replace(now) else { return; };
                let elapsed = now.duration_since(previous);
                if elapsed.is_zero() {
                    cx.notify();
                    return;
                }
                let Some(next) = state.drag_scroll_target(elapsed) else {
                    state.drag_scroll_at = None;
                    return;
                };
                state.scroll.set_offset(next);
                state.drag_selection_pending = true;
                cx.notify();
            });
        });
    }
    pub(super) fn reveal_if_requested(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.reveal_caret { return; }
        self.reveal_caret = false;
        let head = self.document.selection().head;
        self.ensure_display(cx);
        let row = self.display.borrow().display_row_for_offset_with_bias(head, self.affinity);
        let Some(shaped) = self.shape_display_row(row, window) else { return; };
        let x = shaped.origin.x + shaped.x_for_byte(head);
        let (origin, viewport, line_height, content_size, text_width) = {
            let layout = self.layout.borrow();
            let layout = layout.as_ref().expect("Editor reveal requires layout");
            (layout.origin, layout.viewport, layout.line_height, layout.content_size, layout.width_measure.width)
        };
        if viewport.is_empty() { return; }
        let y = line_height * row;
        let caret = origin + gpui::point(x, y);
        let before = self.scroll.offset();
        let mut offset = before;
        if caret.x < viewport.left() { offset.x += viewport.left() - caret.x; }
        if caret.x + px(1.) > viewport.right() { offset.x -= caret.x + px(1.) - viewport.right(); }
        let margin = cursor_surrounding_padding(self.cursor_surrounding_lines, viewport.size.height, line_height);
        if caret.y < viewport.top() + margin { offset.y += viewport.top() + margin - caret.y; }
        if caret.y + line_height > viewport.bottom() - margin { offset.y -= caret.y + line_height - (viewport.bottom() - margin); }
        // At document edges, keep the viewport's own leading/trailing padding.
        let maximum = self.scroll.max_offset();
        if x == px(0.) { offset.x = px(0.); }
        else if !self.soft_wrap && x + px(1.) >= text_width { offset.x = -maximum.x; }
        if row == 0 { offset.y = px(0.); }
        else if y + line_height >= content_size.height { offset.y = -maximum.y; }
        self.scroll.set_offset(offset);
        if self.scroll.offset() != before { cx.notify(); }
    }
}
// These are editor navigation policies, not general scroll physics.
pub(super) fn empty_bottom_height(rows: Option<usize>, viewport_height: Pixels, line_height: Pixels) -> Pixels {
    rows.map_or_else(|| (viewport_height / 2.).max(line_height * 3), |rows| line_height * rows)
}
fn cursor_surrounding_padding(rows: Option<usize>, viewport_height: Pixels, line_height: Pixels) -> Pixels {
    let visible_rows = (viewport_height / line_height).floor().max(0.) as usize;
    let rows = rows.unwrap_or(if visible_rows < 24 { 1 } else { 3 });
    (line_height * rows).min(viewport_height / 2.)
}
fn drag_axis_delta(position: Pixels, start: Pixels, end: Pixels) -> Pixels {
    if end <= start { return px(0.); }
    let zone = px(16.).min((end - start) / 2.);
    if position > end - zone {
        px(12. + ((position - (end - zone)) / px(96.)).min(1.) * 52.)
    } else if position < start + zone {
        -px(12. + (((start + zone) - position) / px(96.)).min(1.) * 52.)
    } else { px(0.) }
}


impl EntityInputHandler for EditorState {
    fn text_for_range(&mut self, range: Range<usize>, adjusted: &mut Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) -> Option<String> {
        self.synchronize_binding(cx);
        let range = self.document.utf16_to_byte(range.start)..self.document.utf16_to_byte(range.end);
        *adjusted = Some(self.document.byte_to_utf16(range.start)..self.document.byte_to_utf16(range.end));
        Some(self.document.text().slice(range).to_string())
    }
    fn text_length_utf16(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<usize> { self.synchronize_binding(cx); Some(self.document.text().len_utf16()) }
    fn selected_text_range(&mut self, ignore_disabled: bool, _: &mut Window, cx: &mut Context<Self>) -> Option<UTF16Selection> {
        self.synchronize_binding(cx);
        if self.disabled && !ignore_disabled { return None; }
        let selection = self.selection();
        Some(UTF16Selection { range: selection.range, reversed: selection.reversed })
    }
    fn set_selected_text_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.select(crate::InputSelection { range, reversed: false }, window, cx);
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.document.marked().map(|range| self.document.byte_to_utf16(range.start)..self.document.byte_to_utf16(range.end))
    }
    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        self.document.commit_composition();
        self.flush_binding(cx);
        window.notify_text_input_changed(&self.focus);
        self.selection_changed(window, cx);
    }
    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if !self.editable() { return; }
        let revision = self.revision();
        let inserted_start = self.document.insert_text_utf16(range, text);
        self.changed(revision, window, cx);
        self.provider_text_inserted(inserted_start, text, window, cx);
    }
    fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, selected: Option<Range<usize>>, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if !self.editable() { return; }
        let revision = self.revision();
        self.document.compose_utf16(range, text, selected);
        self.changed(revision, window, cx);
    }
    fn bounds_for_range(&mut self, range: Range<usize>, _: Bounds<Pixels>, _: &mut Window, cx: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        self.synchronize_binding(cx);
        let range = self.document.utf16_to_byte(range.start)..self.document.utf16_to_byte(range.end);
        self.layout.borrow().as_ref()?.bounds_for_byte_range(range)
    }
    fn selection_bounds_for_range(&mut self, range: Range<usize>, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> Vec<Bounds<Pixels>> {
        self.synchronize_binding(cx);
        let lower = self.document.utf16_to_byte(range.start);
        let upper = self.document.utf16_to_byte(range.end);
        if lower == upper { return self.bounds_for_range(range, bounds, window, cx).into_iter().collect(); }
        let layout = self.layout.borrow();
        let Some(layout) = layout.as_ref() else { return Vec::new(); };
        layout.rows.iter().filter_map(|row| {
            let start = lower.max(row.start); let end = upper.min(row.start + row.byte_len);
            (start < end).then(|| layout.bounds_for_byte_range(start..end)).flatten()
        }).collect()
    }
    fn character_index_for_point(&mut self, position: Point<Pixels>, _: &mut Window, cx: &mut Context<Self>) -> Option<usize> {
        self.synchronize_binding(cx);
        let offset = self.layout.borrow().as_ref()?.byte_offset_for_position(position)?;
        Some(self.document.byte_to_utf16(offset))
    }
}
impl Render for EditorState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.synchronize_binding(cx);
        self.flush_binding(cx);
        if std::mem::take(&mut self.binding_input_changed) { window.notify_text_input_changed(&self.focus); }
        self.ensure_provider_analysis(window, cx);
        self.dispatch_context_action_after_close(window, cx);
        let context_menu_builder = window.element_context::<EditorPresentation>()
            .and_then(|presentation| presentation.context_menu.clone());
        let provider_popup = self.completion_popup(window, cx);
        let provider_open = provider_popup.is_some();
        let mut root = div().size_full().min_w_0().min_h_0().id("editor-viewport")
            .flex().flex_col().track_focus(&self.focus.clone().tab_stop(!self.disabled))
            .role(Role::MultilineTextInput).aria_label(self.label.clone())
            .accessibility_id(self.ax_id.clone()).aria_expanded(provider_open)
            .aria_read_only(self.read_only).aria_disabled(self.disabled)
            .key_context("KinuTextInput KinuEditor")
            .capture_any_mouse_down(cx.listener(|state, event: &gpui::MouseDownEvent, window, cx| { if event.button == MouseButton::Right { state.pointer_context_request(event, window, cx); } }))
            .on_action(cx.listener(Self::on_command))
            .on_action(cx.listener(Self::on_indent))
            .on_action(cx.listener(Self::on_block_indent))
            .on_action(cx.listener(Self::on_page))
            .on_action(cx.listener(Self::on_kill_line))
            .on_action(cx.listener(Self::on_search_action))
            .on_action(cx.listener(Self::on_provider_action));
        if provider_open {
            root = root.aria_controls(self.ax_provider_list_id.clone())
                .aria_has_popup(Some(gpui::accesskit::HasPopup::Listbox));
        }
        let diagnostic_content = window.element_context::<EditorPresentation>()
            .and_then(|presentation| presentation.diagnostic_content.clone());
        if diagnostic_content.is_none() && window.element_context::<EditorPresentation>()
            .is_none_or(|presentation| presentation.hover_content.is_none()) {
            root = root
                .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
                .on_hover(cx.listener(|state, hovered: &bool, _, cx| state.pointer_presence(*hovered, cx)));
        }
        if let Some(presentation) = window.element_context::<EditorPresentation>().cloned() {
            if let Some(callback) = presentation.callback {
                let focused = self.focus.is_focused(window);
                let state = crate::TextInputState {
                    hovered: self.hovered && !self.disabled,
                    focused,
                    focus_visible: focused && window.last_input_was_keyboard(),
                    disabled: self.disabled,
                    read_only: self.read_only,
                    multiline: true,
                    invalid: false,
                };
                root.style().refine(&callback(state, window, cx));
            }
            root.style().refine(&presentation.style);
            if let Some(transition) = presentation.transition {
                root = root.transition((*transition).clone());
            }
        }
        // Native accessibility explicitly requests a complete value. Materialize it
        // only while active, and retain it across selection/caret-only redraws.
        if window.is_a11y_active() {
            if self.ax_text.as_ref().is_none_or(|(revision, _)| *revision != self.revision()) {
                self.ax_text = Some((self.revision(), self.document.text().to_string().into()));
            }
            root = root.aria_value(self.ax_text.as_ref().expect("Active editor AX value").1.clone());
        }
        let native = NativeTextElement::new(cx.entity(), self.appearance).into_any_element();
        let body = if let Some(style) = window.element_context::<EditorPresentation>().and_then(|presentation| presentation.body_style.as_ref()) {
            let mut body = div().min_w_0().w_full().child(native);
            body.style().refine(style);
            body.into_any_element()
        } else { native };
        let state = cx.entity();
        let root = root.on_a11y_action(gpui::accesskit::Action::SetValue, move |data, window, cx| {
            if let Some(gpui::accesskit::ActionData::Value(text)) = data {
                state.update(cx, |state, cx| {
                    if state.editable() { state.set_text(text, window, cx); }
                });
            }
        })
        .children(provider_popup)
        .children(self.search_panel(window, cx))
        .child(div().id("editor-text-viewport").relative().flex_1().w_full().min_h_0().min_w_0()
            .overflow_scroll().track_scroll(&self.scroll)
            .on_scroll(cx.listener(|state, _: &gpui::ScrollEvent, _, cx| state.clear_diagnostic_hover(cx)))
            .child(body));
        let (root, context_bounds) = self.render_context_menu(root, context_menu_builder, window, cx);
        let root = self.diagnostic_popup(root, diagnostic_content, window, cx);
        match context_bounds {
            Some(observer) => crate::popup::ObserveBounds::new(root, observer).into_any_element(),
            None => root,
        }
    }
}

/// Presentation targets in the native search panel. Behavior stays in EditorState.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorSearchPart { Panel, Input, Button }
type EditorSearchStyle = Rc<dyn Fn(EditorSearchPart, &Window, &App) -> StyleRefinement>;

/// State passed to a source-fold indicator renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorFoldIndicatorState { pub source_row: usize, pub folded: bool }
pub type EditorFoldIndicatorRenderer = Rc<dyn Fn(EditorFoldIndicatorState, &mut Window, &mut App) -> gpui::AnyElement>;

type EditorStateStyle = Rc<dyn Fn(crate::TextInputState, &Window, &App) -> StyleRefinement>;
type EditorDiagnosticContent = Rc<dyn Fn(&EditorDiagnostic, &Window, &App) -> gpui::Div>;

#[derive(Clone)]
struct EditorPresentation {
    fold_indicator: Option<EditorFoldIndicatorRenderer>,
    search_style: Option<EditorSearchStyle>,
    callback: Option<EditorStateStyle>,
    diagnostic_content: Option<EditorDiagnosticContent>,
    context_menu: Option<context_menu::ContextMenuBuilder>,
    completion_content: Option<providers::EditorCompletionContent>,
    code_action_content: Option<providers::EditorCodeActionContent>,
    code_action_style: Option<providers::EditorCompletionStyle>,
    completion_style: Option<providers::EditorCompletionStyle>,
    hover_content: Option<providers::EditorHoverContent>,
    style: StyleRefinement,
    body_style: Option<StyleRefinement>,
    transition: Option<Rc<gpui::StyleTransition>>,
}
impl PartialEq for EditorPresentation {
    fn eq(&self, other: &Self) -> bool {
        let callback_equal = match (&self.callback, &other.callback) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right),
            (None, None) => true,
            _ => false,
        };
        let transition_equal = match (&self.transition, &other.transition) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right),
            (None, None) => true,
            _ => false,
        };
        let search_equal = match (&self.search_style, &other.search_style) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right),
            (None, None) => true, _ => false,
        };
        let diagnostic_equal = match (&self.diagnostic_content, &other.diagnostic_content) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right),
            (None, None) => true,
            _ => false,
        };
        let action_equal = match (&self.code_action_content, &other.code_action_content) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right), (None, None) => true, _ => false,
        };
        let action_style_equal = match (&self.code_action_style, &other.code_action_style) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right), (None, None) => true, _ => false,
        };
        let completion_equal = match (&self.completion_content, &other.completion_content) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right), (None, None) => true, _ => false,
        };
        let completion_style_equal = match (&self.completion_style, &other.completion_style) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right), (None, None) => true, _ => false,
        };
        let hover_equal = match (&self.hover_content, &other.hover_content) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right), (None, None) => true, _ => false,
        };
        let menu_equal = match (&self.context_menu, &other.context_menu) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right), (None, None) => true, _ => false,
        };
        let fold_equal = match (&self.fold_indicator, &other.fold_indicator) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right),
            (None, None) => true,
            _ => false,
        };
        fold_equal && menu_equal && callback_equal && transition_equal && search_equal && diagnostic_equal
            && action_equal && action_style_equal && completion_equal && completion_style_equal && hover_equal && self.style == other.style && self.body_style == other.body_style
    }
}

/// Presentation of a retained EditorState. All editing, focus, IME, scrolling,
/// history, and accessibility remain in kinu_ui rather than copied style code.
#[derive(IntoElement)]
pub struct Editor {
    fold_indicator: Option<EditorFoldIndicatorRenderer>,
    search_style: Option<EditorSearchStyle>,
    state: Entity<EditorState>,
    style: StyleRefinement,
    body_style: Option<StyleRefinement>,
    state_style: Option<EditorStateStyle>,
    diagnostic_content: Option<EditorDiagnosticContent>,
    context_menu: Option<context_menu::ContextMenuBuilder>,
    completion_content: Option<providers::EditorCompletionContent>,
    code_action_content: Option<providers::EditorCodeActionContent>,
    code_action_style: Option<providers::EditorCompletionStyle>,
    completion_style: Option<providers::EditorCompletionStyle>,
    hover_content: Option<providers::EditorHoverContent>,
    transition: Option<Rc<gpui::StyleTransition>>,
}
impl Editor {
    pub fn new(state: &Entity<EditorState>) -> Self {
        Self { context_menu: None, fold_indicator: None, state: state.clone(), style: StyleRefinement::default(), body_style: None, state_style: None, diagnostic_content: None, completion_content: None, code_action_content: None, code_action_style: None, completion_style: None, hover_content: None, transition: None, search_style: None }
    }
    /// Styles the document body inside the full-width native scroll viewport.
    /// Padding belongs to the document as a whole, including an empty document.
    pub fn body_style(mut self, style: StyleRefinement) -> Self {
        self.body_style = Some(style);
        self
    }
    /// Styles native search controls without duplicating their input handlers.
    pub fn search_style(mut self, style: impl Fn(EditorSearchPart, &Window, &App) -> StyleRefinement + 'static) -> Self {
        self.search_style = Some(Rc::new(style)); self
    }
    /// Supplies the presentation of a folding control without owning its interaction.
    pub fn fold_indicator(mut self, render: impl Fn(EditorFoldIndicatorState, &mut Window, &mut App) -> gpui::AnyElement + 'static) -> Self {
        self.fold_indicator = Some(Rc::new(render)); self
    }
    /// Styles the native viewport from its current interaction state.
    /// Explicit Styled refinements are applied after the callback.
    pub fn style_with_state(
        mut self,
        style: impl Fn(crate::TextInputState, &Window, &App) -> StyleRefinement + 'static,
    ) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
    /// Supplies diagnostic content only. Native Editor and Tooltip retain
    /// pointer intent, delay, placement, dismissal, focus and AX ownership.
    pub fn diagnostic_content(mut self, content: impl Fn(&EditorDiagnostic, &Window, &App) -> gpui::Div + 'static) -> Self {
        self.diagnostic_content = Some(Rc::new(content));
        self
    }
    /// Supplies only source-action row contents; native Editor owns activation.
    pub fn code_action_content(mut self, render: impl Fn(&EditorCodeActionItem, bool, &Window, &App) -> gpui::Div + 'static) -> Self {
        self.code_action_content = Some(Rc::new(render)); self
    }
    pub fn code_action_style(mut self, style: impl Fn(&Window, &App) -> StyleRefinement + 'static) -> Self {
        self.code_action_style = Some(Rc::new(style)); self
    }
    /// Supplies only row contents; native Editor retains completion interaction and focus.
    pub fn completion_content(mut self, render: impl Fn(&lsp_types::CompletionItem, bool, &Window, &App) -> gpui::Div + 'static) -> Self {
        self.completion_content = Some(Rc::new(render)); self
    }
    /// Styles the native completion surface without supplying an alternative popup.
    pub fn completion_style(mut self, style: impl Fn(&Window, &App) -> StyleRefinement + 'static) -> Self {
        self.completion_style = Some(Rc::new(style)); self
    }
    /// Supplies only language-hover contents; native Tooltip retains hover ownership.
    pub fn hover_content(mut self, render: impl Fn(&lsp_types::Hover, &Window, &App) -> gpui::Div + 'static) -> Self {
        self.hover_content = Some(Rc::new(render)); self
    }
    /// Refines presentation of the shared context menu or adds typed application actions.
    pub fn context_menu(mut self, build: impl Fn(EditorContextMenu, &mut Window, &mut App) -> EditorContextMenu + 'static) -> Self {
        self.context_menu = Some(Rc::new(build)); self
    }
    /// Applies GPUI's computed-style transition to the native viewport.
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.transition = Some(Rc::new(transition));
        self
    }
}
impl Styled for Editor { fn style(&mut self) -> &mut StyleRefinement { &mut self.style } }
impl RenderOnce for Editor {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        gpui::ElementContextScope::new(
            EditorPresentation { context_menu: self.context_menu, fold_indicator: self.fold_indicator, callback: self.state_style, diagnostic_content: self.diagnostic_content, completion_content: self.completion_content, code_action_content: self.code_action_content, code_action_style: self.code_action_style, completion_style: self.completion_style, hover_content: self.hover_content, style: self.style, body_style: self.body_style, transition: self.transition, search_style: self.search_style },
            self.state,
        )
    }
}


#[cfg(test)]
mod tests;
