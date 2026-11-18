use super::*;
pub use lsp_types as protocol;
use lsp_types::{CompletionContext, CompletionItem, CompletionResponse, CompletionTextEdit, CompletionTriggerKind, Hover, InsertTextFormat, LocationLink, Position};

/// A persistent snapshot sent to application-owned language services. Offsets
/// are UTF-8 bytes; LSP Positions and TextEdits use UTF-16 columns.
#[derive(Clone, Debug)]
pub struct EditorProviderRequest {
    pub text: Rope,
    pub revision: u64,
    pub offset: usize,
    pub language: SharedString,
    pub position: Position,
    pub uri: Option<lsp_types::Uri>,
}

pub trait EditorCompletionProvider {
    fn completions(&self, request: &EditorProviderRequest, trigger: CompletionContext, window: &mut Window, cx: &mut App) -> Task<gpui::Result<CompletionResponse>>;
    fn is_completion_trigger(&self, offset: usize, inserted: &str, cx: &App) -> bool;
}
pub trait EditorHoverProvider {
    fn hover(&self, request: &EditorProviderRequest, window: &mut Window, cx: &mut App) -> Task<gpui::Result<Option<Hover>>>;
}
pub trait EditorDefinitionProvider {
    fn definitions(&self, request: &EditorProviderRequest, window: &mut Window, cx: &mut App) -> Task<gpui::Result<Vec<LocationLink>>>;
}

