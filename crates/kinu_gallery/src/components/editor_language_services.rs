use crate::ui::editor::Editor;
use gpui::{App, AppContext, Context, Entity, IntoElement, Render, SharedString, Styled, Subscription, Task, Window, px};
use kinu_ui::{EditorCodeActionProvider, EditorCompletionProvider, EditorDefinitionProvider,
    EditorDiagnostic, EditorDiagnosticSeverity, EditorDocumentColorsProvider, EditorEvent,
    EditorHoverProvider, EditorLanguageProviders, EditorProviderEvent, EditorProviderRequest,
    EditorSemanticTokensProvider, EditorState, InputSelection, editor_protocol as protocol};
use std::{ops::Range, rc::Rc};

const SAMPLE: &str = "let greeting = \"Hello, Kinu!\";\nlet accent = \"#3b82f6\";\nprint(greeting);\nwarn(greeting);\n";

struct Symbol { name: String, bytes: Range<usize>, range: protocol::Range }
fn symbols(request: &EditorProviderRequest) -> Vec<Symbol> {
    let mut result = Vec::new();
    let mut start = None;
    let mut name = String::new();
    let (mut byte, mut row, mut column) = (0, 0, 0);
    for character in request.text.chars().chain(std::iter::once('\0')) {
        let position = protocol::Position::new(row, column);
        if character.is_ascii_alphanumeric() || character == '_' {
            if start.is_none() { start = Some((byte, position)); }
            name.push(character);
        } else if let Some((start_byte, start_position)) = start.take() {
            result.push(Symbol { name: std::mem::take(&mut name), bytes: start_byte..byte,
                range: protocol::Range::new(start_position, position) });
        }
        byte += character.len_utf8();
        if character == '\n' { row += 1; column = 0; } else { column += character.len_utf16() as u32; }
    }
    result
}
fn symbol_at(request: &EditorProviderRequest) -> Option<Symbol> {
    symbols(request).into_iter().find(|symbol| symbol.bytes.start <= request.offset && request.offset <= symbol.bytes.end)
}
fn description(name: &str) -> Option<&'static str> {
    match name {
        "greeting" => Some("The message shared by the print and warn calls."),
        "accent" => Some("A hexadecimal color. Edit its digits to change the document color swatch."),
        "print" => Some("print(message) writes the message to the output."),
        "warn" => Some("warn(message) marks the call as a warning. Use its code action to replace it with print."),
        _ => None,
    }
}
struct LocalLanguage;
impl EditorCompletionProvider for LocalLanguage {
    fn completions(&self, request: &EditorProviderRequest, trigger: protocol::CompletionContext, _: &mut Window, _: &mut App) -> Task<gpui::Result<protocol::CompletionResponse>> {
        let (range, prefix) = if trigger.trigger_character.as_deref() == Some(".") {
            (protocol::Range::new(protocol::Position::new(request.position.line, request.position.character.saturating_sub(1)), request.position), String::new())
        } else if let Some(symbol) = symbol_at(request) {
            (protocol::Range::new(symbol.range.start, request.position), request.text.slice(symbol.bytes.start..request.offset).to_string())
        } else { (protocol::Range::new(request.position, request.position), String::new()) };
        let items = ["greeting", "accent", "print", "warn"].into_iter().filter(|name| name.starts_with(prefix.as_str())).map(|name| protocol::CompletionItem {
            label: name.into(),
            kind: Some(if matches!(name, "print" | "warn") { protocol::CompletionItemKind::FUNCTION } else { protocol::CompletionItemKind::VARIABLE }),
            detail: Some(if matches!(name, "print" | "warn") { "function" } else { "variable" }.into()),
            documentation: description(name).map(|text| protocol::Documentation::String(text.into())),
            text_edit: Some(protocol::CompletionTextEdit::Edit(protocol::TextEdit { range, new_text: name.into() })),
            ..Default::default()
        }).collect();
        Task::ready(Ok(protocol::CompletionResponse::Array(items)))
    }
    fn is_completion_trigger(&self, _: usize, inserted: &str, _: &App) -> bool { inserted == "." }
}
impl EditorHoverProvider for LocalLanguage {
    fn hover(&self, request: &EditorProviderRequest, _: &mut Window, _: &mut App) -> Task<gpui::Result<Option<protocol::Hover>>> {
        let hover = symbol_at(request).and_then(|symbol| description(&symbol.name).map(|text| protocol::Hover {
            contents: protocol::HoverContents::Scalar(protocol::MarkedString::String(text.into())), range: Some(symbol.range),
        }));
        Task::ready(Ok(hover))
    }
}
impl EditorDefinitionProvider for LocalLanguage {
    fn definitions(&self, request: &EditorProviderRequest, _: &mut Window, _: &mut App) -> Task<gpui::Result<Vec<protocol::LocationLink>>> {
        let locations = symbol_at(request).and_then(|origin| {
            let target = symbols(request).into_iter().find(|symbol| symbol.name == origin.name)?;
            Some(protocol::LocationLink { origin_selection_range: Some(origin.range),
                target_uri: request.uri.clone()?, target_range: target.range, target_selection_range: target.range })
        }).into_iter().collect();
        Task::ready(Ok(locations))
    }
}
impl EditorCodeActionProvider for LocalLanguage {
    fn id(&self) -> SharedString { "kinu-example".into() }
    fn code_actions(&self, request: &EditorProviderRequest, _: Range<usize>, _: &mut Window, _: &mut App) -> Task<gpui::Result<Vec<protocol::CodeAction>>> {
        let actions = symbols(request).into_iter().find(|symbol| symbol.name == "warn").and_then(|symbol| {
            let changes = [(request.uri.clone()?, vec![protocol::TextEdit { range: symbol.range, new_text: "print".into() }])].into_iter().collect();
            Some(protocol::CodeAction { title: "Replace warn with print".into(), kind: Some(protocol::CodeActionKind::QUICKFIX),
                edit: Some(protocol::WorkspaceEdit { changes: Some(changes), ..Default::default() }), ..Default::default() })
        }).into_iter().collect();
        Task::ready(Ok(actions))
    }
    fn resolve_code_action(&self, _: &EditorProviderRequest, action: &protocol::CodeAction, _: &mut Window, _: &mut App) -> Task<gpui::Result<protocol::CodeAction>> {
        Task::ready(Ok(action.clone()))
    }
}
impl EditorSemanticTokensProvider for LocalLanguage {
    fn legend(&self) -> protocol::SemanticTokensLegend {
        protocol::SemanticTokensLegend { token_types: vec![protocol::SemanticTokenType::FUNCTION, protocol::SemanticTokenType::VARIABLE], token_modifiers: vec![] }
    }
    fn semantic_tokens(&self, request: &EditorProviderRequest, _: Range<usize>, _: &mut Window, _: &mut App) -> Task<gpui::Result<protocol::SemanticTokens>> {
        let mut previous = protocol::Position::new(0, 0);
        let data = symbols(request).into_iter().filter(|symbol| description(&symbol.name).is_some()).map(|symbol| {
            let position = symbol.range.start;
            let token = protocol::SemanticToken { delta_line: position.line - previous.line,
                delta_start: if position.line == previous.line { position.character - previous.character } else { position.character },
                length: symbol.range.end.character - position.character,
                token_type: u32::from(!matches!(symbol.name.as_str(), "print" | "warn")), token_modifiers_bitset: 0 };
            previous = position;
            token
        }).collect();
        Task::ready(Ok(protocol::SemanticTokens { result_id: None, data }))
    }
}
impl EditorDocumentColorsProvider for LocalLanguage {
    fn document_colors(&self, request: &EditorProviderRequest, _: &mut Window, _: &mut App) -> Task<gpui::Result<Vec<protocol::ColorInformation>>> {
        let colors = symbols(request).into_iter().filter_map(|symbol| {
            if symbol.name.len() != 6 || symbol.bytes.start == 0 || request.text.byte(symbol.bytes.start - 1) != b'#' { return None; }
            let value = u32::from_str_radix(&symbol.name, 16).ok()?;
            Some(protocol::ColorInformation { range: protocol::Range::new(
                protocol::Position::new(symbol.range.start.line, symbol.range.start.character - 1), symbol.range.end),
                color: protocol::Color { red: ((value >> 16) & 255) as f32 / 255., green: ((value >> 8) & 255) as f32 / 255., blue: (value & 255) as f32 / 255., alpha: 1. } })
        }).collect();
        Task::ready(Ok(colors))
    }
}
fn absolute_utf16(characters: impl Iterator<Item = char>, target: protocol::Position) -> Option<usize> {
    let (mut row, mut column, mut absolute) = (0, 0, 0);
    for character in characters.chain(std::iter::once('\0')) {
        if row == target.line && column == target.character { return Some(absolute); }
        if character == '\n' { row += 1; column = 0; } else { column += character.len_utf16() as u32; }
        absolute += character.len_utf16();
    }
    None
}
fn refresh_diagnostics(state: &mut EditorState, cx: &mut Context<EditorState>) {
    let request = EditorProviderRequest { text: state.text().clone(), revision: state.revision(), offset: 0,
        position: protocol::Position::new(0, 0), language: "example".into(), uri: None };
    let diagnostics = symbols(&request).into_iter().filter(|symbol| symbol.name == "warn").map(|symbol|
        EditorDiagnostic::new(symbol.bytes, "Replace this warning call with print.")
            .with_severity(EditorDiagnosticSeverity::Warning).with_source("Kinu")).collect();
    state.set_diagnostics(state.revision(), diagnostics, cx).expect("Current revision diagnostics");
}
pub struct EditorLanguageServicesPreview { editor: Entity<EditorState>, _events: Subscription }
impl EditorLanguageServicesPreview {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(SAMPLE, window, cx);
            state.set_accessibility_label("Language services editor", cx);
            state.set_document_uri(Some("file:///kinu-example.rs".parse().expect("Valid example document URI")), cx);
            let provider = Rc::new(LocalLanguage);
            state.set_language_providers("example", EditorLanguageProviders { completion: Some(provider.clone()), hover: Some(provider.clone()),
                definition: Some(provider.clone()), code_actions: vec![provider.clone()], semantic_tokens: Some(provider.clone()), document_colors: Some(provider) }, cx);
            refresh_diagnostics(&mut state, cx);
            state
        });
        let events = cx.subscribe_in(&editor, window, |_, editor, event, window, cx| {
            if matches!(event, EditorEvent::Change { .. }) { editor.update(cx, refresh_diagnostics); }
            if let EditorEvent::Provider(EditorProviderEvent::Definitions(locations)) = event {
                if let Some(location) = locations.first() { editor.update(cx, |state, cx| {
                    let start = absolute_utf16(state.text().chars(), location.target_selection_range.start).expect("Valid local definition start");
                    let end = absolute_utf16(state.text().chars(), location.target_selection_range.end).expect("Valid local definition end");
                    state.select(InputSelection { range: start..end, reversed: false }, window, cx);
                }); }
            }
        });
        Self { editor, _events: events }
    }
}
impl Render for EditorLanguageServicesPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Editor::new(&self.editor).h(px(240.)).w_full()
    }
}
