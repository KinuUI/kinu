use gpui::{
    App, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, Element, ElementId,
    ElementInputHandler, Entity, EntityInputHandler, FocusHandle, GlobalElementId, Hsla,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, MouseButton, ParentElement,
    Pixels, Point, RenderOnce, Role, ShapedLine, SharedString, Stateful,
    StatefulInteractiveElement, Style, StyleRefinement, Styled, Subscription, Task, TextRun,
    UTF16Selection, UnderlineStyle, Window, div, fill, point, px, relative, size,
};
use std::{ops::Range, rc::Rc, time::Duration};
use unicode_segmentation::UnicodeSegmentation;

/// UTF-16 selection as used by native text services. The range is ordered;
/// reversed indicates that the insertion point is at its beginning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputSelection {
    pub range: Range<usize>,
    pub reversed: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Buffer {
    pub(crate) text: SharedString,
    anchor: usize,
    head: usize,
    pub(crate) marked: Option<Range<usize>>,
}
impl Buffer {
    pub(crate) fn new(text: SharedString) -> Self {
        Self {
            text,
            anchor: 0,
            head: 0,
            marked: None,
        }
    }
    pub(crate) fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
    pub(crate) fn move_to(&self, offset: usize) -> Self {
        Self {
            anchor: offset,
            head: offset,
            ..self.clone()
        }
    }
    pub(crate) fn select_to(&self, offset: usize) -> Self {
        Self {
            head: offset,
            ..self.clone()
        }
    }
    pub(crate) fn selection(&self) -> InputSelection {
        InputSelection {
            range: to_utf16(&self.text, self.range()),
            reversed: self.head < self.anchor,
        }
    }
    pub(crate) fn replacement_range(&self, range: Option<Range<usize>>) -> Range<usize> {
        range
            .map(|range| from_utf16(&self.text, range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.range())
    }
    pub(crate) fn replace(&self, range: Range<usize>, text: &str) -> Self {
        let text = single_line(text);
        let content = format!(
            "{}{}{}",
            &self.text[..range.start],
            text,
            &self.text[range.end..]
        );
        let cursor = range.start + text.len();
        Self {
            text: content.into(),
            anchor: cursor,
            head: cursor,
            marked: None,
        }
    }
    pub(crate) fn compose(
        &self,
        range: Range<usize>,
        text: &str,
        selected: Option<Range<usize>>,
    ) -> Self {
        let inserted = single_line(text);
        let mut result = self.replace(range.clone(), &inserted);
        result.marked = (!inserted.is_empty()).then_some(range.start..range.start + inserted.len());
        if let Some(selected) = selected {
            let selection = from_utf16(&inserted, selected);
            result.anchor = range.start + selection.start;
            result.head = range.start + selection.end;
        }
        result
    }
}
fn single_line(text: &str) -> SharedString {
    text.chars()
        .filter(|c| !matches!(c, '\r' | '\n'))
        .collect::<String>()
        .into()
}
fn byte_offset(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (byte, c) in text.char_indices() {
        if units + c.len_utf16() > offset {
            return byte;
        }
        units += c.len_utf16();
    }
    text.len()
}
pub(crate) fn from_utf16(text: &str, range: Range<usize>) -> Range<usize> {
    let start = byte_offset(text, range.start.min(range.end));
    let end = byte_offset(text, range.start.max(range.end));
    start..end
}
pub(crate) fn to_utf16(text: &str, range: Range<usize>) -> Range<usize> {
    text[..range.start].encode_utf16().count()..text[..range.end].encode_utf16().count()
}
fn previous(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .map(|(i, _)| i)
        .take_while(|i| *i < offset)
        .last()
        .unwrap_or(0)
}
fn next(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .map(|(i, _)| i)
        .find(|i| *i > offset)
        .unwrap_or(text.len())
}
fn previous_word(text: &str, offset: usize) -> usize {
    text.unicode_word_indices()
        .map(|(i, _)| i)
        .take_while(|i| *i < offset)
        .last()
        .unwrap_or(0)
}
fn next_word(text: &str, offset: usize) -> usize {
    text.unicode_word_indices()
        .map(|(i, w)| i + w.len())
        .find(|i| *i > offset)
        .unwrap_or(text.len())
}
type Change = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
#[derive(Clone, Copy)]
pub(crate) enum TextEdit {
    Preedit,
    Commit,
}
type CompositeChange = Rc<dyn Fn(&SharedString, TextEdit, &mut Window, &mut App)>;

#[derive(Clone)]
pub(crate) struct TextDocument(gpui::WeakEntity<Runtime>);
pub(crate) struct TextDocumentState {
    pub composing: bool,
    pub editable: bool,
    pub text: SharedString,
}
impl TextDocument {
    pub(crate) fn state(&self, cx: &App) -> Option<TextDocumentState> {
        self.0.upgrade().map(|runtime| {
            let input = runtime.read(cx);
            TextDocumentState {
                composing: input.buffer.marked.is_some(),
                editable: input.editable(),
                text: input.buffer.text.clone(),
            }
        })
    }
}
pub(crate) struct TextComposite {
    pub value: SharedString,
    pub focus: FocusHandle,
    pub disabled: bool,
    pub read_only: bool,
    pub on_edit: CompositeChange,
    pub on_command: CommandHandler,
    pub decorate: Option<
        Box<
            dyn FnOnce(
                Stateful<gpui::Div>,
                TextDocument,
                &mut Window,
                &mut App,
            ) -> Stateful<gpui::Div>,
        >,
    >,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextDirection {
    Previous,
    Next,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextBoundary {
    Start,
    End,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextCommand {
    MoveHorizontal {
        direction: TextDirection,
        modifiers: gpui::Modifiers,
    },
    MoveVertical {
        direction: TextDirection,
        modifiers: gpui::Modifiers,
    },
    MoveToBoundary {
        boundary: TextBoundary,
        modifiers: gpui::Modifiers,
    },
    Delete {
        direction: TextDirection,
        modifiers: gpui::Modifiers,
    },
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Submit {
        modifiers: gpui::Modifiers,
    },
    Cancel {
        modifiers: gpui::Modifiers,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextCommandResult {
    Handled,
    ContinueToInput,
    Propagate,
}
type CommandHandler =
    std::rc::Rc<dyn Fn(&TextCommand, &mut gpui::Window, &mut gpui::App) -> TextCommandResult>;

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct InputCommand {
    command: TextCommand,
}
struct InputCommandBindings;
impl gpui::Global for InputCommandBindings {}
fn ensure_input_command_bindings(cx: &mut App) {
    if cx.has_global::<InputCommandBindings>() {
        return;
    }
    for function in [false, true] {
        for control in [false, true] {
            for alt in [false, true] {
                for platform in [false, true] {
                    for shift in [false, true] {
                        let modifiers = gpui::Modifiers {
                            control,
                            alt,
                            platform,
                            shift,
                            function,
                            ..Default::default()
                        };
                        let mut prefix = String::new();
                        for (enabled, name) in [
                            (control, "ctrl-"),
                            (alt, "alt-"),
                            (platform, "cmd-"),
                            (shift, "shift-"),
                            (function, "fn-"),
                        ] {
                            if enabled {
                                prefix.push_str(name);
                            }
                        }
                        let mut bindings = vec![
                            (
                                "left",
                                TextCommand::MoveHorizontal {
                                    direction: TextDirection::Previous,
                                    modifiers,
                                },
                            ),
                            (
                                "right",
                                TextCommand::MoveHorizontal {
                                    direction: TextDirection::Next,
                                    modifiers,
                                },
                            ),
                            (
                                "up",
                                TextCommand::MoveVertical {
                                    direction: TextDirection::Previous,
                                    modifiers,
                                },
                            ),
                            (
                                "down",
                                TextCommand::MoveVertical {
                                    direction: TextDirection::Next,
                                    modifiers,
                                },
                            ),
                            (
                                "home",
                                TextCommand::MoveToBoundary {
                                    boundary: TextBoundary::Start,
                                    modifiers,
                                },
                            ),
                            (
                                "end",
                                TextCommand::MoveToBoundary {
                                    boundary: TextBoundary::End,
                                    modifiers,
                                },
                            ),
                            (
                                "backspace",
                                TextCommand::Delete {
                                    direction: TextDirection::Previous,
                                    modifiers,
                                },
                            ),
                            (
                                "delete",
                                TextCommand::Delete {
                                    direction: TextDirection::Next,
                                    modifiers,
                                },
                            ),
                            ("enter", TextCommand::Submit { modifiers }),
                            ("escape", TextCommand::Cancel { modifiers }),
                        ];
                        let primary = if cfg!(target_os = "macos") {
                            platform
                        } else {
                            control
                        };
                        if primary {
                            bindings.extend([
                                ("a", TextCommand::SelectAll),
                                ("c", TextCommand::Copy),
                                ("x", TextCommand::Cut),
                                ("v", TextCommand::Paste),
                                (
                                    "z",
                                    if shift {
                                        TextCommand::Redo
                                    } else {
                                        TextCommand::Undo
                                    },
                                ),
                            ]);
                            if !cfg!(target_os = "macos") {
                                bindings.push(("y", TextCommand::Redo));
                            }
                        }
                        for (key, command) in bindings {
                            cx.bind_keys([gpui::KeyBinding::new(
                                &format!("{prefix}{key}"),
                                InputCommand { command },
                                Some("KinuTextInput"),
                            )]);
                        }
                    }
                }
            }
        }
    }
    cx.set_global(InputCommandBindings);
}
fn decorate_input_commands(
    element: Stateful<gpui::Div>,
    runtime: Entity<Runtime>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<gpui::Div> {
    ensure_input_command_bindings(cx);
    if runtime.read(cx).disabled || !runtime.read(cx).focus.is_focused(window) {
        return element;
    }
    element
        .key_context("KinuTextInput")
        .on_action(move |action: &InputCommand, window, cx| {
            // Release the document borrow before calling a composite that may inspect it.
            let (focus, disabled, composing, handler) = {
                let input = runtime.read(cx);
                (
                    input.focus.clone(),
                    input.disabled,
                    input.buffer.marked.is_some(),
                    input.command_handler.clone(),
                )
            };
            if disabled || !focus.is_focused(window) {
                cx.propagate();
                return;
            }
            if composing {
                window.prevent_default();
                cx.stop_propagation();
                return;
            }
            let result = handler.map_or(TextCommandResult::ContinueToInput, |handler| {
                handler(&action.command, window, cx)
            });
            match result {
                TextCommandResult::Handled => {
                    window.prevent_default();
                    cx.stop_propagation();
                }
                TextCommandResult::ContinueToInput => {
                    runtime.update(cx, |input, cx| input.command(&action.command, window, cx))
                }
                TextCommandResult::Propagate => cx.propagate(),
            }
        })
}

type BlurHandler = Rc<dyn Fn(&mut Window, &mut App)>;
type Select = Rc<dyn Fn(&InputSelection, &mut Window, &mut App)>;

#[derive(Clone)]
struct History {
    past: Vec<Buffer>,
    future: Vec<Buffer>,
}
#[derive(Clone)]
struct Pending {
    before: Buffer,
    history: History,
}
#[derive(Clone, Copy)]
struct TextGeometry {
    element: Bounds<Pixels>,
    visual: Bounds<Pixels>,
}
impl TextGeometry {
    fn scale(self) -> Option<f32> {
        let element_height = f32::from(self.element.size.height);
        let visual_height = f32::from(self.visual.size.height);
        let scale = visual_height / element_height;
        (element_height > 0. && scale > 0. && scale.is_finite()).then_some(scale)
    }
    fn to_window(self, bounds: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
        let scale = self.scale()?;
        Some(Bounds::new(
            self.visual.origin + (bounds.origin - self.element.origin) * scale,
            size(bounds.size.width * scale, bounds.size.height * scale),
        ))
    }
    fn to_element(self, position: Point<Pixels>) -> Option<Point<Pixels>> {
        let scale = self.scale()?;
        Some(self.element.origin + (position - self.visual.origin) / scale)
    }
}

struct Runtime {
    buffer: Buffer,
    accepted: SharedString,
    pending: Option<Pending>,
    composition: Option<Buffer>,
    history: History,
    focus: FocusHandle,
    disabled: bool,
    read_only: bool,
    selecting: bool,
    line: Option<ShapedLine>,
    cells: Option<TextCells>,
    cell_geometry: Vec<CellGeometry>,
    bounds: Option<Bounds<Pixels>>,
    geometry: Option<TextGeometry>,
    scroll: Pixels,
    change: Option<Change>,
    composite_change: Option<CompositeChange>,
    submit: Option<Change>,
    select: Option<Select>,
    command_handler: Option<CommandHandler>,
    blur_handler: Option<BlurHandler>,
    field: Option<crate::FieldControlBinding>,
    implicit_submit: Option<crate::form::Interaction>,
    caret_visible: bool,
    blink: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}
impl Runtime {
    fn editable(&self) -> bool {
        !self.disabled && !self.read_only
    }
    fn synchronize(&mut self, value: SharedString) -> bool {
        if (self.cells.is_some() || self.composite_change.is_some())
            && self.buffer.marked.is_some()
            && value == self.accepted
        {
            return false;
        }
        let before = self.buffer.clone();
        if self.buffer.text == value {
            self.pending = None;
        } else if let Some(pending) = self.pending.take() {
            if value == self.accepted {
                self.buffer = pending.before;
                self.history = pending.history;
            } else {
                self.buffer = Buffer::new(value.clone()).move_to(value.len());
                self.history = History {
                    past: Vec::new(),
                    future: Vec::new(),
                };
            }
            self.composition = None;
        } else if value != self.accepted {
            self.buffer = Buffer::new(value.clone()).move_to(value.len());
            self.history = History {
                past: Vec::new(),
                future: Vec::new(),
            };
            self.composition = None;
        }
        self.accepted = value;
        self.buffer != before
    }
    fn notify_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.caret_visible = true;
        window.notify_text_selection_changed(&self.focus);
        if let Some(select) = self.select.clone() {
            select(&self.buffer.selection(), window, cx);
        }
        window.refresh();
        cx.notify();
    }
    fn edit(&mut self, mut next: Buffer, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(cells) = &self.cells {
            if next.marked.is_none() {
                let head = next.text[..next.head]
                    .bytes()
                    .filter(u8::is_ascii_digit)
                    .count()
                    .min(cells.length);
                let text: String = next
                    .text
                    .bytes()
                    .filter(u8::is_ascii_digit)
                    .take(cells.length)
                    .map(char::from)
                    .collect();
                next = Buffer::new(text.into());
                let active = head.min(next.text.len()).min(cells.length - 1);
                next = next
                    .move_to(active)
                    .select_to((active + 1).min(next.text.len()));
            }
        }
        if !self.editable() {
            return;
        }
        if next.text == self.buffer.text && next.marked == self.buffer.marked {
            self.buffer = next;
            self.notify_selection(window, cx);
            return;
        }
        if self.pending.is_none() {
            self.pending = Some(Pending {
                before: self.buffer.clone(),
                history: self.history.clone(),
            });
        }
        if self.buffer.marked.is_none() && next.marked.is_none() {
            let before = self
                .composition
                .take()
                .unwrap_or_else(|| self.buffer.clone());
            self.history.past.push(before);
            self.history.future.clear();
        } else if self.composition.is_none() {
            self.composition = Some(self.buffer.clone());
        }
        if next.marked.is_none() {
            if let Some(before) = self.composition.take() {
                self.history.past.push(before);
                self.history.future.clear();
            }
        }
        self.buffer = next;
        let committed = self.cells.is_none() || self.buffer.marked.is_none();
        if committed && (self.cells.is_none() || self.buffer.text != self.accepted) {
            if let Some(change) = self.change.clone() {
                change(&self.buffer.text, window, cx);
            }
        }
        if self.buffer.marked.is_some() || self.buffer.text != self.accepted {
            if let Some(change) = self.composite_change.clone() {
                change(
                    &self.buffer.text,
                    if self.buffer.marked.is_some() {
                        TextEdit::Preedit
                    } else {
                        TextEdit::Commit
                    },
                    window,
                    cx,
                );
            }
        }
        window.notify_text_input_changed(&self.focus);
        self.notify_selection(window, cx);
    }
    fn navigate(
        &mut self,
        offset: usize,
        extend: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.buffer = if extend {
            self.buffer.select_to(offset)
        } else if let Some(cells) = &self.cells {
            let offset = offset.min(self.buffer.text.len()).min(cells.length - 1);
            self.buffer
                .move_to(offset)
                .select_to((offset + 1).min(self.buffer.text.len()))
        } else {
            self.buffer.move_to(offset)
        };
        self.notify_selection(window, cx);
    }
    fn history_change(
        &mut self,
        direction: HistoryDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() {
            return;
        }
        let before = self.buffer.clone();
        let history = self.history.clone();
        let next = match direction {
            HistoryDirection::Undo => self.history.past.pop(),
            HistoryDirection::Redo => self.history.future.pop(),
        };
        if let Some(next) = next {
            match direction {
                HistoryDirection::Undo => self.history.future.push(before.clone()),
                HistoryDirection::Redo => self.history.past.push(before.clone()),
            }
            self.pending = Some(Pending { before, history });
            self.buffer = next;
            if let Some(change) = self.change.clone() {
                change(&self.buffer.text, window, cx);
            }
            window.notify_text_input_changed(&self.focus);
            self.notify_selection(window, cx);
        }
    }
    fn copy(&self, cx: &mut App) {
        let range = self.buffer.range();
        if !range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.buffer.text[range].to_string(),
            ));
        }
    }
    fn command(&mut self, command: &TextCommand, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || !self.focus.is_focused(window) {
            cx.propagate();
            return;
        }
        if self.buffer.marked.is_some() {
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        match *command {
            TextCommand::SelectAll => {
                self.buffer = self.buffer.move_to(0).select_to(self.buffer.text.len());
                self.notify_selection(window, cx);
            }
            TextCommand::Copy => self.copy(cx),
            TextCommand::Cut => {
                self.copy(cx);
                if self.editable() {
                    self.edit(self.buffer.replace(self.buffer.range(), ""), window, cx);
                }
            }
            TextCommand::Paste => {
                if self.editable() {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        self.replace_text_in_range(None, &text, window, cx);
                    }
                }
            }
            TextCommand::Undo => self.history_change(HistoryDirection::Undo, window, cx),
            TextCommand::Redo => self.history_change(HistoryDirection::Redo, window, cx),
            TextCommand::MoveHorizontal {
                direction,
                modifiers,
            } => {
                if cfg!(target_os = "macos") && modifiers.platform {
                    self.navigate(
                        if direction == TextDirection::Previous {
                            0
                        } else {
                            self.buffer.text.len()
                        },
                        modifiers.shift,
                        window,
                        cx,
                    );
                } else {
                    let words = if cfg!(target_os = "macos") {
                        modifiers.alt
                    } else {
                        modifiers.control
                    };
                    let backward = direction == TextDirection::Previous;
                    let offset = if self.cells.is_some() && !modifiers.shift && !words {
                        let current = self.buffer.range().start;
                        if backward {
                            previous(&self.buffer.text, current)
                        } else {
                            next(&self.buffer.text, current)
                        }
                    } else if !modifiers.shift && !self.buffer.range().is_empty() {
                        if backward {
                            self.buffer.range().start
                        } else {
                            self.buffer.range().end
                        }
                    } else if backward {
                        if words {
                            previous_word(&self.buffer.text, self.buffer.head)
                        } else {
                            previous(&self.buffer.text, self.buffer.head)
                        }
                    } else if words {
                        next_word(&self.buffer.text, self.buffer.head)
                    } else {
                        next(&self.buffer.text, self.buffer.head)
                    };
                    self.navigate(offset, modifiers.shift, window, cx);
                }
            }
            TextCommand::MoveToBoundary {
                boundary,
                modifiers,
            } => self.navigate(
                if boundary == TextBoundary::Start {
                    0
                } else {
                    self.buffer.text.len()
                },
                modifiers.shift,
                window,
                cx,
            ),
            TextCommand::Delete {
                direction,
                modifiers,
            } => {
                let mut range = self.buffer.range();
                if cfg!(target_os = "macos")
                    && modifiers.platform
                    && direction == TextDirection::Previous
                {
                    range.start = 0;
                } else if range.is_empty() {
                    let words = if cfg!(target_os = "macos") {
                        modifiers.alt
                    } else {
                        modifiers.control
                    };
                    if direction == TextDirection::Previous {
                        range.start = if words {
                            previous_word(&self.buffer.text, range.start)
                        } else {
                            previous(&self.buffer.text, range.start)
                        };
                    } else {
                        range.end = if words {
                            next_word(&self.buffer.text, range.end)
                        } else {
                            next(&self.buffer.text, range.end)
                        };
                    }
                }
                let mut next = self.buffer.replace(range.clone(), "");
                if self.cells.is_some()
                    && direction == TextDirection::Previous
                    && !(cfg!(target_os = "macos") && modifiers.platform)
                {
                    next = next.move_to(previous(&next.text, range.start.min(next.text.len())));
                }
                self.edit(next, window, cx);
            }
            TextCommand::Submit { .. } => {
                if let Some(submit) = self.submit.clone() {
                    submit(&self.buffer.text, window, cx);
                }
                if !window.default_prevented() {
                    if let Some(field) = &self.field {
                        field.submit_control(window, cx);
                    } else if let Some(submit) = self.implicit_submit.clone() {
                        submit(window, cx);
                    }
                }
            }
            TextCommand::MoveVertical { .. } | TextCommand::Cancel { .. } => {
                cx.propagate();
                return;
            }
        }
        window.prevent_default();
        cx.stop_propagation();
    }
    fn pointer_index(&self, position: Point<Pixels>) -> usize {
        let position = self
            .geometry
            .and_then(|geometry| geometry.to_element(position))
            .expect("painted input pointer requires valid coordinate geometry");
        if self.cells.is_some() {
            return self
                .cell_geometry
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    (a.bounds.center().x - position.x)
                        .abs()
                        .partial_cmp(&(b.bounds.center().x - position.x).abs())
                        .expect("finite cell positions")
                })
                .map(|(index, _)| {
                    self.buffer
                        .text
                        .char_indices()
                        .nth(index)
                        .map_or(self.buffer.text.len(), |(byte, _)| byte)
                })
                .unwrap_or(0);
        }
        let (Some(line), Some(bounds)) = (&self.line, self.bounds) else {
            return 0;
        };
        let x = position.x - bounds.left() + self.scroll;
        self.buffer
            .text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain(std::iter::once(self.buffer.text.len()))
            .min_by(|a, b| {
                (line.x_for_index(*a) - x)
                    .abs()
                    .partial_cmp(&(line.x_for_index(*b) - x).abs())
                    .expect("finite Input caret positions")
            })
            .unwrap_or(0)
    }
}
enum HistoryDirection {
    Undo,
    Redo,
}

impl EntityInputHandler for Runtime {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = from_utf16(&self.buffer.text, range);
        *actual = Some(to_utf16(&self.buffer.text, range.clone()));
        Some(self.buffer.text[range].to_string())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let selected = self.buffer.selection();
        Some(UTF16Selection {
            range: selected.range,
            reversed: selected.reversed,
        })
    }
    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = from_utf16(&self.buffer.text, range);
        self.buffer = self.buffer.move_to(range.start).select_to(range.end);
        self.notify_selection(window, cx);
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.text.encode_utf16().count())
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.buffer
            .marked
            .clone()
            .map(|range| to_utf16(&self.buffer.text, range))
    }
    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.cells.is_some() {
            if let Some(marked) = self.buffer.marked.clone() {
                let text = self.buffer.text[marked.clone()].to_owned();
                let range = to_utf16(&self.buffer.text, marked);
                self.replace_text_in_range(Some(range), &text, window, cx);
                return;
            }
        }
        let was_composing = self.buffer.marked.take().is_some();
        if was_composing && self.buffer.text != self.accepted {
            if let Some(change) = self.composite_change.clone() {
                change(&self.buffer.text, TextEdit::Commit, window, cx);
            }
        }
        if let Some(before) = self.composition.take() {
            self.history.past.push(before);
            self.history.future.clear();
        }
        window.notify_text_input_changed(&self.focus);
        self.notify_selection(window, cx);
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut range = self.buffer.replacement_range(range);
        if self.cells.is_some() {
            let digits: String = text.chars().filter(char::is_ascii_digit).collect();
            if !text.is_empty() && digits.is_empty() {
                if self.buffer.marked.is_some() {
                    self.buffer.marked = None;
                    self.synchronize(self.accepted.clone());
                    self.composition = None;
                    self.notify_selection(window, cx);
                }
                return;
            }
            if !digits.is_empty() && self.buffer.marked.is_none() {
                range.end = range
                    .end
                    .max((range.start + digits.len()).min(self.buffer.text.len()));
            }
            self.edit(self.buffer.replace(range, &digits), window, cx);
        } else {
            self.edit(self.buffer.replace(range, text), window, cx);
        }
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.buffer.replacement_range(range);
        self.edit(self.buffer.compose(range, text, selection), window, cx);
    }
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if self.cells.is_some() {
            let range = from_utf16(&self.buffer.text, range);
            let start = self.buffer.text[..range.start].chars().count();
            let end = self.buffer.text[..range.end].chars().count();
            let first = self
                .cell_geometry
                .get(start.min(self.cell_geometry.len().checked_sub(1)?))?;
            if range.is_empty() {
                return self.geometry?.to_window(Bounds::new(
                    point(first.bounds.center().x, first.bounds.top()),
                    size(px(1.), first.bounds.size.height),
                ));
            }
            let last = self
                .cell_geometry
                .get(end.saturating_sub(1).min(self.cell_geometry.len() - 1))?;
            return self.geometry?.to_window(Bounds::from_corners(
                first.bounds.origin,
                last.bounds.bottom_right(),
            ));
        }
        let line = self.line.as_ref()?;
        let bounds = self.bounds?;
        if line.text != self.buffer.text {
            return None;
        }
        let range = from_utf16(&self.buffer.text, range);
        self.geometry?.to_window(Bounds::from_corners(
            point(
                bounds.left() + line.x_for_index(range.start) - self.scroll,
                bounds.top(),
            ),
            point(
                bounds.left() + line.x_for_index(range.end) - self.scroll,
                bounds.bottom(),
            ),
        ))
    }
    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range, bounds, window, cx)
            .into_iter()
            .collect()
    }
    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        if self.cells.is_none() && self.line.as_ref()?.text != self.buffer.text {
            return None;
        }
        self.geometry?.scale()?;
        Some(to_utf16(&self.buffer.text, 0..self.pointer_index(position)).end)
    }
    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.editable()
    }
}

