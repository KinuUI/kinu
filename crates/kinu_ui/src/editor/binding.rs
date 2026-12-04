//! Shared document ownership with private, immutable source-view read caches.
//! All source mutations execute synchronously in the document before UI events.

use super::*;
use document::{EditIntent, EditorCoreChange, EditorSnapshot, TextEdit};
use gpui::{AppContext as _, EntityId, WeakEntity};
use std::{fmt, ops::Deref};

/// Source editing operations, independent of rendering and native registration.
#[derive(Clone, Debug)]
pub enum EditorSourceCommand {
    Activate,
    Select(Selection),
    SelectScalar(Selection),
    Replace {
        edit: TextEdit,
        intent: EditIntent,
    },
    ReplaceBatch(Vec<TextEdit>),
    InsertUtf16 {
        range: Option<Range<usize>>,
        text: String,
    },
    ComposeUtf16 {
        range: Option<Range<usize>>,
        text: String,
        selected: Option<Range<usize>>,
    },
    CommitComposition,
    BreakCoalescing,
    Undo,
    Redo,
}

/// A document host owns source, history and registered view selections. Its
/// snapshots must describe one exact revision. Commands must reject stale
/// revisions before mutation; only the requested view's selection is activated.
pub trait EditorDocumentHost: 'static {
    type View: Copy + fmt::Debug + 'static;
    type Error: std::error::Error + 'static;
    fn attach_source_view(&mut self) -> Self::View;
    fn release_source_view(&mut self, view: Self::View) -> Result<(), Self::Error>;
    fn source_snapshot(&self, view: Self::View) -> Result<EditorSnapshot, Self::Error>;
    fn source_command(
        &mut self,
        view: Self::View,
        revision: u64,
        command: &EditorSourceCommand,
    ) -> Result<EditorSnapshot, Self::Error>;
}

/// A failed host command is observable without changing legacy EditorEvent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorBindingError {
    pub operation: &'static str,
    pub message: SharedString,
}
impl fmt::Display for EditorBindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Editor binding {} failed: {}",
            self.operation, self.message
        )
    }
}
impl std::error::Error for EditorBindingError {}

struct SessionData<D: EditorDocumentHost> {
    document: RefCell<D>,
    views: RefCell<Vec<WeakEntity<EditorState>>>,
    releases: RefCell<Vec<D::View>>,
    signal: Entity<()>,
    drivers: RefCell<Vec<std::rc::Weak<dyn SourceDriver>>>,
}
impl<D: EditorDocumentHost> SessionData<D> {
    fn release_closed_views(&self) -> Result<(), EditorBindingError> {
        if self.releases.borrow().is_empty() {
            return Ok(());
        }
        let mut document = self
            .document
            .try_borrow_mut()
            .map_err(|error| EditorBindingError {
                operation: "release",
                message: format!("Document is already borrowed: {error}").into(),
            })?;
        let mut views = std::mem::take(&mut *self.releases.borrow_mut()).into_iter();
        while let Some(view) = views.next() {
            if let Err(error) = document.release_source_view(view) {
                self.releases
                    .borrow_mut()
                    .extend(std::iter::once(view).chain(views));
                return Err(EditorBindingError {
                    operation: "release",
                    message: format!("view={view:?}: {error}").into(),
                });
            }
        }
        Ok(())
    }
    fn capture_snapshots(&self) {
        self.drivers
            .borrow_mut()
            .retain(|driver| driver.strong_count() > 0);
        for driver in self
            .drivers
            .borrow()
            .iter()
            .filter_map(std::rc::Weak::upgrade)
        {
            driver.enqueue_snapshot();
        }
    }
    fn synchronize(&self, except: Option<EntityId>, cx: &mut App) {
        self.views
            .borrow_mut()
            .retain(|view| view.upgrade().is_some());
        let views = self.views.borrow().clone();
        let signal = self.signal.clone();
        cx.defer(move |cx| {
            for view in views {
                if let Some(view) = view.upgrade()
                    && Some(view.entity_id()) != except
                {
                    view.update(cx, |state, cx| state.synchronize_binding(cx));
                }
            }
            signal.update(cx, |_, cx| cx.notify());
        });
    }
}

