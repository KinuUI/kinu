use std::{ops::Range, rc::Rc, cell::RefCell};
use gpui::{
    App, AvailableSpace, Bounds, ContentMask, Element, ElementId, ElementInputHandler,
    Entity, Font, Hitbox, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId,
    Pixels, Point, ShapedLine, Size, Style, TextAlign, TextRun, TextStyle,
    TextTransform, UnderlineStyle, Window, fill, point, px, size,
};
use super::{EditorAppearance, EditorState};
use super::display::DisplayRow;
use crate::input::TextGeometry;

#[derive(Clone)]
pub(super) struct EditorRow {
    pub(super) row: usize,
    pub(super) buffer_row: usize,
    pub(super) number: Option<ShapedLine>,
    pub(super) start: usize,
    pub(super) byte_len: usize,
    pub(super) line: ShapedLine,
    pub(super) origin: Point<Pixels>,
    fragments: Vec<EditorFragment>,
}

#[derive(Clone)]
struct EditorFragment {
    start: usize,
    len: usize,
    x: Pixels,
    width: Pixels,
    line: Option<ShapedLine>,
    tab: Option<(std::sync::Arc<gpui::LineLayout>, gpui::DecorationRun)>,
}
impl EditorRow {
    pub(super) fn x_for_byte(&self, byte: usize) -> Pixels {
        let byte = byte.clamp(self.start, self.start + self.byte_len);
        if self.fragments.is_empty() { return self.line.x_for_index(byte - self.start); }
        for fragment in &self.fragments {
            if byte <= fragment.start + fragment.len {
                return fragment.x + fragment.line.as_ref().map_or_else(
                    || if byte == fragment.start { px(0.) } else { fragment.width },
                    |line| line.x_for_index(byte.saturating_sub(fragment.start)));
            }
        }
        self.width()
    }
    pub(super) fn byte_for_x(&self, x: Pixels) -> usize {
        if self.fragments.is_empty() { return self.start + self.line.closest_index_for_x(x).min(self.byte_len); }
        for fragment in &self.fragments {
            if x <= fragment.x + fragment.width {
                return fragment.start + fragment.line.as_ref().map_or_else(
                    || usize::from(x > fragment.x + fragment.width / 2.),
                    |line| line.closest_index_for_x(x - fragment.x).min(fragment.len));
            }
        }
        self.start + self.byte_len
    }
    pub(super) fn width(&self) -> Pixels {
        self.fragments.last().map_or(self.line.width, |fragment| fragment.x + fragment.width)
    }
    fn paint_background(&self, line_height: Pixels, window: &mut Window, cx: &mut App) {
        if self.fragments.is_empty() {
            self.line.paint_background(self.origin, line_height, TextAlign::Left, None, window, cx)
                .expect("Editor native text background");
        } else {
            for fragment in &self.fragments {
                let origin = self.origin + point(fragment.x, px(0.));
                if let Some(line) = &fragment.line {
                    line.paint_background(origin, line_height, TextAlign::Left, None, window, cx)
                        .expect("Editor native fragment background");
                } else if let Some((layout, decoration)) = &fragment.tab {
                    layout.paint_background(origin, line_height, TextAlign::Left, None,
                        std::slice::from_ref(decoration), window, cx).expect("Editor native tab background");
                }
            }
        }
    }
    fn paint(&self, line_height: Pixels, window: &mut Window, cx: &mut App) {
        if self.fragments.is_empty() {
            self.line.paint(self.origin, line_height, TextAlign::Left, None, window, cx).expect("Editor visible native text must paint");
        } else {
            for fragment in &self.fragments {
                let origin = self.origin + point(fragment.x, px(0.));
                if let Some(line) = &fragment.line {
                    line.paint(origin, line_height, TextAlign::Left, None, window, cx)
                        .expect("Editor visible native text fragment must paint");
                } else if let Some((layout, decoration)) = &fragment.tab {
                    layout.paint(origin, line_height, TextAlign::Left, None,
                        std::slice::from_ref(decoration), window, cx).expect("Editor native tab decoration");
                }
            }
        }
    }
}