/// A single-line, application-controlled text input using native text services.
/// Field owns labeling and validation; caller styles own the presentation.
/// Text editing and IME mechanics are shared privately with other text controls.
#[derive(IntoElement)]
pub struct Input {
    control: TextControl,
}
impl Input {
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        Self {
            control: TextControl::new(id, value),
        }
    }
    pub(crate) fn composite_focus(&self) -> Option<FocusHandle> {
        self.control.focus.clone()
    }
    pub(crate) fn composite(mut self, composite: TextComposite) -> Self {
        self.control = self.control.composite(composite);
        self
    }
    pub fn placeholder(mut self, value: impl Into<SharedString>) -> Self {
        self.control = self.control.placeholder(value);
        self
    }
    pub fn disabled(mut self, value: bool) -> Self {
        self.control = self.control.disabled(value);
        self
    }
    pub fn read_only(mut self, value: bool) -> Self {
        self.control = self.control.read_only(value);
        self
    }
    pub fn accessibility_label(mut self, value: impl Into<SharedString>) -> Self {
        self.control = self.control.accessibility_label(value);
        self
    }
    pub fn placeholder_color(mut self, value: impl Into<Hsla>) -> Self {
        self.control = self.control.placeholder_color(value);
        self
    }
    pub fn selection_color(mut self, value: impl Into<Hsla>) -> Self {
        self.control = self.control.selection_color(value);
        self
    }
    pub fn caret_color(mut self, value: impl Into<Hsla>) -> Self {
        self.control = self.control.caret_color(value);
        self
    }
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.control = self.control.track_focus(focus);
        self
    }
    pub fn focus(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus(style);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus_visible(style);
        self
    }
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.control = self.control.on_change(handler);
        self
    }
    pub fn on_submit(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.control = self.control.on_submit(handler);
        self
    }
    pub fn on_select(
        mut self,
        handler: impl Fn(&InputSelection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.control = self.control.on_select(handler);
        self
    }
}
impl Styled for Input {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}
impl crate::FieldControl for Input {
    type Value = SharedString;
    fn field_value(&self) -> Self::Value {
        self.control.field_value()
    }
    fn field_filled(&self) -> bool {
        self.control.field_filled()
    }
    fn field_disabled(&self) -> bool {
        self.control.field_disabled()
    }
    fn field_requires_value(&self) -> bool {
        self.control.field_requires_value()
    }
    fn field_label_behavior(&self) -> crate::FieldLabelBehavior {
        crate::FieldLabelBehavior::Focus
    }
    fn with_field(mut self, binding: crate::FieldControlBinding) -> Self {
        self.control = self.control.with_field(binding);
        self
    }
}
impl RenderOnce for Input {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.control.render(window, cx)
    }
}