/// A retained UI session owns one document. Application changes go through
/// update so every attached source view receives the same immutable revision.
pub struct EditorSession<D: EditorDocumentHost> {
    data: Rc<SessionData<D>>,
}
impl<D: EditorDocumentHost> Clone for EditorSession<D> {
    fn clone(&self) -> Self {
        Self {
            data: self.data.clone(),
        }
    }
}
impl<D: EditorDocumentHost> EditorSession<D> {
    pub fn new(document: D, cx: &mut App) -> Self {
        Self {
            data: Rc::new(SessionData {
                document: RefCell::new(document),
                views: RefCell::new(Vec::new()),
                releases: RefCell::new(Vec::new()),
                signal: cx.new(|_| ()),
                drivers: RefCell::default(),
            }),
        }
    }
    pub fn read<R>(&self, read: impl FnOnce(&D) -> R) -> Result<R, EditorBindingError> {
        self.data.release_closed_views()?;
        let document = self
            .data
            .document
            .try_borrow()
            .map_err(|error| EditorBindingError {
                operation: "read",
                message: format!("Document is already mutably borrowed: {error}").into(),
            })?;
        Ok(read(&document))
    }
    pub fn update<R>(
        &self,
        cx: &mut App,
        update: impl FnOnce(&mut D) -> Result<R, D::Error>,
    ) -> Result<R, EditorBindingError> {
        self.data.release_closed_views()?;
        let result = {
            let mut document =
                self.data
                    .document
                    .try_borrow_mut()
                    .map_err(|error| EditorBindingError {
                        operation: "update",
                        message: format!("Document is already borrowed: {error}").into(),
                    })?;
            update(&mut document).map_err(|error| EditorBindingError {
                operation: "update",
                message: error.to_string().into(),
            })
        };
        self.data.capture_snapshots();
        self.data.synchronize(None, cx);
        result
    }
    pub fn observe<V: 'static>(
        &self,
        cx: &mut Context<V>,
        mut listener: impl FnMut(&mut V, &Self, &mut Context<V>) + 'static,
    ) -> Subscription {
        let session = self.clone();
        cx.observe(&self.data.signal, move |state, _, cx| {
            listener(state, &session, cx)
        })
    }
    pub fn source_editor(
        &self,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<BoundEditorState, EditorBindingError> {
        self.data.release_closed_views()?;
        let view = self
            .data
            .document
            .try_borrow_mut()
            .map_err(|error| EditorBindingError {
                operation: "attach",
                message: format!("Document is already borrowed: {error}").into(),
            })?
            .attach_source_view();
        let driver: Rc<dyn SourceDriver> = Rc::new(ViewDriver {
            data: self.data.clone(),
            view,
            pending: RefCell::default(),
        });
        self.data.drivers.borrow_mut().push(Rc::downgrade(&driver));
        let snapshot = driver.snapshot()?;
        let state = cx.new(|cx| {
            let mut state =
                EditorState::from_core(Document::read_projection(&snapshot), window, cx);
            state.document = EditorBuffer::shared(driver.clone(), snapshot);
            state
        });
        self.data.views.borrow_mut().push(state.downgrade());
        Ok(BoundEditorState { state, driver })
    }
}