#[derive(Clone, Default)]
pub struct EditorLanguageProviders {
    pub completion: Option<Rc<dyn EditorCompletionProvider>>,
    pub hover: Option<Rc<dyn EditorHoverProvider>>,
    pub definition: Option<Rc<dyn EditorDefinitionProvider>>,
    pub code_actions: Vec<Rc<dyn EditorCodeActionProvider>>,
    pub semantic_tokens: Option<Rc<dyn EditorSemanticTokensProvider>>,
    pub document_colors: Option<Rc<dyn EditorDocumentColorsProvider>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditorProviderEvent {
    Definitions(Vec<LocationLink>),
    Command(lsp_types::Command),
    WorkspaceAction(lsp_types::CodeAction),
    Failure(EditorProviderFailure),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorProviderFailure {
    pub operation: &'static str,
    pub revision: u64,
    pub language: SharedString,
    pub offset: usize,
    pub message: String,
}

/// Native completion facts supplied to presentation slots. The Editor owns
/// navigation, acceptance, edit ranges, and provider request lifetime.
#[derive(Clone, Debug)]
pub struct EditorCompletionState {
    pub items: Rc<Vec<CompletionItem>>,
    pub selected: usize,
    pub request: EditorProviderRequest,
    pub replacement_range: Range<usize>,
}
#[derive(Clone, Debug)]
pub struct EditorHoverState {
    pub hover: Hover,
    pub range: Range<usize>,
    pub request: EditorProviderRequest,
}

#[derive(Default)]
struct RequestChannel {
    serial: u64,
    task: Option<Task<()>>,
}
impl RequestChannel {
    fn cancel(&mut self) { self.serial += 1; self.task = None; }
}
#[derive(Clone)]
struct RequestGuard {
    generation: u64,
    serial: u64,
    request: EditorProviderRequest,
}
#[derive(Default)]
pub(super) struct EditorProviders {
    config: EditorLanguageProviders,
    language: SharedString,
    generation: u64,
    completion: RequestChannel,
    hover: RequestChannel,
    definition: RequestChannel,
    code_action: RequestChannel,
    semantic: RequestChannel,
    colors: RequestChannel,
    document_uri: Option<lsp_types::Uri>,
    code_action_state: Option<EditorCodeActionState>,
    analysis_epoch: Option<(u64, u64)>,
    semantic_tokens: Vec<EditorSemanticToken>,
    semantic_prefix_max_end: Vec<usize>,
    color_prefix_max_end: Vec<usize>,
    document_colors: Vec<EditorDocumentColor>,
    menu_list: RefCell<Option<ProviderMenuList>>,
    completion_state: Option<EditorCompletionState>,
    hover_state: Option<EditorHoverState>,
    hover_offset: Option<usize>,
    failure: Option<EditorProviderFailure>,
}
impl EditorProviders {
    fn invalidate(&mut self) {
        self.completion.cancel(); self.hover.cancel(); self.definition.cancel();
        self.code_action.cancel(); self.semantic.cancel(); self.colors.cancel();
        self.code_action_state = None; self.analysis_epoch = None;
        self.semantic_tokens.clear(); self.document_colors.clear();
        self.semantic_prefix_max_end.clear(); self.color_prefix_max_end.clear();
        self.completion_state = None; self.hover_state = None; self.hover_offset = None;
    }
    fn accepts(&self, guard: &RequestGuard, serial: u64, revision: u64) -> bool {
        self.generation == guard.generation && serial == guard.serial
            && self.language == guard.request.language && revision == guard.request.revision
    }
}
fn same_provider<T: ?Sized>(left: &Option<Rc<T>>, right: &Option<Rc<T>>) -> bool {
    match (left, right) { (Some(left), Some(right)) => Rc::ptr_eq(left, right), (None, None) => true, _ => false }
}
fn invalid_edit(message: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, message.into())
}
fn position_to_byte(text: &Rope, position: Position) -> gpui::Result<usize> {
    let row = position.line as usize;
    if row >= text.len_lines(LineType::LF) { return Err(invalid_edit(format!("LSP position {position:?} exceeds document rows")).into()); }
    let start = text.line_to_byte_idx(row, LineType::LF);
    let mut end = if row + 1 < text.len_lines(LineType::LF) { text.line_to_byte_idx(row + 1, LineType::LF) } else { text.len() };
    if end > start && text.byte(end - 1) == b'\n' {
        end -= 1;
        if end > start && text.byte(end - 1) == b'\r' { end -= 1; }
    }
    let line = text.slice(start..end);
    let utf16 = position.character as usize;
    if utf16 > line.len_utf16() { return Err(invalid_edit(format!("LSP position {position:?} exceeds line UTF-16 length {}", line.len_utf16())).into()); }
    let byte = line.utf16_to_byte_idx(utf16);
    if line.byte_to_utf16_idx(byte) != utf16 { return Err(invalid_edit(format!("LSP position {position:?} splits a surrogate pair")).into()); }
    Ok(start + byte)
}
fn range_to_bytes(text: &Rope, range: lsp_types::Range) -> gpui::Result<Range<usize>> {
    let start = position_to_byte(text, range.start)?;
    let end = position_to_byte(text, range.end)?;
    if start > end { return Err(invalid_edit(format!("Reversed LSP edit range {range:?}")).into()); }
    Ok(start..end)
}

impl EditorState {
    pub fn set_language_providers(&mut self, language: impl Into<SharedString>, providers: EditorLanguageProviders, cx: &mut Context<Self>) {
        let language = language.into();
        if self.providers.language == language
            && same_provider(&self.providers.config.completion, &providers.completion)
            && same_provider(&self.providers.config.hover, &providers.hover)
            && same_provider(&self.providers.config.definition, &providers.definition)
            && same_provider(&self.providers.config.semantic_tokens, &providers.semantic_tokens)
            && same_provider(&self.providers.config.document_colors, &providers.document_colors)
            && self.providers.config.code_actions.len() == providers.code_actions.len()
            && self.providers.config.code_actions.iter().zip(&providers.code_actions).all(|(left, right)| Rc::ptr_eq(left, right)) { return; }
        self.providers.config = providers;
        self.providers.language = language;
        self.providers.generation += 1;
        self.providers.invalidate();
        self.providers.failure = None;
        cx.notify();
    }
    pub fn set_provider_language(&mut self, language: impl Into<SharedString>, cx: &mut Context<Self>) {
        let language = language.into();
        if self.providers.language == language { return; }
        self.providers.language = language;
        self.providers.generation += 1;
        self.providers.invalidate();
        cx.notify();
    }
    pub fn completion_state(&self) -> Option<&EditorCompletionState> { self.providers.completion_state.as_ref() }
    pub fn hover_state(&self) -> Option<&EditorHoverState> { self.providers.hover_state.as_ref() }
    pub fn provider_failure(&self) -> Option<&EditorProviderFailure> { self.providers.failure.as_ref() }
    fn provider_request(&self, offset: usize) -> EditorProviderRequest {
        let text = self.text().clone();
        let offset = text.char_to_byte_idx(text.byte_to_char_idx(offset.min(text.len())));
        let row = text.byte_to_line_idx(offset, LineType::LF);
        let start = text.line_to_byte_idx(row, LineType::LF);
        EditorProviderRequest { uri: self.providers.document_uri.clone(),
            position: Position::new(row as u32, text.slice(start..offset).len_utf16() as u32),
            text, revision: self.revision(), offset, language: self.providers.language.clone(),
        }
    }
    fn provider_failure_at(&mut self, operation: &'static str, request: &EditorProviderRequest, error: impl std::fmt::Display, cx: &mut Context<Self>) {
        let failure = EditorProviderFailure { operation, revision: request.revision, language: request.language.clone(), offset: request.offset, message: error.to_string() };
        self.providers.failure = Some(failure.clone());
        cx.emit(EditorEvent::Provider(EditorProviderEvent::Failure(failure)));
        cx.notify();
    }
    pub(super) fn invalidate_provider_results(&mut self) {
        self.providers.invalidate();
    }
    pub(super) fn provider_selection_changed(&mut self) {
        self.providers.definition.cancel();
        if self.providers.code_action_state.as_ref().is_some_and(|menu| menu.request.offset != self.document.selection().head) {
            self.providers.code_action.cancel(); self.providers.code_action_state = None;
        }
        if self.providers.completion_state.as_ref().is_some_and(|menu| menu.request.offset != self.document.selection().head) {
            self.providers.completion.cancel();
            self.providers.completion_state = None;
        }
    }
    pub(super) fn dismiss_provider_if_open(&mut self, cx: &mut Context<Self>) -> bool {
        if self.providers.completion_state.is_none() && self.providers.hover_state.is_none() && self.providers.code_action_state.is_none() { return false; }
        self.dismiss_provider_overlay(cx);
        true
    }
    pub fn dismiss_provider_overlay(&mut self, cx: &mut Context<Self>) {
        self.providers.completion.cancel(); self.providers.hover.cancel(); self.providers.code_action.cancel();
        self.providers.code_action_state = None;
        self.providers.completion_state = None; self.providers.hover_state = None;
        self.providers.hover_offset = None;
        cx.notify();
    }
    pub fn request_completion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let offset = self.document.selection().head;
        let start = self.document.word_start(offset);
        self.completion_request(CompletionContext { trigger_kind: CompletionTriggerKind::INVOKED, trigger_character: None }, start..offset, window, cx);
    }
    pub(super) fn provider_text_inserted(&mut self, start: usize, inserted: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() || self.document.marked().is_some() { return; }
        let Some(provider) = self.providers.config.completion.clone() else { return; };
        if provider.is_completion_trigger(start, inserted, cx) {
            self.completion_request(CompletionContext { trigger_kind: CompletionTriggerKind::TRIGGER_CHARACTER, trigger_character: Some(inserted.into()) }, start..self.document.selection().head, window, cx);
        }
    }
    fn completion_request(&mut self, trigger: CompletionContext, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() || self.document.marked().is_some() { return; }
        let Some(provider) = self.providers.config.completion.clone() else { return; };
        self.providers.completion.cancel();
        self.providers.code_action.cancel(); self.providers.code_action_state = None;
        let request = self.provider_request(self.document.selection().head);
        let guard = RequestGuard { generation: self.providers.generation, serial: self.providers.completion.serial, request: request.clone() };
        let response = provider.completions(&request, trigger, window, cx);
        self.providers.completion.task = Some(cx.spawn_in(window, async move |entity, cx| {
            let result = response.await;
            // A released editor has no destination for a result.
            let _ = entity.update_in(cx, |state, window, cx| {
                if !state.providers.accepts(&guard, state.providers.completion.serial, state.revision())
                    || state.document.selection().head != guard.request.offset || !state.editable()
                    || state.document.marked().is_some() || !state.focus.is_focused(window) {
                    return;
                }
                match result {
                    Ok(response) => {
                        let items = match response { CompletionResponse::Array(items) => items, CompletionResponse::List(list) => list.items };
                        state.providers.completion_state = (!items.is_empty()).then(|| EditorCompletionState { items: Rc::new(items), selected: 0, request: guard.request.clone(), replacement_range: range });
                        state.providers.failure = None;
                        cx.notify();
                    }
                    Err(error) => state.provider_failure_at("completion", &guard.request, error, cx),
                }
            });
        }));
    }
    pub fn select_completion(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        let Some(menu) = &mut self.providers.completion_state else { return false; };
        if index >= menu.items.len() { return false; }
        if menu.selected == index { return true; }
        menu.selected = index; cx.notify(); true
    }
    pub fn accept_completion(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::Result<bool> {
        self.synchronize_binding(cx);
        if !self.editable() || self.document.marked().is_some() { return Ok(false); }
        let Some(menu) = self.providers.completion_state.clone() else { return Ok(false); };
        if menu.request.revision != self.revision() || menu.request.language != self.providers.language
            || menu.request.offset != self.document.selection().head { return Ok(false); }
        let Some(item) = menu.items.get(menu.selected) else { return Ok(false); };
        if item.insert_text_format == Some(InsertTextFormat::SNIPPET) {
            return Err(invalid_edit("Completion snippets require a snippet provider; raw snippet syntax was not inserted").into());
        }
        let (range, text) = match &item.text_edit {
            Some(CompletionTextEdit::Edit(edit)) => (range_to_bytes(self.text(), edit.range)?, edit.new_text.clone()),
            Some(CompletionTextEdit::InsertAndReplace(edit)) => (range_to_bytes(self.text(), edit.replace)?, edit.new_text.clone()),
            None => match &item.insert_text {
                Some(text) => (menu.replacement_range.end..menu.replacement_range.end, text.clone()),
                None => (menu.replacement_range.clone(), item.label.clone()),
            },
        };
        let mut edits = vec![(range.clone(), text.clone())];
        for edit in item.additional_text_edits.iter().flatten() {
            edits.push((range_to_bytes(self.text(), edit.range)?, edit.new_text.clone()));
        }
        edits.sort_by_key(|(range, _)| (range.start, range.end));
        validate_language_edit_ranges(edits.iter().map(|(range, _)| range.clone()), "completion")?;
        let shift: isize = edits.iter().filter(|(other, _)| other.end <= range.start && other.start != range.start)
            .map(|(other, text)| text.len() as isize - other.len() as isize).sum();
        let caret = (range.start as isize + shift) as usize + text.len();
        let revision = self.revision();
        self.document.replace_edits(edits.iter().map(|(range, text)| (range.clone(), text.as_str())));
        self.document.set_scalar_selection(Selection { anchor: caret, head: caret });
        self.providers.completion_state = None;
        self.changed(revision, window, cx);
        self.focus.focus(window, cx);
        if let Some(command) = &item.command { cx.emit(EditorEvent::Provider(EditorProviderEvent::Command(command.clone()))); }
        Ok(true)
    }
    pub fn request_hover_at(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.document.marked().is_some() || self.selecting { return; }
        let Some(provider) = self.providers.config.hover.clone() else { return; };
        let request = self.provider_request(offset);
        if self.providers.hover_offset == Some(request.offset) { return; }
        self.providers.hover.cancel();
        self.providers.hover_offset = Some(request.offset);
        let guard = RequestGuard { generation: self.providers.generation, serial: self.providers.hover.serial, request: request.clone() };
        let response = provider.hover(&request, window, cx);
        self.providers.hover.task = Some(cx.spawn_in(window, async move |entity, cx| {
            let result = response.await;
            let _ = entity.update(cx, |state, cx| {
                if !state.providers.accepts(&guard, state.providers.hover.serial, state.revision())
                    || state.providers.hover_offset != Some(guard.request.offset) || state.disabled
                    || state.document.marked().is_some() { return; }
                match result {
                    Ok(Some(hover)) => {
                        let range = match hover.range { Some(range) => range_to_bytes(state.text(), range), None => Ok(state.document.word_start(guard.request.offset)..state.document.word_end(guard.request.offset)) };
                        match range {
                            Ok(range) => { state.providers.hover_state = Some(EditorHoverState { hover, range, request: guard.request.clone() }); cx.notify(); }
                            Err(error) => state.provider_failure_at("hover range", &guard.request, error, cx),
                        }
                    }
                    Ok(None) => { state.providers.hover_state = None; cx.notify(); }
                    Err(error) => state.provider_failure_at("hover", &guard.request, error, cx),
                }
            });
        }));
    }
    pub fn request_definition_at(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.document.marked().is_some() { return; }
        let Some(provider) = self.providers.config.definition.clone() else { return; };
        self.providers.definition.cancel();
        let request = self.provider_request(offset);
        let guard = RequestGuard { generation: self.providers.generation, serial: self.providers.definition.serial, request: request.clone() };
        let response = provider.definitions(&request, window, cx);
        self.providers.definition.task = Some(cx.spawn_in(window, async move |entity, cx| {
            let result = response.await;
            let _ = entity.update(cx, |state, cx| {
                if !state.providers.accepts(&guard, state.providers.definition.serial, state.revision()) || state.disabled || state.document.marked().is_some() { return; }
                match result {
                    Ok(locations) => { cx.emit(EditorEvent::Provider(EditorProviderEvent::Definitions(locations))); }
                    Err(error) => state.provider_failure_at("definition", &guard.request, error, cx),
                }
            });
        }));
    }
    pub(super) fn provider_pointer_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let offset = self.layout.borrow().as_ref().and_then(|layout| {
            let position = layout.geometry.to_element(event.position)?;
            if !layout.viewport.contains(&position) || layout.gutter_bounds.contains(&position) { return None; }
            layout.byte_offset_for_position(event.position)
        });
        if let Some(offset) = offset { self.request_hover_at(offset, window, cx); }
        else if self.providers.hover_offset.is_some() || self.providers.hover_state.is_some() {
            self.providers.hover.cancel(); self.providers.hover_state = None; self.providers.hover_offset = None; cx.notify();
        }
    }
    pub(super) fn provider_pointer_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let primary = if cfg!(target_os = "macos") { event.modifiers.platform } else { event.modifiers.control };
        if event.button != MouseButton::Left || !primary || self.providers.config.definition.is_none() { return false; }
        let offset = self.layout.borrow().as_ref().and_then(|layout| layout.byte_offset_for_position(event.position));
        let Some(offset) = offset else { return false; };
        self.request_definition_at(offset, window, cx); true
    }
    pub(super) fn provider_command(&mut self, action: &InputCommand, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(menu) = &mut self.providers.code_action_state {
            match action.command {
                TextCommand::MoveVertical { direction, modifiers } if modifiers == gpui::Modifiers::default() => {
                    let count = menu.items.len();
                    menu.selected = if direction == TextDirection::Previous { (menu.selected + count - 1) % count } else { (menu.selected + 1) % count };
                    cx.notify(); return true;
                }
                TextCommand::Submit { .. } => { self.accept_provider_item(window, cx); return true; }
                TextCommand::Cancel { .. } => { self.dismiss_provider_overlay(cx); return true; }
                _ => return false,
            }
        }
        if self.providers.completion_state.is_none() { return false; }
        match action.command {
            TextCommand::MoveVertical { direction, modifiers } if modifiers == gpui::Modifiers::default() => {
                let menu = self.providers.completion_state.as_mut().expect("Open completion menu");
                menu.selected = if direction == TextDirection::Previous { (menu.selected + menu.items.len() - 1) % menu.items.len() } else { (menu.selected + 1) % menu.items.len() };
                cx.notify(); true
            }
            TextCommand::Submit { .. } => self.accept_completion_if_open(window, cx),
            TextCommand::Cancel { .. } => { self.dismiss_provider_overlay(cx); true }
            _ => false,
        }
    }
    pub(super) fn accept_completion_if_open(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(menu) = self.providers.completion_state.as_ref() else { return false; };
        let request = menu.request.clone();
        if let Err(error) = self.accept_completion(window, cx) { self.provider_failure_at("completion edit", &request, error, cx); }
        true
    }
    pub(super) fn on_provider_action(&mut self, action: &actions::EditorProviderAction, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || !self.focus.is_focused(window) { cx.propagate(); return; }
        if self.document.marked().is_some() { cx.stop_propagation(); return; }
        match action {
            actions::EditorProviderAction::CodeActions => self.request_code_actions(window, cx),
            actions::EditorProviderAction::CodeActionAccept => {
                let index = self.providers.code_action_state.as_ref().map(|state| state.selected);
                if let Some(index) = index {
                    if let Err(error) = self.perform_code_action(index, window, cx) {
                        let request = self.provider_request(self.document.selection().head);
                        self.provider_failure_at("code action edit", &request, error, cx);
                    }
                }
            }
            actions::EditorProviderAction::Completion => self.request_completion(window, cx),
            actions::EditorProviderAction::Definition => self.request_definition_at(self.document.selection().head, window, cx),
            actions::EditorProviderAction::Hover => self.request_hover_at(self.document.selection().head, window, cx),
            actions::EditorProviderAction::Dismiss => {
                if self.providers.completion_state.is_none() && self.providers.hover_state.is_none() && self.providers.code_action_state.is_none() { cx.propagate(); return; }
                self.dismiss_provider_overlay(cx);
            }
        }
        cx.stop_propagation();
    }
}

