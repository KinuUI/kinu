use super::*;
use crate::syntax::{LanguageRegistry, SyntaxCapture, SyntaxEdit, SyntaxError, SyntaxLanguage, SyntaxSnapshot};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

#[derive(Default)]
pub(super) struct EditorSyntax {
    language: Option<Arc<SyntaxLanguage>>,
    registry: Option<Arc<LanguageRegistry>>,
    generation: u64,
    snapshot: Option<SyntaxSnapshot>,
    cancellation: Option<Arc<AtomicBool>>,
    task: Option<Task<()>>,
    captures: RefCell<Option<(u64, Range<usize>, Rc<Vec<SyntaxCapture>>)>>,
}
impl Drop for EditorSyntax {
    fn drop(&mut self) { if let Some(cancel) = &self.cancellation { cancel.store(true, Ordering::Relaxed); } }
}
impl EditorSyntax {
    pub(super) fn captures(&self, revision: u64, range: Range<usize>) -> Rc<Vec<SyntaxCapture>> {
        let Some(snapshot) = self.snapshot.as_ref().filter(|snapshot| snapshot.revision() == revision) else {
            return Rc::default();
        };
        if let Some((cached_revision, cached_range, captures)) = &*self.captures.borrow()
            && *cached_revision == revision && cached_range.start <= range.start && cached_range.end >= range.end { return captures.clone(); }
        let captures = Rc::new(snapshot.captures(range.clone()));
        *self.captures.borrow_mut() = Some((revision, range, captures.clone()));
        captures
    }

}
impl EditorState {
    /// Selects a compiled grammar. None restores plain text without reparsing.
    /// Embedded languages are resolved only within this grammar; use a registry
    /// when the source includes other registered languages.
    pub fn set_language(&mut self, language: Option<Arc<SyntaxLanguage>>, cx: &mut Context<Self>) {
        self.set_syntax_configuration(language, None, cx);
    }
    /// Selects a registered language and its embedded-language registry atomically.
    /// An unknown name leaves the active language, parsed source and job unchanged.
    pub fn set_language_with_registry(&mut self, registry: Arc<LanguageRegistry>, name: &str, cx: &mut Context<Self>) -> Result<(), SyntaxError> {
        let language = registry.language(name)?;
        self.set_syntax_configuration(Some(language), Some(registry), cx);
        Ok(())
    }
    fn set_syntax_configuration(&mut self, language: Option<Arc<SyntaxLanguage>>, registry: Option<Arc<LanguageRegistry>>, cx: &mut Context<Self>) {
        let same_language = match (&self.syntax.language, &language) {
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            (None, None) => true, _ => false,
        };
        let same_registry = match (&self.syntax.registry, &registry) {
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            (None, None) => true, _ => false,
        };
        if same_language && same_registry { return; }
        self.set_provider_language(language.as_ref().map_or("", |language| language.name()), cx);
        self.syntax.language = language;
        self.syntax.registry = registry;
        self.syntax.generation += 1;
        self.syntax.snapshot = None;
        self.set_fold_ranges(Vec::new(), cx);
        self.syntax.captures.borrow_mut().take();
        self.schedule_syntax(cx);
        cx.notify();
    }
    pub fn syntax_revision(&self) -> Option<u64> { self.syntax.snapshot.as_ref().map(SyntaxSnapshot::revision) }
    pub(super) fn schedule_syntax(&mut self, cx: &mut Context<Self>) {
        if let Some(previous) = self.syntax.cancellation.take() { previous.store(true, Ordering::Relaxed); }
        self.syntax.task = None;
        let Some(language) = self.syntax.language.clone() else { return; };
        let revision = self.revision();
        let generation = self.syntax.generation;
        let registry = self.syntax.registry.clone();
        let text = self.text().clone();
        let previous = self.syntax.snapshot.clone();
        let edit = match self.document.last_edit() {
            Some(document::DocumentEdit::Change { before_revision, old_range, new_range,
                start_row, old_end_row, new_end_row, start_column, old_end_column, new_end_column, .. }) => Some(SyntaxEdit {
                    before_revision: *before_revision, old_bytes: old_range.clone(), new_bytes: new_range.clone(),
                    start: (*start_row, *start_column), old_end: (*old_end_row, *old_end_column), new_end: (*new_end_row, *new_end_column),
                }),
            _ => None,
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        self.syntax.cancellation = Some(cancelled.clone());
        let worker_language = language.clone();
        let work = cx.background_executor().spawn(async move {
            match registry {
                Some(registry) => SyntaxSnapshot::parse_with_registry(&registry, worker_language, text, revision, previous.as_ref(), edit.as_ref(), &cancelled),
                None => SyntaxSnapshot::parse(worker_language, text, revision, previous.as_ref(), edit.as_ref(), &cancelled),
            }
        });
        self.syntax.task = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |state, cx| {
                if state.syntax.generation != generation || state.revision() != revision || !state.syntax.language.as_ref().is_some_and(|active| Arc::ptr_eq(active, &language)) { return; }
                match result {
                    Ok(snapshot) => {
                        let folds = snapshot.fold_ranges().into_iter().map(|range| EditorFoldRange {
                            start_line: *range.start(), end_line: *range.end(),
                        }).collect();
                        state.set_fold_ranges(folds, cx);
                        state.syntax.snapshot = Some(snapshot);
                        state.syntax.captures.borrow_mut().take();
                        cx.notify();
                    }
                    Err(SyntaxError::Cancelled) => {},
                    Err(error) => cx.emit(EditorEvent::AnalysisFailed { revision, message: error.to_string().into() }),
                }
            });
        }));
    }
}