/// Shape a single requested display row. The same native geometry drives every input path.
pub(super) fn shape_display_row(state: &EditorState, descriptor: &DisplayRow, display_row: usize,
    origin: Point<Pixels>, style: &TextStyle, font_size: Pixels, window: &mut Window) -> EditorRow {
    let source_range = descriptor.range.bytes.clone();
    let buffer_start = state.document.line_start(descriptor.buffer_row) + source_range.start;
    let text = state.document.text().slice(buffer_start..buffer_start + source_range.len()).to_string();
    let tabs = descriptor.tabs.iter().map(|tab| super::display::TabStop {
        byte: tab.byte - source_range.start, width: tab.width,
    }).collect::<Vec<_>>();
    let range = 0..text.len();
    let start = buffer_start;
    let marked = state.document.marked();
    let highlights = row_highlights(state, style, start..start + range.len());
    let runs = text_runs(style, start, range.len(), marked.as_ref(), &highlights);
    let has_tabs = tabs.iter().any(|tab| range.contains(&tab.byte));
    let line = if has_tabs { window.text_system().shape_line("".into(), font_size, &[style.to_run(0)], None) }
        else { window.text_system().shape_line(text[range.clone()].to_owned().into(), font_size, &runs, None) };
    let mut fragments = Vec::new();
    let mut cursor = range.start;
    let mut x = px(0.);
    let tabs = tabs.iter().filter(|tab| range.contains(&tab.byte)).collect::<Vec<_>>();
    if !tabs.is_empty() {
        for tab in tabs {
            if cursor < tab.byte {
                let runs = text_runs(style, buffer_start + cursor, tab.byte - cursor, marked.as_ref(), &highlights);
                let line = window.text_system().shape_line(text[cursor..tab.byte].to_owned().into(), font_size, &runs, None);
                fragments.push(EditorFragment { start: buffer_start + cursor, len: tab.byte - cursor, x, width: line.width, line: Some(line.clone()), tab: None });
                x += line.width;
            }
            let runs = text_runs(style, buffer_start + tab.byte, 1, marked.as_ref(), &highlights);
            let tab_line = window.text_system().shape_line(" ".into(), font_size, &runs, None);
            // A tab is an editor-owned fixed-width whitespace fragment. The native
            // layout painter retains font metrics and decoration placement.
            let layout = std::sync::Arc::new(gpui::LineLayout {
                font_size: tab_line.font_size, width: tab.width,
                ascent: tab_line.ascent, descent: tab_line.descent,
                runs: tab_line.runs.clone(), len: 1,
            });
            let run = &runs[0];
            let decoration = gpui::DecorationRun { len: 1, color: run.color,
                background_color: run.background_color, underline: run.underline,
                strikethrough: run.strikethrough };
            fragments.push(EditorFragment { start: buffer_start + tab.byte, len: 1, x,
                width: tab.width, line: None, tab: Some((layout, decoration)) });
            x += tab.width; cursor = tab.byte + 1;
        }
        if cursor < range.end {
            let runs = text_runs(style, buffer_start + cursor, range.end - cursor, marked.as_ref(), &highlights);
            let line = window.text_system().shape_line(text[cursor..range.end].to_owned().into(), font_size, &runs, None);
            fragments.push(EditorFragment { start: buffer_start + cursor, len: range.end - cursor, x, width: line.width, line: Some(line), tab: None });
        }
    }
    EditorRow { row: display_row, buffer_row: descriptor.buffer_row, number: None, start,
        byte_len: range.len(), line, origin: origin + point(descriptor.range.indent, px(0.)), fragments }
}

// Keep a trailing gap between source numbers and the text, matching the native editor reference.
const LINE_NUMBER_RIGHT_MARGIN: Pixels = px(10.);
const FOLD_ICON_HITBOX_WIDTH: Pixels = px(18.);
const FOLD_ICON_WIDTH: Pixels = px(14.);