/// Presentation of a native completion row. Interaction remains in EditorState.
pub(super) type EditorCompletionContent = Rc<dyn Fn(&lsp_types::CompletionItem, bool, &Window, &App) -> gpui::Div>;
pub(super) type EditorHoverContent = Rc<dyn Fn(&lsp_types::Hover, &Window, &App) -> gpui::Div>;
pub(super) type EditorCodeActionContent = Rc<dyn Fn(&EditorCodeActionItem, bool, &Window, &App) -> gpui::Div>;
pub(super) type EditorCompletionStyle = Rc<dyn Fn(&Window, &App) -> StyleRefinement>;

impl EditorState {
    pub(super) fn completion_popup(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        use crate::popup::{PopupHandle, PopupVisibility, PopupExit, PopupModality, PopupFocusOptions,
            PopupFocusPolicy, PopupFocusTarget, PopupPositionOptions, PopupSide, PopupAlign, PopupAxisCollision};
        use crate::scroll_area::ScrollViewport;
        let popup = PopupHandle::for_element(("editor-completion", cx.entity_id()).into(), window, cx);
        let menu = self.code_action_state().cloned().map(ProviderMenu::CodeAction)
            .or_else(|| self.completion_state().cloned().map(ProviderMenu::Completion));
        let anchor = menu.as_ref().and_then(|menu| self.layout.borrow().as_ref()
            .and_then(|layout| { let offset = menu.request().offset; layout.bounds_for_byte_range(offset..offset) }));
        let open = menu.is_some() && anchor.is_some() && !self.disabled && !self.read_only;
        let owner = cx.entity().downgrade();
        popup.synchronize_with_focus(if open { PopupVisibility::Visible } else { PopupVisibility::Hidden },
            PopupExit::Immediate, PopupModality::NonModal,
            PopupFocusOptions { policy: PopupFocusPolicy::Editable, initial: PopupFocusTarget::None, final_target: PopupFocusTarget::None },
            self.focus.clone(), Rc::new(move |_, _, cx| {
                if let Some(owner) = owner.upgrade() { owner.update(cx, |state, cx| state.dismiss_provider_overlay(cx)); }
            }), None, window, cx);
        let menu = menu.filter(|_| open)?;
        popup.set_window_anchor(anchor.expect("Visible provider menu has an editor text anchor"));
        let presentation = window.element_context::<EditorPresentation>().cloned();
        let mut surface = div().id(("editor-completion-surface", cx.entity_id())).role(Role::ListBox)
            .accessibility_id(self.ax_provider_list_id.clone())
            .flex().flex_col().min_h_0().min_w(px(120.));
        let style = presentation.as_ref().and_then(|presentation| match &menu {
            ProviderMenu::CodeAction(_) => presentation.code_action_style.clone(),
            ProviderMenu::Completion(_) => presentation.completion_style.clone(),
        });
        if let Some(style) = style { surface.style().refine(&style(window, cx)); }
        let owner = cx.entity().downgrade();
        let contents = menu.clone();
        let appearance = presentation.clone();
        let input_id = self.ax_id.clone();
        let list_id = self.ax_provider_list_id.clone();
        let render = Rc::new(move |index: usize, window: &mut Window, cx: &mut App| {
            let (label, selected, disabled, contents) = match &contents {
                ProviderMenu::Completion(state) => {
                    let item = &state.items[index];
                    let selected = state.selected == index;
                    let render = appearance.as_ref().and_then(|appearance| appearance.completion_content.as_ref());
                    let contents = render.map_or_else(|| div().child(item.label.clone()), |render| render(item, selected, window, cx));
                    (item.label.clone(), selected, false, contents)
                }
                ProviderMenu::CodeAction(state) => {
                    let item = &state.items[index];
                    let selected = state.selected == index;
                    let render = appearance.as_ref().and_then(|appearance| appearance.code_action_content.as_ref());
                    let contents = render.map_or_else(|| div().child(item.action.title.clone()), |render| render(item, selected, window, cx));
                    (item.action.title.clone(), selected, item.action.disabled.is_some(), contents)
                }
            };
            let hover_owner = owner.clone();
            let click_owner = owner.clone();
            let mut row = div().id(("editor-completion-row", index))
                .accessibility_id(format!("{list_id}-item-{index}"))
                .w_full().flex_none().role(Role::ListBoxOption)
                .aria_selected(selected).aria_disabled(disabled).aria_label(label).child(contents)
                .on_mouse_down(MouseButton::Left, |_, window, cx| { window.prevent_default(); cx.stop_propagation(); })
                .on_hover(move |hovered, _, cx| {
                    if *hovered && !disabled { if let Some(owner) = hover_owner.upgrade() { owner.update(cx, |state, cx| state.select_provider_item(index, cx)); } }
                })
                .on_click(move |_, window, cx| {
                    if !disabled { if let Some(owner) = click_owner.upgrade() { owner.update(cx, |state, cx| {
                        state.select_provider_item(index, cx); state.accept_provider_item(window, cx);
                    }); } }
                    cx.stop_propagation();
                });
            if selected { row = row.aria_active_descendant_for(input_id.clone()); }
            row
        });
        let text_style = window.text_style();
        let needs_list = self.providers.menu_list.borrow().as_ref().is_none_or(|cache| {
            !cache.menu.same_items(&menu)
        });
        let reveal = needs_list || self.providers.menu_list.borrow().as_ref()
            .is_some_and(|cache| cache.menu.selected() != menu.selected());
        let generation = self.providers.menu_list.borrow().as_ref().map_or(0, |cache| cache.generation + u64::from(needs_list));
        let list = if needs_list {
            let mut probe = render(0, window, cx).into_any_element();
            let size = probe.layout_as_root(gpui::size(gpui::AvailableSpace::MinContent, gpui::AvailableSpace::MinContent), window, cx);
            let list = gpui::ListState::new(menu.len(), gpui::ListAlignment::Top, px(0.)).with_uniform_item_height(size.height);
            *self.providers.menu_list.borrow_mut() = Some(ProviderMenuList { menu: menu.clone(), generation, text_style: text_style.clone(), list: list.clone() });
            list
        } else {
            let mut cache = self.providers.menu_list.borrow_mut();
            let cache = cache.as_mut().expect("Retained provider list");
            if cache.text_style != text_style {
                // GPUI owns font-metric remeasurement and scroll anchoring.
                // A presentation closure's identity does not change the item set.
                cache.list.remeasure();
                cache.text_style = text_style;
            }
            cache.list.clone()
        };
        let selected = menu.selected();
        if reveal { list.scroll_to_reveal_item(selected); }
        if let Some(cache) = self.providers.menu_list.borrow_mut().as_mut() { cache.menu = menu.clone(); }
        let viewport_id: gpui::ElementId = ("editor-completion-viewport", cx.entity_id()).into();
        let viewport = ScrollViewport::for_list((viewport_id, format!("list-{generation}")).into(), list.clone(), window, cx);
        // Heights are estimates only; GPUI replaces each hint with its actual
        // visible-row measurement. No offscreen content Div is constructed.
        let maximum = match menu { ProviderMenu::Completion(_) => px(240.), ProviderMenu::CodeAction(_) => px(480.) };
        let rows = gpui::list(list, move |index, window, cx| render(index, window, cx).into_any_element())
            .with_sizing_behavior(gpui::ListSizingBehavior::Infer).w_full().min_h_0().max_h(maximum);
        surface = popup.decorate_passive_popup(surface.child(viewport.presentation(rows)));
        Some(popup.positioned(PopupPositionOptions {
            min_anchor_width: None, side: PopupSide::Bottom, align: PopupAlign::Start,
            side_offset: px(0.), align_offset: px(0.), collision_padding: gpui::Edges::all(px(0.)),
            side_collision: PopupAxisCollision::Flip, align_collision: PopupAxisCollision::Shift,
        }, surface).into_any_element())
    }
}

