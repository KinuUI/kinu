use super::*;
use aho_corasick::AhoCorasick;
use std::{fmt, io::{self, Read}, sync::Arc};

/// A literal search uses ASCII case folding, matching GPUI Kit's native editor.
/// Regular expressions and whole-word matching are not implicit modes.
#[derive(Clone)]
pub struct EditorSearchState {
    open: bool,
    replace_mode: bool,
    query: String,
    replacement: String,
    case_insensitive: bool,
    matches: Rc<Vec<Range<usize>>>,
    current: Option<usize>,
    matcher: Option<Arc<AhoCorasick>>,
    revision: Option<u64>,
    error: Option<EditorSearchError>,
    panel_focus: FocusHandle,
    query_focus: FocusHandle,
    replacement_focus: FocusHandle,
    #[cfg(test)]
    scans: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorSearchError(String);
impl fmt::Display for EditorSearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
impl std::error::Error for EditorSearchError {}

impl EditorSearchState {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            open: false, replace_mode: false, query: String::new(), replacement: String::new(),
            case_insensitive: true, matches: Rc::new(Vec::new()), current: None,
            matcher: None, revision: None, error: None,
            panel_focus: cx.focus_handle(), query_focus: cx.focus_handle(), replacement_focus: cx.focus_handle(),
            #[cfg(test)]
            scans: 0,
        }
    }
    pub fn is_open(&self) -> bool { self.open }
    pub fn replace_mode(&self) -> bool { self.replace_mode }
    pub fn query(&self) -> &str { &self.query }
    pub fn replacement(&self) -> &str { &self.replacement }
    pub fn case_insensitive(&self) -> bool { self.case_insensitive }
    pub fn matches(&self) -> Rc<Vec<Range<usize>>> { self.matches.clone() }
    pub fn current_match_index(&self) -> Option<usize> { self.current }
    pub fn current_match(&self) -> Option<Range<usize>> {
        self.current.and_then(|index| self.matches.get(index)).cloned()
    }
    pub fn error(&self) -> Option<&EditorSearchError> { self.error.as_ref() }
    pub fn label(&self) -> String {
        format!("{}/{}", self.current.map_or(0, |index| index + 1), self.matches.len())
    }
    fn configure(&mut self, query: String, insensitive: bool) -> Result<(), EditorSearchError> {
        if self.query == query && self.case_insensitive == insensitive && self.error.is_none() {
            return Ok(());
        }
        self.query = query;
        self.case_insensitive = insensitive;
        self.revision = None;
        self.matches = Rc::new(Vec::new());
        self.current = None;
        self.error = None;
        self.matcher = if self.query.is_empty() { None } else {
            match AhoCorasick::builder().ascii_case_insensitive(insensitive).build([&self.query]) {
                Ok(matcher) => Some(Arc::new(matcher)),
                Err(error) => {
                    let error = EditorSearchError(format!("Cannot compile literal editor search {:?}: {error}", self.query));
                    self.matcher = None;
                    self.error = Some(error.clone());
                    return Err(error);
                }
            }
        };
        Ok(())
    }
    fn refresh(&mut self, text: &Rope, revision: u64) -> Result<(), EditorSearchError> {
        if self.revision == Some(revision) { return Ok(()); }
        let old_offset = self.current_match().map_or(0, |range| range.start);
        let matches = match self.matcher.as_ref() {
            None => Vec::new(),
            Some(matcher) => {
                #[cfg(test)]
                { self.scans += 1; }
                matcher.stream_find_iter(RopeReader::new(text))
                    .map(|matched| matched.map(|matched| matched.range()))
                    .collect::<io::Result<Vec<_>>>()
                    .map_err(|error| EditorSearchError(format!("Cannot scan editor search {:?} at revision {revision}: {error}", self.query)))?
            }
        };
        self.matches = Rc::new(matches);
        self.revision = Some(revision);
        self.current = self.index_at_or_after(old_offset);
        Ok(())
    }
    fn index_at_or_after(&self, offset: usize) -> Option<usize> {
        if self.matches.is_empty() { None } else {
            let index = self.matches.partition_point(|range| range.end <= offset);
            Some(if index == self.matches.len() { 0 } else { index })
        }
    }
    fn advance(&mut self) -> Option<Range<usize>> {
        if self.matches.is_empty() { return None; }
        self.current = Some(self.current.map_or(0, |index| (index + 1) % self.matches.len()));
        self.current_match()
    }
    fn retreat(&mut self) -> Option<Range<usize>> {
        if self.matches.is_empty() { return None; }
        self.current = Some(self.current.map_or(self.matches.len() - 1, |index| {
            if index == 0 { self.matches.len() - 1 } else { index - 1 }
        }));
        self.current_match()
    }
}