/// Presentation of a fixed-length numeric document as individual cells.
#[derive(Clone)]
pub(crate) struct TextCells {
    pub length: usize,
    pub style: StyleRefinement,
    pub focus_visible: StyleRefinement,
}
#[derive(Clone)]
struct CellGeometry {
    bounds: Bounds<Pixels>,
    color: Hsla,
}

/// Private single-line editing and native text services shared by text controls.
/// Callers own value semantics, validation policy, and presentation.
#[derive(IntoElement)]
pub(crate) struct TextControl {
    id: ElementId,
    pub(crate) element: Stateful<gpui::Div>,
    value: SharedString,
    placeholder: SharedString,
    disabled: bool,
    read_only: bool,
    focus: Option<FocusHandle>,
    change: Option<Change>,
    submit: Option<Change>,
    select: Option<Select>,
    command_handler: Option<CommandHandler>,
    blur_handler: Option<BlurHandler>,
    field: Option<crate::FieldControlBinding>,
    placeholder_color: Option<Hsla>,
    selection_color: Option<Hsla>,
    caret_color: Option<Hsla>,
    cells: Option<TextCells>,
    composite: Option<TextComposite>,
    #[cfg(test)]
    probe: Option<RuntimeProbe>,
}
impl TextControl {
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            value: single_line(&value.into()),
            placeholder: "".into(),
            disabled: false,
            read_only: false,
            focus: None,
            change: None,
            submit: None,
            select: None,
            command_handler: None,
            blur_handler: None,
            field: None,
            placeholder_color: None,
            selection_color: None,
            caret_color: None,
            cells: None,
            composite: None,
            #[cfg(test)]
            probe: None,
        }
    }
    pub(crate) fn cells(mut self, cells: TextCells) -> Self {
        assert!(cells.length > 0, "cell input length must be positive");
        self.cells = Some(cells);
        self
    }
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    pub fn read_only(mut self, value: bool) -> Self {
        self.read_only = value;
        self
    }
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.element = self.element.focus_visible(style);
        self
    }
    pub fn focus(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.element = self.element.focus(style);
        self
    }
    pub fn placeholder_color(mut self, color: impl Into<Hsla>) -> Self {
        self.placeholder_color = Some(color.into());
        self
    }
    pub fn selection_color(mut self, color: impl Into<Hsla>) -> Self {
        self.selection_color = Some(color.into());
        self
    }
    pub fn caret_color(mut self, color: impl Into<Hsla>) -> Self {
        self.caret_color = Some(color.into());
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    pub fn on_submit(
        mut self,
        submit: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.submit = Some(Rc::new(submit));
        self
    }
    pub(crate) fn composite(mut self, composite: TextComposite) -> Self {
        self.disabled |= composite.disabled;
        self.read_only |= composite.read_only;
        self.value = composite.value.clone();
        self.focus = Some(composite.focus.clone());
        self.command_handler = Some(composite.on_command.clone());
        self.composite = Some(composite);
        self
    }
    pub(crate) fn on_blur(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.blur_handler = Some(Rc::new(handler));
        self
    }
    pub fn on_select(
        mut self,
        select: impl Fn(&InputSelection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.select = Some(Rc::new(select));
        self
    }
}
impl Styled for TextControl {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl crate::FieldControl for TextControl {
    type Value = SharedString;
    fn field_value(&self) -> Self::Value {
        self.value.clone()
    }
    fn field_filled(&self) -> bool {
        !self.value.is_empty()
    }
    fn field_disabled(&self) -> bool {
        self.disabled
    }
    fn field_requires_value(&self) -> bool {
        !self.read_only
    }
    fn field_label_behavior(&self) -> crate::FieldLabelBehavior {
        crate::FieldLabelBehavior::Focus
    }
    fn with_field(mut self, binding: crate::FieldControlBinding) -> Self {
        self.disabled |= binding.disabled();
        self.field = Some(binding);
        self
    }
}
impl RenderOnce for TextControl {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.disabled |= crate::fieldset::controls_disabled(window);
        let value = self.value.clone();
        let runtime =
            window.use_keyed_state((self.id.clone(), "input-runtime"), cx, |window, cx| {
                let focus = self
                    .focus
                    .clone()
                    .unwrap_or_else(|| cx.focus_handle())
                    .tab_stop(true);
                let enter = cx.on_focus(&focus, window, |input: &mut Runtime, window, cx| {
                    input.caret_visible = true;
                    input.blink = Some(cx.spawn_in(window, async move |input, cx| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(500))
                                .await;
                            if input.upgrade().is_none() {
                                return;
                            }
                            let keep = input
                                .update_in(cx, |input, window, cx| {
                                    if !input.focus.is_focused(window) {
                                        return false;
                                    }
                                    input.caret_visible = !input.caret_visible;
                                    window.refresh();
                                    cx.notify();
                                    true
                                })
                                .expect("focused Input's window remains alive");
                            if !keep {
                                return;
                            }
                        }
                    }));
                });
                let exit = cx.on_blur(&focus, window, |input: &mut Runtime, window, cx| {
                    input.blink = None;
                    input.selecting = false;
                    input.caret_visible = false;
                    if input.buffer.marked.is_some() {
                        input.unmark_text(window, cx);
                    }
                    if let Some(handler) = input.blur_handler.clone() {
                        handler(window, cx);
                    }
                    cx.notify();
                });
                Runtime {
                    buffer: Buffer::new(value.clone()),
                    accepted: value,
                    pending: None,
                    composition: None,
                    history: History {
                        past: Vec::new(),
                        future: Vec::new(),
                    },
                    focus,
                    disabled: false,
                    read_only: false,
                    selecting: false,
                    line: None,
                    cells: None,
                    cell_geometry: Vec::new(),
                    bounds: None,
                    geometry: None,
                    scroll: px(0.),
                    change: None,
                    composite_change: None,
                    submit: None,
                    select: None,
                    command_handler: None,
                    blur_handler: None,
                    field: None,
                    implicit_submit: None,
                    caret_visible: true,
                    blink: None,
                    _subscriptions: vec![enter, exit],
                }
            });
        let changed = runtime.update(cx, |input, _| {
            input.cells = self.cells.clone();
            let changed = input.synchronize(self.value.clone());
            input.disabled = self.disabled;
            input.read_only = self.read_only;
            input.change = self.change;
            input.composite_change = self
                .composite
                .as_ref()
                .map(|composite| composite.on_edit.clone());
            input.submit = self.submit;
            input.select = self.select;
            input.command_handler = self.command_handler;
            input.blur_handler = self.blur_handler;
            input.field = self.field.clone();
            input.implicit_submit =
                crate::form::submit_action(window, crate::FormSubmitReason::Enter);
            if self.disabled || self.read_only {
                input.selecting = false;
                input.buffer.marked = None;
                if let Some(before) = input.composition.take() {
                    input.history.past.push(before);
                    input.history.future.clear();
                }
                if self.disabled {
                    input.blink = None;
                }
            }
            changed
        });
        #[cfg(test)]
        if let Some(probe) = &self.probe {
            *probe.borrow_mut() = Some(runtime.downgrade());
        }

        let focus = runtime.read(cx).focus.clone();
        if changed {
            window.notify_text_input_changed(&focus);
            if let Some(select) = runtime.read(cx).select.clone() {
                let selection = runtime.read(cx).buffer.selection();
                window.defer(cx, move |window, cx| select(&selection, window, cx));
            }
        }

        let mut element = self
            .element
            .flex()
            .items_center()
            .overflow_hidden()
            .role(Role::TextInput)
            .aria_value(self.value)
            .aria_placeholder(self.placeholder.clone())
            .aria_disabled(self.disabled)
            .aria_read_only(self.read_only);
        if let Some(field) = &self.field {
            element = field.decorate(element);
            if !self.disabled {
                field.register_focus(&focus);
                let runtime = runtime.downgrade();
                field.register_text_selection(&focus, move |window, cx| {
                    if let Some(runtime) = runtime.upgrade() {
                        runtime.update(cx, |input, cx| {
                            input.buffer =
                                input.buffer.move_to(0).select_to(input.buffer.text.len());
                            input.notify_selection(window, cx);
                        });
                    }
                });
            }
        }
        if !self.disabled {
            element = element
                .track_focus(&focus)
                .cursor(CursorStyle::IBeam)
                .on_a11y_action(gpui::accesskit::Action::SetValue, {
                    let runtime = runtime.clone();
                    move |data, window, cx| {
                        if let Some(gpui::accesskit::ActionData::Value(value)) = data {
                            runtime.update(cx, |input, cx| {
                                input.replace_text_in_range(
                                    Some(0..input.buffer.text.encode_utf16().count()),
                                    value,
                                    window,
                                    cx,
                                )
                            });
                        }
                    }
                });
        }
        if let Some(cells) = &self.cells {
            element = element.relative();
            let input = runtime.read(cx);
            let active = input.buffer.text[..input.buffer.range().start]
                .chars()
                .count()
                .min(cells.length - 1);
            let focus_visible = input.focus.is_focused(window) && window.last_input_was_keyboard();
            let geometry = vec![
                CellGeometry {
                    bounds: Bounds::default(),
                    color: window.text_style().color
                };
                cells.length
            ];
            runtime.update(cx, |input, _| input.cell_geometry = geometry);
            for index in 0..cells.length {
                let mut cell = div().id(index).relative().overflow_hidden();
                use gpui::Refineable as _;
                cell.style().refine(&cells.style);
                if active == index && focus_visible {
                    cell.style().refine(&cells.focus_visible);
                }
                element = element.child(cell.child(CellGlyph {
                    runtime: runtime.clone(),
                    index,
                    selection_color: self.selection_color,
                }));
            }
        }
        let document = TextDocument(runtime.downgrade());
        let element = element.child(TextElement {
            runtime: runtime.clone(),
            placeholder: self.placeholder,
            placeholder_color: self.placeholder_color,
            selection_color: self.selection_color,
            caret_color: self.caret_color,
        });
        let element =
            if let Some(decorate) = self.composite.and_then(|composite| composite.decorate) {
                decorate(element, document, window, cx)
            } else {
                element
            };
        decorate_input_commands(element, runtime, window, cx)
    }
}