impl EditorState {
    pub(super) fn clear_provider_hover(&mut self) {
        self.providers.hover.cancel();
        self.providers.hover_offset = None;
        self.providers.hover_state = None;
    }
}

/// Application language service for source actions. The Editor applies local
/// text changes; application workspace operations are emitted as events.
pub trait EditorCodeActionProvider {
    fn id(&self) -> SharedString;
    fn code_actions(&self, request: &EditorProviderRequest, range: Range<usize>, window: &mut Window, cx: &mut App) -> Task<gpui::Result<Vec<lsp_types::CodeAction>>>;
    fn resolve_code_action(&self, request: &EditorProviderRequest, action: &lsp_types::CodeAction, window: &mut Window, cx: &mut App) -> Task<gpui::Result<lsp_types::CodeAction>>;
}
pub trait EditorSemanticTokensProvider {
    fn legend(&self) -> lsp_types::SemanticTokensLegend;
    fn semantic_tokens(&self, request: &EditorProviderRequest, range: Range<usize>, window: &mut Window, cx: &mut App) -> Task<gpui::Result<lsp_types::SemanticTokens>>;
}
pub trait EditorDocumentColorsProvider {
    fn document_colors(&self, request: &EditorProviderRequest, window: &mut Window, cx: &mut App) -> Task<gpui::Result<Vec<lsp_types::ColorInformation>>>;
}
#[derive(Clone, Debug)]
pub struct EditorCodeActionItem { pub provider: SharedString, pub action: lsp_types::CodeAction }
#[derive(Clone, Debug)]
pub struct EditorCodeActionState { pub items: Rc<Vec<EditorCodeActionItem>>, pub selected: usize, pub request: EditorProviderRequest }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorSemanticToken { pub range: Range<usize>, pub name: SharedString, pub modifiers: u32 }
#[derive(Clone, Debug, PartialEq)]
pub struct EditorDocumentColor { pub range: Range<usize>, pub color: lsp_types::Color }