/// A shared source-view handle. The inner EditorState remains private so its
/// legacy context-free text accessor cannot expose an out-of-date read cache.
/// editor() reuses the existing Editor presentation and all its style builders.
#[derive(Clone)]
pub struct BoundEditorState {
    state: Entity<EditorState>,
    driver: Rc<dyn SourceDriver>,
}
impl BoundEditorState {
    pub fn editor(&self) -> Editor {
        Editor::new(&self.state)
    }
    pub fn snapshot(&self) -> Result<EditorSnapshot, EditorBindingError> {
        self.driver.snapshot()
    }
    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.read(cx).focus.clone()
    }
    pub fn last_error(&self, cx: &App) -> Option<EditorBindingError> {
        self.state.read(cx).document.last_error()
    }
    pub fn subscribe_errors<V: 'static>(
        &self,
        cx: &mut Context<V>,
        mut listener: impl FnMut(&mut V, &EditorBindingError, &mut Context<V>) + 'static,
    ) -> Subscription {
        cx.subscribe(&self.state, move |state, _, error, cx| {
            listener(state, error, cx)
        })
    }
    pub fn set_accessibility_label(&self, label: impl Into<SharedString>, cx: &mut App) {
        self.state
            .update(cx, |state, cx| state.set_accessibility_label(label, cx));
    }
    /// Selects this view's grammar without changing the shared document or history.
    /// Passing None restores plain text. Requires the syntax feature.
    #[cfg(feature = "syntax")]
    pub fn set_language(
        &self,
        language: Option<std::sync::Arc<crate::syntax::SyntaxLanguage>>,
        cx: &mut App,
    ) {
        self.state.update(cx, |state, cx| state.set_language(language, cx));
    }
    /// Selects this view's language and embedded-language registry atomically.
    /// An unknown name leaves the active parser unchanged. Requires syntax.
    #[cfg(feature = "syntax")]
    pub fn set_language_with_registry(
        &self,
        registry: std::sync::Arc<crate::syntax::LanguageRegistry>,
        name: &str,
        cx: &mut App,
    ) -> Result<(), crate::syntax::SyntaxError> {
        self.state.update(cx, |state, cx| state.set_language_with_registry(registry, name, cx))
    }
    /// Updates this view's capture styles without reparsing or changing sibling views.
    pub fn set_syntax_theme(&self, theme: Vec<(String, gpui::HighlightStyle)>, cx: &mut App) {
        self.state.update(cx, |state, cx| state.set_syntax_theme(theme, cx));
    }
    /// Configures trailing empty rows for this view only. Some(0) disables them;
    /// None opts into half a viewport with a three-line minimum.
    pub fn set_scroll_beyond_last_line(&self, rows: Option<usize>, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |state, cx| state.set_scroll_beyond_last_line(rows, window, cx));
    }
    pub fn set_read_only(&self, value: bool, window: &mut Window, cx: &mut App) {
        self.state
            .update(cx, |state, cx| state.set_read_only(value, window, cx));
    }
    pub fn set_disabled(&self, value: bool, window: &mut Window, cx: &mut App) {
        self.state
            .update(cx, |state, cx| state.set_disabled(value, window, cx));
    }
}

pub(super) trait SourceDriver {
    fn snapshot(&self) -> Result<EditorSnapshot, EditorBindingError>;
    fn enqueue_snapshot(&self);
    fn pending_snapshot_remaining(&self) -> bool;
    fn pending_snapshot(&self) -> Option<Result<EditorSnapshot, EditorBindingError>>;
    fn command(
        &self,
        revision: u64,
        command: &EditorSourceCommand,
    ) -> Result<EditorSnapshot, EditorBindingError>;
    fn notify(&self, source: EntityId, cx: &mut App);
}
struct ViewDriver<D: EditorDocumentHost> {
    data: Rc<SessionData<D>>,
    view: D::View,
    pending: RefCell<std::collections::VecDeque<Result<EditorSnapshot, EditorBindingError>>>,
}
impl<D: EditorDocumentHost> Drop for ViewDriver<D> {
    fn drop(&mut self) {
        self.data.releases.borrow_mut().push(self.view);
    }
}
impl<D: EditorDocumentHost> SourceDriver for ViewDriver<D> {
    fn pending_snapshot_remaining(&self) -> bool {
        !self.pending.borrow().is_empty()
    }
    fn enqueue_snapshot(&self) {
        let snapshot = self.snapshot();
        self.pending.borrow_mut().push_back(snapshot);
    }
    fn pending_snapshot(&self) -> Option<Result<EditorSnapshot, EditorBindingError>> {
        self.pending.borrow_mut().pop_front()
    }