struct TextElement {
    runtime: Entity<Runtime>,
    placeholder: SharedString,
    placeholder_color: Option<Hsla>,
    selection_color: Option<Hsla>,
    caret_color: Option<Hsla>,
}
struct TextPrepaint {
    line: Option<ShapedLine>,
    origin: Point<Pixels>,
    selection: Option<Bounds<Pixels>>,
    caret: Option<Bounds<Pixels>>,
    hitbox: gpui::Hitbox,
    selection_color: Hsla,
    caret_color: Hsla,
}
impl IntoElement for TextElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = TextPrepaint;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        if self.runtime.read(cx).cells.is_some() {
            style.position = gpui::Position::Absolute;
            style.inset = gpui::Edges::all(px(0.).into());
            style.size.height = relative(1.).into();
        } else {
            style.size.height = window.line_height().into();
        }
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> TextPrepaint {
        let input = self.runtime.read(cx);
        let buffer = input.buffer.clone();
        let style = window.text_style();
        let coordinates = TextGeometry {
            element: bounds,
            visual: window.element_to_window(bounds),
        };
        if let Some(cells) = &input.cells {
            let active = buffer.text[..buffer.range().start]
                .chars()
                .count()
                .min(cells.length - 1);
            let geometry = input
                .cell_geometry
                .get(active)
                .expect("each cell has a layout box")
                .clone();
            let caret = buffer.range().is_empty().then(|| {
                Bounds::new(
                    point(geometry.bounds.center().x, geometry.bounds.top()),
                    size(px(1.), geometry.bounds.size.height),
                )
            });
            self.runtime.update(cx, |input, _| {
                input.scroll = px(0.);
                input.line = None;
                input.bounds = Some(bounds);
                input.geometry = Some(coordinates);
            });
            return TextPrepaint {
                line: None,
                origin: bounds.origin,
                selection: None,
                caret,
                hitbox: window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
                selection_color: self.selection_color.unwrap_or(geometry.color),
                caret_color: self.caret_color.unwrap_or(geometry.color),
            };
        }
        let placeholder = buffer.text.is_empty();
        let text = if placeholder {
            self.placeholder.clone()
        } else {
            buffer.text.clone()
        };
        let mut subdued = style.color;
        subdued.a *= 0.5;
        let color = if placeholder {
            self.placeholder_color.unwrap_or(subdued)
        } else {
            style.color
        };
        let run = TextRun {
            len: text.len(),
            letter_spacing: style.letter_spacing,
            text_transform: style.text_transform,
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked) = buffer.marked.as_ref() {
            vec![
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.len(),
                    underline: Some(UnderlineStyle {
                        color: Some(color),
                        thickness: px(1.),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: text.len() - marked.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };
        let line = window.text_system().shape_line(
            text,
            style.font_size.to_pixels(window.rem_size()),
            &runs,
            None,
        );
        let cursor = if placeholder {
            px(0.)
        } else {
            line.x_for_index(buffer.head)
        };
        let width = bounds.size.width.max(px(1.));
        let max_scroll = (line.width - width + px(1.)).max(px(0.));
        let mut scroll = input.scroll.min(max_scroll);
        if cursor < scroll {
            scroll = cursor;
        } else if cursor > scroll + width - px(1.) {
            scroll = cursor - width + px(1.);
        }
        scroll = scroll.clamp(px(0.), max_scroll);
        let origin = point(bounds.left() - scroll, bounds.top());
        let range = buffer.range();
        let selection = (!range.is_empty()).then(|| {
            Bounds::from_corners(
                point(origin.x + line.x_for_index(range.start), bounds.top()),
                point(origin.x + line.x_for_index(range.end), bounds.bottom()),
            )
        });
        let caret = Bounds::new(
            point(origin.x + cursor, bounds.top()),
            size(px(1.), bounds.size.height),
        );
        let mut selected = style.color;
        selected.a *= 0.25;
        self.runtime.update(cx, |input, _| {
            input.scroll = scroll;
            input.line = Some(line.clone());
            input.bounds = Some(bounds);
            input.geometry = Some(coordinates);
        });
        let hitbox = window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal);
        TextPrepaint {
            line: Some(line),
            origin,
            selection,
            caret: selection.is_none().then_some(caret),
            hitbox,
            selection_color: self.selection_color.unwrap_or(selected),
            caret_color: self.caret_color.unwrap_or(style.color),
        }
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut TextPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let input = self.runtime.read(cx);
        let focused = input.focus.is_focused(window);
        let disabled = input.disabled;
        let caret_visible = input.caret_visible;
        if !disabled {
            window.handle_input(
                &input.focus,
                ElementInputHandler::new(
                    input
                        .geometry
                        .expect("painted input has prepaint geometry")
                        .visual,
                    self.runtime.clone(),
                ),
                cx,
            );
        }
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if focused {
                if let Some(selection) = prepaint.selection {
                    window.paint_quad(fill(selection, prepaint.selection_color));
                }
            }
            if let Some(line) = &prepaint.line {
                line.paint(
                    prepaint.origin,
                    window.line_height(),
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                )
                .expect("Input shaped text must paint");
            }
            if focused && caret_visible {
                if let Some(caret) = prepaint.caret {
                    window.paint_quad(fill(caret, prepaint.caret_color));
                }
            }
        });
        if disabled {
            return;
        }
        let hitbox = prepaint.hitbox.clone();
        let runtime = self.runtime.clone();
        window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, window, cx| {
            if !phase.bubble() || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
                return;
            }
            runtime.update(cx, |input, cx| {
                input.focus.focus(window, cx);
                input.selecting = true;
                let index = input.pointer_index(event.position);
                if event.click_count >= 3 {
                    input.buffer = input.buffer.move_to(0).select_to(input.buffer.text.len());
                } else if event.click_count == 2 {
                    let (start, end) = input
                        .buffer
                        .text
                        .split_word_bound_indices()
                        .find(|(i, w)| *i <= index && index < *i + w.len())
                        .map(|(i, w)| (i, i + w.len()))
                        .unwrap_or((index, index));
                    input.buffer = input.buffer.move_to(start).select_to(end);
                } else {
                    input.buffer = if event.modifiers.shift {
                        input.buffer.select_to(index)
                    } else if input.cells.is_some() {
                        input
                            .buffer
                            .move_to(index)
                            .select_to(next(&input.buffer.text, index))
                    } else {
                        input.buffer.move_to(index)
                    };
                }
                input.notify_selection(window, cx);
                window.request_virtual_keyboard();
            });
            window.capture_pointer(hitbox.id);
            window.prevent_default();
            cx.stop_propagation();
        });
        let runtime = self.runtime.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if !phase.capture() || !runtime.read(cx).selecting {
                return;
            }
            runtime.update(cx, |input, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    input.selecting = false;
                    window.release_pointer();
                    return;
                }
                let index = input.pointer_index(event.position);
                input.buffer = input.buffer.select_to(index);
                input.notify_selection(window, cx);
            });
            cx.stop_propagation();
        });
        let runtime = self.runtime.clone();
        window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, window, cx| {
            if phase.capture() && event.button == MouseButton::Left && runtime.read(cx).selecting {
                runtime.update(cx, |input, _| input.selecting = false);
                window.release_pointer();
                cx.stop_propagation();
            }
        });
    }
}