fn decode_semantic_response(text: &Rope, tokens: lsp_types::SemanticTokens, legend: &lsp_types::SemanticTokensLegend) -> gpui::Result<Vec<EditorSemanticToken>> {
    let mut line = 0_u32;
    let mut column = 0_u32;
    let mut result = Vec::with_capacity(tokens.data.len());
    for token in tokens.data {
        line = line.checked_add(token.delta_line).ok_or_else(|| invalid_edit("Semantic token line overflow"))?;
        column = if token.delta_line == 0 { column.checked_add(token.delta_start).ok_or_else(|| invalid_edit("Semantic token column overflow"))? } else { token.delta_start };
        let end = column.checked_add(token.length).ok_or_else(|| invalid_edit("Semantic token length overflow"))?;
        let name = legend.token_types.get(token.token_type as usize).ok_or_else(|| invalid_edit(format!("Semantic token type {} exceeds legend length {}", token.token_type, legend.token_types.len())))?;
        let range = range_to_bytes(text, lsp_types::Range::new(Position::new(line, column), Position::new(line, end)))?;
        if !range.is_empty() { result.push(EditorSemanticToken { range, name: name.as_str().to_owned().into(), modifiers: token.token_modifiers_bitset }); }
    }
    Ok(result)
}
fn decode_document_colors(text: &Rope, colors: Vec<lsp_types::ColorInformation>) -> gpui::Result<Vec<EditorDocumentColor>> {
    if colors.len() > 10_000 { return Err(invalid_edit(format!("Document color response has {} entries; limit is 10000", colors.len())).into()); }
    let mut result = Vec::with_capacity(colors.len());
    for information in colors {
        let color = information.color;
        if ![color.red, color.green, color.blue, color.alpha].into_iter().all(|value| value.is_finite() && (0. ..=1.).contains(&value)) {
            return Err(invalid_edit(format!("Invalid document color RGBA {color:?}")).into());
        }
        let range = range_to_bytes(text, information.range)?;
        if !range.is_empty() { result.push(EditorDocumentColor { range, color }); }
    }
    result.sort_by_key(|color| color.range.start);
    Ok(result)
}
impl EditorState {
    /// Identifies the document for workspace edits; no path or URI is inferred.
    pub fn set_document_uri(&mut self, uri: Option<lsp_types::Uri>, cx: &mut Context<Self>) {
        if self.providers.document_uri == uri { return; }
        self.providers.document_uri = uri;
        self.providers.generation += 1;
        self.providers.invalidate();
        cx.notify();
    }
    pub fn code_action_state(&self) -> Option<&EditorCodeActionState> { self.providers.code_action_state.as_ref() }
    pub fn semantic_tokens(&self) -> &[EditorSemanticToken] { &self.providers.semantic_tokens }
    pub fn document_colors(&self) -> &[EditorDocumentColor] { &self.providers.document_colors }
    pub fn document_colors_for_range(&self, visible: &Range<usize>) -> &[EditorDocumentColor] {
        let start = self.providers.color_prefix_max_end.partition_point(|end| *end <= visible.start);
        let end = self.providers.document_colors.partition_point(|color| color.range.start < visible.end).max(start);
        &self.providers.document_colors[start..end]
    }
    pub fn request_code_actions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() || self.document.marked().is_some() { return; }
        self.providers.code_action.cancel();
        self.providers.completion.cancel(); self.providers.completion_state = None;
        let request = self.provider_request(self.document.selection().head);
        let range = self.selected_bytes();
        let tasks: Vec<_> = self.providers.config.code_actions.iter().map(|provider| (provider.id(), provider.code_actions(&request, range.clone(), window, cx))).collect();
        if tasks.is_empty() { return; }
        let guard = RequestGuard { generation: self.providers.generation, serial: self.providers.code_action.serial, request };
        self.providers.code_action.task = Some(cx.spawn_in(window, async move |entity, cx| {
            let mut items = Vec::new();
            for (provider, task) in tasks {
                match task.await {
                    Ok(actions) => items.extend(actions.into_iter().map(|action| EditorCodeActionItem { provider: provider.clone(), action })),
                    Err(error) => { let _ = entity.update(cx, |state, cx| {
                        if state.providers.accepts(&guard, state.providers.code_action.serial, state.revision()) { state.provider_failure_at("code action", &guard.request, error, cx); }
                    }); }
                }
            }
            let _ = entity.update(cx, |state, cx| {
                if !state.providers.accepts(&guard, state.providers.code_action.serial, state.revision()) || !state.editable() || state.document.marked().is_some() { return; }
                state.providers.code_action_state = (!items.is_empty()).then(|| EditorCodeActionState { items: Rc::new(items), selected: 0, request: guard.request.clone() });
                cx.notify();
            });
        }));
    }
    /// Applies a local, unversioned workspace edit in one undo transaction.
    /// Cross-document, resource and versioned changes are delegated intact.
    pub fn perform_code_action(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> gpui::Result<bool> {
        self.synchronize_binding(cx);
        if !self.editable() || self.document.marked().is_some() { return Ok(false); }
        let Some(state) = self.providers.code_action_state.clone() else { return Ok(false); };
        if state.request.revision != self.revision() { return Ok(false); }
        let Some(item) = state.items.get(index) else { return Err(invalid_edit(format!("Code action index {index} exceeds {} items", state.items.len())).into()); };
        let action = &item.action;
        if action.disabled.is_some() { return Ok(false); }
        if action.edit.is_none() && action.command.is_none() {
            let provider = self.providers.config.code_actions.iter().find(|provider| provider.id() == item.provider)
                .cloned().ok_or_else(|| invalid_edit(format!("Code action provider {} is no longer registered", item.provider)))?;
            self.providers.code_action.cancel();
            let guard = RequestGuard { generation: self.providers.generation, serial: self.providers.code_action.serial, request: state.request.clone() };
            let task = provider.resolve_code_action(&guard.request, action, window, cx);
            self.providers.code_action.task = Some(cx.spawn_in(window, async move |entity, cx| {
                let result = task.await;
                let _ = entity.update_in(cx, |state, window, cx| {
                    if !state.providers.accepts(&guard, state.providers.code_action.serial, state.revision()) || !state.editable() || state.document.marked().is_some() { return; }
                    let action = match result {
                        Ok(action) if action.edit.is_some() || action.command.is_some() => action,
                        Ok(_) => { state.provider_failure_at("resolve code action", &guard.request, invalid_edit("Resolved code action has no edit or command"), cx); return; }
                        Err(error) => { state.provider_failure_at("resolve code action", &guard.request, error, cx); return; }
                    };
                    let Some(menu) = state.providers.code_action_state.as_mut() else { return; };
                    let Some(item) = Rc::make_mut(&mut menu.items).get_mut(index) else { return; };
                    item.action = action;
                    if let Err(error) = state.perform_code_action(index, window, cx) { state.provider_failure_at("code action edit", &guard.request, error, cx); }
                });
            }));
            return Ok(true);
        }
        if let Some(edit) = &action.edit {
            let local = edit.document_changes.is_none() && edit.change_annotations.is_none() && edit.changes.as_ref().is_some_and(|changes| {
                changes.len() == 1 && self.providers.document_uri.as_ref().is_some_and(|uri| changes.contains_key(uri))
            });
            if !local {
                cx.emit(EditorEvent::Provider(EditorProviderEvent::WorkspaceAction(action.clone())));
                self.providers.code_action_state = None;
                cx.notify();
                return Ok(true);
            }
            let uri = self.providers.document_uri.as_ref().expect("Local action has an explicit document URI");
            let edits = &edit.changes.as_ref().expect("Local workspace edit has plain text changes")[uri];
            let mut edits: Vec<_> = edits.iter().map(|edit| range_to_bytes(self.document.text(), edit.range).map(|range| (range, edit.new_text.as_str()))).collect::<gpui::Result<_>>()?;
            edits.sort_by_key(|(range, _)| range.start);
            let revision = self.revision();
            validate_language_edit_ranges(edits.iter().map(|(range, _)| range.clone()), "code action")?;
            self.document.replace_edits(edits.iter().map(|(range, replacement)| (range.clone(), *replacement)));
            self.changed(revision, window, cx);
        }
        if let Some(command) = &action.command { cx.emit(EditorEvent::Provider(EditorProviderEvent::Command(command.clone()))); }
        self.providers.code_action_state = None;
        cx.notify();
        Ok(true)
    }
    pub(super) fn ensure_provider_analysis(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.document.marked().is_some() { return; }
        let epoch = (self.revision(), self.providers.generation);
        if self.providers.analysis_epoch == Some(epoch) { return; }
        self.providers.analysis_epoch = Some(epoch);
        let request = self.provider_request(0);
        if let Some(provider) = self.providers.config.semantic_tokens.clone() {
            self.providers.semantic.cancel();
            let legend = provider.legend();
            let guard = RequestGuard { generation: self.providers.generation, serial: self.providers.semantic.serial, request: request.clone() };
            let range = 0..request.text.len();
            self.providers.semantic.task = Some(cx.spawn_in(window, async move |entity, cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
                let task = cx.update(|window, cx| provider.semantic_tokens(&guard.request, range, window, cx));
                let result = match task { Ok(task) => task.await.and_then(|tokens| decode_semantic_response(&guard.request.text, tokens, &legend)), Err(_) => return };
                let _ = entity.update(cx, |state, cx| {
                    if !state.providers.accepts(&guard, state.providers.semantic.serial, state.revision()) || state.disabled { return; }
                    match result { Ok(tokens) => {
                        let mut maximum = 0;
                        state.providers.semantic_prefix_max_end = tokens.iter().map(|token| { maximum = maximum.max(token.range.end); maximum }).collect();
                        state.providers.semantic_tokens = tokens; cx.notify();
                    }, Err(error) => state.provider_failure_at("semantic tokens", &guard.request, error, cx) }
                });
            }));
        }
        if let Some(provider) = self.providers.config.document_colors.clone() {
            self.providers.colors.cancel();
            let guard = RequestGuard { generation: self.providers.generation, serial: self.providers.colors.serial, request };
            self.providers.colors.task = Some(cx.spawn_in(window, async move |entity, cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
                let task = cx.update(|window, cx| provider.document_colors(&guard.request, window, cx));
                let result = match task { Ok(task) => task.await.and_then(|colors| decode_document_colors(&guard.request.text, colors)), Err(_) => return };
                let _ = entity.update(cx, |state, cx| {
                    if !state.providers.accepts(&guard, state.providers.colors.serial, state.revision()) || state.disabled { return; }
                    match result { Ok(colors) => {
                        let mut maximum = 0;
                        state.providers.color_prefix_max_end = colors.iter().map(|color| { maximum = maximum.max(color.range.end); maximum }).collect();
                        state.providers.document_colors = colors; cx.notify();
                    }, Err(error) => state.provider_failure_at("document colors", &guard.request, error, cx) }
                });
            }));
        }
    }
    /// Resolves semantic names at paint time so theme changes never request
    /// the language service again. Only viewport-intersecting tokens are visited.
    pub(super) fn semantic_styles(&self, visible: &Range<usize>, resolve: impl Fn(&str) -> Option<gpui::HighlightStyle>) -> Vec<(Range<usize>, gpui::HighlightStyle)> {
        let first = self.providers.semantic_prefix_max_end.partition_point(|end| *end <= visible.start);
        self.providers.semantic_tokens[first..].iter().take_while(|token| token.range.start < visible.end)
            .filter_map(|token| resolve(&token.name).map(|style| (token.range.clone(), style))).collect()
    }
}