    fn snapshot(&self) -> Result<EditorSnapshot, EditorBindingError> {
        self.data.release_closed_views()?;
        self.data
            .document
            .try_borrow()
            .map_err(|error| EditorBindingError {
                operation: "snapshot",
                message: format!("Document is already mutably borrowed: {error}").into(),
            })?
            .source_snapshot(self.view)
            .map_err(|error| EditorBindingError {
                operation: "snapshot",
                message: format!("view={:?}: {error}", self.view).into(),
            })
    }
    fn command(
        &self,
        revision: u64,
        command: &EditorSourceCommand,
    ) -> Result<EditorSnapshot, EditorBindingError> {
        self.data.release_closed_views()?;
        let result = self
            .data
            .document
            .try_borrow_mut()
            .map_err(|error| EditorBindingError {
                operation: "command",
                message: format!("Document is already borrowed: {error}").into(),
            })?
            .source_command(self.view, revision, command)
            .map_err(|error| EditorBindingError {
                operation: "command",
                message: format!("view={:?}, revision={revision}: {error}", self.view).into(),
            });
        self.data.capture_snapshots();
        self.pending.borrow_mut().clear();
        result
    }
    fn notify(&self, source: EntityId, cx: &mut App) {
        self.data.synchronize(Some(source), cx);
    }
}