struct CellGlyph {
    runtime: Entity<Runtime>,
    index: usize,
    selection_color: Option<Hsla>,
}
struct CellPrepaint {
    line: ShapedLine,
    origin: Point<Pixels>,
    line_height: Pixels,
    selection: Option<Hsla>,
}
impl IntoElement for CellGlyph {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for CellGlyph {
    type RequestLayoutState = ();
    type PrepaintState = CellPrepaint;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.position = gpui::Position::Absolute;
        style.inset = gpui::Edges::all(px(0.).into());
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> CellPrepaint {
        let input = self.runtime.read(cx);
        let buffer = input.buffer.clone();
        let style = window.text_style();
        let start = buffer
            .text
            .char_indices()
            .nth(self.index)
            .map_or(buffer.text.len(), |(byte, _)| byte);
        let end = buffer
            .text
            .char_indices()
            .nth(self.index + 1)
            .map_or(buffer.text.len(), |(byte, _)| byte);
        let text: SharedString = buffer.text[start..end].to_owned().into();
        let marked = buffer
            .marked
            .as_ref()
            .is_some_and(|range| range.start < end && start < range.end);
        let line = window.text_system().shape_line(
            text.clone(),
            style.font_size.to_pixels(window.rem_size()),
            &[TextRun {
                len: text.len(),
                font: style.font(),
                color: style.color,
                background_color: None,
                underline: marked.then_some(UnderlineStyle {
                    color: Some(style.color),
                    thickness: px(1.),
                    wavy: false,
                }),
                strikethrough: None,
                letter_spacing: style.letter_spacing,
                text_transform: style.text_transform,
            }],
            None,
        );
        let line_height = window.line_height();
        let origin = point(
            bounds.center().x - line.width / 2.,
            bounds.center().y - line_height / 2.,
        );
        let selection = (input.focus.is_focused(window)
            && !buffer.range().is_empty()
            && buffer.range().start < end
            && start < buffer.range().end)
            .then(|| {
                self.selection_color.unwrap_or_else(|| {
                    let mut color = style.color;
                    color.a *= 0.25;
                    color
                })
            });
        self.runtime.update(cx, |input, _| {
            input.cell_geometry[self.index] = CellGeometry {
                bounds,
                color: style.color,
            }
        });
        CellPrepaint {
            line,
            origin,
            line_height,
            selection,
        }
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut CellPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(color) = prepaint.selection {
                window.paint_quad(fill(bounds, color));
            }
            prepaint
                .line
                .paint(
                    prepaint.origin,
                    prepaint.line_height,
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                )
                .expect("cell input glyph must paint");
        });
    }
}

