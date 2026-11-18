//! Shared, frame-local text geometry for parent-owned document editing.
//! Text shaping, layout, clipping and coordinate transforms remain in GPUI.
use crate::input::TextGeometry;
use gpui::{
    AnyElement, App, Bounds, FocusHandle, Hsla, Pixels, Point, RichTextAffinity, RichTextCaret,
    RichTextLayout, RichTextState, TextLayout, Window, WrappedLineLayout, fill, point, px, size,
};
use std::{cell::RefCell, collections::BTreeMap, ops::Range, rc::Rc, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DocumentLeafId(pub u64);
#[derive(Clone)]
pub struct DocumentLeaf {
    pub id: DocumentLeafId,
    pub source: Range<usize>,
    pub selection: Range<usize>,
    pub marked: Option<Range<usize>>,
    pub caret: Option<RichTextCaret>,
}
#[derive(Clone)]
pub struct DocumentHost(Rc<Host>);
type BlockFrame = Rc<dyn Fn(&Range<usize>, AnyElement, &mut Window, &mut App) -> AnyElement>;
type BlockLayoutFrame =
    Rc<dyn Fn(&Range<usize>, DocumentBlockLayout, AnyElement, &mut Window, &mut App) -> AnyElement>;
/// Typography supplied by the document renderer, independent of operation controls.
#[derive(Clone, Copy)]
pub struct DocumentBlockLayout {
    /// Text controls align with the first line; non-text surfaces align at the top.
    pub first_line_height: Option<Pixels>,
}
#[derive(Clone, PartialEq)]
pub(crate) struct ListItemFragment { pub continuation: bool }
struct Host {
    block_frame: Option<BlockLayoutFrame>,
    list_item_frame: Option<BlockLayoutFrame>,
    cell_frame: Option<BlockFrame>,
    revision: u64,
    focus: FocusHandle,
    leaves: Vec<DocumentLeaf>,
    leaf_sources: BTreeMap<(usize, usize), usize>,
    geometry: RefCell<BTreeMap<DocumentLeafId, Vec<Piece>>>,
    completed: RefCell<Rc<BTreeMap<DocumentLeafId, Vec<Piece>>>>,
    selection: Hsla,
    caret: Hsla,
}
impl PartialEq for DocumentHost {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
#[derive(Clone)]
enum Layout {
    Rich(Arc<RichTextLayout>),
    Plain {
        line: Arc<WrappedLineLayout>,
        height: Pixels,
    },
}
#[derive(Clone)]
struct Piece {
    range: Range<usize>,
    origin: Point<Pixels>,
    layout: Layout,
    transform: TextGeometry,
    clip: Bounds<Pixels>,
}
#[derive(Clone)]
pub struct DocumentLeafHost {
    host: DocumentHost,
    leaf: DocumentLeaf,
}
impl PartialEq for DocumentLeafHost {
    fn eq(&self, other: &Self) -> bool {
        self.host == other.host && self.leaf.id == other.leaf.id
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DocumentHit {
    pub leaf: DocumentLeafId,
    pub caret: RichTextCaret,
}

/// Outcome of measured visual-row navigation, independent of document syntax.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DocumentVerticalTarget {
    Hit(DocumentHit),
    Boundary,
    Unmeasured,
}

impl DocumentHost {
    pub fn new(
        revision: u64,
        focus: FocusHandle,
        leaves: Vec<DocumentLeaf>,
        selection: Hsla,
        caret: Hsla,
    ) -> Self {
        let mut ids = std::collections::BTreeSet::new();
        assert!(
            leaves.iter().all(|leaf| ids.insert(leaf.id)),
            "Document leaf identities must be unique within a frame"
        );
        let mut leaf_sources = BTreeMap::new();
        for (index,leaf) in leaves.iter().enumerate() {
            leaf_sources.entry((leaf.source.start,leaf.source.end)).or_insert(index);
        }
        Self(Rc::new(Host {
            block_frame: None,
            list_item_frame: None,
            cell_frame: None,
            revision,
            focus,
            leaves,
            leaf_sources,
            geometry: RefCell::new(BTreeMap::new()),
            completed: RefCell::new(Rc::new(BTreeMap::new())),
            selection,
            caret,
        }))
    }
    /// Decorates caller-owned document blocks without replacing their rendered content.
    pub fn block_frame(
        mut self,
        frame: impl Fn(&Range<usize>, AnyElement, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Rc::get_mut(&mut self.0)
            .expect("Configure a document host before sharing it")
            .block_frame = Some(Rc::new(move |source, _, content, window, cx| {
            frame(source, content, window, cx)
        }));
        self
    }
    /// Frames a block using the same typography that lays out its document text.
    pub fn block_frame_with_layout(
        mut self,
        frame: impl Fn(
            &Range<usize>,
            DocumentBlockLayout,
            AnyElement,
            &mut Window,
            &mut App,
        ) -> AnyElement
        + 'static,
    ) -> Self {
        Rc::get_mut(&mut self.0)
            .expect("Configure a document host before sharing it")
            .block_frame = Some(Rc::new(frame));
        self
    }
    /// Frames list items independently of their parent list container.
    pub fn list_item_frame(
        mut self,
        frame: impl Fn(
            &Range<usize>,
            DocumentBlockLayout,
            AnyElement,
            &mut Window,
            &mut App,
        ) -> AnyElement
        + 'static,
    ) -> Self {
        Rc::get_mut(&mut self.0)
            .expect("Configure a document host before sharing it")
            .list_item_frame = Some(Rc::new(frame));
        self
    }
    pub(crate) fn frame_list_item(
        &self,
        source: &Range<usize>,
        layout: DocumentBlockLayout,
        content: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        match &self.0.list_item_frame {
            Some(frame) => frame(source, layout, content, window, cx),
            None => content,
        }
    }
    /// Decorates native table cells while retaining their original content and geometry.
    pub fn cell_frame(
        mut self,
        frame: impl Fn(&Range<usize>, AnyElement, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Rc::get_mut(&mut self.0)
            .expect("Configure a document host before sharing it")
            .cell_frame = Some(Rc::new(frame));
        self
    }
    pub(crate) fn frame_cell(
        &self,
        source: &Range<usize>,
        content: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        apply_frame(&self.0.cell_frame, source, content, window, cx)
    }
    pub(crate) fn frame_block(
        &self,
        source: &Range<usize>,
        layout: DocumentBlockLayout,
        content: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        match &self.0.block_frame {
            Some(frame) => frame(source, layout, content, window, cx),
            None => content,
        }
    }
    pub(crate) fn begin_frame(&self) {
        self.0.geometry.borrow_mut().clear();
    }
    pub(crate) fn complete_frame(&self) {
        *self.0.completed.borrow_mut() =
            Rc::new(std::mem::take(&mut *self.0.geometry.borrow_mut()));
    }
    pub fn revision(&self) -> u64 {
        self.0.revision
    }
    pub fn leaf(&self, source: &Range<usize>) -> Option<DocumentLeafHost> {
        self.0.leaf_sources.get(&(source.start,source.end))
            .map(|index| self.0.leaves[*index].clone())
            .map(|leaf| DocumentLeafHost {
                host: self.clone(),
                leaf,
            })
    }
    pub fn hit_test(&self, position: Point<Pixels>) -> Option<DocumentHit> {
        let geometries = self.0.completed.borrow();
        let (id, piece) = geometries
            .iter()
            .flat_map(|(id, pieces)| pieces.iter().map(move |piece| (*id, piece)))
            .filter(|(_, piece)| !piece.clip.is_empty())
            .min_by(|(_, left), (_, right)| {
                bounds_distance(left.clip, position)
                    .total_cmp(&bounds_distance(right.clip, position))
            })?;
        hit_piece(id, piece, position)
    }
    /// Chooses an actual measured row rather than interpreting a keyboard move as a pointer hit.
    /// The caller retains document order, selection and handling of unmounted content.
    pub(crate) fn vertical_target(
        &self,
        current: DocumentHit,
        direction: crate::input::TextDirection,
        preferred_x: Option<Pixels>,
    ) -> (DocumentVerticalTarget, Option<Pixels>) {
        let Some(caret) = self.caret_bounds(current, px(1.5)) else {
            return (DocumentVerticalTarget::Unmeasured, preferred_x);
        };
        let x = preferred_x.unwrap_or(caret.left());
        let geometry = self.0.completed.borrow();
        let rows = geometry.iter().flat_map(|(id, pieces)| pieces.iter().flat_map(move |piece| {
            let local = match &piece.layout {
                Layout::Rich(layout) => layout.lines().iter().map(|line| line.bounds).collect::<Vec<_>>(),
                Layout::Plain { line, height } => (0..=line.wrap_boundaries().len()).map(|row| {
                    Bounds::new(point(px(0.), *height * row as f32), size(line.size(*height).width, *height))
                }).collect(),
            };
            local.into_iter().filter_map(move |bounds| piece.transform.to_window(
                Bounds::new(piece.origin + bounds.origin, bounds.size)).map(|bounds| (*id, piece, bounds)))
        }));
        let target = rows.filter(|(_, _, row)| match direction {
            crate::input::TextDirection::Previous => row.top() < caret.top(),
            crate::input::TextDirection::Next => row.top() > caret.top(),
        }).min_by(|(_, _, a), (_, _, b)| {
            (a.top() - caret.top()).abs().partial_cmp(&(b.top() - caret.top()).abs()).expect("Finite text row positions")
                .then_with(|| bounds_distance(*a, point(x, a.center().y)).total_cmp(&bounds_distance(*b, point(x, b.center().y))))
        });
        let Some((id, piece, row)) = target else { return (DocumentVerticalTarget::Boundary, Some(x)); };
        let hit = hit_piece(id, piece, point(x, row.center().y));
        (hit.map_or(DocumentVerticalTarget::Unmeasured, DocumentVerticalTarget::Hit), Some(x))
    }
    pub fn caret_bounds(&self, hit: DocumentHit, width: Pixels) -> Option<Bounds<Pixels>> {
        let geometry = self.0.completed.borrow();
        let pieces = geometry.get(&hit.leaf)?;
        let piece = match hit.caret.affinity {
            RichTextAffinity::Upstream => pieces.iter().find(|piece| {
                piece.range.start <= hit.caret.index && hit.caret.index <= piece.range.end
            }),
            RichTextAffinity::Downstream => pieces.iter().rev().find(|piece| {
                piece.range.start <= hit.caret.index && hit.caret.index <= piece.range.end
            }),
        }?;
        let local = RichTextCaret {
            index: hit.caret.index - piece.range.start,
            affinity: hit.caret.affinity,
        };
        let bounds = match &piece.layout {
            Layout::Rich(layout) => layout.bounds_for_caret(local, width)?,
            Layout::Plain { line, height } => {
                let mut bounds = plain_caret(line, *height, local)?;
                bounds.size.width = width;
                bounds
            }
        };
        piece
            .transform
            .to_window(Bounds::new(piece.origin + bounds.origin, bounds.size))
    }
    pub fn selection_bounds(
        &self,
        leaf: DocumentLeafId,
        range: Range<usize>,
    ) -> Vec<Bounds<Pixels>> {
        let geometry = self.0.completed.borrow();
        let Some(pieces) = geometry.get(&leaf) else {
            return Vec::new();
        };
        pieces
            .iter()
            .flat_map(|piece| {
                let start = range.start.max(piece.range.start);
                let end = range.end.min(piece.range.end);
                if start >= end {
                    return Vec::new();
                }
                let local = start - piece.range.start..end - piece.range.start;
                let boxes = match &piece.layout {
                    Layout::Rich(layout) => layout.bounds_for_range(local),
                    Layout::Plain { line, height } => plain_selection(line, *height, local),
                };
                boxes
                    .into_iter()
                    .filter_map(|bounds| {
                        piece
                            .transform
                            .to_window(Bounds::new(piece.origin + bounds.origin, bounds.size))
                    })
                    .map(|bounds| bounds.intersect(&piece.clip))
                    .filter(|bounds| !bounds.is_empty())
                    .collect()
            })
            .collect()
    }
}
impl DocumentLeafHost {
    pub fn id(&self) -> DocumentLeafId {
        self.leaf.id
    }
    pub fn focus_handle(&self) -> &FocusHandle {
        &self.host.0.focus
    }
    pub fn selection(&self) -> Range<usize> {
        self.leaf.selection.clone()
    }
    pub(crate) fn clear(&self) {
        self.host.0.geometry.borrow_mut().remove(&self.leaf.id);
    }
    pub(crate) fn register_rich(
        &self,
        state: &RichTextState,
        wrapper: Bounds<Pixels>,
        window: &Window,
    ) {
        let layout = state
            .layout()
            .expect("Document RichText must be measured before host prepaint");
        let bounds = state
            .bounds()
            .expect("Document RichText must be prepainted before its host");
        let transform = TextGeometry {
            element: wrapper,
            visual: window.element_to_window(wrapper),
        };
        let clip = transform.visual.intersect(&window.content_mask().bounds);
        self.host.0.geometry.borrow_mut().insert(
            self.leaf.id,
            vec![Piece {
                range: 0..layout.text().len(),
                origin: bounds.origin,
                layout: Layout::Rich(layout),
                transform,
                clip,
            }],
        );
    }
    pub(crate) fn register_plain(
        &self,
        range: Range<usize>,
        layout: &TextLayout,
        wrapper: Bounds<Pixels>,
        window: &Window,
    ) {
        let transform = TextGeometry {
            element: wrapper,
            visual: window.element_to_window(wrapper),
        };
        let clip = transform.visual.intersect(&window.content_mask().bounds);
        let height = layout.line_height();
        let mut origin = layout.bounds().origin;
        let mut start = range.start;
        let mut pieces = Vec::new();
        for line in layout.line_layouts() {
            let end = (start + line.len()).min(range.end);
            let rendered_height = line.size(height).height;
            let row = Bounds::new(
                point(wrapper.left(), origin.y),
                size(wrapper.size.width, rendered_height),
            );
            let row_clip = transform
                .to_window(row)
                .expect("Measured text row must have an invertible layout transform")
                .intersect(&clip);
            pieces.push(Piece {
                range: start..end,
                origin,
                layout: Layout::Plain { line, height },
                transform,
                clip: row_clip,
            });
            start = end + 1;
            origin.y += rendered_height;
        }
        self.host
            .0
            .geometry
            .borrow_mut()
            .entry(self.leaf.id)
            .or_default()
            .extend(pieces);
    }
    pub(crate) fn paint(&self, window: &mut Window) {
        if !self.host.0.focus.is_focused(window) {
            return;
        }
        for bounds in self
            .host
            .selection_bounds(self.leaf.id, self.leaf.selection.clone())
        {
            window.paint_quad(fill(bounds, self.host.0.selection));
        }
        if let Some(marked) = &self.leaf.marked {
            for bounds in self.host.selection_bounds(self.leaf.id, marked.clone()) {
                window.paint_quad(fill(
                    Bounds::new(
                        point(bounds.left(), bounds.bottom() - px(1.)),
                        size(bounds.size.width, px(1.)),
                    ),
                    self.host.0.caret,
                ));
            }
        }
        if let Some(caret) = self.leaf.caret
            && let Some(bounds) = self.host.caret_bounds(
                DocumentHit {
                    leaf: self.leaf.id,
                    caret,
                },
                px(1.5),
            )
        {
            window.paint_quad(fill(bounds, self.host.0.caret));
        }
    }
}
pub(crate) fn bounds_distance(bounds: Bounds<Pixels>, position: Point<Pixels>) -> f32 {
    let x = f32::from(
        (bounds.left() - position.x)
            .max(px(0.))
            .max(position.x - bounds.right()),
    );
    let y = f32::from(
        (bounds.top() - position.y)
            .max(px(0.))
            .max(position.y - bounds.bottom()),
    );
    x * x + y * y
}
fn plain_caret(
    line: &WrappedLineLayout,
    height: Pixels,
    caret: RichTextCaret,
) -> Option<Bounds<Pixels>> {
    if caret.index > line.len() {
        return None;
    }
    let mut start = 0;
    let mut row = 0;
    for end in line
        .wrap_boundaries()
        .iter()
        .map(|boundary| line.unwrapped_layout.runs[boundary.run_ix].glyphs[boundary.glyph_ix].index)
        .chain(std::iter::once(line.len()))
    {
        if caret.index < end
            || caret.index == end
                && (caret.affinity == RichTextAffinity::Upstream || end == line.len())
        {
            let x = line.unwrapped_layout.x_for_index(caret.index)
                - line.unwrapped_layout.x_for_index(start);
            return Some(Bounds::new(
                point(x, height * row as f32),
                size(px(1.5), height),
            ));
        }
        start = end;
        row += 1;
    }
    None
}
fn plain_selection(
    line: &WrappedLineLayout,
    height: Pixels,
    range: Range<usize>,
) -> Vec<Bounds<Pixels>> {
    let mut start = 0;
    let mut boxes = Vec::new();
    for end in line
        .wrap_boundaries()
        .iter()
        .map(|boundary| line.unwrapped_layout.runs[boundary.run_ix].glyphs[boundary.glyph_ix].index)
        .chain(std::iter::once(line.len()))
    {
        let first = range.start.max(start);
        let last = range.end.min(end);
        if first < last
            && let Some(a) = plain_caret(
                line,
                height,
                RichTextCaret {
                    index: first,
                    affinity: RichTextAffinity::Downstream,
                },
            )
            && let Some(b) = plain_caret(
                line,
                height,
                RichTextCaret {
                    index: last,
                    affinity: RichTextAffinity::Upstream,
                },
            )
        {
            boxes.push(Bounds::new(
                a.origin,
                size((b.left() - a.left()).max(px(0.)), height),
            ));
        }
        start = end;
    }
    boxes
}

fn apply_frame(
    frame: &Option<BlockFrame>,
    source: &Range<usize>,
    content: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match frame {
        Some(frame) => frame(source, content, window, cx),
        None => content,
    }
}

fn hit_piece(id: DocumentLeafId, piece: &Piece, position: Point<Pixels>) -> Option<DocumentHit> {
        let local = piece.transform.to_element(position)? - piece.origin;
        let caret = match &piece.layout {
            Layout::Rich(layout) => layout.caret_for_position(local),
            Layout::Plain { line, height } => {
                let index = match line.closest_index_for_position(local, *height) {
                    Ok(index) | Err(index) => index,
                };
                let before = plain_caret(
                    line,
                    *height,
                    RichTextCaret {
                        index,
                        affinity: RichTextAffinity::Upstream,
                    },
                )?;
                let after = plain_caret(
                    line,
                    *height,
                    RichTextCaret {
                        index,
                        affinity: RichTextAffinity::Downstream,
                    },
                )?;
                let affinity = if (local.y - before.top()).abs() < (local.y - after.top()).abs() {
                    RichTextAffinity::Upstream
                } else {
                    RichTextAffinity::Downstream
                };
                RichTextCaret { index, affinity }
            }
        };
        Some(DocumentHit {
            leaf: id,
            caret: RichTextCaret {
                index: piece.range.start + caret.index,
                affinity: caret.affinity,
            },
        })
}