#[derive(Clone, PartialEq)]
struct FontMetricsKey {
    font: Font,
    font_size: Pixels,
    letter_spacing: Pixels,
    text_transform: TextTransform,
}
impl FontMetricsKey {
    fn new(style: &TextStyle, font_size: Pixels) -> Self {
        Self { font: style.font(), font_size, letter_spacing: style.letter_spacing,
            text_transform: style.text_transform }
    }
}
#[derive(Clone)]
pub(super) struct WidthMeasure {
    revision: u64,
    tab_width: usize,
    soft_wrap: bool,
    metrics: FontMetricsKey,
    pub(super) width: Pixels,
}
impl WidthMeasure {
    fn matches(&self, revision: u64, metrics: &FontMetricsKey, tab_width: usize, soft_wrap: bool) -> bool {
        self.revision == revision && self.metrics == *metrics && self.tab_width == tab_width && self.soft_wrap == soft_wrap
    }
}
#[derive(Clone)]
struct GutterMeasure {
    columns: usize,
    metrics: FontMetricsKey,
    width: Pixels,
}

#[derive(Clone)]
pub(super) struct EditorLayout {
    pub(super) viewport: Bounds<Pixels>,
    pub(super) affinity: sum_tree::Bias,
    pub(super) geometry: TextGeometry,
    pub(super) origin: Point<Pixels>,
    pub(super) line_height: Pixels,
    pub(super) text_style: TextStyle,
    pub(super) font_size: Pixels,
    pub(super) rows: Vec<EditorRow>,
    pub(super) content_size: Size<Pixels>,
    pub(super) width_measure: WidthMeasure,
    pub(super) gutter_bounds: Bounds<Pixels>,
    gutter_measure: Option<GutterMeasure>,
}
impl EditorLayout {
    pub(super) fn byte_offset_for_position(&self, position: Point<Pixels>) -> Option<usize> {
        let position = self.geometry.to_element(position)?;
        let first = self.rows.first()?;
        let last = self.rows.last()?;
        let row = (((position.y - self.origin.y) / self.line_height).floor().max(0.) as usize)
            .clamp(first.row, last.row);
        let row = self.rows.iter().find(|candidate| candidate.row == row)?;
        if self.gutter_bounds.contains(&position) { return Some(row.start); }
        Some(row.byte_for_x(position.x - row.origin.x))
    }

    /// Native candidate windows use the first intersecting line for a multiline range.
    pub(super) fn bounds_for_byte_range(&self, range: Range<usize>) -> Option<Bounds<Pixels>> {
        let matches = self.rows.iter().filter(|row| range.start >= row.start && range.start <= row.start + row.byte_len);
        let row = if range.is_empty() && self.affinity == sum_tree::Bias::Left { matches.into_iter().next()? } else { matches.into_iter().last()? };
        let start = range.start - row.start;
        let end = range.end.saturating_sub(row.start).min(row.byte_len).max(start);
        let left = row.x_for_byte(row.start + start);
        let right = row.x_for_byte(row.start + end);
        self.geometry.to_window(Bounds::new(row.origin + point(left, px(0.)), size((right - left).max(px(1.)), self.line_height)))
    }
}

pub(super) struct NativeTextElement {
    state: Entity<EditorState>,
    appearance: EditorAppearance,
    width_measure: Option<WidthMeasure>,
    gutter_measure: Option<GutterMeasure>,
}
impl NativeTextElement {
    pub(super) fn new(state: Entity<EditorState>, appearance: EditorAppearance) -> Self {
        Self { state, appearance, width_measure: None, gutter_measure: None }
    }
}
impl IntoElement for NativeTextElement {
    type Element = Self;
    fn into_element(self) -> Self { self }
}

pub(super) struct EditorPrepaint {
    hitbox: Hitbox,
    fold_icons: Vec<gpui::AnyElement>,
    affordances: super::affordances::EditorAffordances,
    layout: EditorLayout,
    geometry: Rc<RefCell<Option<EditorLayout>>>,
    selections: Vec<Bounds<Pixels>>,
    caret: Option<Bounds<Pixels>>,
    selection_color: Hsla,
    caret_color: Hsla,
}

