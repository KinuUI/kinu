//! Read-only code presentation using GPUI text layout and the common scroll owner.
use gpui::{prelude::*, App, ClipboardItem, Context, Div, ElementContextScope, Entity, FocusHandle, Focusable, Global, HighlightStyle, Hsla, IntoElement, KeyBinding, MouseButton, Pixels, Point, Refineable, Render, RenderOnce, ScrollHandle, SharedString, StyleRefinement, StyledText, Task, Window, div, px};
use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};
use crate::{ScrollAreaAxes, ScrollAreaScrollbar, ScrollFade};
use crate::scroll_area::ScrollViewport;
use crate::input::{Buffer, ReadOnlyTextRegion, ReadOnlyTextScope, read_only_text_offset};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CodeBlockLineVariant { #[default] Default, Added, Removed, Highlighted }
#[derive(Clone, Copy, Debug)]
pub struct CodeBlockFacts { pub copied: bool, pub hovered: bool, pub focused: bool }
type Slot = Rc<dyn Fn(CodeBlockFacts, &mut Window, &mut App) -> Div>;
type ScrollbarRenderer = Rc<dyn Fn(gpui::Axis, &mut Window, &mut App) -> ScrollAreaScrollbar>;
type HighlightResolver = Rc<dyn Fn(&str) -> HighlightStyle>;
#[derive(Clone, Default)]
struct Presentation {
    style: StyleRefinement, focus_style: StyleRefinement, row: StyleRefinement, content: StyleRefinement, gutter: StyleRefinement, marker: StyleRefinement, removed_marker: StyleRefinement,
    added: StyleRefinement, removed: StyleRefinement, highlighted: StyleRefinement,
    selection: Option<Hsla>, numbers: bool, first: usize, wrap: bool,
    variants: Vec<(usize, CodeBlockLineVariant)>, max_height: Option<Pixels>,
    header: Option<Slot>, actions: Option<Slot>, footer: Option<Slot>,
    fade: Option<ScrollFade>, scrollbar: Option<ScrollbarRenderer>, resolver: Option<HighlightResolver>,
}
fn callback_eq<T: ?Sized>(left: &Option<Rc<T>>, right: &Option<Rc<T>>) -> bool {
    match (left, right) { (Some(left), Some(right)) => Rc::ptr_eq(left, right), (None, None) => true, _ => false }
}
impl PartialEq for Presentation {
    fn eq(&self, other: &Self) -> bool {
        self.marker == other.marker && self.removed_marker == other.removed_marker && self.style == other.style && self.focus_style == other.focus_style && self.row == other.row && self.content == other.content && self.gutter == other.gutter
            && self.added == other.added && self.removed == other.removed && self.highlighted == other.highlighted
            && self.selection == other.selection && self.numbers == other.numbers && self.first == other.first
            && self.wrap == other.wrap && self.variants == other.variants && self.max_height == other.max_height && self.fade == other.fade
            && callback_eq(&self.header, &other.header) && callback_eq(&self.actions, &other.actions)
            && callback_eq(&self.scrollbar, &other.scrollbar) && callback_eq(&self.footer, &other.footer) && callback_eq(&self.resolver, &other.resolver)
    }
}
type RowGeometry = ReadOnlyTextRegion;
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct CopySelection;
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct SelectAll;
struct Bindings;
impl Global for Bindings {}
fn bind(cx: &mut App) {
    if cx.has_global::<Bindings>() { return; }
    #[cfg(target_os = "macos")]
    cx.bind_keys([KeyBinding::new("cmd-c", CopySelection, Some("KinuCodeBlock")), KeyBinding::new("cmd-a", SelectAll, Some("KinuCodeBlock"))]);
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([KeyBinding::new("ctrl-c", CopySelection, Some("KinuCodeBlock")), KeyBinding::new("ctrl-a", SelectAll, Some("KinuCodeBlock"))]);
    cx.set_global(Bindings);
}
/// Application-owned source, selection, and copy feedback.
pub struct CodeBlockState {
    source: SharedString, display: SharedString, lines: Rc<Vec<Range<usize>>>, line_text: Rc<Vec<SharedString>>, focus: FocusHandle, scope_focus: FocusHandle, scroll: ScrollHandle,
    selection: Buffer, selecting: bool, copied: bool, copy_task: Option<Task<()>>,
    hovered: bool, geometry: Rc<RefCell<Vec<RowGeometry>>>,
    #[cfg(feature = "syntax")]
    syntax: Option<crate::syntax::SyntaxSnapshot>,
    captures: Rc<Vec<Vec<(Range<usize>, String)>>>,
}
impl Focusable for CodeBlockState { fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() } }
fn source_lines(source: &str) -> Vec<Range<usize>> {
    let display = source.strip_suffix('\n').unwrap_or(source);
    let mut start = 0;
    display.split('\n').map(|line| { let range = start..start + line.len(); start += line.len() + 1; range }).collect()
}
fn display_source(source: &SharedString) -> SharedString {
    match source.strip_suffix('\n') { Some(value) => value.to_owned().into(), None => source.clone() }
}
impl CodeBlockState {
    pub fn new(source: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        bind(cx);
        let source = source.into(); let lines = Rc::new(source_lines(&source));
        let line_text = Rc::new(Vec::new());
        let display = display_source(&source);
        let selection=Buffer::new(source.clone());
        Self { source, display, lines, line_text, focus: cx.focus_handle(), scope_focus: cx.focus_handle(), scroll: ScrollHandle::new(), selection,
            selecting: false, copied: false, copy_task: None, hovered: false, geometry: Rc::default(),
            #[cfg(feature = "syntax")] syntax: None, captures: Rc::default() }
    }
    fn ensure_row_text(&mut self) {
        if self.line_text.len() != self.lines.len() {
            self.line_text = Rc::new(self.lines.iter().map(|range| self.source[range.clone()].to_owned().into()).collect());
        }
    }
    pub fn source(&self) -> &SharedString { &self.source }
    pub fn selection(&self) -> Range<usize> { self.selection.range() }
    pub fn selected_text(&self) -> &str { &self.source[self.selection.range()] }
    pub fn copied(&self) -> bool { self.copied }
    /// Replaces source only when it changes. Presentation updates never invalidate parsing.
    pub fn set_source(&mut self, source: impl Into<SharedString>, cx: &mut Context<Self>) {
        let source = source.into(); if self.source == source { return; }
        let lines = Rc::new(source_lines(&source));
        self.line_text = if self.line_text.is_empty() { Rc::new(Vec::new()) } else { Rc::new(lines.iter().enumerate().map(|(index, range)| {
            let text = &source[range.clone()];
            self.line_text.get(index).filter(|previous| previous.as_ref() == text).cloned().unwrap_or_else(|| text.to_owned().into())
        }).collect()) };
        self.lines = lines; self.display = display_source(&source); self.source = source;
        self.selection = Buffer::new(self.source.clone()); self.selecting = false; self.captures = Rc::default();
        #[cfg(feature = "syntax")] { self.syntax = None; }
        self.geometry.borrow_mut().clear(); self.copied = false; self.copy_task = None; cx.notify();
    }
    /// Applies the same immutable parse snapshot used by other syntax consumers.
    /// Parse on the application's executor; no parser runs during rendering.
    #[cfg(feature = "syntax")]
    pub fn set_syntax_snapshot(&mut self, snapshot: crate::syntax::SyntaxSnapshot, cx: &mut Context<Self>) -> Result<(), String> {
        if snapshot.source().to_string() != self.source.as_ref() { return Err("CodeBlock syntax source does not match the current source".into()); }
        let mut lines = vec![Vec::new(); self.lines.len()];
        for capture in snapshot.captures(0..self.source.len()) {
            let first = self.lines.partition_point(|line| line.end < capture.range.start);
            for (index, line) in self.lines.iter().enumerate().skip(first).take_while(|(_, line)| line.start < capture.range.end) {
                lines[index].push((capture.range.start.max(line.start)..capture.range.end.min(line.end), capture.name.to_string()));
            }
        }
        self.captures = Rc::new(lines);
        self.syntax = Some(snapshot); cx.notify(); Ok(())
    }
    pub fn copy_all(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.source.to_string()));
        self.copied = true;
        self.copy_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let _ = this.update(cx, |state, cx| { state.copied = false; state.copy_task = None; cx.notify(); });
        }));
        cx.notify();
    }
    fn offset(&self, position: Point<Pixels>) -> usize {
        read_only_text_offset(&self.geometry.borrow(),position).unwrap_or(0)
    }
    fn select_to(&mut self, position: Point<Pixels>, extend: bool, cx: &mut Context<Self>) {
        let offset = self.offset(position);
        let anchored=if extend{self.selection.clone()}else{self.selection.move_to(offset)};
        let selection=anchored.select_to(offset);
        if self.selection!=selection {self.selection=selection;cx.notify();}
    }
}
/// Read-only content with explicit rendering slots. Styling is supplied by editable registry source.
#[derive(IntoElement)]
pub struct CodeBlock { state: Entity<CodeBlockState>, presentation: Presentation }
impl CodeBlock {
    pub fn new(state: &Entity<CodeBlockState>) -> Self { Self { state: state.clone(), presentation: Presentation { first: 1, ..Default::default() } } }
    pub fn line_numbers(mut self, enabled: bool) -> Self { self.presentation.numbers = enabled; self }
    pub fn start_line(mut self, line: usize) -> Self { assert!(line > 0, "CodeBlock start line must be positive"); self.presentation.first = line; self }
    pub fn wrap(mut self, enabled: bool) -> Self { self.presentation.wrap = enabled; self }
    pub fn line_variant(mut self, row: usize, variant: CodeBlockLineVariant) -> Self { self.presentation.variants.push((row, variant)); self }
    pub fn max_content_height(mut self, height: Pixels) -> Self { assert!(height > px(0.), "CodeBlock maximum content height must be positive"); self.presentation.max_height = Some(height); self }
    pub fn focus_style(mut self, style: StyleRefinement) -> Self { self.presentation.focus_style = style; self }
    pub fn row_style(mut self, style: StyleRefinement) -> Self { self.presentation.row = style; self }
    pub fn content_style(mut self, style: StyleRefinement) -> Self { self.presentation.content = style; self }
    pub fn marker_style(mut self, style: StyleRefinement) -> Self { self.presentation.marker = style; self }
    pub fn removed_marker_style(mut self, style: StyleRefinement) -> Self { self.presentation.removed_marker = style; self }
    pub fn gutter_style(mut self, style: StyleRefinement) -> Self { self.presentation.gutter = style; self }
    pub fn line_style(mut self, variant: CodeBlockLineVariant, style: StyleRefinement) -> Self { match variant { CodeBlockLineVariant::Added => self.presentation.added = style, CodeBlockLineVariant::Removed => self.presentation.removed = style, CodeBlockLineVariant::Highlighted => self.presentation.highlighted = style, CodeBlockLineVariant::Default => {} } self }
    pub fn selection_color(mut self, color: Hsla) -> Self { self.presentation.selection = Some(color); self }
    pub fn highlight_resolver(mut self, resolve: impl Fn(&str) -> HighlightStyle + 'static) -> Self { self.presentation.resolver = Some(Rc::new(resolve)); self }
    pub fn scrollbar(mut self, render: impl Fn(gpui::Axis, &mut Window, &mut App) -> ScrollAreaScrollbar + 'static) -> Self { self.presentation.scrollbar = Some(Rc::new(render)); self }
    pub fn scroll_fade(mut self, fade: ScrollFade) -> Self { self.presentation.fade = Some(fade); self }
    pub fn header(mut self, render: impl Fn(CodeBlockFacts, &mut Window, &mut App) -> Div + 'static) -> Self { self.presentation.header = Some(Rc::new(render)); self }
    pub fn actions(mut self, render: impl Fn(CodeBlockFacts, &mut Window, &mut App) -> Div + 'static) -> Self { self.presentation.actions = Some(Rc::new(render)); self }
    pub fn footer(mut self, render: impl Fn(CodeBlockFacts, &mut Window, &mut App) -> Div + 'static) -> Self { self.presentation.footer = Some(Rc::new(render)); self }
}
impl Styled for CodeBlock { fn style(&mut self) -> &mut StyleRefinement { &mut self.presentation.style } }
impl RenderOnce for CodeBlock { fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement { ElementContextScope::new(self.presentation, self.state) } }
fn line_highlights(range: &Range<usize>, captures: &[(Range<usize>, String)], resolve: Option<&HighlightResolver>, selected: &Range<usize>, selection: Hsla) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut boundaries = vec![range.start, range.end];
    for (capture, _) in captures.iter().filter(|(capture, _)| capture.start < range.end && capture.end > range.start) { boundaries.extend([capture.start.max(range.start), capture.end.min(range.end)]); }
    if selected.start < range.end && selected.end > range.start { boundaries.extend([selected.start.max(range.start), selected.end.min(range.end)]); }
    boundaries.sort_unstable(); boundaries.dedup();
    boundaries.windows(2).map(|part| {
        let mut style = HighlightStyle::default();
        if let Some(resolve) = resolve { for (capture, name) in captures.iter().filter(|(capture, _)| capture.start <= part[0] && capture.end >= part[1]) { let _ = capture; style = resolve(name); } }
        if selected.start < part[1] && selected.end > part[0] { style.background_color = Some(selection); }
        (part[0] - range.start..part[1] - range.start, style)
    }).collect()
}
impl Render for CodeBlockState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = window.element_context::<Presentation>().cloned().unwrap_or_else(|| Presentation { first: 1, ..Default::default() });
        let document_scope=window.element_context::<ReadOnlyTextScope>().cloned();
        let editable_scope=window.element_context::<crate::document_host::DocumentLeafHost>().cloned();
        if let Some(host)=&editable_scope{host.clear();}
        let selected=if editable_scope.is_some(){0..0}else{document_scope.as_ref().map_or_else(||self.selection.range(),|scope|scope.local_selection(self.source.len()))};
        let facts = CodeBlockFacts { copied: self.copied, hovered: self.hovered, focused: self.scope_focus.contains_focused(window, cx) };
        self.geometry.borrow_mut().clear();
        let started = cx.entity().downgrade();
        let mut rows = div().id("code-rows").flex().flex_col().min_w_full()
            .when(document_scope.is_none(),|rows|rows.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                if let Some(owner) = started.upgrade() { owner.update(cx, |state, cx| {
                    window.focus(&state.focus, cx); state.select_to(event.position, event.modifiers.shift, cx); state.selecting = true;
                }); }
                window.prevent_default(); cx.stop_propagation();
            }));
        let digits = (config.first + self.lines.len().saturating_sub(1)).to_string();
        let selection = config.selection.unwrap_or_else(|| window.text_style().color.opacity(0.25));
        if !config.numbers && config.variants.is_empty() && self.captures.is_empty() {
            let display=if editable_scope.is_some(){self.source.clone()}else{self.display.clone()};
            let range = 0..display.len();
            let highlights = line_highlights(&range, &[], None, &selected, selection);
            let text = StyledText::new(display).with_highlights(highlights);
            let layout = text.layout().clone(); let geometry = self.geometry.clone();
            let mut body = div().min_w_0().child(text);
            if !config.wrap { body = body.whitespace_nowrap(); }
            body.style().refine(&config.row);
            let scope=document_scope.clone();let editable=editable_scope.clone();
            rows = rows.child(body.on_prepainted(move |bounds, window, _| {
                if let Some(host)=&editable{host.register_plain(range.clone(),&layout,bounds,window);}
                let region=ReadOnlyTextRegion::plain(range.clone(),layout.clone(),bounds,window);
                if let Some(scope)=&scope{scope.register(region.clone(),window);}
                geometry.borrow_mut().push(region);
            }));
        } else {
            self.ensure_row_text();
        let hosted_lines=editable_scope.as_ref().map(|_|{let mut start=0;self.source.split('\n').map(|line|{let range=start..start+line.len();start+=line.len()+1;range}).collect::<Vec<_>>()});
        for (index, range) in hosted_lines.as_ref().map_or(self.lines.as_slice(),|lines|lines.as_slice()).iter().enumerate() {
            let value = if editable_scope.is_some(){self.source[range.clone()].to_owned().into()}else{self.line_text[index].clone()};
            let highlights = line_highlights(range, self.captures.get(index).map_or(&[], Vec::as_slice), config.resolver.as_ref(), &selected, selection);
            let text = StyledText::new(value).with_highlights(highlights);
            let layout = text.layout().clone(); let geometry = self.geometry.clone(); let range = range.clone();
            let mut body = div().flex_1().min_w_0().child(text);
            if !config.wrap { body = body.whitespace_nowrap().flex_none(); }
            let variant = config.variants.iter().rev().find(|(row, _)| *row == index).map_or(CodeBlockLineVariant::Default, |(_, variant)| *variant);
            let mut row = div().id(("code-line", index)).flex().items_start().min_w_full().flex_none();
            row.style().refine(&config.row);
            let mut marker = div().flex_none();
            marker.style().refine(&config.marker);
            if variant == CodeBlockLineVariant::Removed { marker.style().refine(&config.removed_marker); }
            match variant {
                CodeBlockLineVariant::Added => { row.style().refine(&config.added); marker = marker.child("+"); },
                CodeBlockLineVariant::Removed => { row.style().refine(&config.removed); marker = marker.child("−"); },
                CodeBlockLineVariant::Highlighted => { row.style().refine(&config.highlighted); },
                CodeBlockLineVariant::Default => {},
            }
            if config.variants.iter().any(|(_, variant)| matches!(variant, CodeBlockLineVariant::Added | CodeBlockLineVariant::Removed)) { row = row.child(marker); }
            if config.numbers {
                let mut number = div().relative().flex_none().child(div().opacity(0.).child(digits.clone()))
                    .child(div().absolute().right_0().top_0().child((config.first + index).to_string()));
                number.style().refine(&config.gutter); row = row.child(number);
            }
            let scope=document_scope.clone();let editable=editable_scope.clone();
            rows = rows.child(row.child(body).on_prepainted(move |bounds, window, _| {
                if let Some(host)=&editable{host.register_plain(range.clone(),&layout,bounds,window);}
                let region=ReadOnlyTextRegion::plain(range.clone(),layout.clone(),bounds,window);
                if let Some(scope)=&scope{scope.register(region.clone(),window);}
                geometry.borrow_mut().push(region);
            }));
        }
        }
        let axes = if config.wrap { ScrollAreaAxes::Vertical } else { ScrollAreaAxes::Both };
        let controller = ScrollViewport::for_native(("code-scroll", cx.entity_id()).into(), self.scroll.clone(), axes, window, cx);
        if !config.wrap { rows = rows.flex_none(); } else { rows = rows.w_full(); }
        let mut viewport = div().id("code-content").flex().items_start().min_w_0().min_h_0().role(gpui::Role::ScrollView).aria_label(self.source.clone()).child(rows);
        viewport.style().refine(&config.content);
        if let Some(height) = config.max_height { viewport = viewport.max_h(height); }
        let viewport = controller.clone().focusable_element(viewport, &self.focus, window, cx);
        let mut area = controller.presentation(viewport);
        if let Some(fade) = config.fade { area = area.scroll_fade(fade); }
        if let Some(scrollbar) = config.scrollbar.as_ref() {
            area = area.scrollbar(scrollbar(gpui::Axis::Vertical, window, cx));
            if !config.wrap { area = area.scrollbar(scrollbar(gpui::Axis::Horizontal, window, cx)); }
        }
        let owner = cx.entity().downgrade(); let moved = owner.clone(); let released = owner.clone(); let copied = owner.clone(); let all = owner.clone(); let hover = owner.clone();
        let mut root = div().id("code-block-root").relative().flex().flex_col().min_w_0().track_focus(&self.scope_focus.clone().tab_stop(false))
            .when(document_scope.is_none(),|root|root.key_context("KinuCodeBlock")
            .on_action(move |_: &CopySelection, _, cx| { if let Some(owner) = copied.upgrade() { let state = owner.read(cx); if !state.selection.range().is_empty() { cx.write_to_clipboard(ClipboardItem::new_string(state.selected_text().to_owned())); } } })
            .on_action(move |_: &SelectAll, _, cx| { if let Some(owner) = all.upgrade() { owner.update(cx, |state, cx| { state.selection = state.selection.move_to(0).select_to(state.source.len()); cx.notify(); }); } }))
            .on_hover(move |value, _, cx| { if let Some(owner) = hover.upgrade() { owner.update(cx, |state, cx| { if state.hovered != *value { state.hovered = *value; cx.notify(); } }); } });
        // Match the native text-selection contract: once selection starts in
        // content, movement and release continue outside its hover hitbox.
        let input = gpui::canvas(|_, _, _| (), move |_, _, window, _| {
            let moved = moved.clone();
            window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, _, cx| {
                if !phase.capture() { return; }
                if let Some(owner) = moved.upgrade() { if owner.read(cx).selecting {
                    owner.update(cx, |state, cx| { if event.pressed_button == Some(MouseButton::Left) { state.select_to(event.position, true, cx); } else { state.selecting = false; } });
                    cx.stop_propagation();
                } }
            });
            let released = released.clone();
            window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, _, cx| {
                if !phase.capture() || event.button != MouseButton::Left { return; }
                if let Some(owner) = released.upgrade() { if owner.read(cx).selecting {
                    owner.update(cx, |state, _| state.selecting = false); cx.stop_propagation();
                } }
            });
        }).absolute().size_full();
        if document_scope.is_none(){root = root.child(input);}
        root.style().refine(&config.style);
        if facts.focused && window.last_input_was_keyboard() { root.style().refine(&config.focus_style); }
        root = root.child(crate::live_region::LiveRegion(div().id("copy-status").role(gpui::Role::Status).aria_label(if self.copied { "Copied" } else { "" }).absolute().size(px(0.)).overflow_hidden(), gpui::accesskit::Live::Polite));
        if let Some(header) = config.header { root = root.child(header(facts, window, cx)); }
        root = root.child(area);
        if let Some(host)=editable_scope{root=root.child(gpui::canvas(|_,_,_|(),move|_,(),window,_|host.paint(window)).absolute().size_full());}
        if let Some(actions) = config.actions { root = root.child(actions(facts, window, cx)); }
        if let Some(footer) = config.footer { root = root.child(footer(facts, window, cx)); }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{draw, key};
    use gpui::{AppContext as _, TestAppContext, VisualTestContext, point};
    struct Harness { state: Entity<CodeBlockState> }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(360.)).child(CodeBlock::new(&self.state).w(px(320.))
                .line_numbers(true).start_line(42).line_variant(0, CodeBlockLineVariant::Added)
                .max_content_height(px(80.))
                .content_style(StyleRefinement::default().text_size(px(14.)).line_height(px(20.)).p(px(8.))))
        }
    }
    struct NaturalHarness { state: Entity<CodeBlockState>, bounds: Rc<std::cell::Cell<gpui::Bounds<Pixels>>> }
    impl Render for NaturalHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let bounds = self.bounds.clone();
            div().w(px(360.)).on_children_prepainted(move |children, _, _| bounds.set(children[0]))
                .child(CodeBlock::new(&self.state).w(px(320.)).content_style(StyleRefinement::default().text_size(px(14.)).line_height(px(20.)).p(px(8.))))
        }
    }
    #[gpui::test]
    fn natural_code_block_keeps_content_height_without_a_caller_height(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| NaturalHarness { state: cx.new(|cx| CodeBlockState::new("first\nsecond\nthird", cx)), bounds: Rc::new(std::cell::Cell::new(gpui::Bounds::default())) });
        draw(cx);
        let height = view.read_with(cx, |view, _| view.bounds.get().size.height);
        assert!(height >= px(60.), "Three source lines must have a natural height, got {height:?}");
    }
    #[gpui::test]
    fn long_unwrapped_source_has_a_real_horizontal_scroll_range(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| NaturalHarness {
            state: cx.new(|cx| CodeBlockState::new("a long code line ".repeat(40), cx)),
            bounds: Rc::new(std::cell::Cell::new(gpui::Bounds::default())),
        });
        draw(cx);
        let state = view.read_with(cx, |view, _| view.state.clone());
        assert!(state.read_with(cx, |state, _| state.scroll.max_offset().x) > px(0.), "The actual text width must reach the shared scroll owner");
        cx.update(|window, cx| window.focus(&state.read(cx).focus.clone(), cx)); draw(cx);
        key(cx, "right");
        assert!(state.read_with(cx, |state, _| state.scroll.offset().x) < px(0.));
    }
    fn primary(key: &str) -> String { format!("{}-{key}", if cfg!(target_os = "macos") { "cmd" } else { "ctrl" }) }
    fn state(view: &Entity<Harness>, cx: &VisualTestContext) -> Entity<CodeBlockState> { view.read_with(cx, |view, _| view.state.clone()) }
    #[gpui::test]
    fn source_selection_and_copy_keep_blank_lines_without_gutter_or_diff_markers(cx: &mut TestAppContext) {
        let source = "first\n\n日本🙂\n";
        let (view, cx) = cx.add_window_view(|_, cx| Harness { state: cx.new(|cx| CodeBlockState::new(source, cx)) });
        let state = state(&view, cx); draw(cx);
        let (start, end) = state.read_with(cx, |state, _| {
            let rows = state.geometry.borrow();
            (rows[0].geometry.to_window(gpui::Bounds::new(rows[0].layout.position_for_index(0).unwrap(), gpui::size(px(1.), px(1.)))).unwrap().origin + point(px(0.), px(5.)),
             rows[2].geometry.to_window(gpui::Bounds::new(rows[2].layout.position_for_index(10).unwrap(), gpui::size(px(1.), px(1.)))).unwrap().origin + point(px(0.), px(5.)))
        });
        assert_eq!(state.read_with(cx, |state, _| state.offset(start)), 0, "Start geometry");
        assert_eq!(state.read_with(cx, |state, _| state.offset(end)), 17, "End geometry");
        cx.simulate_mouse_down(start, MouseButton::Left, gpui::Modifiers::default());
        assert!(state.read_with(cx, |state, _| state.selecting), "Document receives pointer down");
        assert_eq!(state.read_with(cx, |state, _| state.offset(end)), 17, "End geometry after focus");
        cx.simulate_mouse_move(end, Some(MouseButton::Left), gpui::Modifiers::default());
        assert_eq!(state.read_with(cx, |state, _| state.selection()), 0..17, "Drag update before release");
        cx.simulate_mouse_up(end, MouseButton::Left, gpui::Modifiers::default()); draw(cx);
        assert_eq!(state.read_with(cx, |state, _| state.selected_text().to_owned()), "first\n\n日本🙂");
        key(cx, &primary("c"));
        cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "first\n\n日本🙂"));
        key(cx, &primary("a")); key(cx, &primary("c"));
        cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), source));
        assert_eq!(state.read_with(cx, |state, _| state.source().to_string()), source);
    }
    #[gpui::test]
    fn copy_feedback_expires_and_unchanged_completed_lines_reuse_text(cx: &mut TestAppContext) {
        let state = cx.new(|cx| CodeBlockState::new("completed source line with enough length for shared storage\ntail", cx));
        state.update(cx, |state, _| state.ensure_row_text());
        let pointer = state.read_with(cx, |state, _| state.line_text[0].as_ptr());
        state.update(cx, |state, cx| state.set_source("completed source line with enough length for shared storage\ntail appended", cx));
        assert_eq!(state.read_with(cx, |state, _| state.line_text[0].as_ptr()), pointer);
        state.update(cx, |state, cx| state.copy_all(cx));
        assert!(state.read_with(cx, |state, _| state.copied()));
        cx.run_until_parked(); cx.executor().advance_clock(Duration::from_secs(3)); cx.run_until_parked();
        assert!(!state.read_with(cx, |state, _| state.copied()));
        assert_eq!(state.read_with(cx, |state, _| state.source().to_string()), "completed source line with enough length for shared storage\ntail appended");
    }
    #[gpui::test]
    fn height_cap_scrolls_by_keyboard_using_the_shared_scroll_area(cx: &mut TestAppContext) {
        let source = (0..40).map(|index| format!("line {index}")).collect::<Vec<_>>().join("\n");
        let (view, cx) = cx.add_window_view(|_, cx| Harness { state: cx.new(|cx| CodeBlockState::new(source, cx)) });
        let state = state(&view, cx); draw(cx);
        cx.update(|window, cx| window.focus(&state.read(cx).focus.clone(), cx)); draw(cx);
        assert!(state.read_with(cx, |state, _| state.scroll.max_offset().y) > px(0.));
        key(cx, "pagedown");
        assert!(state.read_with(cx, |state, _| state.scroll.offset().y) < px(0.));
    }
    #[cfg(feature = "syntax-rust")]
    #[gpui::test]
    fn shared_snapshot_is_explicit_and_rejected_for_a_different_source(cx: &mut TestAppContext) {
        use crate::syntax::{LanguageRegistry, Rope, SyntaxSnapshot};
        use std::sync::atomic::AtomicBool;
        let languages = LanguageRegistry::with_rust().unwrap();
        let snapshot = SyntaxSnapshot::parse(languages.language("rust").unwrap(), Rope::from_str("fn main() {}"), 3, None, None, &AtomicBool::new(false)).unwrap();
        let state = cx.new(|cx| CodeBlockState::new("fn main() {}", cx));
        state.update(cx, |state, cx| state.set_syntax_snapshot(snapshot.clone(), cx).unwrap());
        assert!(state.read_with(cx, |state, _| state.captures.iter().flatten().any(|(_, name)| name == "keyword")));
        state.update(cx, |state, cx| { state.set_source("other", cx); assert!(state.set_syntax_snapshot(snapshot, cx).is_err()); });
        assert!(state.read_with(cx, |state, _| state.captures.is_empty()));
    }
}