#[cfg(test)]
mod analysis_tests {
    use super::*;
    #[test]
    fn semantic_tokens_validate_utf16_and_keep_names_for_late_theme_resolution() {
        let text = Rope::from_str("a😀b\nnext");
        let legend = lsp_types::SemanticTokensLegend { token_types: vec![lsp_types::SemanticTokenType::VARIABLE], token_modifiers: vec![] };
        let response = |length| lsp_types::SemanticTokens { result_id: None, data: vec![lsp_types::SemanticToken { delta_line: 0, delta_start: 1, length, token_type: 0, token_modifiers_bitset: 0 }] };
        let decoded = decode_semantic_response(&text, response(2), &legend).unwrap();
        assert_eq!(decoded[0].range, 1..5);
        assert_eq!(decoded[0].name.as_ref(), "variable");
        assert!(decode_semantic_response(&text, response(1), &legend).is_err());
    }
    #[test]
    fn document_colors_reject_nonfinite_and_out_of_document_responses() {
        let text = Rope::from_str("#fff");
        let range = lsp_types::Range::new(Position::new(0, 0), Position::new(0, 4));
        let color = lsp_types::Color { red: 1., green: 1., blue: 1., alpha: 1. };
        assert_eq!(decode_document_colors(&text, vec![lsp_types::ColorInformation { range, color }]).unwrap()[0].range, 0..4);
        assert!(decode_document_colors(&text, vec![lsp_types::ColorInformation { range, color: lsp_types::Color { red: f32::NAN, ..color } }]).is_err());
        let range = lsp_types::Range::new(Position::new(2, 0), Position::new(2, 1));
        assert!(decode_document_colors(&text, vec![lsp_types::ColorInformation { range, color }]).is_err());
    }
}