impl Element for NativeTextElement {
    type RequestLayoutState = ();
    type PrepaintState = EditorPrepaint;
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> { None }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let text_style = window.text_style();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
        let line_height = window.line_height();
        assert!(line_height > px(0.), "Editor requires a positive inherited line height");
        let state = self.state.read(cx);
        let revision = state.document.revision();
        let metrics = FontMetricsKey::new(&text_style, font_size);
        let cached = state.layout.borrow().as_ref().map(|layout| layout.width_measure.clone());
        let measured = cached.filter(|cached| cached.matches(revision, &metrics, state.tab_size.width.get(), state.soft_wrap)).unwrap_or_else(|| {
            if state.soft_wrap {
                return WidthMeasure { revision, tab_width: state.tab_size.width.get(), soft_wrap: true,
                    metrics: metrics.clone(), width: px(1.) };
            }
            let text = state.document.line_text(state.document.longest_row());
            let descriptor = DisplayRow { buffer_row: state.document.longest_row(), local_row: 0,
                range: super::display::RowRange { bytes: 0..text.len(), indent: px(0.) },
                tabs: super::display::tabs_for_text(&text, state.tab_size.width.get(), &text_style, font_size, cx), folded: false };
            let row = shape_display_row(state, &descriptor, 0, point(px(0.), px(0.)), &text_style, font_size, window);
            WidthMeasure { revision, tab_width: state.tab_size.width.get(), soft_wrap: false, metrics: metrics.clone(), width: row.width() + px(1.) }
        });
        let gutter = if state.line_number {
            // A leading spare column keeps the widest line number away from the left edge.
            let columns = state.document.line_count().max(1).ilog10() as usize + 2;
            let cached = state.layout.borrow().as_ref().and_then(|layout| layout.gutter_measure.clone());
            Some(cached.filter(|cached| cached.columns == columns && cached.metrics == metrics).unwrap_or_else(|| {
                let sample = "+".repeat(columns);
                let width = window.text_system().shape_line(sample.clone().into(), font_size,
                    &[text_style.to_run(sample.len())], None).width + LINE_NUMBER_RIGHT_MARGIN;
                GutterMeasure { columns, metrics, width }
            }))
        } else { None };
        let gutter_width = gutter.as_ref().map_or(px(0.), |measure| measure.width)
            + if state.folding { FOLD_ICON_HITBOX_WIDTH } else { px(0.) };
        let natural_width = (measured.width + gutter_width).ceil();
        self.gutter_measure = gutter;
        let trailing_rows = state.scroll_beyond_last_line;
        let soft_wrap = state.soft_wrap;
        self.width_measure = Some(measured);
        let state = self.state.clone();
        let mut layout_style = Style::default();
        layout_style.flex_shrink = 0.;
        if !soft_wrap { layout_style.min_size.width = natural_width.ceil().into(); }
        let layout = window.request_measured_layout(layout_style, move |known, available, window, cx| {
            let constrained_width = known.width.or_else(|| match available.width {
                AvailableSpace::Definite(width) => Some(width), _ => None,
            });
            let width = constrained_width.unwrap_or(natural_width)
                .max(if soft_wrap { gutter_width + px(1.) } else { natural_width });
            let state = state.read(cx);
            let viewport_height = known.height.or_else(|| match available.height { AvailableSpace::Definite(height) => Some(height), _ => None })
                .unwrap_or_else(|| window.viewport_size().height);
            let trailing = super::empty_bottom_height(trailing_rows, viewport_height, line_height);
            if soft_wrap && constrained_width.is_none() {
                // Intrinsic queries have no wrapping width. They must not replace
                // the live projection with a one-pixel provisional layout.
                let display = state.display.borrow();
                let rows = if display.revision() == Some(state.document.revision()) {
                    display.row_count()
                } else { state.document.line_count() };
                return size(width, line_height * rows + trailing);
            }
            let mut display = state.display.borrow_mut();
            display.prepare(&state.document, &text_style, font_size,
                soft_wrap.then_some((width - gutter_width).max(px(1.))), state.tab_size.width.get(), cx);
            size(width, line_height * display.row_count() + trailing)
        });
        (layout, ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> EditorPrepaint {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = window.line_height();
        let state = self.state.read(cx);
        // The scroll port owns vertical visibility; the document body constrains width.
        // Content bounds already include the parent's scroll offset.
        let scroll_viewport = state.scroll.bounds();
        let body_viewport = Bounds::from_corners(
            point(bounds.left(), scroll_viewport.top()),
            point(bounds.right(), scroll_viewport.bottom()),
        );
        let complete_viewport = body_viewport.intersect(&scroll_viewport).intersect(&window.content_mask().bounds);
        let gutter_width = self.gutter_measure.as_ref().map_or(px(0.), |measure| measure.width)
            + if state.folding { FOLD_ICON_HITBOX_WIDTH } else { px(0.) };
        let gutter_left = bounds.left() - state.scroll.offset().x;
        let gutter_bounds = Bounds::new(point(gutter_left, complete_viewport.top()),
            size(gutter_width, complete_viewport.size.height)).intersect(&complete_viewport);
        let text_left = (gutter_left + gutter_width).max(complete_viewport.left()).min(complete_viewport.right());
        let viewport = Bounds::from_corners(point(text_left, complete_viewport.top()), complete_viewport.bottom_right());
        let text_origin = bounds.origin + point(gutter_width, px(0.));
        let display = state.display.borrow();
        let count = display.row_count();
        let first = (((viewport.top() - bounds.top()) / line_height).floor().max(0.) as usize).min(count);
        let end = (((viewport.bottom() - bounds.top()) / line_height).ceil().max(0.) as usize).min(count);
        #[cfg(feature = "syntax")]
        if let (Some(first_row), Some(last_row)) = (display.row(first), display.row(end.saturating_sub(1))) {
            let range = state.document.line_start(first_row.buffer_row) + first_row.range.bytes.start
                ..state.document.line_start(last_row.buffer_row) + last_row.range.bytes.end;
            let _ = state.syntax.captures(state.revision(), range);
        }
        let marked = state.document.marked();
        let selection = state.document.selection();
        let selected = selection.anchor.min(selection.head)..selection.anchor.max(selection.head);
        let focused = state.focus.is_focused(window) && !state.disabled;
        let mut rows = Vec::with_capacity(end.saturating_sub(first));
        let mut selections = Vec::new();
        let mut caret = None;
        if !complete_viewport.is_empty() {
            for row in first..end {
                let descriptor = display.row(row).expect("Editor visible display row must exist");
                let mut shaped = shape_display_row(state, &descriptor, row,
                    text_origin + point(px(0.), line_height * row), &style, font_size, window);
                let start = shaped.start;
                let byte_len = shaped.byte_len;
                let continues = state.document.line_start(descriptor.buffer_row) + descriptor.range.bytes.end < state.document.text().len()
                    || descriptor.buffer_row + 1 < state.document.line_count();
                if focused && !selected.is_empty() && selected.end > start && selected.start < start + byte_len + usize::from(continues) {
                    let left = shaped.x_for_byte(selected.start.max(start));
                    let right = if selected.end > start + byte_len { shaped.width().max(viewport.right() - shaped.origin.x) }
                        else { shaped.x_for_byte(selected.end) };
                    selections.push(Bounds::new(shaped.origin + point(left, px(0.)), size((right - left).max(px(1.)), line_height)));
                }
                let head = marked.as_ref().filter(|range| !range.is_empty()).map_or(selection.head, |range| range.end);
                if focused && state.caret_visible && (selected.is_empty() || marked.is_some())
                    && display.display_row_for_offset_with_bias(head, state.affinity) == row {
                    caret = Some(Bounds::new(shaped.origin + point(shaped.x_for_byte(head), px(0.)), size(px(1.), line_height)));
                }
                if descriptor.local_row == 0 {
                    shaped.number = self.gutter_measure.as_ref().map(|gutter| {
                        let text = format!("{:>width$}", descriptor.buffer_row + 1, width = gutter.columns);
                        let mut run = style.to_run(text.len());
                        if state.row_for_offset(selection.head) != descriptor.buffer_row { run.color = run.color.opacity(0.5); }
                        window.text_system().shape_line(text.into(), font_size, &[run], None)
                    });
                }
                rows.push(shaped);
            }
        }
        let layout = EditorLayout { affinity: state.affinity, viewport, geometry: TextGeometry { element: bounds, visual: window.element_to_window(bounds) }, origin: text_origin, line_height, text_style: style.clone(), font_size, rows, content_size: size((bounds.size.width - gutter_width).max(px(0.)), bounds.size.height),
                width_measure: self.width_measure.clone().expect("Editor layout measurement must precede prepaint"),
                gutter_bounds, gutter_measure: self.gutter_measure.clone() };
        let affordances = super::affordances::layout_affordances(&state, &layout, window);
        let mut prepaint = EditorPrepaint {
            fold_icons: Vec::new(),
            hitbox: window.insert_hitbox(complete_viewport, HitboxBehavior::Normal),
            layout,
            affordances,
            geometry: state.layout.clone(), selections, caret,
            selection_color: self.appearance.selection.unwrap_or_else(|| style.color.opacity(0.25)),
            caret_color: self.appearance.caret.unwrap_or(style.color),
        };
        let folding = state.folding;
        let show = state.hovered || focused;
        let candidates = display.candidates().to_vec();
        let folded = display.folded_ranges().to_vec();
        drop(display);
        let renderer = window.element_context::<super::EditorPresentation>().and_then(|presentation| presentation.fold_indicator.clone());
        if let Some(render) = renderer.filter(|_| folding) {
            use gpui::{ParentElement as _, InteractiveElement as _, Styled as _};
            for row in &prepaint.layout.rows {
                if row.number.is_none() && row.start != self.state.read(cx).document.line_start(row.buffer_row) { continue; }
                if !candidates.iter().any(|range| range.start_line == row.buffer_row) { continue; }
                let collapsed = folded.iter().any(|range| range.start_line == row.buffer_row);
                if !show && !collapsed { continue; }
                let buffer_row = row.buffer_row;
                let state = self.state.clone();
                let mut icon = gpui::div().id(("editor-fold", buffer_row)).size(FOLD_ICON_WIDTH)
                    .child(render(super::EditorFoldIndicatorState { source_row: buffer_row, folded: collapsed }, window, cx))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        state.update(cx, |state, cx| state.toggle_fold(buffer_row, window, cx));
                        cx.stop_propagation();
                    }).into_any_element();
                let origin = point(gutter_bounds.right() - FOLD_ICON_HITBOX_WIDTH + (FOLD_ICON_HITBOX_WIDTH - FOLD_ICON_WIDTH) / 2.,
                    row.origin.y + (line_height - FOLD_ICON_WIDTH) / 2.);
                icon.prepaint_as_root(origin, size(FOLD_ICON_WIDTH, FOLD_ICON_WIDTH).into(), window, cx);
                prepaint.fold_icons.push(icon);
            }
        }
        prepaint
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), prepaint: &mut EditorPrepaint, window: &mut Window, cx: &mut App) {
        *prepaint.geometry.borrow_mut() = Some(prepaint.layout.clone());
        self.state.update(cx, |state, cx| state.schedule_drag_scroll(window, cx));
        if self.state.read(cx).reveal_caret {
            let state = self.state.clone();
            window.defer(cx, move |window, cx| {
                state.update(cx, |state, cx| state.reveal_if_requested(window, cx));
            });
        }
        let focus = self.state.read(cx).focus.clone();
        let disabled = self.state.read(cx).disabled;
        if !disabled {
            if let Some(visual) = prepaint.layout.geometry.to_window(prepaint.layout.viewport) {
                window.handle_input(&focus, ElementInputHandler::new(visual, self.state.clone()), cx);
            }
        }
        window.with_content_mask(Some(ContentMask { bounds: prepaint.layout.viewport }), |window| {
            for row in &prepaint.layout.rows { row.paint_background(prepaint.layout.line_height, window, cx); }
            prepaint.affordances.paint_guides(window);
            for selection in &prepaint.selections { window.paint_quad(fill(*selection, prepaint.selection_color)); }
            for row in &prepaint.layout.rows {
                row.paint(prepaint.layout.line_height, window, cx);
            }
            prepaint.affordances.paint_whitespace(prepaint.layout.line_height, window, cx);
            if let Some(caret) = prepaint.caret { window.paint_quad(fill(caret, prepaint.caret_color)); }
        });
        // Separate clips keep the fixed gutter clear without inventing an opaque background.
        window.with_content_mask(Some(ContentMask { bounds: prepaint.layout.gutter_bounds }), |window| {
            for row in &prepaint.layout.rows {
                if let Some(number) = &row.number {
                    let x = prepaint.layout.gutter_bounds.right() - if self.state.read(cx).folding { FOLD_ICON_HITBOX_WIDTH } else { px(0.) }
                        - LINE_NUMBER_RIGHT_MARGIN - number.width;
                    number.paint(point(x, row.origin.y), prepaint.layout.line_height,
                        TextAlign::Left, None, window, cx).expect("Editor visible source line number must paint");
                }
            }
        });
        if !disabled {
            window.set_cursor_style(gpui::CursorStyle::IBeam, &prepaint.hitbox);
            let hitbox = prepaint.hitbox.clone();
            let state = self.state.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if !phase.bubble() || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
                    return;
                }
                state.update(cx, |state, cx| state.pointer_down(event, window, cx));
                cx.stop_propagation();
            });
            let state = self.state.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.capture() { return; }
                let selecting = state.read(cx).selecting;
                state.update(cx, |state, cx| {
                    if selecting { state.pointer_drag(event, window, cx); }
                    else {
                        state.pointer_diagnostic_hover(event.position, window, cx);
                        state.provider_pointer_move(event, window, cx);
                    }
                });
                if selecting { cx.stop_propagation(); }
            });
            let state = self.state.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if !phase.capture() || event.button != MouseButton::Left || !state.read(cx).selecting { return; }
                state.update(cx, |state, cx| state.pointer_up(event, window, cx));
                cx.stop_propagation();
            });
        }
        // Native child controls take precedence over the document's pointer handlers.
        for icon in &mut prepaint.fold_icons { icon.paint(window, cx); }
    }
}