pub(super) enum EditorBuffer {
    Owned(Document),
    Shared {
        projection: Document,
        snapshot: EditorSnapshot,
        driver: Rc<dyn SourceDriver>,
        dirty: bool,
        failure: Option<EditorBindingError>,
        reported: bool,
    },
}
impl Deref for EditorBuffer {
    type Target = Document;
    fn deref(&self) -> &Document {
        match self {
            Self::Owned(core) => core,
            Self::Shared { projection, .. } => projection,
        }
    }
}
impl EditorBuffer {
    pub(super) fn owned(core: Document) -> Self {
        Self::Owned(core)
    }
    fn shared(driver: Rc<dyn SourceDriver>, snapshot: EditorSnapshot) -> Self {
        Self::Shared {
            projection: Document::read_projection(&snapshot),
            snapshot,
            driver,
            dirty: false,
            failure: None,
            reported: false,
        }
    }
    pub(super) fn standalone(&mut self) -> &mut Document {
        match self {
            Self::Owned(core) => core,
            Self::Shared { .. } => unreachable!(
                "Bound source transactions enter through EditorSession, not legacy EditorState"
            ),
        }
    }
    fn dispatch(&mut self, command: EditorSourceCommand) -> bool {
        let Self::Shared {
            projection,
            snapshot,
            driver,
            dirty,
            failure,
            reported,
        } = self
        else {
            unreachable!("Shared dispatch requires a shared source buffer")
        };
        *dirty = true;
        match driver.command(snapshot.revision(), &command) {
            Ok(next) => {
                *projection = Document::read_projection(&next);
                *snapshot = next;
                *failure = None;
                *reported = false;
                true
            }
            Err(error) => {
                *failure = Some(error);
                *reported = false;
                false
            }
        }
    }
    fn refresh(&mut self) -> bool {
        let Self::Shared {
            projection,
            snapshot,
            driver,
            failure,
            reported,
            ..
        } = self
        else {
            return false;
        };
        match driver
            .pending_snapshot()
            .unwrap_or_else(|| driver.snapshot())
        {
            Ok(next) => {
                let changed = next.revision() != snapshot.revision()
                    || next.selection() != snapshot.selection()
                    || next.marked() != snapshot.marked()
                    || next.can_undo() != snapshot.can_undo()
                    || next.can_redo() != snapshot.can_redo();
                if changed {
                    *projection = Document::read_projection(&next);
                    *snapshot = next;
                }
                changed || driver.pending_snapshot_remaining()
            }
            Err(error) => {
                if failure.as_ref() != Some(&error) {
                    *failure = Some(error);
                    *reported = false;
                }
                false
            }
        }
    }
    fn last_error(&self) -> Option<EditorBindingError> {
        match self {
            Self::Owned(_) => None,
            Self::Shared { failure, .. } => failure.clone(),
        }
    }
    pub(super) fn notify_binding(&mut self, entity: EntityId, cx: &mut Context<EditorState>) {
        if let Self::Shared { driver, dirty, .. } = self {
            if std::mem::take(dirty) {
                driver.notify(entity, cx);
            }
        }
        self.report_failure(cx);
    }
    fn report_failure(&mut self, cx: &mut Context<EditorState>) {
        if let Self::Shared {
            failure, reported, ..
        } = self
        {
            if !*reported && let Some(error) = failure {
                cx.emit(error.clone());
                *reported = true;
            }
        }
    }
    pub(super) fn can_undo(&self) -> bool {
        match self {
            Self::Owned(core) => core.can_undo(),
            Self::Shared { snapshot, .. } => snapshot.can_undo(),
        }
    }
    pub(super) fn can_redo(&self) -> bool {
        match self {
            Self::Owned(core) => core.can_redo(),
            Self::Shared { snapshot, .. } => snapshot.can_redo(),
        }
    }
    pub(super) fn change_since(&self, before_revision: u64) -> EditorCoreChange {
        match self {
            Self::Owned(core) => core.change_since(before_revision),
            Self::Shared {
                projection,
                snapshot,
                ..
            } => EditorCoreChange {
                before_revision,
                snapshot: snapshot.clone(),
                edits: if before_revision == snapshot.revision() {
                    Vec::new()
                } else {
                    projection.last_edits().to_vec()
                },
            },
        }
    }
    pub(super) fn set_selection(&mut self, selection: Selection) {
        if let Self::Owned(core) = self {
            core.set_selection(selection);
        } else {
            self.dispatch(EditorSourceCommand::Select(selection));
        }
    }
    pub(super) fn activate(&mut self) {
        if matches!(self, Self::Shared { .. }) {
            self.dispatch(EditorSourceCommand::Activate);
        }
    }
    pub(super) fn set_scalar_selection(&mut self, selection: Selection) {
        if let Self::Owned(core) = self {
            core.set_scalar_selection(selection);
        } else {
            self.dispatch(EditorSourceCommand::SelectScalar(selection));
        }
    }
    pub(super) fn break_coalescing(&mut self) {
        if let Self::Owned(core) = self {
            core.break_coalescing();
        } else {
            self.dispatch(EditorSourceCommand::BreakCoalescing);
        }
    }
    pub(super) fn commit_composition(&mut self) {
        if let Self::Owned(core) = self {
            core.commit_composition();
        } else {
            self.dispatch(EditorSourceCommand::CommitComposition);
        }
    }
    pub(super) fn replace(&mut self, range: Range<usize>, text: &str) {
        self.replace_with_intent(range, text, EditIntent::Atomic);
    }
    pub(super) fn replace_with_intent(
        &mut self,
        range: Range<usize>,
        text: &str,
        intent: EditIntent,
    ) {
        if let Self::Owned(core) = self {
            core.replace_with_intent(range, text, intent);
        } else {
            self.dispatch(EditorSourceCommand::Replace {
                edit: TextEdit {
                    range,
                    text: text.into(),
                },
                intent,
            });
        }
    }
    pub(super) fn replace_edits<'a>(
        &mut self,
        edits: impl DoubleEndedIterator<Item = (Range<usize>, &'a str)> + Clone,
    ) {
        if let Self::Owned(core) = self {
            core.replace_edits(edits);
        } else {
            self.dispatch(EditorSourceCommand::ReplaceBatch(
                edits
                    .map(|(range, text)| TextEdit {
                        range,
                        text: text.into(),
                    })
                    .collect(),
            ));
        }
    }
    pub(super) fn replace_ranges(&mut self, ranges: &[Range<usize>], text: &str) {
        self.replace_edits(ranges.iter().map(|range| (range.clone(), text)));
    }
    pub(super) fn undo(&mut self) -> bool {
        if let Self::Owned(core) = self {
            core.undo()
        } else {
            let available = self.can_undo();
            self.dispatch(EditorSourceCommand::Undo) && available
        }
    }
    pub(super) fn redo(&mut self) -> bool {
        if let Self::Owned(core) = self {
            core.redo()
        } else {
            let available = self.can_redo();
            self.dispatch(EditorSourceCommand::Redo) && available
        }
    }
    pub(super) fn insert_text_utf16(&mut self, range: Option<Range<usize>>, text: &str) -> usize {
        if let Self::Owned(core) = self {
            core.insert_text_utf16(range, text)
        } else {
            let start = range
                .as_ref()
                .map(|range| self.utf16_to_byte(range.start))
                .or_else(|| self.marked().map(|range| range.start))
                .unwrap_or_else(|| self.selected_bytes().start);
            self.dispatch(EditorSourceCommand::InsertUtf16 {
                range,
                text: text.into(),
            });
            start
        }
    }
    pub(super) fn compose_utf16(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
    ) {
        if let Self::Owned(core) = self {
            core.compose_utf16(range, text, selected);
        } else {
            self.dispatch(EditorSourceCommand::ComposeUtf16 {
                range,
                text: text.into(),
                selected,
            });
        }
    }
}

