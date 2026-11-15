//! Visible-line editing affordances following GPUI Kit 14359a0. Glyph shaping,
//! line-box placement, clipping and quad painting use existing GPUI APIs.
use gpui::{App, Bounds, Hsla, Pixels, Point, ShapedLine, TextAlign, Window, fill, point, px, size};
use super::{EditorState, element::EditorLayout};

/// Optional presentation colors; unspecified colors derive from the inherited foreground.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EditorAffordanceAppearance {
    pub whitespace: Option<Hsla>,
    pub indent_guide: Option<Hsla>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WhitespaceKind { Space, Tab }
struct WhitespaceMark { origin: Point<Pixels>, kind: WhitespaceKind }

pub(super) struct EditorAffordances {
    space: Option<ShapedLine>,
    tab: Option<ShapedLine>,
    marks: Vec<WhitespaceMark>,
    guides: Vec<Bounds<Pixels>>,
    guide_color: Hsla,
}
impl EditorAffordances {
    #[cfg(test)]
    pub(super) fn counts(&self) -> (usize, usize, usize) {
        (self.marks.iter().filter(|mark| mark.kind == WhitespaceKind::Space).count(),
            self.marks.iter().filter(|mark| mark.kind == WhitespaceKind::Tab).count(), self.guides.len())
    }
    pub(super) fn paint_guides(&self, window: &mut Window) {
        for guide in &self.guides { window.paint_quad(fill(*guide, self.guide_color)); }
    }
    pub(super) fn paint_whitespace(&self, line_height: Pixels, window: &mut Window, cx: &mut App) {
        for mark in &self.marks {
            let glyph = match mark.kind { WhitespaceKind::Space => &self.space, WhitespaceKind::Tab => &self.tab };
            glyph.as_ref().expect("Enabled whitespace markers have a shaped glyph")
                .paint(mark.origin, line_height, TextAlign::Left, None, window, cx)
                .expect("Editor native whitespace indicator must paint");
        }
    }
}

pub(super) fn layout_affordances(state: &EditorState, layout: &EditorLayout, window: &mut Window) -> EditorAffordances {
    let color = state.affordance_appearance.whitespace.unwrap_or(layout.text_style.color.opacity(0.5));
    let shape = |text: &'static str, font_size: Pixels, window: &mut Window| {
        let mut run = layout.text_style.to_run(text.len());
        run.color = color; run.background_color = None; run.underline = None; run.strikethrough = None;
        window.text_system().shape_line(text.into(), font_size, &[run], None)
    };
    let (space, tab) = if state.show_whitespaces {
        (Some(shape("•", layout.font_size / 2., window)), Some(shape("→", layout.font_size, window)))
    } else { (None, None) };
    let mut marks = Vec::new();
    let mut guides = Vec::new();
    let tab_width = state.tab_size.width.get();
    let mut previous_indents = 0;
    let mut previous_buffer_row = None;
    let mut indent_count = 0;
    let measure = " ".repeat(tab_width);
    let indent_width = if state.indent_guides {
        window.text_system().shape_line(measure.clone().into(), layout.font_size,
            &[layout.text_style.to_run(measure.len())], None).width
    } else { px(0.) };
    for row in &layout.rows {
        if state.show_whitespaces {
            let text = state.document.text().slice(row.start..row.start + row.byte_len);
            let mut byte = row.start;
            for character in text.chars() {
                if character == ' ' || character == '\t' {
                    let start = row.x_for_byte(byte);
                    let end = row.x_for_byte(byte + character.len_utf8());
                    let (kind, x) = if character == ' ' {
                        (WhitespaceKind::Space, (start + end) / 2. - space.as_ref().unwrap().width / 2.)
                    } else { (WhitespaceKind::Tab, start) };
                    marks.push(WhitespaceMark { origin: row.origin + point(x, px(0.)), kind });
                }
                byte += character.len_utf8();
            }
        }
        if !state.indent_guides { continue; }
        if previous_buffer_row != Some(row.buffer_row) {
            let start = state.document.line_start(row.buffer_row);
            let end = state.document.line_start(row.buffer_row + 1);
            let text = state.document.text().slice(start..end);
            let empty = text.chars().next().is_none_or(|character| character == '\n');
            indent_count = if empty { previous_indents } else { count_indent(text.chars(), tab_width) };
            previous_indents = indent_count;
            previous_buffer_row = Some(row.buffer_row);
        }
        // Upstream draws one guide segment on the source line's first display
        // row; wrapped continuation indentation is owned by the display map.
        if row.start != state.document.line_start(row.buffer_row) { continue; }
        for column in (0..indent_count).step_by(tab_width) {
            let x = row.origin.x + indent_width * (column as f32 / tab_width as f32);
            if x >= layout.viewport.right() { break; }
            if x + px(1.) <= layout.viewport.left() { continue; }
            guides.push(Bounds::new(point(x, row.origin.y), size(px(1.), layout.line_height)));
        }
    }
    EditorAffordances { space, tab, marks, guides,
        guide_color: state.affordance_appearance.indent_guide.unwrap_or(layout.text_style.color.opacity(0.15)) }
}
fn count_indent(characters: impl Iterator<Item = char>, tab_width: usize) -> usize {
    characters.take_while(|character| matches!(character, ' ' | '\t'))
        .map(|character| if character == '\t' { tab_width } else { 1 }).sum()
}

impl EditorState {
    pub fn show_whitespaces(mut self, show: bool) -> Self { self.show_whitespaces = show; self }
    pub fn set_show_whitespaces(&mut self, show: bool, _: &mut Window, cx: &mut gpui::Context<Self>) {
        if self.show_whitespaces != show { self.show_whitespaces = show; cx.notify(); }
    }
    pub fn indent_guides(mut self, show: bool) -> Self { self.indent_guides = show; self }
    pub fn set_indent_guides(&mut self, show: bool, _: &mut Window, cx: &mut gpui::Context<Self>) {
        if self.indent_guides != show { self.indent_guides = show; cx.notify(); }
    }
    pub fn set_affordance_appearance(&mut self, appearance: EditorAffordanceAppearance, cx: &mut gpui::Context<Self>) {
        if self.affordance_appearance != appearance { self.affordance_appearance = appearance; cx.notify(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indentation_counts_whole_tabs_and_stops_at_non_whitespace() {
        assert_eq!(count_indent("    code".chars(), 4), 4);
        assert_eq!(count_indent(" \tcode".chars(), 4), 5);
        assert_eq!(count_indent("\t\t".chars(), 4), 8);
        assert_eq!(count_indent("code  ".chars(), 4), 0);
    }
}