// The standard GPUI TextStyle/HighlightStyle composition also owns overlapping
// syntax, find results, diagnostics and decorations. IME marking is applied last.
fn text_runs(style: &TextStyle, start: usize, len: usize, marked: Option<&Range<usize>>,
    highlights: &[(Range<usize>, gpui::HighlightStyle)],
) -> Vec<TextRun> {
    let end = start + len;
    let mut boundaries = vec![start, end];
    for range in highlights.iter().map(|(range, _)| range).chain(marked) {
        if range.start < end && range.end > start {
            boundaries.push(range.start.max(start)); boundaries.push(range.end.min(end));
        }
    }
    boundaries.sort_unstable(); boundaries.dedup();
    let mut runs = Vec::with_capacity(boundaries.len().saturating_sub(1));
    for pair in boundaries.windows(2) {
        let range = pair[0]..pair[1];
        let mut text_style = style.clone();
        for (highlight_range, highlight) in highlights {
            if highlight_range.start <= range.start && highlight_range.end >= range.end {
                text_style = text_style.highlight(*highlight);
            }
        }
        let mut run = text_style.to_run(range.len());
        if marked.is_some_and(|marked| marked.start <= range.start && marked.end >= range.end) {
            run.underline = Some(UnderlineStyle { thickness: px(1.), color: Some(style.color), wavy: false });
        }
        runs.push(run);
    }
    if runs.is_empty() { runs.push(style.to_run(0)); }
    runs
}

