// Injection range handling follows tree-sitter-highlight v0.26.12 (MIT)
// and GPUI Kit 14359a0cdd00657eb68fa946bfd99cd83c26e002 (Apache-2.0).
use std::{collections::BTreeMap, ops::Range, sync::{Arc, atomic::AtomicBool}};
use ropey::{LineType, Rope};
use tree_sitter::{InputEdit, Node, Point, QueryCursor, StreamingIterator, Tree};
use super::{RopeProvider, SyntaxError, SyntaxLanguage, check_cancelled, parse_tree};

#[derive(Clone)]
pub(super) struct InjectionLayer {
    pub(super) language: Arc<SyntaxLanguage>,
    pub(super) ranges: Arc<[tree_sitter::Range]>,
    pub(super) bytes: Range<usize>,
    pub(super) tree: Tree,
    pub(super) children: Arc<[InjectionLayer]>,
}
type LayerKey = (Arc<str>, Vec<Range<usize>>);
struct Request { language: Arc<SyntaxLanguage>, ranges: Vec<tree_sitter::Range> }

pub(super) fn full_range(text: &Rope) -> tree_sitter::Range {
    let row = text.byte_to_line_idx(text.len(), LineType::LF);
    tree_sitter::Range { start_byte: 0, end_byte: text.len(), start_point: Point::new(0,0),
        end_point: Point::new(row, text.len() - text.line_to_byte_idx(row, LineType::LF)) }
}

pub(super) fn parse_children(
    language: &Arc<SyntaxLanguage>, parent: Option<&Arc<SyntaxLanguage>>, tree: &Tree,
    included: &[tree_sitter::Range], text: &Rope, previous: &[InjectionLayer], edit: Option<&InputEdit>,
    resolve: &dyn Fn(&str) -> Option<Arc<SyntaxLanguage>>, ancestors: &mut Vec<LayerKey>, cancelled: &AtomicBool,
) -> Result<Arc<[InjectionLayer]>, SyntaxError> {
    let Some(query) = &language.injections else { return Ok(Arc::from([])); };
    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(query, tree.root_node(), RopeProvider(text));
    let mut requests = Vec::<Request>::new();
    let mut combined = BTreeMap::<(Arc<str>, usize), usize>::new();
    while let Some(matched) = matches.next() {
        check_cancelled(cancelled)?;
        let captured_language = matched.captures.iter().find(|capture| names[capture.index as usize] == "injection.language")
            .map(|capture| text.slice(capture.node.byte_range()).to_string());
        let properties = query.property_settings(matched.pattern_index);
        let mut name = captured_language;
        let mut include_children = false; let mut combine = false;
        for property in properties {
            match property.key.as_ref() {
                "injection.language" if name.is_none() => name = property.value.as_ref().map(ToString::to_string),
                "injection.self" if name.is_none() => name = Some(language.name().into()),
                "injection.parent" if name.is_none() => name = parent.map(|language| language.name().into()),
                "injection.include-children" => include_children = true,
                "injection.combined" => combine = true,
                _ => {},
            }
        }
        let Some(name) = name else { continue; };
        // Unregistered injection languages retain host highlighting. No other
        // grammar is substituted, matching both reference highlighters.
        let target = if name.eq_ignore_ascii_case(language.name()) { Some(language.clone()) }
            else if parent.is_some_and(|parent| name.eq_ignore_ascii_case(parent.name())) { parent.cloned() }
            else { resolve(name.trim()) };
        let Some(target) = target else { continue; };
        let mut ranges = Vec::new();
        for capture in matched.captures.iter().filter(|capture| names[capture.index as usize] == "injection.content") {
            ranges.extend(content_ranges(capture.node, included, include_children));
        }
        let ranges = normalize(ranges);
        if ranges.is_empty() { continue; }
        if combine {
            let key = (target.name.clone(), matched.pattern_index);
            if let Some(index) = combined.get(&key) { requests[*index].ranges.extend(ranges); }
            else { combined.insert(key, requests.len()); requests.push(Request { language: target, ranges }); }
        } else { requests.push(Request { language: target, ranges }); }
    }
    let mut result = Vec::with_capacity(requests.len());
    for mut request in requests {
        check_cancelled(cancelled)?;
        request.ranges = normalize(request.ranges);
        let key = (request.language.name.clone(), request.ranges.iter().map(|range| range.start_byte..range.end_byte).collect::<Vec<_>>());
        if ancestors.contains(&key) { return Err(SyntaxError::InjectionCycle { language: request.language.name().into(), ranges: key.1 }); }
        let reusable = previous.iter().find_map(|layer| {
            if !Arc::ptr_eq(&layer.language, &request.language) { return None; }
            let mut tree = layer.tree.clone();
            if let Some(edit) = edit { tree.edit(edit); }
            (tree.included_ranges() == request.ranges).then_some((tree, layer))
        });
        let parsed = parse_tree(&request.language, text, reusable.as_ref().map(|(tree, _)| tree), Some(&request.ranges), cancelled)?;
        ancestors.push(key);
        let children = parse_children(&request.language, Some(language), &parsed, &request.ranges, text,
            reusable.as_ref().map_or(&[], |(_, layer)| layer.children.as_ref()), edit, resolve, ancestors, cancelled)?;
        ancestors.pop();
        let first = request.ranges.first().expect("Nonempty injection ranges").start_byte;
        let last = request.ranges.last().expect("Nonempty injection ranges").end_byte;
        result.push(InjectionLayer { language: request.language, ranges: request.ranges.into(), bytes: first..last,
            tree: parsed, children });
    }
    result.sort_by_key(|layer| layer.bytes.start);
    Ok(result.into())
}

fn content_ranges(node: Node, included: &[tree_sitter::Range], include_children: bool) -> Vec<tree_sitter::Range> {
    let mut fragments = Vec::new();
    if include_children { fragments.push(node.range()); }
    else {
        let mut byte = node.start_byte(); let mut point = node.start_position();
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if byte < child.start_byte() { fragments.push(tree_sitter::Range { start_byte: byte, end_byte: child.start_byte(), start_point: point, end_point: child.start_position() }); }
            byte = child.end_byte(); point = child.end_position();
        }
        if byte < node.end_byte() { fragments.push(tree_sitter::Range { start_byte: byte, end_byte: node.end_byte(), start_point: point, end_point: node.end_position() }); }
    }
    fragments.into_iter().flat_map(|fragment| included.iter().filter_map(move |parent| {
        let start = fragment.start_byte.max(parent.start_byte); let end = fragment.end_byte.min(parent.end_byte);
        (start < end).then(|| tree_sitter::Range { start_byte: start, end_byte: end,
            start_point: if start == fragment.start_byte { fragment.start_point } else { parent.start_point },
            end_point: if end == fragment.end_byte { fragment.end_point } else { parent.end_point } })
    })).collect()
}
fn normalize(mut ranges: Vec<tree_sitter::Range>) -> Vec<tree_sitter::Range> {
    ranges.retain(|range| range.start_byte < range.end_byte);
    ranges.sort_by_key(|range| range.start_byte);
    let mut result: Vec<tree_sitter::Range> = Vec::with_capacity(ranges.len());
    for range in ranges {
        if let Some(last) = result.last_mut().filter(|last| range.start_byte <= last.end_byte) {
            if range.end_byte > last.end_byte { last.end_byte = range.end_byte; last.end_point = range.end_point; }
        } else { result.push(range); }
    }
    result
}