impl EditorState {
    pub(super) fn select_provider_item(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(menu) = &mut self.providers.code_action_state {
            if index < menu.items.len() && menu.selected != index { menu.selected = index; cx.notify(); }
        } else { self.select_completion(index, cx); }
    }
    pub(super) fn accept_provider_item(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(menu) = &self.providers.code_action_state {
            let index = menu.selected;
            let request = menu.request.clone();
            if let Err(error) = self.perform_code_action(index, window, cx) { self.provider_failure_at("code action edit", &request, error, cx); }
            true
        } else { self.accept_completion_if_open(window, cx) }
    }
}

#[derive(Clone)]
enum ProviderMenu { Completion(EditorCompletionState), CodeAction(EditorCodeActionState) }
impl ProviderMenu {
    fn request(&self) -> &EditorProviderRequest { match self { Self::Completion(state) => &state.request, Self::CodeAction(state) => &state.request } }
    fn selected(&self) -> usize { match self { Self::Completion(state) => state.selected, Self::CodeAction(state) => state.selected } }
    fn len(&self) -> usize { match self { Self::Completion(state) => state.items.len(), Self::CodeAction(state) => state.items.len() } }
    fn same_items(&self, other: &Self) -> bool { match (self, other) {
        (Self::Completion(left), Self::Completion(right)) => Rc::ptr_eq(&left.items, &right.items),
        (Self::CodeAction(left), Self::CodeAction(right)) => Rc::ptr_eq(&left.items, &right.items),
        _ => false,
    } }
}
struct ProviderMenuList {
    menu: ProviderMenu,
    generation: u64,
    text_style: gpui::TextStyle,
    list: gpui::ListState,
}

fn validate_language_edit_ranges(ranges: impl IntoIterator<Item = Range<usize>>, operation: &str) -> gpui::Result<()> {
    let mut previous: Option<Range<usize>> = None;
    for range in ranges {
        if previous.as_ref().is_some_and(|previous| previous.end > range.start || previous.start == range.start) {
            return Err(invalid_edit(format!("Overlapping {operation} edits were rejected atomically")).into());
        }
        previous = Some(range);
    }
    Ok(())
}

#[cfg(test)]
mod list_lifetime_tests {
    use super::*;
    use gpui::{AppContext as _, TestAppContext};
    use crate::test_support::{draw, key};
    struct Provider;
    impl EditorCompletionProvider for Provider {
        fn completions(&self, _: &EditorProviderRequest, _: CompletionContext, _: &mut Window, _: &mut App) -> Task<gpui::Result<CompletionResponse>> {
            Task::ready(Ok(CompletionResponse::Array(vec![CompletionItem { label: "item".into(), ..Default::default() }])))
        }
        fn is_completion_trigger(&self, _: usize, _: &str, _: &App) -> bool { false }
    }
    struct View { editor: Entity<EditorState>, render_count: Rc<std::cell::Cell<usize>> }
    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.render_count.set(self.render_count.get() + 1);
            // Each parent render deliberately creates new slot closures, as
            // ordinary copied component builders do.
            super::super::Editor::new(&self.editor).w(px(600.)).h(px(300.))
                .completion_style(|_, _| StyleRefinement::default().w(px(240.)))
                .completion_content(|item, _, _, _| div().h(px(24.)).child(item.label.clone()))
        }
    }
    #[gpui::test]
    fn parent_slot_recreation_keeps_provider_list_owner_and_reveal_generation(cx: &mut TestAppContext) {
        let renders = Rc::new(std::cell::Cell::new(0));
        let (view, cx) = cx.add_window_view(|window, cx| View {
            editor: cx.new(|cx| EditorState::new("", window, cx)), render_count: renders.clone(),
        });
        let state = view.read_with(cx, |view, _| view.editor.clone());
        state.update(cx, |state, cx| state.set_language_providers("test", EditorLanguageProviders {
            completion: Some(Rc::new(Provider)), ..Default::default()
        }, cx));
        cx.update(|window, cx| { let focus = state.read(cx).focus.clone(); window.focus(&focus, cx); });
        key(cx, "ctrl-space"); draw(cx);
        let generation = state.read_with(cx, |state, _| state.providers.menu_list.borrow().as_ref().unwrap().generation);
        let before = renders.get();
        for _ in 0..3 { view.update(cx, |_, cx| cx.notify()); draw(cx); }
        assert!(renders.get() > before, "The parent must actually rebuild its slots");
        assert_eq!(state.read_with(cx, |state, _| state.providers.menu_list.borrow().as_ref().unwrap().generation), generation,
            "New presentation closures must not replace the same provider List");
        assert_eq!(state.read_with(cx, |state, _| state.completion_state().unwrap().selected), 0);
        key(cx, "enter");
        assert_eq!(state.read_with(cx, |state, _| state.text().to_string()), "item");
    }
}