fn row_highlights(state: &EditorState, style: &TextStyle, range: Range<usize>) -> Vec<(Range<usize>, gpui::HighlightStyle)> {
    let mut highlights = Vec::new();
    #[cfg(feature = "syntax")]
    for capture in state.syntax.captures(state.revision(), range.clone()).iter() {
        if capture.range.start >= range.end || capture.range.end <= range.start {
            continue;
        }
        highlights.push((capture.range.clone(), state.syntax_style(&capture.name)));
    }
    highlights.extend(state.semantic_styles(&range, |name| Some(state.syntax_style(name))));
    let matched = gpui::HighlightStyle { background_color: Some(style.color.opacity(0.12)), ..Default::default() };
    let current = gpui::HighlightStyle { background_color: Some(style.color.opacity(0.25)), ..Default::default() };
    highlights.extend(state.decoration_styles(&range));
    highlights.extend(state.diagnostic_styles(&range));
    highlights.extend(state.search_highlights(range.clone(), matched, current));
    for token in state.document_colors_for_range(&range) {
        let color = gpui::Hsla::from(gpui::Rgba { r: token.color.red, g: token.color.green, b: token.color.blue, a: token.color.alpha });
        highlights.push((token.range.clone(), gpui::HighlightStyle {
            color: Some(if color.l >= 0.5 { gpui::black() } else { gpui::white() }),
            background_color: Some(color), ..Default::default()
        }));
    }
    highlights
}