#[cfg(test)]
type RuntimeProbe = Rc<std::cell::RefCell<Option<gpui::WeakEntity<Runtime>>>>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Button, Field, FieldError, FieldErrorMatch, FieldLabel, FieldState, FieldValidationMode,
        FieldValidity,
        test_support::{draw as draw_frame, key},
    };
    use gpui::{AnyElement, Modifiers, Render, TestAppContext, VisualTestContext};
    struct Harness {
        value: SharedString,
        disabled: bool,
        read_only: bool,
        reject: bool,
        uppercase: bool,
        field: bool,
        submits: usize,
        state: Option<FieldState>,
        probe: RuntimeProbe,
        focus: FocusHandle,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut input = Input::new("input", self.value.clone())
                .placeholder("Your name")
                .track_focus(&self.focus)
                .disabled(self.disabled)
                .read_only(self.read_only)
                .w(px(200.))
                .h(px(32.))
                .px(px(8.))
                .text_size(px(14.))
                .line_height(px(20.))
                .on_change(cx.listener(|view, value: &SharedString, _, cx| {
                    if !view.reject {
                        view.value = if view.uppercase {
                            value.to_uppercase().into()
                        } else {
                            value.clone()
                        };
                    }
                    cx.notify();
                }))
                .on_submit(cx.listener(|view, _, _, cx| {
                    view.submits += 1;
                    cx.notify();
                }));
            input.control.element = input.control.element.debug_selector(|| "input".into());
            input.control.probe = Some(self.probe.clone());
            let control: AnyElement = if self.field {
                Field::new("name-field", input)
                    .label(FieldLabel::new("Name"))
                    .error(FieldError::new(FieldErrorMatch::Invalid))
                    .required("Required")
                    .validation_mode(FieldValidationMode::OnSubmit)
                    .validate(|value| {
                        if !value.is_empty() && value.graphemes(true).count() < 2 {
                            vec!["Use at least two characters".into()]
                        } else {
                            Vec::new()
                        }
                    })
                    .flex()
                    .flex_col()
                    .on_state_change(cx.listener(|view, state: &FieldState, _, cx| {
                        view.state = Some(state.clone());
                        cx.notify();
                    }))
                    .into_any_element()
            } else {
                input.into_any_element()
            };
            div()
                .id("root")
                .tab_group()
                .flex()
                .flex_col()
                .child(control)
                .child(Button::new("after").size(px(30.)).child("After"))
        }
    }
    fn harness(value: &str, cx: &mut Context<Harness>) -> Harness {
        Harness {
            value: value.into(),
            disabled: false,
            read_only: false,
            reject: false,
            uppercase: false,
            field: false,
            submits: 0,
            state: None,
            probe: Rc::new(std::cell::RefCell::new(None)),
            focus: cx.focus_handle(),
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.activate_window());
        draw_frame(cx);
        cx.run_until_parked();
    }
    fn focus(view: &Entity<Harness>, cx: &mut VisualTestContext) {
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        draw(cx);
    }
    fn runtime(view: &Entity<Harness>, cx: &mut VisualTestContext) -> Entity<Runtime> {
        cx.update(|_, cx| {
            view.read(cx)
                .probe
                .borrow()
                .as_ref()
                .expect("Input rendered")
                .upgrade()
                .expect("Input remains mounted")
        })
    }
    fn primary(key: &str) -> String {
        format!(
            "{}-{key}",
            if cfg!(target_os = "macos") {
                "cmd"
            } else {
                "ctrl"
            }
        )
    }
    #[gpui::test]
    fn typing_selection_grapheme_deletion_and_history(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| harness("", cx));
        draw(cx);
        focus(&view, cx);
        cx.simulate_input("Ae\u{301}👨‍👩‍👧‍👦Z");
        draw(cx);
        key(cx, "end");
        key(cx, "backspace");
        key(cx, "backspace");
        cx.update(|_, cx| assert_eq!(view.read(cx).value, "Ae\u{301}"));
        key(cx, "backspace");
        cx.update(|_, cx| assert_eq!(view.read(cx).value, "A"));
        key(cx, &primary("z"));
        cx.update(|_, cx| assert_eq!(view.read(cx).value, "Ae\u{301}"));
        key(cx, &primary("shift-z"));
        cx.update(|_, cx| assert_eq!(view.read(cx).value, "A"));
        key(cx, "home");
        key(cx, "shift-right");
        key(cx, "delete");
        cx.update(|_, cx| assert!(view.read(cx).value.is_empty()));
    }
    #[gpui::test]
    fn native_utf16_composition_selection_commit_and_one_undo(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| harness("A🙂Z", cx));
        draw(cx);
        focus(&view, cx);
        let input = runtime(&view, cx);
        input.update_in(cx, |input, window, cx| {
            assert_eq!(input.text_length_utf16(window, cx), Some(4));
            input.set_selected_text_range(1..3, window, cx);
            input.replace_and_mark_text_in_range(None, "é🙂", Some(1..3), window, cx);
            assert_eq!(input.buffer.text, "Aé🙂Z");
            assert_eq!(input.marked_text_range(window, cx), Some(1..4));
            assert_eq!(
                input.selected_text_range(false, window, cx).unwrap().range,
                2..4
            );
        });
        draw(cx);
        input.update_in(cx, |input, window, cx| {
            input.replace_and_mark_text_in_range(None, "漢", Some(1..1), window, cx)
        });
        draw(cx);
        key(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).submits, 0));
        input.update_in(cx, |input, window, cx| {
            input.replace_text_in_range(None, "漢字", window, cx)
        });
        draw(cx);
        cx.update(|_, cx| assert_eq!(view.read(cx).value, "A漢字Z"));
        key(cx, &primary("z"));
        cx.update(|_, cx| assert_eq!(view.read(cx).value, "A🙂Z"));
        input.update_in(cx, |input, window, cx| {
            let mut actual = None;
            assert_eq!(
                input.text_for_range(1..3, &mut actual, window, cx),
                Some("🙂".into())
            );
            assert_eq!(actual, Some(1..3));
        });
    }
    #[gpui::test]
    fn controlled_rejection_rewrite_and_programmatic_reset(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| harness("base", cx));
        draw(cx);
        focus(&view, cx);
        key(cx, "end");
        view.update(cx, |view, cx| {
            view.reject = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_input("x");
        draw(cx);
        let input = runtime(&view, cx);
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).value, "base");
            assert_eq!(input.read(cx).buffer.text, "base");
            assert_eq!(input.read(cx).buffer.head, 4);
        });
        view.update(cx, |view, cx| {
            view.reject = false;
            view.uppercase = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_input("z");
        draw(cx);
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).value, "BASEZ");
            assert_eq!(input.read(cx).buffer.text, "BASEZ");
        });
        view.update(cx, |view, cx| {
            view.value = "日本語🙂".into();
            cx.notify();
        });
        draw(cx);
        cx.update(|_, cx| assert_eq!(input.read(cx).buffer.text, "日本語🙂"));
    }
    #[gpui::test]
    fn clipboard_single_line_read_only_and_disabled(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| harness("text", cx));
        draw(cx);
        focus(&view, cx);
        key(cx, &primary("a"));
        key(cx, &primary("c"));
        cx.update(|_, cx| {
            assert_eq!(
                cx.read_from_clipboard().unwrap().text(),
                Some("text".into())
            )
        });
        key(cx, &primary("x"));
        cx.update(|_, cx| assert!(view.read(cx).value.is_empty()));
        cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("日本\r\n語🙂".into())));
        key(cx, &primary("v"));
        cx.update(|_, cx| assert_eq!(view.read(cx).value, "日本語🙂"));
        view.update(cx, |view, cx| {
            view.read_only = true;
            cx.notify();
        });
        draw(cx);
        key(cx, &primary("a"));
        key(cx, "backspace");
        cx.simulate_input("x");
        draw(cx);
        let input = runtime(&view, cx);
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).value, "日本語🙂");
            assert_eq!(input.read(cx).buffer.selection().range, 0..5);
        });
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        key(cx, &primary("v"));
        cx.update(|_, cx| assert_eq!(view.read(cx).value, "日本語🙂"));
    }
    #[gpui::test]
    fn long_text_scroll_and_native_geometry_follow_caret(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| harness(&"日本🙂".repeat(100), cx));
        draw(cx);
        focus(&view, cx);
        key(cx, "end");
        draw(cx);
        let input = runtime(&view, cx);
        input.update_in(cx, |input, window, cx| {
            assert!(input.scroll > px(0.));
            let bounds = input.bounds.unwrap();
            let end = input.buffer.text.encode_utf16().count();
            let caret = input
                .bounds_for_range(end..end, bounds, window, cx)
                .unwrap();
            assert!(caret.left() >= bounds.left() && caret.right() <= bounds.right() + px(1.));
            assert_eq!(
                input.character_index_for_point(caret.origin, window, cx),
                Some(end)
            );
            assert_eq!(
                input
                    .selection_bounds_for_range(0..end, bounds, window, cx)
                    .len(),
                1
            );
        });
        key(cx, "home");
        draw(cx);
        cx.update(|_, cx| assert_eq!(input.read(cx).scroll, px(0.)));
    }
    #[gpui::test]
    fn drag_selection_continues_outside_control(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| harness("Drag this text", cx));
        draw(cx);
        let bounds = cx.debug_bounds("input").unwrap();
        let start = point(bounds.left() + px(8.), bounds.center().y);
        let end = point(bounds.right() + px(60.), bounds.top() - px(20.));
        cx.simulate_mouse_move(start, None, Modifiers::default());
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
        draw(cx);
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        draw(cx);
        let input = runtime(&view, cx);
        cx.update(|_, cx| assert_eq!(input.read(cx).buffer.range(), 0..14));
        key(cx, "backspace");
        cx.update(|_, cx| assert!(view.read(cx).value.is_empty()));
    }
    #[gpui::test]
    fn enter_validates_latest_accepted_field_value_and_read_only_skips_required(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = harness("", cx);
            view.field = true;
            view
        });
        draw(cx);
        focus(&view, cx);
        key(cx, "enter");
        draw(cx);
        cx.update(|_, cx| {
            assert!(view.read(cx).state.as_ref().unwrap().invalid());
            assert_eq!(view.read(cx).submits, 1);
        });
        cx.simulate_input("Ab");
        draw(cx);
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).state.as_ref().unwrap().validity,
                FieldValidity::Valid
            )
        });
        view.update(cx, |view, cx| {
            view.value = "".into();
            view.read_only = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "enter");
        draw(cx);
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).state.as_ref().unwrap().validity,
                FieldValidity::Valid
            )
        });
    }
    #[test]
    fn utf16_offsets_and_single_line_values_never_split_unicode_scalars() {
        let value = "A🙂漢e\u{301}";
        for index in 0..=10 {
            let offset = byte_offset(value, index);
            assert!(value.is_char_boundary(offset));
        }
        assert_eq!(from_utf16(value, 1..3), 1..5);
        assert_eq!(single_line("a\r\nb\nc"), "abc");
        let buffer = Buffer::new("e\u{301}🙂".into());
        assert_eq!(next(&buffer.text, 0), 3);
        assert_eq!(previous(&buffer.text, 7), 3);
    }

    // Insert inside input.rs's existing tests module.
    gpui::actions!(input_owner_regression, [InputAncestorHome, InputUnrelated]);
    struct InputOwnerRegression {
        value: SharedString,
        focus: FocusHandle,
        ancestor: usize,
        unrelated: usize,
    }
    impl Render for InputOwnerRegression {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .key_context("InputOwnerRegression")
                .on_action(cx.listener(|view, _: &InputAncestorHome, _, cx| {
                    view.ancestor += 1;
                    cx.notify();
                }))
                .on_action(cx.listener(|view, _: &InputUnrelated, _, cx| {
                    view.unrelated += 1;
                    cx.notify();
                }))
                .child(
                    Input::new("plain-input", self.value.clone())
                        .track_focus(&self.focus)
                        .w(px(180.))
                        .h(px(28.))
                        .on_change(cx.listener(|view, text: &SharedString, _, cx| {
                            view.value = text.clone();
                            cx.notify();
                        })),
                )
        }
    }
    #[gpui::test]
    fn plain_input_home_owns_selection_before_ancestor_binding(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.bind_keys([
                gpui::KeyBinding::new("home", InputAncestorHome, Some("InputOwnerRegression")),
                gpui::KeyBinding::new("ctrl-k", InputUnrelated, Some("InputOwnerRegression")),
            ])
        });
        let (view, cx) = cx.add_window_view(|_, cx| InputOwnerRegression {
            value: "A🙂Z".into(),
            focus: cx.focus_handle(),
            ancestor: 0,
            unrelated: 0,
        });
        draw(cx);
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        draw(cx);
        let handle = cx.update(|window, _| window.window_handle());
        for command in ["home", "fn-home"] {
            {
                use gpui::PlatformWindow as _;
                let mut window = cx.cx.test_window(handle);
                let mut handler = window
                    .take_input_handler()
                    .expect("editable focused Input owns native text services");
                handler.set_selected_text_range(4..4);
                window.set_input_handler(handler);
            }
            draw(cx);
            key(cx, command);
            assert_eq!(view.read_with(cx, |view, _| view.ancestor), 0);
            {
                use gpui::PlatformWindow as _;
                let mut window = cx.cx.test_window(handle);
                let mut handler = window.take_input_handler().unwrap();
                assert_eq!(handler.selected_text_range(false).unwrap().range, 0..0);
                assert_eq!(handler.text_for_range(0..4, &mut None), Some("A🙂Z".into()));
                window.set_input_handler(handler);
            }
        }
        key(cx, "ctrl-k");
        assert_eq!(view.read_with(cx, |view, _| view.unrelated), 1);
        assert_eq!(view.read_with(cx, |view, _| view.value.to_string()), "A🙂Z");
    }
}
#[cfg(test)]
mod text_geometry_scale_regressions {
    use super::*;
    use gpui::{Modifiers, PlatformWindow as _, Render, TestAppContext, VisualTestContext};
    use std::cell::RefCell;

