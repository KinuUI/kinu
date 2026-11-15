mod data_table;
pub use data_table::DataTable;

use gpui::{
    AnyElement, App, Bounds, Div, ElementId, FocusHandle, IntoElement, Pixels, Point, Refineable,
    RenderOnce, Role, SharedString, StyleRefinement, Subscription, Window, div, prelude::*, px,
};
use std::{cell::Cell, ops::Range, rc::Rc};

/// A column's shared sizing rule, applied to its header and every body cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TableColumnWidth {
    Auto,
    Fixed(Pixels),
    Flex(f32),
}

/// Column data, rather than a separately mounted table element.
pub struct TableColumn {
    pub id: ElementId,
    header: AnyElement,
    pub sizing: TableColumnWidth,
}
impl TableColumn {
    pub fn new(id: impl Into<ElementId>, header: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            header: header.into_any_element(),
            sizing: TableColumnWidth::Auto,
        }
    }
    pub fn width(mut self, width: Pixels) -> Self {
        self.sizing = TableColumnWidth::Fixed(width);
        self
    }
    pub fn flex(mut self, weight: f32) -> Self {
        self.sizing = TableColumnWidth::Flex(weight);
        self
    }
}

/// Row data. Cells must correspond one-to-one with the declared columns.
pub struct TableRow {
    pub id: ElementId,
    cells: Vec<AnyElement>,
}
impl TableRow {
    pub fn new<E: IntoElement>(
        id: impl Into<ElementId>,
        cells: impl IntoIterator<Item = E>,
    ) -> Self {
        Self {
            id: id.into(),
            cells: cells
                .into_iter()
                .map(IntoElement::into_any_element)
                .collect(),
        }
    }
}

/// Content shown across the whole table when there are no body rows.
pub struct TableEmpty {
    content: AnyElement,
    rows: usize,
}
impl TableEmpty {
    pub fn new(content: impl IntoElement) -> Self {
        Self {
            content: content.into_any_element(),
            rows: 3,
        }
    }
    pub fn rows(mut self, rows: usize) -> Self {
        assert!(rows > 0, "TableEmpty rows must be positive");
        self.rows = rows;
        self
    }
}