impl EventEmitter<EditorBindingError> for EditorState {}
impl EditorState {
    pub(super) fn synchronize_binding(&mut self, cx: &mut Context<Self>) {
        loop {
            let revision = self.revision();
            if self.document.refresh() {
                if revision != self.revision() {
                    self.invalidate_provider_results();
                    self.clear_diagnostic_hover(cx);
                    self.annotations.sync_document(&self.document);
                    self.refresh_search();
                    self.ax_text = None;
                    #[cfg(feature = "syntax")]
                    self.schedule_syntax(cx);
                }
                self.layout.borrow_mut().take();
                self.preferred_x = None;
                self.binding_input_changed = true;
                cx.notify();
            } else {
                break;
            }
        }
        self.document.report_failure(cx);
    }
    pub(super) fn flush_binding(&mut self, cx: &mut Context<Self>) {
        self.document.notify_binding(cx.entity_id(), cx);
    }
}

#[cfg(all(test, feature = "syntax-rust", feature = "block-editor"))]
mod syntax_tests {
    use super::*;
    use crate::{block_editor::MarkdownDocument, syntax::LanguageRegistry};
    use gpui::{ParentElement, Render, Styled, TestAppContext, VisualTestContext, div, px};
    use std::sync::Arc;

    const SOURCE: &str = "fn main() { let value = 1; }\n";

