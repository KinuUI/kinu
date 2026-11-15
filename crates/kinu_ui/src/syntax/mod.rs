//! Theme-independent, incremental syntax analysis shared by editable and read-only views.
//! Parsing consumes persistent Rope snapshots; capture queries are restricted to requested bytes.

mod injections;
mod languages;

use std::{collections::BTreeMap, fmt, ops::{ControlFlow, Range}, sync::{Arc, atomic::{AtomicBool, Ordering}}};
pub use ropey::Rope;
use tree_sitter::{InputEdit, Language, Node, Parser, Point, Query, QueryCursor, StreamingIterator, TextProvider, Tree};

#[derive(Debug)]
pub enum SyntaxError {
    Language(tree_sitter::LanguageError),
    Query(tree_sitter::QueryError),
    UnknownLanguage(String),
    Cancelled,
    IncludedRanges { language: String, ranges: Vec<Range<usize>>, error: tree_sitter::IncludedRangesError },
    InjectionCycle { language: String, ranges: Vec<Range<usize>> },
}
impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Language(error) => write!(f, "Syntax grammar rejected: {error}"),
            Self::Query(error) => write!(f, "Syntax query rejected: {error}"),
            Self::UnknownLanguage(name) => write!(f, "Syntax language is not registered: {name}"),
            Self::Cancelled => write!(f, "Syntax parse was cancelled"),
            Self::IncludedRanges { language, ranges, error } => write!(f, "Syntax injection ranges rejected for {language}, ranges={ranges:?}: {error:?}"),
            Self::InjectionCycle { language, ranges } => write!(f, "Syntax injection cycle for {language}, ranges={ranges:?}"),
        }
    }
}
impl std::error::Error for SyntaxError {}

/// A compiled grammar and semantic query. Colors are deliberately absent.
pub struct SyntaxLanguage {
    name: Arc<str>,
    grammar: Language,
    highlights: Query,
    injections: Option<Query>,
    // Retained and validated like GPUI Kit; no extra local-resolution policy.
    _locals: Option<Query>,
}
impl SyntaxLanguage {
    pub fn new(name: &str, grammar: Language, highlights: &str) -> Result<Self, SyntaxError> {
        Self::with_queries(name, grammar, highlights, "", "")
    }
    /// Compiles semantic, injection and lexical-scope queries independently of colors.
    pub fn with_queries(name: &str, grammar: Language, highlights: &str, injections: &str, locals: &str) -> Result<Self, SyntaxError> {
        let highlights = Query::new(&grammar, highlights).map_err(SyntaxError::Query)?;
        let injections = if injections.is_empty() { None } else { Some(Query::new(&grammar, injections).map_err(SyntaxError::Query)?) };
        let locals = if locals.is_empty() { None } else { Some(Query::new(&grammar, locals).map_err(SyntaxError::Query)?) };
        Ok(Self { name: name.into(), grammar, highlights, injections, _locals: locals })
    }
    pub fn name(&self) -> &str { &self.name }
}

/// Languages and aliases belong to the application, without process-global mutation.
#[derive(Clone, Default)]
pub struct LanguageRegistry { languages: BTreeMap<String, Arc<SyntaxLanguage>> }
impl LanguageRegistry {
    pub fn register(&mut self, language: SyntaxLanguage, aliases: &[&str]) {
        let language = Arc::new(language);
        self.languages.insert(language.name.to_lowercase(), language.clone());
        for alias in aliases { self.languages.insert(alias.to_lowercase(), language.clone()); }
    }
    pub fn language(&self, name: &str) -> Result<Arc<SyntaxLanguage>, SyntaxError> {
        self.languages.get(&name.to_lowercase()).cloned()
            .ok_or_else(|| SyntaxError::UnknownLanguage(name.into()))
    }
    #[cfg(feature = "syntax-rust")]
    pub fn with_rust() -> Result<Self, SyntaxError> {
        let mut registry = Self::default();
        registry.register(SyntaxLanguage::with_queries("rust", tree_sitter_rust::LANGUAGE.into(), include_str!("queries/rust/highlights.scm"), include_str!("queries/rust/injections.scm"), "")?, &["rs"]);
        Ok(registry)
    }
}