/// Editable appearance data; row height also determines the empty state's minimum height.
#[derive(Clone, Default)]
pub struct TableAppearance {
    pub root: StyleRefinement,
    pub header: StyleRefinement,
    pub body: StyleRefinement,
    pub row: StyleRefinement,
    pub header_cell: StyleRefinement,
    pub cell: StyleRefinement,
    pub empty: StyleRefinement,
    pub row_height: Pixels,
    pub row_transition: Option<gpui::StyleTransition>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableRowFacts {
    pub id: ElementId,
    pub index: usize,
    pub bounds: Option<Bounds<Pixels>>,
    pub selected: bool,
    pub focused: bool,
    pub focus_visible: bool,
    pub decorative_active: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct TableFacts {
    pub rows: Rc<[TableRowFacts]>,
    pub bounds: Bounds<Pixels>,
    pub header_bounds: Option<Bounds<Pixels>>,
    pub body_bounds: Option<Bounds<Pixels>>,
    pub pointer_position: Option<Point<Pixels>>,
    pub focused_id: Option<ElementId>,
    pub focus_visible: bool,
    pub decorative_active_id: Option<ElementId>,
}
type Layer = Rc<dyn Fn(&TableFacts, &mut Window, &mut App) -> AnyElement>;
type RowStyle = Rc<dyn Fn(&TableRowFacts, &mut Window, &mut App) -> StyleRefinement>;
/// Decorative slots are inert; controls and semantic cells remain owned by Table.
#[derive(Clone, Default)]
pub struct TablePresentation {
    behind: Option<Layer>,
    above: Option<Layer>,
    row: Option<RowStyle>,
}
impl TablePresentation {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn behind(
        mut self,
        render: impl Fn(&TableFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.behind = Some(Rc::new(render));
        self
    }
    pub fn above(
        mut self,
        render: impl Fn(&TableFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.above = Some(Rc::new(render));
        self
    }
    pub fn row(
        mut self,
        render: impl Fn(&TableRowFacts, &mut Window, &mut App) -> StyleRefinement + 'static,
    ) -> Self {
        self.row = Some(Rc::new(render));
        self
    }
}
struct Registration {
    id: ElementId,
    index: usize,
    focus: FocusHandle,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    selected: bool,
    _subscriptions: Vec<Subscription>,
}
struct Runtime {
    rows: Vec<Registration>,
    bounds: Bounds<Pixels>,
    header_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    body_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    visible_range: Option<Range<usize>>,
    pointer: Option<Point<Pixels>>,
    keyboard_owner: bool,
}
impl Runtime {
    fn new() -> Self {
        Self {
            rows: Vec::new(),
            bounds: Bounds::default(),
            header_bounds: Rc::new(Cell::new(None)),
            body_bounds: Rc::new(Cell::new(None)),
            visible_range: None,
            pointer: None,
            keyboard_owner: false,
        }
    }
    fn is_visible(&self, row: &Registration) -> bool {
        self.visible_range
            .as_ref()
            .is_none_or(|range| range.contains(&row.index))
    }
    fn nearest(&self, point: Point<Pixels>) -> Option<ElementId> {
        nearest(self.rows.iter().filter(|row| self.is_visible(row)), point)
    }
    fn register(
        &mut self,
        index: usize,
        id: ElementId,
        selected: bool,
        window: &mut Window,
        cx: &mut gpui::Context<Self>,
    ) -> RowOwner {
        let position = self.rows.iter().position(|row| row.id == id);
        let position = if let Some(position) = position {
            position
        } else {
            let focus = cx.focus_handle().tab_stop(false);
            let subscriptions = vec![
                cx.on_focus_in(&focus, window, |state, window, cx| {
                    if window.last_input_was_keyboard() {
                        state.keyboard_owner = true;
                    }
                    cx.notify();
                }),
                cx.on_focus_out(&focus, window, |_, _, _, cx| cx.notify()),
            ];
            self.rows.push(Registration {
                id,
                index,
                focus,
                bounds: Rc::new(Cell::new(None)),
                selected,
                _subscriptions: subscriptions,
            });
            self.rows.len() - 1
        };
        let row = &mut self.rows[position];
        row.index = index;
        row.selected = selected;
        RowOwner {
            focus: row.focus.clone(),
            bounds: row.bounds.clone(),
            selected,
        }
    }
    fn row_facts(&self, id: &ElementId, window: &Window, cx: &App) -> TableRowFacts {
        let row = self
            .rows
            .iter()
            .find(|row| &row.id == id)
            .expect("Table row must be registered before presentation");
        let focused = row.focus.contains_focused(window, cx);
        let active = self.snapshot(window, cx).decorative_active_id;
        TableRowFacts {
            id: row.id.clone(),
            index: row.index,
            bounds: row.bounds.get(),
            selected: row.selected,
            focused,
            focus_visible: focused && window.last_input_was_keyboard(),
            decorative_active: active.as_ref() == Some(id),
        }
    }
    fn snapshot(&self, window: &Window, cx: &App) -> TableFacts {
        let focused = self
            .rows
            .iter()
            .filter(|row| self.is_visible(row))
            .find(|row| row.focus.contains_focused(window, cx));
        let focus_visible = focused.is_some() && window.last_input_was_keyboard();
        let active = if self.keyboard_owner && focus_visible {
            focused.map(|row| row.id.clone())
        } else {
            self.pointer.and_then(|point| self.nearest(point))
        };
        TableFacts {
            rows: self
                .rows
                .iter()
                .filter(|row| self.is_visible(row))
                .map(|row| TableRowFacts {
                    id: row.id.clone(),
                    index: row.index,
                    bounds: row.bounds.get(),
                    selected: row.selected,
                    focused: focused.is_some_and(|focused| focused.id == row.id),
                    focus_visible: focus_visible
                        && focused.is_some_and(|focused| focused.id == row.id),
                    decorative_active: active.as_ref() == Some(&row.id),
                })
                .collect(),
            bounds: self.bounds,
            header_bounds: self.header_bounds.get(),
            body_bounds: self.body_bounds.get(),
            pointer_position: self.pointer,
            focused_id: focused.map(|row| row.id.clone()),
            focus_visible,
            decorative_active_id: active,
        }
    }
    fn move_pointer(&mut self, point: Point<Pixels>) -> bool {
        if self.pointer == Some(point) {
            return false;
        }
        let previous = self.pointer.and_then(|position| self.nearest(position));
        let next = self.nearest(point);
        let changed = self.keyboard_owner || previous != next;
        self.pointer = Some(point);
        self.keyboard_owner = false;
        changed
    }
}
fn nearest<'a>(
    rows: impl IntoIterator<Item = &'a Registration>,
    point: Point<Pixels>,
) -> Option<ElementId> {
    rows.into_iter()
        .filter_map(|row| row.bounds.get().map(|bounds| (row, bounds)))
        .min_by(|(_, a), (_, b)| {
            let distance = |bounds: Bounds<Pixels>| {
                let y = point.y.max(bounds.top()).min(bounds.bottom());
                (point.y - y).abs()
            };
            distance(*a)
                .partial_cmp(&distance(*b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(row, _)| row.id.clone())
}
/// Keeps a measured cell's original layout and dispatch registrations alive.
struct MeasuredCell {
    child: AnyElement,
    layout: gpui::LayoutId,
}
impl MeasuredCell {
    fn new(
        child: impl IntoElement,
        column: usize,
        intrinsic: &mut [(Pixels, Pixels)],
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let mut child = child.into_any_element();
        let layout = child.request_layout(window, cx);
        window.compute_layout(
            layout,
            gpui::size(
                gpui::AvailableSpace::MinContent,
                gpui::AvailableSpace::MaxContent,
            ),
            cx,
        );
        let minimum = window.layout_bounds(layout).size.width;
        window.compute_layout(
            layout,
            gpui::size(
                gpui::AvailableSpace::MaxContent,
                gpui::AvailableSpace::MaxContent,
            ),
            cx,
        );
        let maximum = window.layout_bounds(layout).size.width;
        intrinsic[column].0 = intrinsic[column].0.max(minimum);
        intrinsic[column].1 = intrinsic[column].1.max(maximum);
        Self { child, layout }
    }
}
impl gpui::Element for MeasuredCell {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: &mut Window,
        _: &mut App,
    ) -> (gpui::LayoutId, ()) {
        (self.layout, ())
    }
    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
impl IntoElement for MeasuredCell {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
/// The empty message spans the declared columns in the semantic table as well as layout.
struct SpanningCell {
    child: AnyElement,
    columns: usize,
}
impl gpui::Element for SpanningCell {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        Some("empty-cell".into())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Cell)
    }
    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        node.set_column_index(0);
        node.set_column_span(self.columns);
    }
    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
impl IntoElement for SpanningCell {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
fn column_frame(
    cell: impl IntoElement,
    sizing: TableColumnWidth,
    intrinsic: (Pixels, Pixels),
) -> Div {
    let frame = div().flex().min_w_0().child(cell);
    match sizing {
        TableColumnWidth::Fixed(width) => frame.w(width).flex_none(),
        TableColumnWidth::Flex(weight) => {
            frame.flex_basis(px(0.)).flex_grow(weight).flex_shrink_1()
        }
        TableColumnWidth::Auto => {
            let (minimum, maximum) = intrinsic;
            let basis = maximum.max(minimum);
            let shrink = if basis > px(0.) {
                ((basis - minimum) / basis).max(0.)
            } else {
                0.
            };
            frame
                .min_w(minimum)
                .flex_basis(basis)
                .flex_grow(f32::from(basis))
                .flex_shrink(shrink)
        }
    }
}

#[derive(Clone)]
struct RowOwner {
    focus: FocusHandle,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    selected: bool,
}
fn semantic_cell(
    id: ElementId,
    role: Role,
    column: usize,
    content: AnyElement,
    style: &StyleRefinement,
) -> gpui::Stateful<Div> {
    let mut cell = div()
        .id(id)
        .role(role)
        .aria_column_index(column + 1)
        .flex()
        .items_center()
        .w_full()
        .child(content);
    cell.style().refine(style);
    cell
}
fn header_row(
    id: ElementId,
    appearance: &TableAppearance,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    cells: impl IntoIterator<Item = AnyElement>,
) -> AnyElement {
    let mut header = div()
        .id((id, "header"))
        .role(Role::Row)
        .aria_row_index(1)
        .flex()
        .w_full()
        .children(cells)
        .on_prepainted(move |measured, window, _| {
            bounds.set(Some(window.element_to_window(measured)))
        });
    header.style().refine(&appearance.header);
    header.into_any_element()
}
fn render_row(
    id: ElementId,
    index: usize,
    owner: RowOwner,
    appearance: &TableAppearance,
    style: StyleRefinement,
    cells: impl IntoIterator<Item = AnyElement>,
) -> gpui::Stateful<Div> {
    let bounds = owner.bounds;
    let mut row = div()
        .id(id)
        .role(Role::Row)
        .aria_row_index(index + 2)
        .aria_selected(owner.selected)
        .track_focus(&owner.focus)
        .flex()
        .w_full()
        .min_h(appearance.row_height)
        .children(cells)
        .on_prepainted(move |measured, window, _| {
            bounds.set(Some(window.element_to_window(measured)))
        });
    row.style().refine(&style);
    if let Some(transition) = &appearance.row_transition {
        row = row.transition(transition.clone());
    }
    row
}
fn row_style(
    appearance: &TableAppearance,
    presentation: &TablePresentation,
    facts: &TableRowFacts,
    window: &mut Window,
    cx: &mut App,
) -> StyleRefinement {
    let mut style = appearance.row.clone();
    if let Some(render) = &presentation.row {
        style.refine(&render(facts, window, cx));
    }
    style
}
fn empty_row(empty: TableEmpty, columns: usize, appearance: &TableAppearance) -> AnyElement {
    let mut content = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .min_h(appearance.row_height * empty.rows as f32)
        .child(empty.content);
    content.style().refine(&appearance.empty);
    div()
        .id("empty-row")
        .role(Role::Row)
        .aria_row_index(2)
        .w_full()
        .child(SpanningCell {
            child: content.into_any_element(),
            columns,
        })
        .into_any_element()
}
fn table_root(
    id: ElementId,
    row_count: usize,
    column_count: usize,
    label: Option<SharedString>,
    appearance: &TableAppearance,
    runtime: gpui::Entity<Runtime>,
    children: impl IntoIterator<Item = AnyElement>,
) -> gpui::Stateful<Div> {
    let pointer = runtime.clone();
    let leave = runtime;
    let mut root = div()
        .id(id)
        .role(Role::Table)
        .aria_column_count(column_count)
        .aria_row_count(row_count)
        .flex()
        .flex_col()
        .w_full()
        .children(children)
        .on_mouse_move(move |event, _, cx| {
            pointer.update(cx, |state, cx| {
                if state.move_pointer(event.position) {
                    cx.notify();
                }
            })
        })
        .on_hover(move |over, window, cx| {
            leave.update(cx, |state, cx| {
                if *over {
                    if state.move_pointer(window.mouse_position()) {
                        cx.notify();
                    }
                } else if !state.keyboard_owner && state.pointer.take().is_some() {
                    cx.notify();
                }
            })
        });
    root.style().refine(&appearance.root);
    if let Some(label) = label {
        root = root.aria_label(label);
    }
    root
}
fn present(
    child: AnyElement,
    runtime: gpui::Entity<Runtime>,
    presentation: TablePresentation,
    active: Option<ElementId>,
) -> AnyElement {
    crate::popup::PresentationLayers {
        clip: crate::popup::PresentationLayerClip::Inherited,
        child,
        behind: presentation.behind,
        above: presentation.above,
        snapshot: Rc::new(move |bounds, window, cx| {
            runtime.update(cx, |state, cx| {
                state.bounds = bounds;
                let measured = state.snapshot(window, cx);
                if measured.decorative_active_id != active {
                    cx.notify();
                }
                measured
            })
        }),
    }
    .into_any_element()
}
fn validate_columns(columns: &[TableColumn]) {
    assert!(!columns.is_empty(), "Table requires at least one column");
    for (index, column) in columns.iter().enumerate() {
        assert!(
            !columns[..index].iter().any(|prior| prior.id == column.id),
            "Table column IDs must be unique: {:?}",
            column.id
        );
        assert!(
            match column.sizing {
                TableColumnWidth::Auto => true,
                TableColumnWidth::Fixed(width) => f32::from(width).is_finite() && width >= px(0.),
                TableColumnWidth::Flex(weight) => weight.is_finite() && weight > 0.,
            },
            "Table column sizing must be finite and nonnegative (positive for flex): {:?}",
            column.id
        );
    }
}

/// A semantic table with controlled selection and no implicit grid keyboard navigation.
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    columns: Vec<TableColumn>,
    rows: Vec<TableRow>,
    empty: Option<TableEmpty>,
    selected: Vec<ElementId>,
    appearance: TableAppearance,
    presentation: TablePresentation,
    label: Option<SharedString>,
}
impl Table {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            columns: vec![],
            rows: vec![],
            empty: None,
            selected: vec![],
            appearance: TableAppearance::default(),
            presentation: TablePresentation::new(),
            label: None,
        }
    }
    pub fn columns(mut self, columns: impl IntoIterator<Item = TableColumn>) -> Self {
        self.columns = columns.into_iter().collect();
        self
    }
    pub fn rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        self.rows = rows.into_iter().collect();
        self
    }
    pub fn empty(mut self, empty: TableEmpty) -> Self {
        self.empty = Some(empty);
        self
    }
    pub fn selected<I: Into<ElementId>>(mut self, selected: impl IntoIterator<Item = I>) -> Self {
        self.selected = selected.into_iter().map(Into::into).collect();
        self
    }
    pub fn appearance(mut self, appearance: TableAppearance) -> Self {
        self.appearance = appearance;
        self
    }
    /// Omits the header row for documents containing only body cells.
    pub fn without_header(mut self) -> Self {
        self.appearance.header.display = Some(gpui::Display::None);
        self
    }
    pub fn presentation(mut self, presentation: TablePresentation) -> Self {
        self.presentation = presentation;
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    fn validate(&self) {
        validate_columns(&self.columns);
        for (index, row) in self.rows.iter().enumerate() {
            assert_eq!(
                row.cells.len(),
                self.columns.len(),
                "Table row {:?} must have one cell per column",
                row.id
            );
            assert!(
                !self.rows[..index].iter().any(|prior| prior.id == row.id),
                "Table row IDs must be unique: {:?}",
                row.id
            );
        }
        assert!(
            self.appearance.row_height >= px(0.),
            "Table row height must be nonnegative"
        );
    }
}
impl Styled for Table {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.appearance.root
    }
}
impl RenderOnce for Table {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.validate();
        let has_empty = self.rows.is_empty() && self.empty.is_some();
        let runtime = window.use_keyed_state((self.id.clone(), "table-runtime"), cx, |_, _| {
            Runtime::new()
        });
        runtime.update(cx, |state, cx| {
            state.visible_range = None;
            state
                .rows
                .retain(|registered| self.rows.iter().any(|row| row.id == registered.id));
            for (index, row) in self.rows.iter().enumerate() {
                state.register(
                    index,
                    row.id.clone(),
                    self.selected.contains(&row.id),
                    window,
                    cx,
                );
            }
            state.rows.sort_by_key(|row| row.index);
        });
        let facts = runtime.read(cx).snapshot(window, cx);
        let sizing = self
            .columns
            .iter()
            .map(|column| column.sizing)
            .collect::<Vec<_>>();
        let mut intrinsic = vec![(px(0.), px(0.)); sizing.len()];
        let mut inherited = gpui::Style::default();
        inherited.refine(&self.appearance.root);
        let mut header_style = inherited.clone();
        header_style.refine(&self.appearance.header);
        let mut body_style = inherited.clone();
        body_style.refine(&self.appearance.body);
        body_style.refine(&self.appearance.row);
        let mut headers = Vec::new();
        for (index, column) in self.columns.into_iter().enumerate() {
            let cell = semantic_cell(
                format!("kinu-table-{:?}-header-{:?}", self.id, column.id).into(),
                Role::ColumnHeader,
                index,
                column.header,
                &self.appearance.header_cell,
            );
            let measured = window.with_element_namespace(self.id.clone(), |window| {
                window.with_element_namespace((self.id.clone(), "header"), |window| {
                    window.with_text_style(header_style.text_style().cloned(), |window| {
                        MeasuredCell::new(cell, index, &mut intrinsic, window, cx)
                    })
                })
            });
            headers.push(measured);
        }
        let mut rows = Vec::new();
        for (index, row) in self.rows.into_iter().enumerate() {
            let row_style = row_style(
                &self.appearance,
                &self.presentation,
                &facts.rows[index],
                window,
                cx,
            );
            let mut measured_style = body_style.clone();
            measured_style.refine(&row_style);
            let mut cells = Vec::new();
            for (column, content) in row.cells.into_iter().enumerate() {
                let cell = semantic_cell(
                    format!("kinu-table-{:?}-row-{:?}-cell-{column}", self.id, row.id).into(),
                    Role::Cell,
                    column,
                    content,
                    &self.appearance.cell,
                );
                let measured = window.with_element_namespace(self.id.clone(), |window| {
                    window.with_element_namespace((self.id.clone(), "body"), |window| {
                        window.with_element_namespace(row.id.clone(), |window| {
                            window.with_text_style(measured_style.text_style().cloned(), |window| {
                                MeasuredCell::new(cell, column, &mut intrinsic, window, cx)
                            })
                        })
                    })
                });
                cells.push(measured);
            }
            rows.push((index, row.id, cells, row_style));
        }
        let header = header_row(
            self.id.clone(),
            &self.appearance,
            runtime.read(cx).header_bounds.clone(),
            headers.into_iter().enumerate().map(|(index, cell)| {
                column_frame(cell, sizing[index], intrinsic[index]).into_any_element()
            }),
        );
        let mut body = div()
            .id((self.id.clone(), "body"))
            .role(Role::RowGroup)
            .flex()
            .flex_col()
            .w_full();
        body.style().refine(&self.appearance.body);
        let body_bounds = runtime.read(cx).body_bounds.clone();
        body = body.on_prepainted(move |bounds, window, _| {
            body_bounds.set(Some(window.element_to_window(bounds)))
        });
        for (index, id, cells, row_style) in rows {
            let registration = &runtime.read(cx).rows[index];
            let owner = RowOwner {
                focus: registration.focus.clone(),
                bounds: registration.bounds.clone(),
                selected: registration.selected,
            };
            let element = render_row(
                id,
                index,
                owner,
                &self.appearance,
                row_style,
                cells.into_iter().enumerate().map(|(column, cell)| {
                    column_frame(cell, sizing[column], intrinsic[column]).into_any_element()
                }),
            );
            body = body.child(element);
        }
        if facts.rows.is_empty() {
            if let Some(empty) = self.empty {
                body = body.child(empty_row(empty, sizing.len(), &self.appearance));
            }
        }
        let root = table_root(
            self.id,
            facts.rows.len() + 1 + usize::from(has_empty),
            sizing.len(),
            self.label,
            &self.appearance,
            runtime.clone(),
            [header, body.into_any_element()],
        );
        present(
            root.into_any_element(),
            runtime,
            self.presentation,
            facts.decorative_active_id,
        )
    }
}


#[cfg(test)]
#[path = "table/tests.rs"]
mod tests;
