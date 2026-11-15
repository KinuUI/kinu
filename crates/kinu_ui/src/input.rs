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
    pub(crate) fn word_range(&self, index: usize) -> Range<usize> {
        self.text.split_word_bound_indices()
            .find(|(start, word)| *start <= index && index < *start + word.len())
            .map_or(index..index, |(start, word)| start..start + word.len())
    }
    pub(crate) fn move_to(&self, offset: usize) -> Self {
        Self {
            anchor: offset,
            head: offset,
            ..self.clone()
        }
    }
    pub(crate) fn with_appended_text(&self,text:SharedString)->Self{
        assert!(text.starts_with(self.text.as_ref()),"Append-only buffer updates must preserve the existing text");
        Self{text,..self.clone()}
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
        let inserted: SharedString = text.into();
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

/// Chooses document editing semantics independently of presentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    SingleLine,
    Multiline,
}

/// The font metric used to vertically center single-line text within its line box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputTextAlignment {
    #[default]
    LineBox,
    CapHeight,
}
impl InputMode {
    fn normalize(self, text: &str) -> SharedString {
        match self {
            Self::SingleLine => single_line(text),
            Self::Multiline => text.replace("\r\n", "\n").replace('\r', "\n").into(),
        }
    }
}
/// Enables the native multiline control's manual border-box resize handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputResize {
    #[default]
    None,
    Both,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextInputState {
    /// Pointer presence over the native control, independently of keyboard modality.
    pub hovered: bool,
    pub disabled: bool,
    pub read_only: bool,
    pub invalid: bool,
    pub focused: bool,
    pub focus_visible: bool,
    pub multiline: bool,
}
#[derive(Clone, Default)]
pub struct TextInputAppearance {
    pub resize: Option<InputResize>,
    pub style: StyleRefinement,
    pub placeholder_color: Option<Hsla>,
    pub transition: Option<gpui::StyleTransition>,
}
pub(crate) type TextStateStyle = Rc<dyn Fn(TextInputState, &Window, &App) -> TextInputAppearance>;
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
    pub selection: Range<usize>,
    pub composing: bool,
    pub editable: bool,
    pub text: SharedString,
}
impl TextDocument {
    pub(crate) fn set_composite_text_focus(&self, focus: Option<FocusHandle>, cx: &mut App) {
        if let Some(runtime) = self.0.upgrade() {
            runtime.update(cx, |input, _| input.composite_text_focus = focus);
        }
    }
    pub(crate) fn insert_text(&self, text: &str, window: &mut Window, cx: &mut App) {
        if let Some(runtime) = self.0.upgrade() {
            runtime.update(cx, |input, cx| {
                if input.editable() && input.buffer.marked.is_none() {
                    input.focus.focus(window, cx);
                    input.replace_text_in_range(None, text, window, cx);
                }
            });
        }
    }
    pub(crate) fn select_all(&self, window: &mut Window, cx: &mut App) {
        if let Some(runtime) = self.0.upgrade() {
            runtime.update(cx, |input, cx| {
                if input.editable() {
                    input.buffer = input.buffer.move_to(0).select_to(input.buffer.text.len());
                    input.notify_selection(window, cx);
                }
            });
        }
    }
    pub(crate) fn state(&self, cx: &App) -> Option<TextDocumentState> {
        self.0.upgrade().map(|runtime| {
            let input = runtime.read(cx);
            TextDocumentState {
                selection: input.buffer.selection().range,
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
pub(crate) struct InputCommand {
    pub(crate) command: TextCommand,
}
struct InputCommandBindings;
impl gpui::Global for InputCommandBindings {}
pub(crate) fn ensure_input_command_bindings(cx: &mut App) {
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
pub(crate) struct TextGeometry {
    pub(crate) element: Bounds<Pixels>,
    pub(crate) visual: Bounds<Pixels>,
}

/// Source-coordinate geometry shared by read-only documents and code surfaces.
#[derive(Clone)]
pub(crate) enum ReadOnlyTextLayout {
    Plain(gpui::TextLayout),
    Rich { layout: std::sync::Arc<gpui::RichTextLayout>, origin: Point<Pixels> },
}
impl ReadOnlyTextLayout {
    pub(crate) fn index_for_position(&self, position: Point<Pixels>) -> Result<usize, usize> {
        match self {
            Self::Plain(layout) => layout.index_for_position(position),
            Self::Rich { layout, origin } => Ok(layout.index_for_position(position - *origin)),
        }
    }
    #[cfg(test)]
    pub(crate) fn position_for_index(&self, index: usize) -> Option<Point<Pixels>> {
        match self {
            Self::Plain(layout) => layout.position_for_index(index),
            Self::Rich { layout, origin } => layout.position_for_index(index).map(|point|point + *origin),
        }
    }
}
#[derive(Clone)]
pub(crate) struct ReadOnlyTextMapping {
    pub(crate) local: Range<usize>,
    pub(crate) document: Range<usize>,
}
#[derive(Clone)]
pub(crate) struct ReadOnlyTextRegion {
    pub(crate) range: Range<usize>,
    pub(crate) layout: ReadOnlyTextLayout,
    pub(crate) geometry: TextGeometry,
    pub(crate) hit_bounds: Bounds<Pixels>,
    pub(crate) mapping: std::sync::Arc<[ReadOnlyTextMapping]>,
}
impl ReadOnlyTextRegion {
    pub(crate) fn plain(range:Range<usize>,layout:gpui::TextLayout,bounds:Bounds<Pixels>,window:&Window)->Self {
        let geometry=TextGeometry{element:bounds,visual:window.element_to_window(bounds)};
        Self{range,layout:ReadOnlyTextLayout::Plain(layout),geometry,hit_bounds:geometry.visual,mapping:std::sync::Arc::from([])}
    }
    pub(crate) fn offset(&self,position:Point<Pixels>)->Option<usize>{
        let position=self.geometry.to_element(position)?;
        let local=self.layout.index_for_position(position).unwrap_or_else(|index|index);
        if self.mapping.is_empty(){return Some(self.range.start+local.min(self.range.len()));}
        let mapping=self.mapping.iter().find(|mapping|mapping.local.start<=local&&local<=mapping.local.end).or(self.mapping.last())?;
        Some(if mapping.local.len()==mapping.document.len(){mapping.document.start+(local.saturating_sub(mapping.local.start)).min(mapping.document.len())}
            else if local>=mapping.local.end{mapping.document.end}else{mapping.document.start})
    }
    pub(crate) fn selection_bounds(&self,selection:&Range<usize>)->Vec<Bounds<Pixels>>{
        let start=selection.start.max(self.range.start);let end=selection.end.min(self.range.end);
        if start>=end{return Vec::new();}
        match &self.layout{
            ReadOnlyTextLayout::Plain(_)=>Vec::new(),
            ReadOnlyTextLayout::Rich{..}=>{
                let mut local=None::<Range<usize>>;
                for mapping in self.mapping.iter(){
                    let first=start.max(mapping.document.start);let last=end.min(mapping.document.end);if first>=last{continue;}
                    let mapped=if mapping.local.len()==mapping.document.len(){mapping.local.start+first-mapping.document.start..mapping.local.start+last-mapping.document.start}else{mapping.local.clone()};
                    local=Some(match local{Some(range)=>range.start.min(mapped.start)..range.end.max(mapped.end),None=>mapped});
                }
                local.map_or_else(Vec::new,|range|self.local_bounds(range))
            }
        }
    }
    pub(crate) fn local_bounds(&self,range:Range<usize>)->Vec<Bounds<Pixels>>{
        match &self.layout{
            ReadOnlyTextLayout::Plain(_)=>Vec::new(),
            ReadOnlyTextLayout::Rich{layout,origin}=>layout.bounds_for_range(range).into_iter().map(|bounds|Bounds::new(bounds.origin+*origin,bounds.size)).collect(),
        }
    }
}
pub(crate) fn read_only_text_offset(regions:&[ReadOnlyTextRegion],position:Point<Pixels>)->Option<usize>{
    regions.iter().filter(|region|!region.hit_bounds.is_empty()).min_by(|left,right|{
        let distance=|bounds:Bounds<Pixels>|{
            let x=f32::from((bounds.left()-position.x).max(px(0.)).max(position.x-bounds.right()));
            let y=f32::from((bounds.top()-position.y).max(px(0.)).max(position.y-bounds.bottom()));
            x*x+y*y
        };
        distance(left.hit_bounds).total_cmp(&distance(right.hit_bounds)).then(left.range.start.cmp(&right.range.start))
    }).and_then(|region|region.offset(position))
}
/// An enclosing document retains focus and selection while code keeps its renderer.
#[derive(Clone)]
pub(crate) struct ReadOnlyTextScope {
    pub(crate) focus: FocusHandle,
    pub(crate) selection: Range<usize>,
    pub(crate) source_start: usize,
    pub(crate) regions: Rc<std::cell::RefCell<Vec<ReadOnlyTextRegion>>>,
}
impl PartialEq for ReadOnlyTextScope{
    fn eq(&self,other:&Self)->bool{self.focus==other.focus&&self.selection==other.selection&&self.source_start==other.source_start&&Rc::ptr_eq(&self.regions,&other.regions)}
}
impl ReadOnlyTextScope {
    pub(crate) fn local_selection(&self,len:usize)->Range<usize>{
        self.selection.start.saturating_sub(self.source_start).min(len)..self.selection.end.saturating_sub(self.source_start).min(len)
    }
    pub(crate) fn register(&self,mut region:ReadOnlyTextRegion,window:&Window){
        region.range=region.range.start+self.source_start..region.range.end+self.source_start;
        region.hit_bounds=region.hit_bounds.intersect(&window.content_mask().bounds);
        if region.hit_bounds.is_empty(){return;}
        let mut regions=self.regions.borrow_mut();
        if let Some(old)=regions.iter_mut().find(|old|old.range==region.range){*old=region;}else{regions.push(region);}
    }
}

#[derive(Clone)]
struct ParagraphLayout {
    start: usize,
    y: Pixels,
    line: Rc<gpui::WrappedLine>,
}
#[derive(Clone)]
struct MultilineLayout {
    text: SharedString,
    paragraphs: Vec<ParagraphLayout>,
    line_height: Pixels,
    width: Pixels,
    height: Pixels,
}
impl MultilineLayout {
    fn new(
        text: SharedString,
        lines: Vec<gpui::WrappedLine>,
        line_height: Pixels,
        width: Pixels,
    ) -> Self {
        let mut start = 0;
        let mut y = px(0.);
        let paragraphs = lines
            .into_iter()
            .map(|line| {
                let paragraph = ParagraphLayout {
                    start,
                    y,
                    line: Rc::new(line),
                };
                start += paragraph.line.len() + 1;
                y += paragraph.line.size(line_height).height;
                paragraph
            })
            .collect();
        Self {
            text,
            paragraphs,
            line_height,
            width,
            height: y,
        }
    }
    fn position(&self, index: usize) -> Point<Pixels> {
        let paragraph = self
            .paragraphs
            .iter()
            .find(|line| index <= line.start + line.line.len())
            .expect("document index must lie in a shaped paragraph");
        let local = index
            .saturating_sub(paragraph.start)
            .min(paragraph.line.len());
        let mut position = paragraph
            .line
            .position_for_index(local, self.line_height)
            .expect("document index is a valid shaped text boundary");
        position.y += paragraph.y;
        position
    }
    fn index(&self, position: Point<Pixels>) -> usize {
        let y = position.y.clamp(px(0.), (self.height - px(1.)).max(px(0.)));
        let paragraph = self
            .paragraphs
            .iter()
            .rev()
            .find(|line| line.y <= y)
            .expect("text layout begins at zero");
        let index = paragraph
            .line
            .closest_index_for_position(point(position.x, y - paragraph.y), self.line_height)
            .unwrap_or_else(|index| index);
        (paragraph.start + index).min(self.text.len())
    }
    fn selection(&self, range: Range<usize>, origin: Point<Pixels>) -> Vec<Bounds<Pixels>> {
        let start = self.position(range.start);
        let end = self.position(range.end);
        let mut rectangles = Vec::new();
        let mut y = start.y;
        while y <= end.y {
            let x = if y == start.y { start.x } else { px(0.) };
            let right = if y == end.y { end.x } else { self.width };
            rectangles.push(Bounds::new(
                origin + point(x, y),
                size((right - x).max(px(1.)), self.line_height),
            ));
            y += self.line_height;
        }
        rectangles
    }
}
impl TextGeometry {
    fn scale(self) -> Option<gpui::Point<f32>> {
        let width = f32::from(self.element.size.width);
        let height = f32::from(self.element.size.height);
        let scale = point(
            f32::from(self.visual.size.width) / width,
            f32::from(self.visual.size.height) / height,
        );
        (width > 0. && height > 0. && scale.x > 0. && scale.y > 0.
            && scale.x.is_finite() && scale.y.is_finite()).then_some(scale)
    }
    pub(crate) fn to_window(self, bounds: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
        let scale = self.scale()?;
        let offset = bounds.origin - self.element.origin;
        Some(Bounds::new(
            self.visual.origin + point(offset.x * scale.x, offset.y * scale.y),
            size(bounds.size.width * scale.x, bounds.size.height * scale.y),
        ))
    }
    pub(crate) fn to_element(self, position: Point<Pixels>) -> Option<Point<Pixels>> {
        let scale = self.scale()?;
        let offset = position - self.visual.origin;
        Some(self.element.origin + point(offset.x / scale.x, offset.y / scale.y))
    }
}

#[derive(Clone, Copy)]
struct InputResizeDrag {
    origin: Point<Pixels>,
    initial: gpui::Size<Pixels>,
    capture: gpui::HitboxId,
}
/// Shares native text-caret timer lifecycle without sharing document ownership.
pub(crate) fn spawn_cursor_blink<T: 'static>(
    window: &mut Window,
    cx: &mut Context<T>,
    tick: fn(&mut T, &mut Window, &mut Context<T>) -> bool,
) -> Task<()> {
    cx.spawn_in(window, async move |state, cx| {
        loop {
            cx.background_executor().timer(Duration::from_millis(500)).await;
            let Ok(keep) = state.update_in(cx, |state, window, cx| tick(state, window, cx)) else { break; };
            if !keep { break; }
        }
    })
}

struct Runtime {
    hovered: bool,
    resize: InputResize,
    resize_size: Option<gpui::Size<Pixels>>,
    resize_geometry: Option<TextGeometry>,
    resize_drag: Option<InputResizeDrag>,
    buffer: Buffer,
    accepted: SharedString,
    pending: Option<Pending>,
    composition: Option<Buffer>,
    history: History,
    focus: FocusHandle,
    composite_text_focus: Option<FocusHandle>,
    disabled: bool,
    read_only: bool,
    select_all_on_focus: bool,
    selecting: bool,
    line: Option<ShapedLine>,
    #[cfg(test)]
    text_origin: Option<Point<Pixels>>,
    mode: InputMode,
    multiline: Option<MultilineLayout>,
    vertical_scroll: Pixels,
    reveal_caret: bool,
    preferred_x: Option<Pixels>,
    cells: Option<TextCells>,
    cell_geometry: Vec<CellGeometry>,
    bounds: Option<Bounds<Pixels>>,
    geometry: Option<TextGeometry>,
    scroll: Pixels,
    horizontal_offset: Pixels,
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
        self.reveal_caret = true;
        self.preferred_x = None;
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
                if self.mode == InputMode::Multiline && !(modifiers.platform || modifiers.control) {
                    let layout = self
                        .multiline
                        .as_ref()
                        .expect("focused multiline input has text layout");
                    let cursor = layout.position(self.buffer.head);
                    layout.index(point(
                        if boundary == TextBoundary::Start {
                            px(0.)
                        } else {
                            layout.width
                        },
                        cursor.y,
                    ))
                } else if boundary == TextBoundary::Start {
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
            TextCommand::Submit { .. } if self.mode == InputMode::Multiline => {
                if self.editable() {
                    self.edit(self.buffer.replace(self.buffer.range(), "\n"), window, cx);
                }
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
            TextCommand::MoveVertical {
                direction,
                modifiers,
            } if self.mode == InputMode::Multiline => {
                let layout = self
                    .multiline
                    .as_ref()
                    .expect("focused multiline input has text layout");
                let current = layout.position(self.buffer.head);
                let x = self.preferred_x.unwrap_or(current.x);
                let offset = if modifiers.platform || modifiers.control {
                    if direction == TextDirection::Previous {
                        0
                    } else {
                        self.buffer.text.len()
                    }
                } else {
                    let y = current.y
                        + if direction == TextDirection::Previous {
                            -layout.line_height
                        } else {
                            layout.line_height
                        };
                    layout.index(point(x, y))
                };
                self.navigate(offset, modifiers.shift, window, cx);
                self.preferred_x = Some(x);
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
        if let Some(layout) = &self.multiline {
            let bounds = self.bounds.expect("painted multiline input has bounds");
            return layout.index(position - bounds.origin + point(px(0.), self.vertical_scroll));
        }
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
        let x = position.x - bounds.left() - self.horizontal_offset + self.scroll;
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
        if self.editable()
            && self
                .composite_text_focus
                .as_ref()
                .is_some_and(|focus| focus.is_focused(window))
        {
            self.focus.focus(window, cx);
        }

        let text = self.mode.normalize(text);
        let text = text.as_ref();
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
        if self.editable()
            && self
                .composite_text_focus
                .as_ref()
                .is_some_and(|focus| focus.is_focused(window))
        {
            self.focus.focus(window, cx);
        }

        let range = self.buffer.replacement_range(range);
        let selection = selection.map(|selection| {
            let bytes = from_utf16(text, selection);
            self.mode
                .normalize(&text[..bytes.start])
                .encode_utf16()
                .count()
                ..self
                    .mode
                    .normalize(&text[..bytes.end])
                    .encode_utf16()
                    .count()
        });
        let text = self.mode.normalize(text);
        self.edit(self.buffer.compose(range, &text, selection), window, cx);
    }
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if let Some(layout) = &self.multiline {
            if layout.text != self.buffer.text {
                return None;
            }
            let range = from_utf16(&self.buffer.text, range);
            let bounds = self.bounds?;
            let origin = bounds.origin - point(px(0.), self.vertical_scroll);
            let selection = layout.selection(range, origin).into_iter().next()?;
            return self.geometry?.to_window(selection);
        }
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
                bounds.left() + self.horizontal_offset + line.x_for_index(range.start) - self.scroll,
                bounds.top(),
            ),
            point(
                bounds.left() + self.horizontal_offset + line.x_for_index(range.end) - self.scroll,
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
        if let Some(layout) = &self.multiline {
            if layout.text != self.buffer.text {
                return Vec::new();
            }
            let Some(input_bounds) = self.bounds else {
                return Vec::new();
            };
            let Some(geometry) = self.geometry else {
                return Vec::new();
            };
            return layout
                .selection(
                    from_utf16(&self.buffer.text, range),
                    input_bounds.origin - point(px(0.), self.vertical_scroll),
                )
                .into_iter()
                .filter_map(|rect| geometry.to_window(rect))
                .collect();
        }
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
        if self.mode == InputMode::Multiline {
            if self.multiline.as_ref()?.text != self.buffer.text {
                return None;
            }
        } else if self.cells.is_none() && self.line.as_ref()?.text != self.buffer.text {
            return None;
        }
        self.geometry?.scale()?;
        Some(to_utf16(&self.buffer.text, 0..self.pointer_index(position)).end)
    }
    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.editable()
    }
}

/// An application-controlled text input using native text services.
/// Field owns labeling and validation; caller styles own the presentation.
/// Text editing and IME mechanics are shared privately with other text controls.
#[derive(IntoElement)]
pub struct Input {
    control: TextControl,
}
impl Input {
    /// Centers text using the line box or the font's cap-to-baseline bounds.
    pub fn text_alignment(mut self, alignment: InputTextAlignment) -> Self {
        self.control.text_alignment = alignment;
        self
    }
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
    pub fn mode(mut self, mode: InputMode) -> Self {
        self.control.value = mode.normalize(&self.control.raw_value);
        self.control.mode = mode;
        self
    }
    /// Enables manual multiline sizing independently of whether text is editable.
    pub fn resize(mut self, resize: InputResize) -> Self {
        self.control.resize = Some(resize);
        self
    }
    pub fn preferred_rows(mut self, rows: usize) -> Self {
        assert!(rows > 0, "input preferred rows must be positive");
        self.control.preferred_rows = rows;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.control.invalid = invalid;
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(TextInputState, &Window, &App) -> StyleRefinement + 'static,
    ) -> Self {
        self.control.state_style = Some(Rc::new(move |state, window, cx| TextInputAppearance {
            style: style(state, window, cx),
            resize: None,
            placeholder_color: None,
            transition: None,
        }));
        self
    }
    pub fn appearance(
        mut self,
        appearance: impl Fn(TextInputState, &Window, &App) -> TextInputAppearance + 'static,
    ) -> Self {
        self.control = self.control.appearance(Rc::new(appearance));
        self
    }
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.control.element = self.control.element.transition(transition);
        self
    }
    /// Sets the preferred natural width in font-relative character columns.
    /// Explicit layout dimensions and flex constraints take precedence.
    pub fn preferred_columns(mut self, columns: usize) -> Self {
        assert!(
            columns > 0,
            "Input preferred columns must be greater than zero"
        );
        self.control.preferred_columns = Some(columns);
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
    /// Supplies an accessible description independently of the input's name and value.
    pub fn accessibility_description(mut self, value: impl Into<SharedString>) -> Self {
        self.control = self.control.accessibility_description(value);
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
    /// Selects the complete value when this input acquires focus.
    pub fn select_all_on_focus(mut self, enabled: bool) -> Self {
        self.control = self.control.select_all_on_focus(enabled);
        self
    }
    pub(crate) fn on_blur(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.control = self.control.on_blur(handler);
        self
    }
    pub fn focus(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus(style);
        self
    }
    /// Styles a focused text input, including focus acquired through a pointing device.
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus(style);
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

/// Semantic slots around a text input. Editing and text services remain in Input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputGroupAddonKind {
    Content,
    Button,
    Keycap,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputGroupAddonAlign {
    Start,
    End,
    Top,
    Bottom,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputGroupState {
    pub disabled: bool,
    pub invalid: bool,
    pub has_start: bool,
    pub has_end: bool,
    pub has_top: bool,
    pub has_bottom: bool,
    pub multiline: bool,
}
#[derive(Clone, Default)]
pub struct InputGroupControlAppearance {
    pub root: StyleRefinement,
    pub input: StyleRefinement,
    pub focus: StyleRefinement,
    pub transition: Option<gpui::StyleTransition>,
}
#[derive(Clone)]
pub struct InputGroupAppearance {
    pub control: Rc<dyn Fn(InputGroupState) -> InputGroupControlAppearance>,
    pub addon: Rc<dyn Fn(InputGroupAddonAlign, InputGroupAddonKind) -> StyleRefinement>,
    pub placeholder: Option<Hsla>,
}
struct InputGroupAddon {
    content: gpui::AnyElement,
    kind: InputGroupAddonKind,
}

/// A controlled input with explicit accessory slots and shared focus ownership.
#[derive(IntoElement)]
pub struct InputGroup {
    id: ElementId,
    input: Input,
    start: Option<InputGroupAddon>,
    end: Option<InputGroupAddon>,
    top: Option<InputGroupAddon>,
    bottom: Option<InputGroupAddon>,
    appearance: Option<InputGroupAppearance>,
    invalid: bool,
    style: StyleRefinement,
}
impl InputGroup {
    pub fn text_alignment(mut self, alignment: InputTextAlignment) -> Self {
        self.input = self.input.text_alignment(alignment);
        self
    }
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            input: Input::new((id.clone(), "control"), value),
            id,
            start: None,
            end: None,
            top: None,
            bottom: None,
            appearance: None,
            invalid: false,
            style: StyleRefinement::default(),
        }
    }
    /// Wraps a prepared input without replacing its editing, focus, or accessibility ownership.
    pub fn with_input(mut self, input: Input) -> Self {
        self.invalid |= input.control.invalid;
        self.input = input;
        self
    }
    pub fn start(mut self, content: impl IntoElement, kind: InputGroupAddonKind) -> Self {
        self.start = Some(InputGroupAddon {
            content: content.into_any_element(),
            kind,
        });
        self
    }
    pub fn end(mut self, content: impl IntoElement, kind: InputGroupAddonKind) -> Self {
        self.end = Some(InputGroupAddon {
            content: content.into_any_element(),
            kind,
        });
        self
    }
    pub fn top(mut self, content: impl IntoElement, kind: InputGroupAddonKind) -> Self {
        self.top = Some(InputGroupAddon {
            content: content.into_any_element(),
            kind,
        });
        self
    }
    pub fn bottom(mut self, content: impl IntoElement, kind: InputGroupAddonKind) -> Self {
        self.bottom = Some(InputGroupAddon {
            content: content.into_any_element(),
            kind,
        });
        self
    }
    pub fn appearance(mut self, appearance: InputGroupAppearance) -> Self {
        self.appearance = Some(appearance);
        self
    }
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.input = self.input.placeholder(placeholder);
        self
    }
    pub fn mode(mut self, mode: InputMode) -> Self {
        self.input = self.input.mode(mode);
        self
    }
    pub fn preferred_rows(mut self, rows: usize) -> Self {
        self.input = self.input.preferred_rows(rows);
        self
    }
    pub fn input_style(mut self, style: StyleRefinement) -> Self {
        use gpui::Refineable as _;
        self.input.style().refine(&style);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.input = self.input.accessibility_label(label);
        self
    }
    pub fn accessibility_description(mut self, description: impl Into<SharedString>) -> Self {
        self.input = self.input.accessibility_description(description);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.input = self.input.disabled(disabled);
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.input = self.input.read_only(read_only);
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.input = self.input.track_focus(focus);
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.input = self.input.on_change(change);
        self
    }
    pub fn on_submit(
        mut self,
        submit: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.input = self.input.on_submit(submit);
        self
    }
}
impl Styled for InputGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl crate::FieldControl for InputGroup {
    type Value = SharedString;
    fn field_value(&self) -> Self::Value {
        self.input.field_value()
    }
    fn field_filled(&self) -> bool {
        self.input.field_filled()
    }
    fn field_disabled(&self) -> bool {
        self.input.field_disabled()
    }
    fn field_requires_value(&self) -> bool {
        self.input.field_requires_value()
    }
    fn field_label_behavior(&self) -> crate::FieldLabelBehavior {
        crate::FieldLabelBehavior::Focus
    }
    fn with_field(mut self, binding: crate::FieldControlBinding) -> Self {
        self.input = self.input.with_field(binding);
        self
    }
}
impl RenderOnce for InputGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui::Refineable as _;
        let focus = self.input.control.focus.clone().unwrap_or_else(|| {
            window
                .use_keyed_state((self.id.clone(), "group-focus"), cx, |_, cx| {
                    cx.focus_handle()
                })
                .read(cx)
                .clone()
        });
        let disabled = self.input.control.disabled
            || crate::fieldset::controls_disabled(window)
            || self
                .input
                .control
                .field
                .as_ref()
                .is_some_and(|field| field.disabled());
        let state = InputGroupState {
            disabled,
            invalid: self.invalid
                || self
                    .input
                    .control
                    .field
                    .as_ref()
                    .is_some_and(|field| field.invalid()),
            has_start: self.start.is_some(),
            has_end: self.end.is_some(),
            has_top: self.top.is_some(),
            has_bottom: self.bottom.is_some(),
            multiline: self.input.control.mode == InputMode::Multiline,
        };
        let presentation = self
            .appearance
            .as_ref()
            .map(|appearance| (appearance.control)(state))
            .unwrap_or_default();
        self.input = self
            .input
            .track_focus(&focus)
            .disabled(disabled)
            .invalid(self.invalid);
        let mut input_style = presentation.input;
        input_style.refine(self.input.style());
        *self.input.style() = input_style;
        if let Some(color) = self
            .appearance
            .as_ref()
            .and_then(|appearance| appearance.placeholder)
        {
            self.input = self.input.placeholder_color(color);
        }
        let focus_input = focus.clone();
        let mut root = div()
            .id(self.id)
            .role(Role::Group)
            .relative()
            .flex()
            .w_full()
            .min_w(px(0.))
            .items_center()
            .on_click(move |_, window, cx| {
                if !disabled {
                    focus_input.focus(window, cx);
                }
            });
        root.style().refine(&presentation.root);
        if !disabled && focus.is_focused(window) {
            root.style().refine(&presentation.focus);
        }
        if state.has_top || state.has_bottom {
            root = root.flex_col();
        }
        if let Some(transition) = presentation.transition {
            root = root.transition(transition);
        }
        let addon = |slot: InputGroupAddon, align| {
            let mut element = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .child(slot.content);
            if let Some(appearance) = &self.appearance {
                element
                    .style()
                    .refine(&(appearance.addon)(align, slot.kind));
            }
            element
        };
        if let Some(top) = self.top {
            root = root.child(addon(top, InputGroupAddonAlign::Top));
        }
        let mut row = div().flex().items_center().w_full().min_w(px(0.));
        if let Some(start) = self.start {
            row = row.child(addon(start, InputGroupAddonAlign::Start));
        }
        row = row.child(self.input);
        if let Some(end) = self.end {
            row = row.child(addon(end, InputGroupAddonAlign::End));
        }
        root = root.child(row);
        if let Some(bottom) = self.bottom {
            root = root.child(addon(bottom, InputGroupAddonAlign::Bottom));
        }
        root.style().refine(&self.style);
        root
    }
}

/// Presentation of a fixed-length numeric document as individual cells.
#[derive(Clone)]
pub(crate) struct TextCells {
    pub length: usize,
    pub style: StyleRefinement,
    pub focus_visible: StyleRefinement,
    pub presentation: Option<Rc<dyn Fn(crate::otp_field::OtpSlotState) -> StyleRefinement>>,
    pub transition: Option<gpui::StyleTransition>,
    pub caret_height: Option<Pixels>,
}
#[derive(Clone)]
struct CellGeometry {
    bounds: Bounds<Pixels>,
    color: Hsla,
}

/// Private editing and native text services shared by text controls.
/// Callers own value semantics, validation policy, and presentation.
#[derive(IntoElement)]
pub(crate) struct TextControl {
    id: ElementId,
    pub(crate) element: Stateful<gpui::Div>,
    value: SharedString,
    raw_value: SharedString,
    mode: InputMode,
    text_alignment: InputTextAlignment,
    resize: Option<InputResize>,
    preferred_rows: usize,
    invalid: bool,
    state_style: Option<TextStateStyle>,
    placeholder: SharedString,
    preferred_columns: Option<usize>,
    disabled: bool,
    read_only: bool,
    select_all_on_focus: bool,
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
    pub(crate) fn text_alignment(mut self, alignment: InputTextAlignment) -> Self {
        self.text_alignment = alignment;
        self
    }
    pub(crate) fn appearance(mut self, appearance: TextStateStyle) -> Self {
        self.state_style = Some(appearance);
        self
    }
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        let id = id.into();
        let raw_value = value.into();
        Self {
            element: div().id(id.clone()),
            id,
            value: single_line(&raw_value),
            raw_value,
            mode: InputMode::SingleLine,
            text_alignment: InputTextAlignment::LineBox,
            resize: None,
            preferred_rows: 1,
            invalid: false,
            state_style: None,
            placeholder: "".into(),
            preferred_columns: None,
            disabled: false,
            read_only: false,
            select_all_on_focus: false,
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
        self.mode = InputMode::SingleLine;
        self.value = single_line(&self.value);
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
    pub(crate) fn select_all_on_focus(mut self, enabled: bool) -> Self {
        self.select_all_on_focus = enabled;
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
    pub fn accessibility_description(mut self, description: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_description(description);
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
        self.mode = InputMode::SingleLine;
        self.value = single_line(&composite.value);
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
                    if input.select_all_on_focus && !input.disabled {
                        input.buffer = input.buffer.move_to(0).select_to(input.buffer.text.len());
                        input.notify_selection(window, cx);
                    }
                    input.blink = Some(spawn_cursor_blink(window, cx, |input, window, cx| {
                        if !input.focus.is_focused(window) { return false; }
                        input.caret_visible = !input.caret_visible;
                        window.refresh();
                        cx.notify();
                        true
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
                let release = cx.on_release_in(window, |input: &mut Runtime, window, _| {
                    if let Some(drag) = input.resize_drag.take() {
                        if window.captured_hitbox() == Some(drag.capture) {
                            window.release_pointer();
                        }
                    }
                });
                Runtime {
                    hovered: false,
                    resize: InputResize::None,
                    resize_size: None,
                    resize_geometry: None,
                    resize_drag: None,
                    buffer: {
                        let buffer = Buffer::new(value.clone());
                        if self.select_all_on_focus && !self.disabled && focus.is_focused(window) {
                            buffer.move_to(0).select_to(value.len())
                        } else {
                            buffer
                        }
                    },
                    accepted: value,
                    pending: None,
                    composition: None,
                    history: History {
                        past: Vec::new(),
                        future: Vec::new(),
                    },
                    focus,
                    composite_text_focus: None,
                    disabled: false,
                    read_only: false,
                    select_all_on_focus: self.select_all_on_focus,
                    selecting: false,
                    line: None,
                    #[cfg(test)]
                    text_origin: None,
                    mode: self.mode,
                    multiline: None,
                    vertical_scroll: px(0.),
                    reveal_caret: true,
                    preferred_x: None,
                    cells: None,
                    cell_geometry: Vec::new(),
                    bounds: None,
                    geometry: None,
                    scroll: px(0.),
                    horizontal_offset: px(0.),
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
                    _subscriptions: vec![enter, exit, release],
                }
            });
        let changed = runtime.update(cx, |input, _| {
            input.cells = self.cells.clone();
            input.mode = self.mode;
            let changed = input.synchronize(self.value.clone());
            input.disabled = self.disabled;
            input.read_only = self.read_only;
            input.select_all_on_focus = self.select_all_on_focus;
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

        let mut element = self.element;
        if self.state_style.is_some() {
            let hover_runtime = runtime.downgrade();
            element = element
                .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
                .on_hover(move |hovered, _, cx| {
                    if let Some(runtime) = hover_runtime.upgrade() {
                        runtime.update(cx, |input, cx| {
                            if input.hovered != *hovered {
                                input.hovered = *hovered;
                                cx.notify();
                            }
                        });
                    }
                });
        }
        let mut element = element
            .flex()
            .items_center()
            .role(if self.mode == InputMode::Multiline {
                Role::MultilineTextInput
            } else {
                Role::TextInput
            })
            .aria_value(self.value)
            .aria_placeholder(self.placeholder.clone())
            .aria_disabled(self.disabled)
            .aria_read_only(self.read_only);
        if self.invalid {
            element = element.aria_invalid(true);
        }
        if self.mode == InputMode::Multiline {
            element = element.flex_col().items_stretch();
        }
        if let Some(state_style) = &self.state_style {
            use gpui::Refineable as _;
            let focused = focus.is_focused(window);
            let state = TextInputState {
                hovered: runtime.read(cx).hovered && !self.disabled,
                disabled: self.disabled,
                read_only: self.read_only,
                invalid: self.invalid || self.field.as_ref().is_some_and(|field| field.invalid()),
                focused,
                focus_visible: focused,
                multiline: self.mode == InputMode::Multiline,
            };
            let presentation = state_style(state, window, cx);
            self.resize = self.resize.or(presentation.resize);
            self.placeholder_color = self.placeholder_color.or(presentation.placeholder_color);
            let mut style = presentation.style;
            style.refine(element.style());
            *element.style() = style;
            if let Some(transition) = presentation.transition {
                element = element.transition(transition);
            }
        }
        let resize = self.resize.unwrap_or_default();
        assert!(
            resize == InputResize::None || self.mode == InputMode::Multiline,
            "manual resizing requires a multiline Input"
        );
        runtime.update(cx, |input, _| {
            input.resize = resize;
            if resize == InputResize::None {
                if let Some(drag) = input.resize_drag.take() {
                    if window.captured_hitbox() == Some(drag.capture) {
                        window.release_pointer();
                    }
                }
            }
        });
        if let Some(size) = runtime.read(cx).resize_size {
            element = element.w(size.width).h(size.height).flex_shrink_0();
        }
        if resize == InputResize::Both {
            let measured = runtime.clone();
            if element.style().position.is_none() {
                element = element.relative();
            }
            element = element.on_prepainted(move |bounds, window, cx| {
                let geometry = TextGeometry {
                    element: bounds,
                    visual: window.element_to_window(bounds),
                };
                measured.update(cx, |input, _| input.resize_geometry = Some(geometry));
            });
        }
        if self.cells.is_none() {
            element = element.overflow_hidden();
        }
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
            let focused = input.focus.is_focused(window);
            let focus_visible = focused && window.last_input_was_keyboard();
            let length = cells.length;
            element = element.with_dynamic_paint_order(move |_, _| {
                (0..length)
                    .filter(|index| !focused || *index != active)
                    .chain(focused.then_some(active))
                    .chain(std::iter::once(length))
                    .collect()
            });
            let geometry = vec![
                CellGeometry {
                    bounds: Bounds::default(),
                    color: window.text_style().color
                };
                cells.length
            ];
            runtime.update(cx, |input, _| input.cell_geometry = geometry);
            for index in 0..cells.length {
                let mut cell = div().id(index).relative();
                use gpui::Refineable as _;
                cell.style().refine(&cells.style);
                if active == index && focus_visible {
                    cell.style().refine(&cells.focus_visible);
                }
                if let Some(presentation) = &cells.presentation {
                    cell.style()
                        .refine(&presentation(crate::otp_field::OtpSlotState {
                            index,
                            length: cells.length,
                            active: active == index && focused,
                            focus_visible: active == index && focus_visible,
                        }));
                }
                if let Some(transition) = &cells.transition {
                    cell = cell.transition(transition.clone());
                }
                element = element.child(cell.child(CellGlyph {
                    runtime: runtime.clone(),
                    index,
                    selection_color: self.selection_color,
                }));
            }
        }
        let document = TextDocument(runtime.downgrade());
        let mut element = element.child(TextElement {
            runtime: runtime.clone(),
            text_alignment: self.text_alignment,
            placeholder: self.placeholder,
            preferred_columns: self.preferred_columns,
            preferred_rows: self.preferred_rows,
            placeholder_color: self.placeholder_color,
            selection_color: self.selection_color,
            caret_color: self.caret_color,
        });
        if resize == InputResize::Both {
            element = element.child(InputResizeHandle {
                runtime: runtime.clone(),
            });
        }
        let element =
            if let Some(decorate) = self.composite.and_then(|composite| composite.decorate) {
                decorate(element, document, window, cx)
            } else {
                element
            };
        decorate_input_commands(element, runtime, window, cx)
    }
}

struct InputResizeHandle {
    runtime: Entity<Runtime>,
}
impl IntoElement for InputResizeHandle {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for InputResizeHandle {
    type RequestLayoutState = ();
    type PrepaintState = gpui::Hitbox;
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
        style.inset.right = px(1.).into();
        style.inset.bottom = px(1.).into();
        style.size = size(px(12.).into(), px(12.).into());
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
    ) -> gpui::Hitbox {
        let hitbox = window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal);
        self.runtime.update(cx, |input, _| {
            if let Some(drag) = input.resize_drag.as_mut() {
                if window.captured_hitbox() == Some(drag.capture) {
                    window.capture_pointer(hitbox.id);
                    drag.capture = hitbox.id;
                } else {
                    input.resize_drag = None;
                }
            }
        });
        hitbox
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut gpui::Hitbox,
        window: &mut Window,
        _: &mut App,
    ) {
        window.set_cursor_style(CursorStyle::ResizeUpLeftDownRight, hitbox);
        let mut path = gpui::PathBuilder::stroke(px(1.));
        for offset in [3., 6., 9.] {
            path.move_to(point(bounds.right() - px(offset), bounds.bottom() - px(1.)));
            path.line_to(point(bounds.right() - px(1.), bounds.bottom() - px(offset)));
        }
        window.paint_path(
            path.build().expect("resize grip paths are finite"),
            window.text_style().color.opacity(0.5),
        );
        let runtime = self.runtime.clone();
        let hitbox = hitbox.clone();
        window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, window, cx| {
            if !phase.bubble()
                || event.button != MouseButton::Left
                || !hitbox.is_hovered_at(event.position, window)
            {
                return;
            }
            let started = runtime.update(cx, |input, _| {
                if input.resize != InputResize::Both {
                    return false;
                }
                let geometry = input
                    .resize_geometry
                    .expect("painted resize handle has control geometry");
                let origin = geometry
                    .to_element(event.position)
                    .expect("resize geometry must be invertible");
                input.selecting = false;
                input.resize_drag = Some(InputResizeDrag {
                    origin: origin - geometry.element.origin,
                    initial: geometry.element.size,
                    capture: hitbox.id,
                });
                true
            });
            if started {
                window.capture_pointer(hitbox.id);
                window.prevent_default();
                cx.stop_propagation();
            }
        });
        let runtime = self.runtime.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if !phase.capture() || runtime.read(cx).resize_drag.is_none() {
                return;
            }
            runtime.update(cx, |input, cx| {
                let drag = input.resize_drag.expect("active resize drag");
                if event.pressed_button != Some(MouseButton::Left)
                    || window.captured_hitbox() != Some(drag.capture)
                {
                    input.resize_drag = None;
                    if window.captured_hitbox() == Some(drag.capture) {
                        window.release_pointer();
                    }
                    return;
                }
                let geometry = input.resize_geometry.expect("dragged input has geometry");
                let position = geometry
                    .to_element(event.position)
                    .expect("resize geometry must be invertible");
                let delta = position - geometry.element.origin - drag.origin;
                let requested = size(drag.initial.width + delta.x, drag.initial.height + delta.y);
                if requested.width > px(0.) && requested.height > px(0.) {
                    input.resize_size = Some(requested);
                    cx.notify();
                    window.refresh();
                }
            });
            cx.stop_propagation();
        });
        let runtime = self.runtime.clone();
        window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, window, cx| {
            if !phase.capture() || event.button != MouseButton::Left {
                return;
            }
            let stopped = runtime.update(cx, |input, _| input.resize_drag.take());
            if let Some(drag) = stopped {
                if window.captured_hitbox() == Some(drag.capture) {
                    window.release_pointer();
                }
                cx.stop_propagation();
            }
        });
    }
}

struct TextElement {
    runtime: Entity<Runtime>,
    text_alignment: InputTextAlignment,
    placeholder: SharedString,
    preferred_columns: Option<usize>,
    preferred_rows: usize,
    placeholder_color: Option<Hsla>,
    selection_color: Option<Hsla>,
    caret_color: Option<Hsla>,
}
struct TextPrepaint {
    line: Option<ShapedLine>,
    multiline: Option<MultilineLayout>,
    multiline_selection: Vec<Bounds<Pixels>>,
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
            return (window.request_layout(style, [], cx), ());
        }
        let text_style = window.text_style();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
        let text = self.runtime.read(cx).buffer.text.clone();
        if self.runtime.read(cx).mode == InputMode::Multiline {
            let text = if text.is_empty() {
                self.placeholder.clone()
            } else {
                text
            };
            let run = TextRun {
                len: text.len(),
                letter_spacing: text_style.letter_spacing,
                text_transform: text_style.text_transform,
                font: text_style.font(),
                color: text_style.color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line_height = window.line_height();
            let rows = self.preferred_rows;
            style.flex_grow = 1.;
            style.flex_shrink = 1.;
            style.min_size.height = px(0.).into();
            return (
                window.request_measured_layout(style, move |known, available, window, _| {
                    let width = known.width.or_else(|| match available.width {
                        gpui::AvailableSpace::Definite(width) => Some(width),
                        _ => None,
                    });
                    let lines = window
                        .text_system()
                        .shape_text(
                            text.clone(),
                            font_size,
                            std::slice::from_ref(&run),
                            width,
                            None,
                        )
                        .expect("multiline input text must shape");
                    let natural_width = lines
                        .iter()
                        .map(|line| line.size(line_height).width)
                        .fold(px(0.), Pixels::max);
                    let natural_height: Pixels =
                        lines.iter().map(|line| line.size(line_height).height).sum();
                    size(
                        known.width.unwrap_or(natural_width),
                        known
                            .height
                            .unwrap_or(natural_height.max(line_height * rows)),
                    )
                }),
                (),
            );
        }
        let measure_text = match self.preferred_columns {
            Some(columns) => vec!["0".repeat(columns).into()],
            None => vec![text, self.placeholder.clone()],
        };
        let natural_width = measure_text
            .into_iter()
            .map(|text| {
                let run = TextRun {
                    len: text.len(),
                    letter_spacing: text_style.letter_spacing,
                    text_transform: text_style.text_transform,
                    font: text_style.font(),
                    color: text_style.color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                window
                    .text_system()
                    .shape_line(text, font_size, &[run], None)
                    .width
            })
            .fold(px(0.), Pixels::max);
        let line_height = window.line_height();
        style.size.height = line_height.into();
        (
            window.request_measured_layout(style, move |known, _, _, _| {
                size(
                    known.width.unwrap_or(natural_width),
                    known.height.unwrap_or(line_height),
                )
            }),
            (),
        )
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
            let caret_height = cells.caret_height.unwrap_or(geometry.bounds.size.height);
            let caret = buffer.range().is_empty().then(|| {
                Bounds::new(
                    point(
                        geometry.bounds.center().x,
                        geometry.bounds.center().y - caret_height / 2.,
                    ),
                    size(px(1.), caret_height),
                )
            });
            self.runtime.update(cx, |input, _| {
                input.scroll = px(0.);
                input.horizontal_offset = px(0.);
                input.line = None;
                input.bounds = Some(bounds);
                input.geometry = Some(coordinates);
            });
            return TextPrepaint {
                line: None,
                multiline: None,
                multiline_selection: Vec::new(),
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
        if input.mode == InputMode::Multiline {
            let line_height = window.line_height();
            let lines = window
                .text_system()
                .shape_text(
                    text.clone(),
                    style.font_size.to_pixels(window.rem_size()),
                    &runs,
                    Some(bounds.size.width.max(px(1.))),
                    None,
                )
                .expect("multiline input text must shape")
                .into_vec();
            let layout = MultilineLayout::new(text, lines, line_height, bounds.size.width);
            let document_layout = if placeholder {
                let empty: SharedString = "".into();
                let empty_run = TextRun {
                    len: 0,
                    ..runs[0].clone()
                };
                let lines = window
                    .text_system()
                    .shape_text(
                        empty.clone(),
                        style.font_size.to_pixels(window.rem_size()),
                        &[empty_run],
                        Some(bounds.size.width.max(px(1.))),
                        None,
                    )
                    .expect("empty document text must shape")
                    .into_vec();
                MultilineLayout::new(empty, lines, line_height, bounds.size.width)
            } else {
                layout.clone()
            };
            let cursor = if placeholder {
                point(px(0.), px(0.))
            } else {
                layout.position(buffer.head)
            };
            let max_scroll = (document_layout.height - bounds.size.height).max(px(0.));
            let mut scroll = input.vertical_scroll.clamp(px(0.), max_scroll);
            if input.reveal_caret {
                if cursor.y < scroll {
                    scroll = cursor.y;
                } else if cursor.y + line_height > scroll + bounds.size.height {
                    scroll = cursor.y + line_height - bounds.size.height;
                }
            }
            scroll = scroll.clamp(px(0.), max_scroll);
            let origin = bounds.origin - point(px(0.), scroll);
            let range = buffer.range();
            let selections = if range.is_empty() {
                Vec::new()
            } else {
                layout.selection(range.clone(), origin)
            };
            let caret = Bounds::new(origin + cursor, size(px(1.), line_height));
            self.runtime.update(cx, |input, _| {
                input.scroll = px(0.);
                input.horizontal_offset = px(0.);
                input.vertical_scroll = scroll;
                input.reveal_caret = false;
                input.line = None;
                input.multiline = Some(document_layout);
                input.bounds = Some(bounds);
                input.geometry = Some(coordinates);
            });
            let mut selection_color = style.color;
            selection_color.a *= 0.25;
            return TextPrepaint {
                line: None,
                multiline: Some(layout),
                multiline_selection: selections,
                origin,
                selection: None,
                caret: range.is_empty().then_some(caret),
                hitbox: window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
                selection_color: self.selection_color.unwrap_or(selection_color),
                caret_color: self.caret_color.unwrap_or(style.color),
            };
        }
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
        let line_height = window.line_height();
        let baseline = (line_height - line.ascent - line.descent) / 2. + line.ascent;
        let top = match self.text_alignment {
            InputTextAlignment::LineBox => bounds.center().y - line_height / 2.,
            InputTextAlignment::CapHeight => {
                let font = window.text_system().resolve_font(&style.font());
                let cap_height = window
                    .text_system()
                    .cap_height(font, style.font_size.to_pixels(window.rem_size()));
                bounds.center().y + cap_height / 2. - baseline
            }
        };
        let remaining = (bounds.size.width - line.width).max(px(0.));
        let horizontal_offset = match style.text_align {
            gpui::TextAlign::Left => px(0.),
            gpui::TextAlign::Center => remaining / 2.,
            gpui::TextAlign::Right => remaining,
        };
        let origin = point(bounds.left() + horizontal_offset - scroll, top);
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
            input.horizontal_offset = horizontal_offset;
            input.line = Some(line.clone());
            #[cfg(test)]
            {
                input.text_origin = Some(origin);
            }
            input.multiline = None;
            input.bounds = Some(bounds);
            input.geometry = Some(coordinates);
        });
        let hitbox = window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal);
        TextPrepaint {
            line: Some(line),
            multiline: None,
            multiline_selection: Vec::new(),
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
        let multiline = input.mode == InputMode::Multiline;
        let caret_visible = input.caret_visible;
        if !disabled {
            window.handle_input(
                input
                    .composite_text_focus
                    .as_ref()
                    .filter(|focus| focus.is_focused(window))
                    .unwrap_or(&input.focus),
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
                for selection in &prepaint.multiline_selection {
                    window.paint_quad(fill(*selection, prepaint.selection_color));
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
            if let Some(layout) = &prepaint.multiline {
                for paragraph in &layout.paragraphs {
                    paragraph
                        .line
                        .paint(
                            prepaint.origin + point(px(0.), paragraph.y),
                            layout.line_height,
                            gpui::TextAlign::Left,
                            None,
                            window,
                            cx,
                        )
                        .expect("Input wrapped text must paint");
                }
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
        if multiline {
            let hitbox = prepaint.hitbox.clone();
            let runtime = self.runtime.clone();
            window.on_mouse_event(move |event: &gpui::ScrollEvent, phase, window, cx| {
                if !phase.bubble() || !hitbox.is_hovered(window) {
                    return;
                }
                let delta = event.delta.pixel_delta(window.line_height()).y;
                let changed = runtime.update(cx, |input, cx| {
                    let (Some(layout), Some(bounds)) = (&input.multiline, input.bounds) else {
                        return false;
                    };
                    let offset = (input.vertical_scroll - delta)
                        .clamp(px(0.), (layout.height - bounds.size.height).max(px(0.)));
                    if offset == input.vertical_scroll {
                        return false;
                    }
                    input.vertical_scroll = offset;
                    input.reveal_caret = false;
                    cx.notify();
                    true
                });
                if changed {
                    cx.stop_propagation();
                }
            });
        }
        let hitbox = prepaint.hitbox.clone();
        let runtime = self.runtime.clone();
        window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, window, cx| {
            if !phase.bubble() || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
                return;
            }
            runtime.update(cx, |input, cx| {
                let select_all = input.select_all_on_focus && !input.focus.is_focused(window);
                input.focus.focus(window, cx);
                input.selecting = true;
                let index = input.pointer_index(event.position);
                if select_all || event.click_count >= 3 {
                    input.buffer = input.buffer.move_to(0).select_to(input.buffer.text.len());
                } else if event.click_count == 2 {
                    let range = input.buffer.word_range(index);
                    input.buffer = input.buffer.move_to(range.start).select_to(range.end);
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
pub(crate) fn native_input_handler<R>(
    cx: &mut gpui::VisualTestContext,
    inspect: impl FnOnce(&mut gpui::PlatformInputHandler) -> R,
) -> R {
    use gpui::PlatformWindow as _;
    let window = cx.update(|window, _| window.window_handle());
    let mut test_window = cx.cx.test_window(window);
    let mut handler = test_window
        .take_input_handler()
        .expect("focused input owns native editing");
    let result = inspect(&mut handler);
    test_window.set_input_handler(handler);
    result
}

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
        mode: InputMode,
        text_alignment: InputTextAlignment,
        horizontal_alignment: gpui::TextAlign,
        disabled: bool,
        read_only: bool,
        select_all_on_focus: bool,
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
                .mode(self.mode)
                .text_alignment(self.text_alignment)
                .text_align(self.horizontal_alignment)
                .preferred_rows(2)
                .placeholder("Your name")
                .track_focus(&self.focus)
                .disabled(self.disabled)
                .read_only(self.read_only)
                .w(px(200.))
                .h(px(if self.mode == InputMode::Multiline {
                    96.
                } else {
                    32.
                }))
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
            input.control = input.control.select_all_on_focus(self.select_all_on_focus);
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
            mode: InputMode::SingleLine,
            text_alignment: InputTextAlignment::LineBox,
            horizontal_alignment: gpui::TextAlign::Left,
            disabled: false,
            read_only: false,
            select_all_on_focus: false,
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
    fn single_line_placeholder_and_value_center_using_the_actual_font_metrics(
        cx: &mut TestAppContext,
    ) {
        for value in ["", "HELLO"] {
            let (view, cx) = cx.add_window_view(|_, cx| {
                let mut view = harness(value, cx);
                view.text_alignment = InputTextAlignment::CapHeight;
                view
            });
            draw(cx);
            let runtime = runtime(&view, cx);
            cx.update(|window, cx| {
                    let input = runtime.read(cx);
                    let bounds = input.bounds.expect("The native input is measured");
                    let line = input.line.as_ref().expect("Single-line value or placeholder is shaped");
                    let font = line.runs[0].font_id;
                    let cap = window.text_system().cap_height(font, line.font_size);
                    let baseline = input.text_origin.unwrap().y + (px(20.) - line.ascent - line.descent) / 2. + line.ascent;
                    assert!((f32::from(baseline - cap / 2. - bounds.center().y)).abs() < 0.01,
                        "The cap-to-baseline box centers independently of placeholder/value and line height");
            });
        }
    }
    #[gpui::test]
    fn single_line_alignment_positions_value_placeholder_and_caret_in_the_same_frame(cx: &mut TestAppContext) {
        for alignment in [gpui::TextAlign::Center, gpui::TextAlign::Right] {
            for value in ["", "123"] {
                let (view, cx) = cx.add_window_view(|_, cx| {
                    let mut view = harness(value, cx);
                    view.horizontal_alignment = alignment;
                    view
                });
                draw(cx);
                let owner = runtime(&view, cx);
                cx.update(|_, cx| {
                    let input = owner.read(cx);
                    let bounds = input.bounds.unwrap();
                    let line = input.line.as_ref().unwrap();
                    let space = (bounds.size.width - line.width).max(px(0.));
                    let expected = bounds.left() + match alignment { gpui::TextAlign::Center => space / 2., gpui::TextAlign::Right => space, _ => px(0.) };
                    assert!((f32::from(input.text_origin.unwrap().x - expected)).abs() < 0.01,
                        "Value and placeholder must honor the requested text alignment");
                    if !value.is_empty() {
                        assert_eq!(input.pointer_index(point(expected + line.x_for_index(1), bounds.center().y)), 1,
                            "Pointer caret targeting must follow the aligned glyphs");
                    }
                });
            }
        }
    }
    #[gpui::test]
    fn select_all_on_focus_supports_programmatic_and_pointer_focus(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = harness("12345", cx);
            view.select_all_on_focus = true;
            view
        });
        draw(cx);
        focus(&view, cx);
        let input = runtime(&view, cx);
        assert_eq!(input.read_with(cx, |input, _| input.buffer.range()), 0..5);
        let bounds = cx.debug_bounds("input").unwrap();
        cx.simulate_click(bounds.center(), Modifiers::default());
        draw(cx);
        assert!(input.read_with(cx, |input, _| input.buffer.range().is_empty()));
        cx.update(|window, cx| window.blur(cx));
        draw(cx);
        cx.update(|window, cx| assert!(!view.read(cx).focus.is_focused(window)));
        cx.simulate_click(bounds.center(), Modifiers::default());
        draw(cx);
        assert_eq!(input.read_with(cx, |input, _| input.buffer.range()), 0..5);
    }
    #[gpui::test]
    fn select_all_on_focus_observes_focus_acquired_in_the_mounting_update(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = harness("12345", cx);
            view.select_all_on_focus = true;
            view
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let focus = view.read(cx).focus.clone();
            focus.focus(window, cx);
        });
        draw(cx);
        let input = runtime(&view, cx);
        assert_eq!(input.read_with(cx, |input, _| input.buffer.range()), 0..5);
    }
    #[gpui::test]
    fn select_all_on_focus_applies_when_mounted_with_existing_focus(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| {
            let mut view = harness("e\u{301}東京", cx);
            view.select_all_on_focus = true;
            view.focus.focus(window, cx);
            view
        });
        draw(cx);
        let input = runtime(&view, cx);
        assert_eq!(input.read_with(cx, |input, _| input.buffer.range()), 0..9);
    }
    #[gpui::test]
    fn single_line_normalizes_initial_reset_paste_and_composition(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| harness("A\r\nB", cx));
        draw(cx);
        focus(&view, cx);
        let input = runtime(&view, cx);
        assert_eq!(
            input.read_with(cx, |input, _| input.buffer.text.clone()),
            "AB"
        );
        view.update(cx, |view, cx| {
            view.value = "C\nD\rE".into();
            cx.notify();
        });
        draw(cx);
        assert_eq!(
            input.read_with(cx, |input, _| input.buffer.text.clone()),
            "CDE"
        );
        key(cx, &primary("a"));
        cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("one\r\ntwo".into())));
        key(cx, &primary("v"));
        assert_eq!(
            input.read_with(cx, |input, _| input.buffer.text.clone()),
            "onetwo"
        );
        input.update_in(cx, |input, window, cx| {
            input.replace_and_mark_text_in_range(Some(0..6), "漢\n字", Some(2..2), window, cx);
            assert_eq!(input.buffer.text, "漢字");
            input.replace_text_in_range(None, "完\r\n了", window, cx);
            assert_eq!(input.buffer.text, "完了");
        });
    }
    #[gpui::test]
    fn multiline_enter_crlf_composition_undo_and_read_only_share_the_document(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = harness("One\r\nTwo", cx);
            view.mode = InputMode::Multiline;
            view
        });
        draw(cx);
        focus(&view, cx);
        let input = runtime(&view, cx);
        assert_eq!(
            input.read_with(cx, |input, _| input.buffer.text.clone()),
            "One\nTwo"
        );
        key(cx, &primary("a"));
        key(cx, "enter");
        assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "\n");
        assert_eq!(view.read_with(cx, |view, _| view.submits), 0);
        key(cx, &primary("z"));
        assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "One\nTwo");
        input.update_in(cx, |input, window, cx| {
            input.replace_and_mark_text_in_range(Some(4..7), "漢\r\n字", Some(3..3), window, cx);
            assert_eq!(input.buffer.text, "One\n漢\n字");
            input.replace_text_in_range(None, "完\r\n了", window, cx);
        });
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.value.clone()),
            "One\n完\n了"
        );
        view.update(cx, |view, cx| {
            view.read_only = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "enter");
        assert_eq!(
            view.read_with(cx, |view, _| view.value.clone()),
            "One\n完\n了"
        );
    }
    #[gpui::test]
    fn multiline_vertical_selection_wrap_scroll_and_ime_coordinates(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = harness("Alpha🙂\nSecond row\nThird row", cx);
            view.mode = InputMode::Multiline;
            view
        });
        draw(cx);
        focus(&view, cx);
        let input = runtime(&view, cx);
        key(cx, "down");
        input.read_with(cx, |input, _| {
            assert_eq!(input.buffer.head, "Alpha🙂\n".len())
        });
        key(cx, "shift-down");
        input.read_with(cx, |input, _| {
            assert_eq!(
                input.buffer.range(),
                "Alpha🙂\n".len().."Alpha🙂\nSecond row\n".len()
            )
        });
        let second = input.update_in(cx, |input, window, cx| {
            let end = input.buffer.text.encode_utf16().count();
            let rectangles =
                input.selection_bounds_for_range(0..end, Bounds::default(), window, cx);
            assert_eq!(rectangles.len(), 3);
            assert_eq!(rectangles[1].top() - rectangles[0].top(), px(20.));
            input
                .bounds_for_range(8..9, Bounds::default(), window, cx)
                .unwrap()
        });
        cx.simulate_click(second.center(), Modifiers::default());
        draw(cx);
        input.read_with(cx, |input, _| {
            assert!(input.buffer.head >= "Alpha🙂\n".len())
        });
        view.update(cx, |view, cx| {
            view.value = "word ".repeat(80).into();
            cx.notify();
        });
        draw(cx);
        input.update_in(cx, |input, window, cx| {
            let end = input.buffer.text.encode_utf16().count();
            input.set_selected_text_range(end..end, window, cx);
        });
        draw(cx);
        input.update_in(cx, |input, window, cx| {
            let layout = input.multiline.as_ref().unwrap();
            assert!(layout.height > px(96.));
            assert!(input.vertical_scroll > px(0.));
            let end = input.buffer.text.encode_utf16().count();
            let caret = input
                .bounds_for_range(end..end, Bounds::default(), window, cx)
                .unwrap();
            let bounds = input.geometry.unwrap().visual;
            assert!(caret.top() >= bounds.top() && caret.bottom() <= bounds.bottom());
        });
    }
    struct GroupHarness {
        value: SharedString,
        focus: FocusHandle,
        button_focus: FocusHandle,
        clicks: usize,
        disabled: bool,
    }
    fn pointer_test_ring() -> gpui::BoxShadow {
        gpui::BoxShadow {
            color: gpui::blue(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(3.),
            inset: false,
        }
    }
    impl Render for GroupHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let appearance = InputGroupAppearance {
                control: Rc::new(|_| InputGroupControlAppearance {
                    root: StyleRefinement::default().h(px(36.)).shadow(Vec::new()),
                    input: StyleRefinement::default().flex_1().min_w(px(0.)).h(px(32.)),
                    focus: StyleRefinement::default().shadow(vec![pointer_test_ring()]),
                    ..Default::default()
                }),
                addon: Rc::new(|_, _| StyleRefinement::default().px(px(4.))),
                placeholder: None,
            };
            let mut button = Button::new("group-button")
                .track_focus(&self.button_focus)
                .size(px(24.))
                .child("Go")
                .on_click(cx.listener(|view, _, _, cx| {
                    view.clicks += 1;
                    cx.notify();
                }));
            button.control.element = button
                .control
                .element
                .debug_selector(|| "group-button".into());
            InputGroup::new("group", self.value.clone())
                .w(px(320.))
                .appearance(appearance)
                .track_focus(&self.focus)
                .disabled(self.disabled)
                .start(
                    div()
                        .debug_selector(|| "group-addon".into())
                        .child("https://"),
                    InputGroupAddonKind::Content,
                )
                .end(button, InputGroupAddonKind::Button)
                .on_change(cx.listener(|view, value: &SharedString, _, cx| {
                    view.value = value.clone();
                    cx.notify();
                }))
        }
    }
    #[gpui::test]
    fn input_group_addon_focuses_input_but_button_keeps_its_own_focus_and_click(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| GroupHarness {
            value: "".into(),
            focus: cx.focus_handle(),
            button_focus: cx.focus_handle(),
            clicks: 0,
            disabled: false,
        });
        draw(cx);
        let addon = cx.debug_bounds("group-addon").unwrap().center();
        cx.simulate_click(addon, Modifiers::default());
        draw(cx);
        cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
        cx.update(|window, _| {
            assert!(!window.last_input_was_keyboard());
            assert!(
                window
                    .painted_shadows()
                    .iter()
                    .any(|shadow| shadow.color == gpui::blue())
            );
        });
        cx.simulate_input("example.com");
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.value.clone()),
            "example.com"
        );
        cx.update(|window, cx| view.read(cx).button_focus.clone().focus(window, cx));
        draw(cx);
        let button = cx.debug_bounds("group-button").unwrap().center();
        cx.simulate_click(button, Modifiers::default());
        draw(cx);
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).clicks, 1);
            assert!(view.read(cx).button_focus.is_focused(window));
        });
        cx.update(|window, _| {
            assert!(
                !window
                    .painted_shadows()
                    .iter()
                    .any(|shadow| shadow.color == gpui::blue())
            )
        });
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        let addon = cx.debug_bounds("group-addon").unwrap().center();
        cx.simulate_click(addon, Modifiers::default());
        draw(cx);
        cx.update(|window, cx| assert!(!view.read(cx).focus.is_focused(window)));
    }
    struct ResizeHarness {
        value: SharedString,
        visible: bool,
        resize: InputResize,
        disabled: bool,
        read_only: bool,
        scale: f32,
        absolute: bool,
        offset: Pixels,
        scroll: gpui::ScrollHandle,
        focus: FocusHandle,
        probe: RuntimeProbe,
    }
    impl Render for ResizeHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut input = Input::new("resizable-message", self.value.clone())
                .mode(InputMode::Multiline)
                .resize(self.resize)
                .placeholder("A placeholder that wraps over multiple lines.")
                .track_focus(&self.focus)
                .disabled(self.disabled)
                .read_only(self.read_only)
                .w(px(200.))
                .h(px(96.))
                .min_w(px(100.))
                .max_w(px(300.))
                .min_h(px(64.))
                .max_h(px(220.))
                .p(px(4.))
                .text_size(px(14.))
                .line_height(px(20.))
                .on_change(cx.listener(|view, value: &SharedString, _, cx| {
                    view.value = value.clone();
                    cx.notify();
                }));
            if self.absolute {
                input = input.absolute().left(px(30.)).top(px(24.));
            }
            input.control.probe = Some(self.probe.clone());
            div()
                .id("resize-scroll-parent")
                .w(px(600.))
                .h(px(500.))
                .p(px(40.))
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(
                    div().min_h(px(800.)).child(
                        div()
                            .relative()
                            .top(self.offset)
                            .scale(self.scale)
                            .flex()
                            .flex_col()
                            .items_start()
                            .children(self.visible.then_some(input)),
                    ),
                )
        }
    }
    fn resizable_harness(cx: &mut Context<ResizeHarness>) -> ResizeHarness {
        ResizeHarness {
            value: "".into(),
            visible: true,
            resize: InputResize::Both,
            disabled: false,
            read_only: false,
            scale: 1.,
            absolute: false,
            offset: px(0.),
            scroll: gpui::ScrollHandle::new(),
            focus: cx.focus_handle(),
            probe: Rc::new(std::cell::RefCell::new(None)),
        }
    }
    fn resize_runtime(view: &Entity<ResizeHarness>, cx: &mut VisualTestContext) -> Entity<Runtime> {
        view.read_with(cx, |view, _| {
            view.probe
                .borrow()
                .as_ref()
                .unwrap()
                .upgrade()
                .expect("resize runtime must remain alive")
        })
    }
    fn begin_resize(
        view: &Entity<ResizeHarness>,
        cx: &mut VisualTestContext,
    ) -> (Entity<Runtime>, Point<Pixels>) {
        let runtime = resize_runtime(view, cx);
        let geometry = runtime.read_with(cx, |input, _| input.resize_geometry.unwrap());
        let start = geometry
            .to_window(Bounds::new(
                geometry.element.bottom_right() - point(px(4.), px(4.)),
                size(px(0.), px(0.)),
            ))
            .unwrap()
            .origin;
        cx.simulate_mouse_move(start, None, Modifiers::default());
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        assert!(runtime.read_with(cx, |input, _| input.resize_drag.is_some()));
        cx.update(|window, _| assert!(window.captured_hitbox().is_some()));
        (runtime, start)
    }
    #[gpui::test]
    fn multiline_resize_captures_pointer_and_preserves_empty_document_and_focus(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| resizable_harness(cx));
        draw(cx);
        let (runtime, start) = begin_resize(&view, cx);
        let end = start + point(px(50.), px(30.));
        cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
        draw(cx);
        runtime.read_with(cx, |input, _| {
            assert_eq!(
                input.resize_geometry.unwrap().element.size,
                size(px(250.), px(126.))
            );
            assert_eq!(input.buffer.selection().range, 0..0);
            assert!(!input.selecting);
        });
        cx.update(|window, cx| assert!(!view.read(cx).focus.is_focused(window)));
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
        assert!(runtime.read_with(cx, |input, _| input.resize_drag.is_none()));
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        draw(cx);
        native_input_handler(cx, |handler| {
            assert_eq!(handler.selected_text_range(false).unwrap().range, 0..0)
        });
        cx.simulate_input("One\nTwo");
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "One\nTwo");
        native_input_handler(cx, |handler| {
            assert_eq!(handler.selected_text_range(false).unwrap().range, 7..7)
        });
    }
    #[gpui::test]
    fn multiline_resize_uses_local_scaled_coordinates_and_layout_limits(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = resizable_harness(cx);
            view.scale = 1.5;
            view.offset = px(-12.);
            view
        });
        draw(cx);
        let (runtime, start) = begin_resize(&view, cx);
        let end = start + point(px(75.), px(45.));
        cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
        draw(cx);
        assert_eq!(
            runtime.read_with(cx, |input, _| input.resize_geometry.unwrap().element.size),
            size(px(250.), px(126.))
        );
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        let (_, start) = begin_resize(&view, cx);
        let end = start - point(px(210.), px(120.));
        cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
        draw(cx);
        assert_eq!(
            runtime.read_with(cx, |input, _| input.resize_geometry.unwrap().element.size),
            size(px(110.), px(64.))
        );
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        let (_, start) = begin_resize(&view, cx);
        let end = start + point(px(600.), px(600.));
        cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
        draw(cx);
        assert_eq!(
            runtime.read_with(cx, |input, _| input.resize_geometry.unwrap().element.size),
            size(px(300.), px(220.))
        );
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    }
    #[gpui::test]
    fn multiline_resize_removing_control_releases_only_its_capture(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| resizable_harness(cx));
        draw(cx);
        let (runtime, _) = begin_resize(&view, cx);
        let weak = runtime.downgrade();
        drop(runtime);
        view.update(cx, |view, cx| {
            view.visible = false;
            cx.notify();
        });
        draw(cx);
        draw(cx);
        assert!(
            weak.upgrade().is_none(),
            "removed Input runtime must be released"
        );
        cx.update(|window, _| {
            assert!(
                window.captured_hitbox().is_none(),
                "removed resize control must release capture without MouseUp"
            )
        });
    }
    #[gpui::test]
    fn multiline_resize_removal_preserves_another_owners_capture(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| resizable_harness(cx));
        draw(cx);
        let (runtime, _) = begin_resize(&view, cx);
        let weak = runtime.downgrade();
        let foreign = gpui::HitboxId::placeholder();
        cx.update(|window, _| {
            assert_ne!(window.captured_hitbox(), Some(foreign));
            window.capture_pointer(foreign);
        });
        drop(runtime);
        view.update(cx, |view, cx| {
            view.visible = false;
            cx.notify();
        });
        draw(cx);
        draw(cx);
        assert!(
            weak.upgrade().is_none(),
            "removed Input runtime must be released"
        );
        cx.update(|window, _| {
            assert_eq!(window.captured_hitbox(), Some(foreign));
            window.release_pointer();
        });
    }
    #[gpui::test]
    fn multiline_resize_preserves_caller_absolute_position(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = resizable_harness(cx);
            view.absolute = true;
            view
        });
        draw(cx);
        let runtime = resize_runtime(&view, cx);
        let before = runtime.read_with(cx, |input, _| input.resize_geometry.unwrap().element);
        assert_eq!(before.origin, point(px(70.), px(64.)));
        let (_, start) = begin_resize(&view, cx);
        let end = start + point(px(20.), px(20.));
        cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
        draw(cx);
        let after = runtime.read_with(cx, |input, _| input.resize_geometry.unwrap().element);
        assert_eq!(after.origin, before.origin);
        assert_eq!(after.size, size(px(220.), px(116.)));
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    }
    #[gpui::test]
    fn multiline_resize_coordinates_follow_a_scrolled_parent(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| resizable_harness(cx));
        draw(cx);
        let runtime = resize_runtime(&view, cx);
        let before = runtime.read_with(cx, |input, _| input.resize_geometry.unwrap().visual.top());
        view.update(cx, |view, cx| {
            view.scroll.set_offset(point(px(0.), px(-20.)));
            cx.notify();
        });
        draw(cx);
        let after = runtime.read_with(cx, |input, _| input.resize_geometry.unwrap().visual.top());
        assert_eq!(before - after, px(20.));
        let (_, start) = begin_resize(&view, cx);
        let end = start + point(px(40.), px(24.));
        cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
        draw(cx);
        assert_eq!(
            runtime.read_with(cx, |input, _| input.resize_geometry.unwrap().element.size),
            size(px(240.), px(120.))
        );
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    }
    #[gpui::test]
    fn multiline_resize_is_independent_of_editability_and_configuration_cancels_capture(
        cx: &mut TestAppContext,
    ) {
        for (disabled, read_only) in [(true, false), (false, true)] {
            let (view, cx) = cx.add_window_view(|_, cx| {
                let mut view = resizable_harness(cx);
                view.disabled = disabled;
                view.read_only = read_only;
                view
            });
            draw(cx);
            let (runtime, start) = begin_resize(&view, cx);
            cx.simulate_mouse_move(
                start + point(px(20.), px(20.)),
                Some(MouseButton::Left),
                Modifiers::default(),
            );
            draw(cx);
            assert_eq!(
                runtime.read_with(cx, |input, _| input.resize_geometry.unwrap().element.size),
                size(px(220.), px(116.))
            );
            view.update(cx, |view, cx| {
                view.resize = InputResize::None;
                cx.notify();
            });
            draw(cx);
            cx.update(|window, _| assert!(window.captured_hitbox().is_none()));
            assert!(runtime.read_with(cx, |input, _| input.resize_drag.is_none()));
            cx.simulate_mouse_move(
                start + point(px(60.), px(60.)),
                Some(MouseButton::Left),
                Modifiers::default(),
            );
            cx.simulate_mouse_up(start, MouseButton::Left, Modifiers::default());
            draw(cx);
            assert_eq!(
                runtime.read_with(cx, |input, _| input.resize_size),
                Some(size(px(220.), px(116.)))
            );
            assert!(view.read_with(cx, |view, _| view.value.is_empty()));
        }
    }
    struct PointerTextHarness {
        value: SharedString,
        legacy_focus: bool,
        focus: FocusHandle,
        observed: Rc<std::cell::Cell<Option<TextInputState>>>,
    }
    impl Render for PointerTextHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let observed = self.observed.clone();
            let legacy_focus = self.legacy_focus;
            let mut input = Input::new("message", self.value.clone())
                .placeholder("Type your message here. This placeholder wraps onto several lines.")
                .mode(InputMode::Multiline)
                .w(px(200.))
                .h(px(96.))
                .track_focus(&self.focus)
                .on_change(cx.listener(|view, value: &SharedString, _, cx| {
                    view.value = value.clone();
                    cx.notify();
                }))
                .appearance(move |state, _, _| {
                    observed.set(Some(state));
                    TextInputAppearance {
                        style: StyleRefinement::default().shadow(
                            if state.focus_visible && !legacy_focus {
                                vec![pointer_test_ring()]
                            } else {
                                Vec::new()
                            },
                        ),
                        ..Default::default()
                    }
                });
            if self.legacy_focus {
                input = input.focus_visible(|style| style.shadow(vec![pointer_test_ring()]));
            }
            input.control.element = input
                .control
                .element
                .debug_selector(|| "pointer-text-control".into());
            div()
                .w(px(200.))
                .debug_selector(|| "pointer-text".into())
                .child(input)
        }
    }
    #[gpui::test]
    fn text_input_pointer_focus_enables_text_appearance_ring(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| PointerTextHarness {
            value: "".into(),
            legacy_focus: false,
            focus: cx.focus_handle(),
            observed: Rc::new(std::cell::Cell::new(None)),
        });
        draw(cx);
        let control = cx.debug_bounds("pointer-text-control").unwrap();
        assert_eq!(control.size, gpui::size(px(200.), px(96.)));
        let position = control.center();
        cx.simulate_click(position, Modifiers::default());
        draw(cx);
        cx.update(|window, cx| {
            assert!(!window.last_input_was_keyboard());
            assert!(view.read(cx).focus.is_focused(window));
            assert!(view.read(cx).observed.get().unwrap().focus_visible);
            assert!(
                window
                    .painted_shadows()
                    .iter()
                    .any(|shadow| shadow.color == gpui::blue())
            );
        });
    }
    #[gpui::test]
    fn legacy_input_focus_visible_builder_shows_ring_after_pointer_focus(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| PointerTextHarness {
            value: "".into(),
            legacy_focus: true,
            focus: cx.focus_handle(),
            observed: Rc::new(std::cell::Cell::new(None)),
        });
        draw(cx);
        let position = cx.debug_bounds("pointer-text-control").unwrap().center();
        cx.simulate_click(position, Modifiers::default());
        draw(cx);
        cx.update(|window, cx| {
            assert!(!window.last_input_was_keyboard());
            assert!(view.read(cx).focus.is_focused(window));
            assert!(
                window
                    .painted_shadows()
                    .iter()
                    .any(|shadow| shadow.color == gpui::blue())
            );
        });
    }
    #[gpui::test]
    fn empty_multiline_placeholder_never_becomes_document_selection(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| PointerTextHarness {
            value: "".into(),
            legacy_focus: false,
            focus: cx.focus_handle(),
            observed: Rc::new(std::cell::Cell::new(None)),
        });
        draw(cx);
        let bounds = cx.debug_bounds("pointer-text-control").unwrap();
        for position in [
            bounds.center(),
            bounds.bottom_right() - point(px(2.), px(2.)),
        ] {
            cx.simulate_click(position, Modifiers::default());
            draw(cx);
            native_input_handler(cx, |handler| {
                assert_eq!(handler.selected_text_range(false).unwrap().range, 0..0);
                let mut actual = None;
                assert_eq!(
                    handler.text_for_range(0..100, &mut actual),
                    Some(String::new())
                );
            });
            key(cx, "shift-down");
            key(cx, "shift-end");
            native_input_handler(cx, |handler| {
                assert_eq!(handler.selected_text_range(false).unwrap().range, 0..0)
            });
        }
        cx.simulate_input("One\nTwo");
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "One\nTwo");
        native_input_handler(cx, |handler| {
            assert_eq!(handler.selected_text_range(false).unwrap().range, 7..7)
        });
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
    use gpui::{Modifiers, Render, TestAppContext};
    use std::cell::RefCell;

    struct Harness {
        cells: bool,
        scale: gpui::Point<f32>,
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
                    presentation: None,
                    transition: None,
                    caret_height: None,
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
                .scale_x(self.scale.x)
                .scale_y(self.scale.y)
                .flex()
                .flex_col()
                .items_start()
                .child(input)
        }
    }
    #[test]
    fn nonuniform_geometry_maps_points_and_ime_bounds_per_axis() {
        let geometry = TextGeometry {
            element: Bounds::new(point(px(10.), px(20.)), size(px(100.), px(20.))),
            visual: Bounds::new(point(px(40.), px(60.)), size(px(150.), px(16.))),
        };
        let local = point(px(25.), px(30.));
        let visual = point(px(62.5), px(68.));
        assert_eq!(geometry.to_element(visual), Some(local),
            "Pointer X must use the horizontal factor, not scaleY");
        let range = Bounds::new(local, size(px(12.), px(20.)));
        assert_eq!(geometry.to_window(range), Some(Bounds::new(visual, size(px(18.), px(16.)))),
            "IME X and width must use scaleX while Y and height use scaleY");
    }

    #[gpui::test]
    fn nonuniform_cells_keep_native_ime_width_and_real_pointer_selection(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Harness {
            cells: true,
            scale: point(1.25, 0.8),
            focus: cx.focus_handle(),
            observed: Rc::new(RefCell::new(None)),
        });
        cx.update(|window, cx| {
            window.activate_window();
            view.read(cx).focus.clone().focus(window, cx);
        });
        crate::test_support::draw(cx);
        let visual = view.read_with(cx, |view, _| view.observed.borrow().unwrap());
        native_input_handler(cx, |handler| {
            let first = handler.bounds_for_range(0..1).unwrap();
            assert!((first.size.width - px(50.)).abs() < px(0.1),
                "A 40px cell at scaleX1.25 must expose a 50px IME range, independent of scaleY0.8: {first:?}");
        });
        // Use the actual visual cell layout, rather than an IME range that could share a bad transform.
        let third = point(visual.left() + px((40. + 8.) * 1.25 * 2. + 25.), visual.center().y);
        native_input_handler(cx, |handler| assert_eq!(handler.character_index_for_point(third), Some(2)));
        cx.simulate_click(third, Modifiers::default());
        crate::test_support::draw(cx);
        native_input_handler(cx, |handler| {
            assert_eq!(handler.selected_text_range(false).unwrap().range.start, 2);
        });
    }

    #[gpui::test]
    fn scaled_line_and_cells_share_native_range_point_and_pointer_coordinates(
        cx: &mut TestAppContext,
    ) {
        for cells in [false, true] {
            let (view, cx) = cx.add_window_view(|_, cx| Harness {
                cells,
                scale: point(1.25, 1.25),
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
            let point = native_input_handler(cx, |handler| {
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
            native_input_handler(cx, |handler| {
                assert_eq!(handler.selected_text_range(false).unwrap().range.start, 1)
            });
        }
    }
}

#[cfg(test)]
mod hover_state_tests {
    use super::*;
    use gpui::{AppContext, Modifiers, Render, TestAppContext, VisualTestContext};
    use std::cell::Cell;

    struct HoverInput {
        disabled: bool,
        focus: FocusHandle,
        observed: Rc<Cell<Option<TextInputState>>>,
        renders: Rc<Cell<usize>>,
    }
    impl Render for HoverInput {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let observed = self.observed.clone();
            let mut input = Input::new("hover-input", "")
                .track_focus(&self.focus)
                .disabled(self.disabled)
                .w(px(200.))
                .h(px(40.))
                .appearance(move |state, _, _| {
                    observed.set(Some(state));
                    TextInputAppearance::default()
                });
            input.control.element = input
                .control
                .element
                .debug_selector(|| "hover-input".into());
            input
        }
    }
    struct UnrelatedView(Rc<Cell<usize>>);
    impl Render for UnrelatedView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.set(self.0.get() + 1);
            div().w(px(200.)).h(px(40.)).child("Unrelated cached view")
        }
    }
    struct HoverRoot {
        input: Entity<HoverInput>,
        unrelated: Entity<UnrelatedView>,
    }
    impl Render for HoverRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .p(px(20.))
                .child(
                    self.input
                        .clone()
                        .cached(StyleRefinement::default().w(px(200.)).h(px(40.))),
                )
                .child(
                    self.unrelated
                        .clone()
                        .cached(StyleRefinement::default().w(px(200.)).h(px(40.))),
                )
        }
    }
    fn draw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    }
    fn root(cx: &mut Context<HoverRoot>) -> HoverRoot {
        HoverRoot {
            input: cx.new(|cx| HoverInput {
                disabled: false,
                focus: cx.focus_handle(),
                observed: Rc::new(Cell::new(None)),
                renders: Rc::new(Cell::new(0)),
            }),
            unrelated: cx.new(|_| UnrelatedView(Rc::new(Cell::new(0)))),
        }
    }
    #[gpui::test]
    fn appearance_hover_tracks_pointer_across_focus_and_disabled(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| root(cx));
        draw(cx);
        let input = view.read_with(cx, |view, _| view.input.clone());
        let position = cx.debug_bounds("hover-input").unwrap().center();
        cx.simulate_mouse_move(position, None, Modifiers::default());
        draw(cx);
        assert!(input.read_with(cx, |input, _| input.observed.get().unwrap().hovered));
        cx.update(|window, cx| input.read(cx).focus.clone().focus(window, cx));
        draw(cx);
        crate::test_support::key(cx, "left");
        draw(cx);
        let state = input.read_with(cx, |input, _| input.observed.get().unwrap());
        assert!(
            state.hovered && state.focused,
            "keyboard input must not clear physical hover"
        );
        input.update(cx, |input, cx| {
            input.disabled = true;
            cx.notify();
        });
        draw(cx);
        let state = input.read_with(cx, |input, _| input.observed.get().unwrap());
        assert!(state.disabled && !state.hovered);
        input.update(cx, |input, cx| {
            input.disabled = false;
            cx.notify();
        });
        draw(cx);
        cx.simulate_mouse_move(point(px(500.), px(300.)), None, Modifiers::default());
        draw(cx);
        assert!(!input.read_with(cx, |input, _| input.observed.get().unwrap().hovered));
    }
    #[gpui::test]
    fn hover_only_invalidates_its_owner_and_not_cached_siblings(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| root(cx));
        draw(cx);
        let (input, unrelated) =
            view.read_with(cx, |view, _| (view.input.clone(), view.unrelated.clone()));
        let sibling_renders = unrelated.read_with(cx, |view, _| view.0.get());
        let bounds = cx.debug_bounds("hover-input").unwrap();
        cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
        draw(cx);
        assert!(input.read_with(cx, |input, _| input.observed.get().unwrap().hovered));
        assert_eq!(
            unrelated.read_with(cx, |view, _| view.0.get()),
            sibling_renders,
            "hover must not bypass unrelated cached view boundaries via Window::refresh"
        );
        let owner_renders = input.read_with(cx, |input, _| input.renders.get());
        for inset in [2., 4., 6.] {
            cx.simulate_mouse_move(
                bounds.center() + point(px(inset), px(0.)),
                None,
                Modifiers::default(),
            );
            draw(cx);
        }
        assert_eq!(
            input.read_with(cx, |input, _| input.renders.get()),
            owner_renders,
            "movement inside the same hovered control must not notify repeatedly"
        );
        cx.simulate_mouse_move(point(px(500.), px(300.)), None, Modifiers::default());
        draw(cx);
        assert!(!input.read_with(cx, |input, _| input.observed.get().unwrap().hovered));
        assert_eq!(
            unrelated.read_with(cx, |view, _| view.0.get()),
            sibling_renders
        );
    }
}