/// A contiguous edit in UTF-8 bytes and tree-sitter byte-column coordinates.
#[derive(Clone, Debug)]
pub struct SyntaxEdit {
    pub before_revision: u64,
    pub old_bytes: Range<usize>,
    pub new_bytes: Range<usize>,
    pub start: (usize, usize),
    pub old_end: (usize, usize),
    pub new_end: (usize, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxCapture {
    pub range: Range<usize>,
    pub name: Arc<str>,
}

/// Immutable parsed source. Clones share Rope/tree storage and can be used on workers.
#[derive(Clone)]
pub struct SyntaxSnapshot {
    language: Arc<SyntaxLanguage>,
    text: Rope,
    revision: u64,
    tree: Tree,
    injections: Arc<[injections::InjectionLayer]>,
}
impl SyntaxSnapshot {
    pub fn revision(&self) -> u64 { self.revision }
    pub fn language(&self) -> &Arc<SyntaxLanguage> { &self.language }
    pub fn source(&self) -> &Rope { &self.text }
    /// Multiline named syntax nodes supply fold headings, as in GPUI Kit.
    pub fn fold_ranges(&self) -> Vec<std::ops::RangeInclusive<usize>> {
        let mut ranges = Vec::new();
        collect_folds(&self.tree, &mut ranges);
        collect_injected_folds(&self.injections, &mut ranges);
        ranges.sort_by_key(|range| (*range.start(), std::cmp::Reverse(*range.end())));
        ranges.dedup_by_key(|range| *range.start());
        ranges
    }
    pub fn captures(&self, range: Range<usize>) -> Vec<SyntaxCapture> {
        if range.is_empty() { return Vec::new(); }
        let included = [injections::full_range(&self.text)];
        capture_layer(&self.language, &self.tree, &included, &self.injections, &self.text, range)
    }
    /// Parse on the caller's executor. A stale/missing edit chain causes a fresh
    /// parse rather than applying invalid offsets to an old tree.
    pub fn parse(language: Arc<SyntaxLanguage>, text: Rope, revision: u64,
        previous: Option<&Self>, edit: Option<&SyntaxEdit>, cancelled: &AtomicBool,
    ) -> Result<Self, SyntaxError> {
        let root = language.clone();
        Self::parse_resolved(language, text, revision, previous, edit,
            &|name| name.eq_ignore_ascii_case(root.name()).then(|| root.clone()), cancelled)
    }
    /// Parses registered embedded languages without a process-global registry.
    pub fn parse_with_registry(registry: &LanguageRegistry, language: Arc<SyntaxLanguage>, text: Rope, revision: u64,
        previous: Option<&Self>, edit: Option<&SyntaxEdit>, cancelled: &AtomicBool,
    ) -> Result<Self, SyntaxError> {
        Self::parse_resolved(language, text, revision, previous, edit,
            &|name| match registry.language(name) { Ok(language) => Some(language), Err(SyntaxError::UnknownLanguage(_)) => None,
                Err(_) => unreachable!("Registry lookup only returns UnknownLanguage") }, cancelled)
    }
    fn parse_resolved(language: Arc<SyntaxLanguage>, text: Rope, revision: u64,
        previous: Option<&Self>, edit: Option<&SyntaxEdit>, resolve: &dyn Fn(&str) -> Option<Arc<SyntaxLanguage>>, cancelled: &AtomicBool,
    ) -> Result<Self, SyntaxError> {
        check_cancelled(cancelled)?;
        let previous = previous.filter(|previous| Arc::ptr_eq(&previous.language, &language)
            && edit.is_some_and(|edit| previous.revision == edit.before_revision));
        let input_edit = previous.and_then(|_| edit).map(|edit| InputEdit {
            start_byte: edit.old_bytes.start, old_end_byte: edit.old_bytes.end, new_end_byte: edit.new_bytes.end,
            start_position: Point::new(edit.start.0, edit.start.1), old_end_position: Point::new(edit.old_end.0, edit.old_end.1),
            new_end_position: Point::new(edit.new_end.0, edit.new_end.1),
        });
        let old_tree = previous.map(|previous| { let mut tree = previous.tree.clone(); tree.edit(input_edit.as_ref().expect("Validated syntax edit")); tree });
        let tree = parse_tree(&language, &text, old_tree.as_ref(), None, cancelled)?;
        let included = [injections::full_range(&text)];
        let mut ancestors = vec![(language.name.clone(), vec![0..text.len()])];
        let injections = injections::parse_children(&language, None, &tree, &included, &text,
            previous.map_or(&[], |previous| previous.injections.as_ref()), input_edit.as_ref(), resolve, &mut ancestors, cancelled)?;
        Ok(Self { language, text, revision, tree, injections })
    }
}
fn check_cancelled(cancelled: &AtomicBool) -> Result<(), SyntaxError> {
    if cancelled.load(Ordering::Relaxed) { Err(SyntaxError::Cancelled) } else { Ok(()) }
}
fn parse_tree(language: &SyntaxLanguage, text: &Rope, previous: Option<&Tree>, ranges: Option<&[tree_sitter::Range]>, cancelled: &AtomicBool) -> Result<Tree, SyntaxError> {
    check_cancelled(cancelled)?;
    let mut parser = Parser::new();
    parser.set_language(&language.grammar).map_err(SyntaxError::Language)?;
    if let Some(ranges) = ranges { parser.set_included_ranges(ranges).map_err(|error| SyntaxError::IncludedRanges {
        language: language.name().into(), ranges: ranges.iter().map(|range| range.start_byte..range.end_byte).collect(), error,
    })?; }
    let mut input = |offset: usize, _: Point| {
        if offset >= text.len() { return &[][..]; }
        let (chunk, start) = text.chunk(offset); &chunk.as_bytes()[offset-start..]
    };
    let mut progress = |_: &tree_sitter::ParseState| {
        if cancelled.load(Ordering::Relaxed) { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    };
    parser.parse_with_options(&mut input, previous, Some(tree_sitter::ParseOptions::new().progress_callback(&mut progress)))
        .ok_or(SyntaxError::Cancelled)
}
fn collect_folds(tree: &Tree, ranges: &mut Vec<std::ops::RangeInclusive<usize>>) {
    let root = tree.root_node(); let mut cursor = root.walk();
    let mut stack = root.named_children(&mut cursor).collect::<Vec<_>>();
    while let Some(node) = stack.pop() {
        let first = node.start_position().row; let last = node.end_position().row;
        if last.saturating_sub(first) < 2 { continue; }
        ranges.push(first..=last); let mut cursor = node.walk(); stack.extend(node.named_children(&mut cursor));
    }
}
fn collect_injected_folds(layers: &[injections::InjectionLayer], ranges: &mut Vec<std::ops::RangeInclusive<usize>>) {
    for layer in layers { collect_folds(&layer.tree, ranges); collect_injected_folds(&layer.children, ranges); }
}
fn capture_layer(language: &SyntaxLanguage, tree: &Tree, included: &[tree_sitter::Range],
    children: &[injections::InjectionLayer], text: &Rope, range: Range<usize>,
) -> Vec<SyntaxCapture> {
    let mut cursor = QueryCursor::new(); cursor.set_byte_range(range.clone());
    let mut captures = cursor.captures(&language.highlights, tree.root_node(), RopeProvider(text));
    let names = language.highlights.capture_names(); let mut result = Vec::new();
    while let Some((matched, index)) = captures.next() {
        let capture = matched.captures[*index];
        let name = names[capture.index as usize];
        if name.starts_with('_') { continue; }
        let name: Arc<str> = name.into();
        for part in included {
            let start = range.start.max(part.start_byte).max(capture.node.start_byte());
            let end = range.end.min(part.end_byte).min(capture.node.end_byte());
            if start >= end { continue; }
            let mut fragments = vec![start..end];
            for child in children.iter().filter(|child| child.bytes.start < end && child.bytes.end > start) {
                for mask in child.ranges.iter() {
                    fragments = fragments.into_iter().flat_map(|fragment| subtract_range(fragment, mask.start_byte..mask.end_byte)).collect();
                }
            }
            result.extend(fragments.into_iter().map(|range| SyntaxCapture { range, name: name.clone() }));
        }
    }
    for child in children.iter().filter(|child| child.bytes.start < range.end && child.bytes.end > range.start) {
        result.extend(capture_layer(&child.language, &child.tree, &child.ranges, &child.children, text, range.clone()));
    }
    result
}
fn subtract_range(range: Range<usize>, mask: Range<usize>) -> Vec<Range<usize>> {
    if mask.start >= range.end || mask.end <= range.start { return vec![range]; }
    let mut parts = Vec::with_capacity(2);
    if range.start < mask.start { parts.push(range.start..mask.start.min(range.end)); }
    if mask.end < range.end { parts.push(mask.end.max(range.start)..range.end); }
    parts
}

struct RopeProvider<'a>(&'a Rope);
impl<'a> TextProvider<&'a [u8]> for RopeProvider<'a> {
    type I = std::iter::Map<ropey::iter::Chunks<'a>, fn(&'a str) -> &'a [u8]>;
    fn text(&mut self, node: Node) -> Self::I {
        self.0.slice(node.byte_range()).chunks().map(str::as_bytes)
    }
}