#[cfg(all(test,feature="syntax-rust"))]
mod row_capture_tests {
    use super::*;
    #[gpui::test]
    fn cached_viewport_captures_do_not_escape_the_row_being_shaped(cx:&mut gpui::TestAppContext) {
        let text="let first = 1;\nlet second = 2;\nlet third = 3;\n";
        let (state,cx)=cx.add_window_view(|window,cx|EditorState::new(text,window,cx));
        let registry=std::sync::Arc::new(crate::syntax::LanguageRegistry::with_builtins().unwrap());
        state.update(cx,|state,cx|state.set_language_with_registry(registry,"rust",cx).unwrap());
        cx.run_until_parked();
        state.update(cx,|state,_| {
            assert_eq!(state.syntax_revision(),Some(state.revision()));
            state.syntax.captures(state.revision(),0..text.len());
            let first=0..text.find('\n').unwrap();
            let highlights=row_highlights(state,&gpui::TextStyle::default(),first.clone());
            assert!(!highlights.is_empty());
            assert!(highlights.iter().all(|(range,_)|range.start<first.end&&range.end>first.start),"Unrelated viewport captures must not be cloned or styled for this row: {highlights:?}");
        });
    }
    #[gpui::test]
    fn cached_multiline_capture_still_highlights_an_intersecting_utf8_row(cx:&mut gpui::TestAppContext) {
        let text="/* first\n日本語\nlast */\nlet after = 1;\n";
        let (state,cx)=cx.add_window_view(|window,cx|EditorState::new(text,window,cx));
        let registry=std::sync::Arc::new(crate::syntax::LanguageRegistry::with_builtins().unwrap());
        state.update(cx,|state,cx|state.set_language_with_registry(registry,"rust",cx).unwrap());
        cx.run_until_parked();
        state.update(cx,|state,_| {
            assert_eq!(state.syntax_revision(),Some(state.revision()));
            state.syntax.captures(state.revision(),0..text.len());
            let start=text.find("日本語").unwrap();let range=start..start+"日本語".len();
            let highlights=row_highlights(state,&gpui::TextStyle::default(),range.clone());
            assert!(highlights.iter().any(|(capture,_)|capture.start<range.start&&capture.end>range.end),"The spanning comment must retain its full source range: {highlights:?}");
            assert!(highlights.iter().all(|(capture,_)|capture.start<range.end&&capture.end>range.start));
        });
    }
}