/// Aho-Corasick's existing streaming matcher reads the persistent Rope directly.
/// No document-sized string is created when a query or document revision changes.
struct RopeReader<'a> {
    chunks: ropey::iter::Chunks<'a>,
    remaining: &'a [u8],
}
impl<'a> RopeReader<'a> {
    fn new(text: &'a Rope) -> Self {
        Self { chunks: text.chunks(), remaining: &[] }
    }
}
impl Read for RopeReader<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut copied = 0;
        while copied < buffer.len() {
            if self.remaining.is_empty() {
                let Some(chunk) = self.chunks.next() else { break; };
                self.remaining = chunk.as_bytes();
                continue;
            }
            let count = self.remaining.len().min(buffer.len() - copied);
            buffer[copied..copied + count].copy_from_slice(&self.remaining[..count]);
            self.remaining = &self.remaining[count..];
            copied += count;
        }
        Ok(copied)
    }
}

impl EditorState {
    pub fn search(&self) -> &EditorSearchState { &self.search }
    pub fn set_search_query(&mut self, query: impl Into<String>, case_insensitive: bool, cx: &mut Context<Self>) -> Result<(), EditorSearchError> {
        self.synchronize_binding(cx);
        let revision = self.revision();
        let result = self.search.configure(query.into(), case_insensitive)
            .and_then(|()| self.search.refresh(self.document.text(), revision));
        if let Err(error) = &result { self.search.error = Some(error.clone()); }
        cx.notify();
        result
    }
    pub fn set_search_replacement(&mut self, replacement: impl Into<String>, cx: &mut Context<Self>) {
        self.search.replacement = replacement.into();
        cx.notify();
    }
    pub fn open_search(&mut self, replace_mode: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.document.marked().is_some() { return; }
        self.search.open = true;
        self.search.replace_mode = replace_mode && self.editable();
        let selected = self.selected_bytes();
        let query = if selected.is_empty() { self.search.query.clone() }
            else { self.document.text().slice(selected).to_string() };
        let anchor = self.layout.borrow().as_ref().and_then(|layout| layout.rows.first())
            .map_or(self.document.selection().head, |row| row.start);
        self.update_search_query_from_ui(query, self.search.case_insensitive, cx);
        self.search.current = self.search.index_at_or_after(anchor);
        self.search.query_focus.focus(window, cx);
        cx.notify();
    }
    pub fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.open = false;
        if !self.disabled { self.focus.focus(window, cx); }
        cx.notify();
    }
    pub fn next_search_match(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        self.synchronize_binding(cx);
        if self.disabled || self.document.marked().is_some() { return None; }
        let range = self.search.advance()?;
        self.select_search_range(range.clone(), window, cx);
        Some(range)
    }
    pub fn previous_search_match(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        self.synchronize_binding(cx);
        if self.disabled || self.document.marked().is_some() { return None; }
        let range = self.search.retreat()?;
        self.select_search_range(range.clone(), window, cx);
        Some(range)
    }
    pub fn replace_current_search_match(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.synchronize_binding(cx);
        if !self.editable() || self.document.marked().is_some() { return false; }
        let Some(range) = self.search.current_match() else { return false; };
        let end = range.start + self.search.replacement.len();
        let revision = self.revision();
        self.document.replace(range, &self.search.replacement);
        self.changed(revision, window, cx);
        self.search.current = self.search.index_at_or_after(end);
        if let Some(range) = self.search.current_match() { self.select_search_range(range, window, cx); }
        true
    }
    pub fn replace_all_search_matches(&mut self, window: &mut Window, cx: &mut Context<Self>) -> usize {
        self.synchronize_binding(cx);
        if !self.editable() || self.document.marked().is_some() { return 0; }
        let ranges = self.search.matches.clone();
        if ranges.is_empty() { return 0; }
        let revision = self.revision();
        self.document.replace_ranges(&ranges, &self.search.replacement);
        self.changed(revision, window, cx);
        ranges.len()
    }
    fn select_search_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.document.set_scalar_selection(Selection { anchor: range.start, head: range.end });
        self.preferred_x = None;
        self.selection_changed(window, cx);
    }
    fn update_search_query_from_ui(&mut self, query: String, insensitive: bool, cx: &mut Context<Self>) {
        if let Err(error) = self.set_search_query(query, insensitive, cx) {
            // The panel exposes the actual error; invalid input is not replaced
            // with another query or an unreported empty result.
            self.search.error = Some(error);
        }
    }
    /// Supply only visible search ranges to the shared syntax/decoration run
    /// compositor. The caller owns the two highlight styles and merge order.
    pub(super) fn search_highlights(
        &self,
        visible: Range<usize>,
        matched: gpui::HighlightStyle,
        current: gpui::HighlightStyle,
    ) -> Vec<(Range<usize>, gpui::HighlightStyle)> {
        if !self.search.open || visible.is_empty() { return Vec::new(); }
        let start = self.search.matches.partition_point(|range| range.end <= visible.start);
        self.search.matches.iter().enumerate().skip(start)
            .take_while(|(_, range)| range.start < visible.end)
            .map(|(index, range)| (
                range.start.max(visible.start)..range.end.min(visible.end),
                if self.search.current == Some(index) { current } else { matched },
            )).collect()
    }
    pub(super) fn refresh_search(&mut self) {
        let revision = self.revision();
        if let Err(error) = self.search.refresh(self.document.text(), revision) {
            self.search.error = Some(error);
        }
    }
    pub(super) fn owns_search_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus.is_focused(window) || self.search.panel_focus.contains_focused(window, cx)
    }
    pub(super) fn on_search_action(&mut self, action: &actions::EditorSearchAction, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || !self.owns_search_focus(window, cx) { cx.propagate(); return; }
        if self.document.marked().is_some() { cx.stop_propagation(); return; }
        match action {
            actions::EditorSearchAction::Open => self.open_search(false, window, cx),
            actions::EditorSearchAction::OpenReplace => self.open_search(true, window, cx),
            actions::EditorSearchAction::Next => { self.next_search_match(window, cx); }
            actions::EditorSearchAction::Previous => { self.previous_search_match(window, cx); }
            actions::EditorSearchAction::Close => if self.dismiss_provider_if_open(cx) {} else if self.search.open { self.close_search(window, cx); } else { cx.propagate(); return; },
            actions::EditorSearchAction::Replace => { self.replace_current_search_match(window, cx); }
            actions::EditorSearchAction::ReplaceAll => { self.replace_all_search_matches(window, cx); }
        }
        cx.stop_propagation();
    }
    /// A functional, unstyled panel built with existing native controls. Styled
    /// wrappers can supply presentation without owning search or edit state.
    pub(super) fn search_panel(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if !self.search.open { return None; }
        let style = window.element_context::<EditorPresentation>().and_then(|presentation| presentation.search_style.clone());
        let apply = |part| style.as_ref().map_or_else(StyleRefinement::default, |style| style(part, window, cx));
        let input_style = apply(EditorSearchPart::Input);
        let button_style = apply(EditorSearchPart::Button);
        let panel_style = apply(EditorSearchPart::Panel);
        let mut query = crate::Input::new("editor-search-query", self.search.query.clone()).w(px(120.)).min_w_0().flex_1();
        query.style().refine(&input_style);
        let button = |id: &'static str, label: &'static str| {
            let mut button = crate::Button::new(id).accessibility_label(label).child(label);
            button.style().refine(&button_style);
            button
        };
        let mut panel = div().id("editor-search-panel").key_context("KinuEditorSearch")
            .track_focus(&self.search.panel_focus.clone().tab_stop(false))
            .w_full().flex_shrink_0().flex().flex_col().gap(px(4.))
            .child(div().flex().flex_wrap().items_center().gap(px(4.))
                .child(query
                    .track_focus(&self.search.query_focus).accessibility_label("Find").disabled(self.disabled)
                    .on_change(cx.listener(|state, value: &SharedString, _, cx| {
                        state.update_search_query_from_ui(value.to_string(), state.search.case_insensitive, cx);
                    }))
                    .on_submit(cx.listener(|state, _, window, cx| { state.next_search_match(window, cx); })))
                .child(button("editor-search-case", "Match case").disabled(self.disabled)
                    .pressed(Some(!self.search.case_insensitive))
                    .on_click(cx.listener(|state, _, _, cx| {
                        state.update_search_query_from_ui(state.search.query.clone(), !state.search.case_insensitive, cx);
                    })))
                .child(button("editor-search-previous", "Previous").disabled(self.disabled || self.search.matches.is_empty())
                    .on_click(cx.listener(|state, _, window, cx| { state.previous_search_match(window, cx); })))
                .child(button("editor-search-next", "Next").disabled(self.disabled || self.search.matches.is_empty())
                    .on_click(cx.listener(|state, _, window, cx| { state.next_search_match(window, cx); })))
                .child(self.search.label())
                .child(button("editor-search-close", "Close")
                    .on_click(cx.listener(|state, _, window, cx| state.close_search(window, cx)))));
        panel.style().refine(&panel_style);
        if self.search.replace_mode {
            let mut replacement = crate::Input::new("editor-search-replacement", self.search.replacement.clone()).w(px(120.)).min_w_0().flex_1();
            replacement.style().refine(&input_style);
            panel = panel.child(div().flex().items_center().gap(px(4.))
                .child(replacement
                    .track_focus(&self.search.replacement_focus).accessibility_label("Replace with")
                    .disabled(!self.editable())
                    .on_change(cx.listener(|state, value: &SharedString, _, cx| state.set_search_replacement(value.to_string(), cx)))
                    .on_submit(cx.listener(|state, _, window, cx| { state.replace_current_search_match(window, cx); })))
                .child(button("editor-search-replace", "Replace").disabled(!self.editable() || self.search.matches.is_empty())
                    .on_click(cx.listener(|state, _, window, cx| { state.replace_current_search_match(window, cx); })))
                .child(button("editor-search-replace-all", "Replace all").disabled(!self.editable() || self.search.matches.is_empty())
                    .on_click(cx.listener(|state, _, window, cx| { state.replace_all_search_matches(window, cx); }))));
        }
        if let Some(error) = &self.search.error {
            panel = panel.child(div().id("editor-search-error").role(Role::Alert).child(error.to_string()));
        }
        Some(panel.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn literal_search_matches_kit_ascii_case_folding_and_escapes_nothing(cx: &mut TestAppContext) {
        let mut search = cx.update(EditorSearchState::new);
        let text = Rope::from("foo FOO [a].* É é");
        search.configure("foo".into(), true).unwrap();
        search.refresh(&text, 0).unwrap();
        assert_eq!(&*search.matches(), &[0..3, 4..7]);
        search.configure("foo".into(), false).unwrap();
        search.refresh(&text, 0).unwrap();
        assert_eq!(&*search.matches(), &[0..3]);
        search.configure("[a].*".into(), true).unwrap();
        search.refresh(&text, 0).unwrap();
        assert_eq!(&*search.matches(), &[8..13]);
        search.configure("É".into(), true).unwrap();
        search.refresh(&text, 0).unwrap();
        assert_eq!(&*search.matches(), &[14..16]);
    }

    #[gpui::test]
    fn streaming_search_crosses_rope_chunks_and_reuses_one_revision(cx: &mut TestAppContext) {
        let mut search = cx.update(EditorSearchState::new);
        let query = format!("{}尾", "ab".repeat(2_500));
        let text = Rope::from(format!("pre{query}post").as_str());
        assert!(text.chunks().count() > 1);
        search.configure(query.clone(), false).unwrap();
        search.refresh(&text, 9).unwrap();
        assert_eq!(&*search.matches(), &[3..3 + query.len()]);
        let matches = search.matches();
        search.refresh(&text.clone(), 9).unwrap();
        assert!(Rc::ptr_eq(&matches, &search.matches()));
        assert_eq!(search.scans, 1);
        search.configure(String::new(), false).unwrap();
        search.refresh(&text, 9).unwrap();
        assert_eq!(search.label(), "0/0");
        assert_eq!(search.advance(), None);
        assert_eq!(search.retreat(), None);
    }
}