    struct Harness {
        cells: bool,
        focus: FocusHandle,
        observed: Rc<RefCell<Option<Bounds<Pixels>>>>,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut input = Input::new("input-scale", "1234")
                .track_focus(&self.focus)
                .w(px(280.))
                .h(px(40.))
                .p(px(0.))
                .gap(px(8.))
                .text_size(px(16.))
                .line_height(px(24.));
            if self.cells {
                input.control = input.control.cells(TextCells {
                    length: 6,
                    style: StyleRefinement::default().size(px(40.)).flex_shrink_0(),
                    focus_visible: StyleRefinement::default(),
                });
            }
            let observed = self.observed.clone();
            input.control.element =
                input
                    .control
                    .element
                    .on_prepainted(move |bounds, window, _| {
                        *observed.borrow_mut() = Some(window.element_to_window(bounds));
                    });
            div()
                .w(px(400.))
                .h(px(300.))
                .p(px(80.))
                .scale(1.25)
                .flex()
                .flex_col()
                .items_start()
                .child(input)
        }
    }
    fn native<R>(
        cx: &mut VisualTestContext,
        inspect: impl FnOnce(&mut gpui::PlatformInputHandler) -> R,
    ) -> R {
        let window = cx.update(|window, _| window.window_handle());
        let mut test_window = cx.cx.test_window(window);
        let mut handler = test_window
            .take_input_handler()
            .expect("focused input owns native editing");
        let result = inspect(&mut handler);
        test_window.set_input_handler(handler);
        result
    }
    #[gpui::test]
    fn scaled_line_and_cells_share_native_range_point_and_pointer_coordinates(
        cx: &mut TestAppContext,
    ) {
        for cells in [false, true] {
            let (view, cx) = cx.add_window_view(|_, cx| Harness {
                cells,
                focus: cx.focus_handle(),
                observed: Rc::new(RefCell::new(None)),
            });
            cx.update(|window, cx| {
                window.activate_window();
                view.read(cx).focus.clone().focus(window, cx);
            });
            crate::test_support::draw(cx);
            let visual = view.read_with(cx, |view, _| {
                view.observed
                    .borrow()
                    .expect("measured visual input bounds")
            });
            let point = native(cx, |handler| {
                let first = handler
                    .bounds_for_range(0..1)
                    .expect("first character bounds");
                let second = handler
                    .bounds_for_range(1..2)
                    .expect("second character bounds");
                assert!(
                    (first.left() - visual.left()).abs() < px(0.1),
                    "cell mode {cells}: {first:?} versus {visual:?}"
                );
                assert!((first.center().y - visual.center().y).abs() < px(0.1));
                let point = point(second.left() + px(1.), second.center().y);
                assert_eq!(handler.character_index_for_point(point), Some(1));
                let element = handler
                    .element_bounds()
                    .expect("native editing surface bounds");
                assert!((element.left() - visual.left()).abs() < px(0.1));
                assert!((element.center().y - visual.center().y).abs() < px(0.1));
                point
            });
            cx.simulate_click(point, Modifiers::default());
            crate::test_support::draw(cx);
            native(cx, |handler| {
                assert_eq!(handler.selected_text_range(false).unwrap().range.start, 1)
            });
        }
    }
}