#[cfg(all(test, feature = "syntax-rust"))]
mod tests {
    use super::*;
    #[test]
    fn captures_are_semantic_range_bounded_and_language_aliases_share_grammar() {
        let registry = LanguageRegistry::with_rust().unwrap();
        assert!(Arc::ptr_eq(&registry.language("rs").unwrap(), &registry.language("RUST").unwrap()));
        let text = Rope::from("fn main() { let value = 42; } // comment\n");
        let parsed = SyntaxSnapshot::parse(registry.language("rs").unwrap(), text.clone(), 0, None, None, &AtomicBool::new(false)).unwrap();
        let captures = parsed.captures(0..text.len());
        assert!(captures.iter().any(|capture| capture.name.starts_with("keyword")));
        assert!(captures.iter().any(|capture| capture.name.as_ref() == "constant.builtin"));
        assert!(parsed.captures(0..2).iter().all(|capture| capture.range.end<=2));
        assert!(registry.language("missing").is_err());
    }
    #[test]
    fn incremental_unicode_edit_matches_fresh_parse_and_cancellation_is_explicit() {
        let language = LanguageRegistry::with_rust().unwrap().language("rust").unwrap();
        let text = Rope::from("fn main() { let x = \"é\"; }\n");
        let first = SyntaxSnapshot::parse(language.clone(), text, 7, None, None, &AtomicBool::new(false)).unwrap();
        let next = Rope::from("fn main() { let x = \"日本語\"; }\n");
        let edit = SyntaxEdit { before_revision: 7, old_bytes: 21..23, new_bytes: 21..30,
            start: (0,21), old_end: (0,23), new_end: (0,30) };
        let incremental = SyntaxSnapshot::parse(language.clone(), next.clone(), 8, Some(&first), Some(&edit), &AtomicBool::new(false)).unwrap();
        let full = SyntaxSnapshot::parse(language.clone(), next.clone(), 8, None, None, &AtomicBool::new(false)).unwrap();
        assert_eq!(incremental.captures(0..next.len()), full.captures(0..next.len()));
        assert!(matches!(SyntaxSnapshot::parse(language, next, 9, None, None, &AtomicBool::new(true)), Err(SyntaxError::Cancelled)));
    }
}

#[cfg(test)]
#[path = "completeness_tests.rs"]
mod completeness_tests;