#[cfg(test)]
mod provider_accessibility_tests {
    use super::*;
    use gpui::{AppContext as _, TestAppContext, VisualTestContext};
    use crate::test_support::{draw, key};
    type Json = gpui::private::serde_json::Value;

    struct Completion;
    impl EditorCompletionProvider for Completion {
        fn completions(&self, _: &EditorProviderRequest, _: CompletionContext, _: &mut Window, _: &mut App) -> Task<gpui::Result<CompletionResponse>> {
            Task::ready(Ok(CompletionResponse::Array((0..10_000).map(|index| CompletionItem {label:format!("item {index:05}"),..Default::default()}).collect())))
        }
        fn is_completion_trigger(&self, _: usize, _: &str, _: &App) -> bool { false }
    }
    struct Actions;
    impl EditorCodeActionProvider for Actions {
        fn id(&self) -> SharedString { "test-actions".into() }
        fn code_actions(&self, _: &EditorProviderRequest, _: Range<usize>, _: &mut Window, _: &mut App) -> Task<gpui::Result<Vec<lsp_types::CodeAction>>> {
            Task::ready(Ok((0..2).map(|index| lsp_types::CodeAction {title:format!("action {index}"),..Default::default()}).collect()))
        }
        fn resolve_code_action(&self, _: &EditorProviderRequest, action: &lsp_types::CodeAction, _: &mut Window, _: &mut App) -> Task<gpui::Result<lsp_types::CodeAction>> {
            Task::ready(Ok(action.clone()))
        }
    }
    struct View { editor: Entity<EditorState> }
    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            super::super::Editor::new(&self.editor).w(px(600.)).h(px(300.))
                .completion_style(|_,_|StyleRefinement::default().w(px(240.)))
                .completion_content(|item,_,_,_|div().h(px(24.)).child(item.label.clone()))
                .code_action_content(|item,_,_,_|div().h(px(24.)).child(item.action.title.clone()))
                // Exercise the same native owner used by diagnostic and hover Tooltip.
                .hover_content(|_,_,_|div())
        }
    }
    fn fixture(cx: &mut TestAppContext) -> (Entity<View>, Entity<EditorState>, &mut VisualTestContext) {
        let (view,cx)=cx.add_window_view(|window,cx|View {editor:cx.new(|cx|EditorState::new("",window,cx))});
        cx.simulate_resize(gpui::size(px(800.),px(700.)));
        let state=view.read_with(cx,|view,_|view.editor.clone());
        state.update(cx,|state,cx|{
            state.set_accessibility_label("AX source editor",cx);
            state.set_language_providers("test",EditorLanguageProviders {completion:Some(Rc::new(Completion)),code_actions:vec![Rc::new(Actions)],..Default::default()},cx);
        });
        cx.update(|window,cx|{window.simulate_a11y_activation().unwrap();window.focus(&state.read(cx).focus.clone(),cx);});
        draw(cx);
        (view,state,cx)
    }
    fn tree(cx: &mut VisualTestContext) -> Json {
        cx.update(|window,_|gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap())
    }
    fn owner(tree: &Json) -> &Json {
        tree["nodes"].as_object().unwrap().values().find(|node|node["aria"]["label"]=="AX source editor").expect("real native editor owner")
    }
    fn assert_open(cx: &mut VisualTestContext, input_focus: &Json, expected: &str) {
        let tree=tree(cx);let owner=owner(&tree);
        assert_eq!(owner["aria"]["role"],"MultilineTextInput");
        assert_eq!(owner["aria"]["expanded"],true);
        assert_eq!(&tree["gpui_focus"],input_focus,"keyboard focus must remain on the text input");
        let controls=owner["aria"]["controls"].as_array().expect("owner controls its popup");assert_eq!(controls.len(),1);
        // Debug node keys are frame-local IDs; controls retains raw AccessKit IDs.
        let list=tree["nodes"].as_object().unwrap().values()
            .find(|node|node["accesskit_id"]==controls[0])
            .unwrap_or_else(||panic!("Controlled AccessKit target {:?} missing from AX tree: {tree:#}",controls[0]));
        assert_eq!(list["aria"]["role"],"ListBox","Controlled target: {list:#}");
        let active=tree["active_descendant_focus"].as_str().expect("selected option announced through its explicit owner");
        assert_eq!(tree["nodes"][active]["aria"]["label"],expected);
        assert_eq!(tree["nodes"][active]["aria"]["selected"],true);
    }
    fn assert_closed(cx: &mut VisualTestContext) {
        let tree=tree(cx);let owner=owner(&tree);
        assert_eq!(owner["aria"]["expanded"],false);
        assert!(owner["aria"]["controls"].is_null());
        assert!(tree["active_descendant_focus"].is_null());
        assert!(!tree["nodes"].as_object().unwrap().values().any(|node|node["aria"]["role"]=="ListBox"));
    }
    #[gpui::test]
    fn completion_owns_deferred_virtual_options_without_replacing_native_focus(cx: &mut TestAppContext) {
        let (view,state,cx)=fixture(cx);let focus=tree(cx)["gpui_focus"].clone();
        state.update_in(cx,|state,window,cx|state.request_completion(window,cx));cx.run_until_parked();draw(cx);
        assert_open(cx,&focus,"item 00000");
        state.update(cx,|state,cx|assert!(state.select_completion(9999,cx)));draw(cx);draw(cx);
        assert_open(cx,&focus,"item 09999");
        assert!(tree(cx)["nodes"].as_object().unwrap().values().filter(|node|node["aria"]["role"]=="ListBoxOption").count()<100,
            "AX rows must remain virtualized");
        for _ in 0..2 {view.update(cx,|_,cx|cx.notify());draw(cx);assert_open(cx,&focus,"item 09999");}
        key(cx,"escape");draw(cx);assert_closed(cx);
    }
    #[gpui::test]
    fn code_action_switch_and_close_update_the_same_input_owner_relations(cx: &mut TestAppContext) {
        let (_,state,cx)=fixture(cx);let focus=tree(cx)["gpui_focus"].clone();
        state.update_in(cx,|state,window,cx|state.request_completion(window,cx));cx.run_until_parked();draw(cx);assert_open(cx,&focus,"item 00000");
        state.update_in(cx,|state,window,cx|state.request_code_actions(window,cx));cx.run_until_parked();draw(cx);assert_open(cx,&focus,"action 0");
        state.update(cx,|state,cx|state.select_provider_item(1,cx));draw(cx);assert_open(cx,&focus,"action 1");
        key(cx,"escape");draw(cx);assert_closed(cx);
    }
}