    struct SharedSyntax {
        session: EditorSession<MarkdownDocument>,
        views: [BoundEditorState; 2],
    }
    impl Render for SharedSyntax {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().flex().flex_col()
                .child(self.views[0].editor().w(px(600.)).h(px(160.)))
                .child(self.views[1].editor().w(px(600.)).h(px(160.)))
        }
    }
    fn shared_syntax(window: &mut Window, cx: &mut Context<SharedSyntax>) -> SharedSyntax {
        let session = EditorSession::new(MarkdownDocument::new(SOURCE), cx);
        let views = [session.source_editor(window, cx).unwrap(), session.source_editor(window, cx).unwrap()];
        SharedSyntax { session, views }
    }
    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    #[gpui::test]
    fn bound_language_and_theme_are_view_local_without_replacing_document(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(shared_syntax);
        let [first, second] = view.read_with(cx, |view, _| view.views.clone());
        let before = first.snapshot().unwrap();
        let registry = Arc::new(LanguageRegistry::with_rust().unwrap());
        cx.update(|_, cx| {
            first.set_language_with_registry(registry, "rust", cx).unwrap();
            first.set_syntax_theme(vec![("keyword".into(), gpui::HighlightStyle {
                color: Some(gpui::red()), ..Default::default()
            })], cx);
        });
        settle(cx);
        let captures = first.state.read_with(cx, |state, _| {
            assert_eq!(state.syntax_revision(), Some(before.revision()));
            assert_eq!(state.syntax_style("keyword.function").color, Some(gpui::red()));
            let captures = state.syntax.captures(state.revision(), 0..state.text().len());
            assert!(captures.iter().any(|capture| capture.name.starts_with("keyword")));
            captures
        });
        second.state.read_with(cx, |state, _| {
            assert_eq!(state.syntax_revision(), None);
            assert_eq!(state.syntax_style("keyword.function").color, None);
        });
        cx.update(|_, cx| first.set_syntax_theme(vec![("keyword".into(), gpui::HighlightStyle {
            color: Some(gpui::blue()), ..Default::default()
        })], cx));
        settle(cx);
        first.state.read_with(cx, |state, _| {
            assert_eq!(state.syntax_style("keyword.function").color, Some(gpui::blue()));
            assert!(Rc::ptr_eq(&captures, &state.syntax.captures(state.revision(), 0..state.text().len())));
        });
        let after = second.snapshot().unwrap();
        assert_eq!(before.text(), after.text());
        assert_eq!(before.revision(), after.revision());
        assert_eq!(before.selection(), after.selection());
        assert_eq!(before.can_undo(), after.can_undo());
        assert_eq!(before.can_redo(), after.can_redo());
    }

    #[gpui::test]
    fn bound_invalid_language_preserves_parser_and_none_clears_it(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(shared_syntax);
        let first = view.read_with(cx, |view, _| view.views[0].clone());
        let registry = Arc::new(LanguageRegistry::with_rust().unwrap());
        let language = registry.language("rust").unwrap();
        cx.update(|_, cx| first.set_language(Some(language), cx));
        settle(cx);
        let captures = first.state.read_with(cx, |state, _| state.syntax.captures(state.revision(), 0..state.text().len()));
        cx.update(|_, cx| {
            let error = first.set_language_with_registry(registry, "missing-language", cx).unwrap_err();
            assert!(error.to_string().contains("missing-language"));
        });
        first.state.read_with(cx, |state, _| {
            assert!(Rc::ptr_eq(&captures, &state.syntax.captures(state.revision(), 0..state.text().len())));
            assert_eq!(state.syntax_revision(), Some(state.revision()));
        });
        cx.update(|_, cx| first.set_language(None, cx));
        settle(cx);
        first.state.read_with(cx, |state, _| assert_eq!(state.syntax_revision(), None));
        assert_eq!(first.snapshot().unwrap().text().to_string(), SOURCE);
    }

    #[gpui::test]
    fn bound_trailing_space_is_disabled_by_default_and_explicitly_configurable(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(shared_syntax);
        let [first, second] = view.read_with(cx, |view, _| view.views.clone());
        first.state.read_with(cx, |state, _| assert_eq!(state.scroll_beyond_last_line, Some(0)));
        cx.update(|window, cx| first.set_scroll_beyond_last_line(Some(4), window, cx));
        settle(cx);
        first.state.read_with(cx, |state, _| assert_eq!(state.scroll_beyond_last_line, Some(4)));
        second.state.read_with(cx, |state, _| assert_eq!(state.scroll_beyond_last_line, Some(0)));
        cx.update(|window, cx| first.set_scroll_beyond_last_line(None, window, cx));
        settle(cx);
        first.state.read_with(cx, |state, _| assert_eq!(state.scroll_beyond_last_line, None));
        assert_eq!(first.snapshot().unwrap().text().to_string(), SOURCE);
    }

    #[gpui::test]
    fn bound_syntax_tracks_shared_input_and_undo_from_another_view(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(shared_syntax);
        let [first, second] = view.read_with(cx, |view, _| view.views.clone());
        let registry = Arc::new(LanguageRegistry::with_rust().unwrap());
        cx.update(|_, cx| first.set_language_with_registry(registry, "rust", cx).unwrap());
        settle(cx);
        cx.update(|window, cx| window.focus(&second.focus_handle(cx), cx));
        cx.simulate_input("// note");
        settle(cx);
        let edited = first.snapshot().unwrap();
        assert_ne!(edited.text().to_string(), SOURCE);
        first.state.read_with(cx, |state, _| assert_eq!(state.syntax_revision(), Some(edited.revision())));
        cx.update(|window, cx| window.focus(&first.focus_handle(cx), cx));
        cx.simulate_keystrokes(if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" });
        settle(cx);
        assert_eq!(second.snapshot().unwrap().text().to_string(), SOURCE);
        first.state.read_with(cx, |state, _| assert_eq!(state.syntax_revision(), Some(state.revision())));
        view.read_with(cx, |view, _| assert_eq!(view.session.read(|doc| doc.snapshot().text().to_string()).unwrap(), SOURCE));
    }
}
