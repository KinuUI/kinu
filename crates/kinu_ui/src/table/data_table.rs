use super::*;
use std::collections::HashSet;

type DataRowFactory = Rc<dyn Fn(usize, &mut Window, &mut App) -> TableRow>;

/// A fixed-height virtual table. Columns must have explicit fixed widths or flex weights.
/// The row factory is lazy; the native list also generates its single measurement probe.
/// Cell focus is not retained when its row leaves the viewport.
#[derive(IntoElement)]
pub struct DataTable {
    id: ElementId,
    row_count: usize,
    factory: DataRowFactory,
    columns: Vec<TableColumn>,
    viewport_height: Option<Pixels>,
    scroll: Option<gpui::UniformListScrollHandle>,
    selected: HashSet<ElementId>,
    appearance: TableAppearance,
    presentation: TablePresentation,
    empty: Option<TableEmpty>,
    label: Option<SharedString>,
    scrollbars: Vec<crate::scroll_area::ScrollAreaScrollbar>,
    scroll_fade: Option<crate::scroll_area::ScrollFade>,
}
impl DataTable {
    pub fn new(
        id: impl Into<ElementId>,
        row_count: usize,
        row_factory: impl Fn(usize, &mut Window, &mut App) -> TableRow + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            row_count,
            factory: Rc::new(row_factory),
            columns: Vec::new(),
            viewport_height: None,
            scroll: None,
            selected: HashSet::new(),
            appearance: TableAppearance::default(),
            presentation: TablePresentation::new(),
            empty: None,
            label: None,
            scrollbars: Vec::new(),
            scroll_fade: None,
        }
    }
    pub fn columns(mut self, columns: impl IntoIterator<Item = TableColumn>) -> Self {
        self.columns = columns.into_iter().collect();
        self
    }
    /// Height of the scrollable body, excluding the header.
    pub fn viewport_height(mut self, height: Pixels) -> Self {
        self.viewport_height = Some(height);
        self
    }
    pub fn track_scroll(mut self, scroll: &gpui::UniformListScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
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
    pub fn presentation(mut self, presentation: TablePresentation) -> Self {
        self.presentation = presentation;
        self
    }
    pub fn empty(mut self, empty: TableEmpty) -> Self {
        self.empty = Some(empty);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Decorates the native list's existing scroll owner with a shared Scroll Area scrollbar.
    pub fn scrollbar(mut self, scrollbar: crate::scroll_area::ScrollAreaScrollbar) -> Self {
        self.scrollbars.push(scrollbar);
        self
    }
    /// Fades the scrollable body with the shared Scroll Area presentation.
    /// The header, outer surface, and scrollbar remain outside the mask.
    /// Omit this setting to keep the viewport unfaded.
    pub fn scroll_fade(mut self, fade: crate::scroll_area::ScrollFade) -> Self {
        self.scroll_fade = Some(fade);
        self
    }
    pub(super) fn validate(&self) -> Pixels {
        validate_columns(&self.columns);
        assert!(
            self.columns
                .iter()
                .all(|column| column.sizing != TableColumnWidth::Auto),
            "DataTable requires explicit Fixed or Flex columns; Auto would require generating every row"
        );
        assert!(
            f32::from(self.appearance.row_height).is_finite()
                && self.appearance.row_height > px(0.),
            "DataTable requires a finite positive appearance.row_height"
        );
        let height = self
            .viewport_height
            .expect("DataTable requires viewport_height");
        assert!(
            f32::from(height).is_finite() && height > px(0.),
            "DataTable viewport_height must be finite and positive"
        );
        self.row_count
            .checked_add(1)
            .expect("DataTable row count including its header must fit usize");
        height
    }
}
impl Styled for DataTable {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.appearance.root
    }
}

/// Runs after the list's visible items are prepainted, so stale and probe registrations cannot leak into presentation.
struct VisibleRows {
    runtime: gpui::Entity<Runtime>,
}
impl gpui::UniformListDecoration for VisibleRows {
    fn compute(
        &self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: Point<Pixels>,
        _: Pixels,
        _: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.runtime.update(cx, |state, _| {
            state.rows.retain(|row| range.contains(&row.index));
            state.rows.sort_by_key(|row| row.index);
            state.visible_range = Some(range);
        });
        gpui::Empty.into_any_element()
    }
}
impl RenderOnce for DataTable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let viewport_height = self.validate();
        let has_empty = self.row_count == 0 && self.empty.is_some();
        let runtime =
            window.use_keyed_state((self.id.clone(), "data-table-runtime"), cx, |_, _| {
                Runtime::new()
            });
        runtime.update(cx, |state, _| {
            state.rows.retain(|row| row.index < self.row_count);
            state.visible_range = Some(
                state
                    .visible_range
                    .clone()
                    .unwrap_or(0..0)
                    .start
                    .min(self.row_count)
                    ..state
                        .visible_range
                        .as_ref()
                        .map_or(0, |range| range.end)
                        .min(self.row_count),
            );
        });
        let internal_scroll =
            window.use_keyed_state((self.id.clone(), "data-table-scroll"), cx, |_, _| {
                gpui::UniformListScrollHandle::new()
            });
        let scroll = self
            .scroll
            .unwrap_or_else(|| internal_scroll.read(cx).clone());
        if self.row_count == 0 {
            scroll.0.borrow().base_handle.set_offset(Point::default());
        }
        let sizing: Rc<[TableColumnWidth]> =
            self.columns.iter().map(|column| column.sizing).collect();
        let header_cells = self
            .columns
            .into_iter()
            .enumerate()
            .map(|(index, column)| {
                let cell = semantic_cell(
                    format!("kinu-table-{:?}-header-{:?}", self.id, column.id).into(),
                    Role::ColumnHeader,
                    index,
                    column.header,
                    &self.appearance.header_cell,
                );
                column_frame(cell, sizing[index], (px(0.), px(0.))).into_any_element()
            })
            .collect::<Vec<_>>();
        let header = header_row(
            self.id.clone(),
            &self.appearance,
            runtime.read(cx).header_bounds.clone(),
            header_cells,
        );
        let active = runtime.read(cx).snapshot(window, cx).decorative_active_id;
        let body_bounds = runtime.read(cx).body_bounds.clone();
        let mut body = div()
            .id((self.id.clone(), "body"))
            .role(Role::RowGroup)
            .w_full()
            .h(viewport_height)
            .flex_none()
            .on_prepainted(move |bounds, window, _| {
                body_bounds.set(Some(window.element_to_window(bounds)))
            });
        body.style().refine(&self.appearance.body);
        let appearance = Rc::new(self.appearance.clone());
        if self.row_count > 0 {
            let factory = self.factory;
            let rows_runtime = runtime.clone();
            let table_id = self.id.clone();
            let selected = self.selected;
            let row_presentation = self.presentation.clone();
            let columns = sizing.clone();
            let rows = gpui::uniform_list(
                (self.id.clone(), "rows"),
                self.row_count,
                move |range, window, cx| {
                    let mut ids = HashSet::new();
                    range
                        .map(|index| {
                            let row = factory(index, window, cx);
                            assert_eq!(
                                row.cells.len(),
                                columns.len(),
                                "DataTable row {:?} must have one cell per column",
                                row.id
                            );
                            assert!(
                                ids.insert(row.id.clone()),
                                "DataTable visible row IDs must be unique: {:?}",
                                row.id
                            );
                            let owner = rows_runtime.update(cx, |state, cx| {
                                state.register(
                                    index,
                                    row.id.clone(),
                                    selected.contains(&row.id),
                                    window,
                                    cx,
                                )
                            });
                            let facts = rows_runtime.read(cx).row_facts(&row.id, window, cx);
                            let style =
                                row_style(&appearance, &row_presentation, &facts, window, cx);
                            let row_id = row.id.clone();
                            let cells = row
                                .cells
                                .into_iter()
                                .enumerate()
                                .map(|(column, content)| {
                                    let cell = semantic_cell(
                                        format!(
                                            "kinu-table-{:?}-row-{:?}-cell-{column}",
                                            table_id, row_id
                                        )
                                        .into(),
                                        Role::Cell,
                                        column,
                                        content,
                                        &appearance.cell,
                                    );
                                    column_frame(cell, columns[column], (px(0.), px(0.)))
                                        .into_any_element()
                                })
                                .collect::<Vec<_>>();
                            render_row(row.id, index, owner, &appearance, style, cells)
                                .h(appearance.row_height)
                                .max_h(appearance.row_height)
                                .overflow_hidden()
                                .into_any_element()
                        })
                        .collect::<Vec<_>>()
                },
            )
            .w_full()
            .h(viewport_height)
            .with_sizing_behavior(gpui::ListSizingBehavior::Auto)
            .track_scroll(&scroll)
            .with_decoration(VisibleRows {
                runtime: runtime.clone(),
            });
            let viewport = crate::scroll_area::ScrollViewport::new(
                (self.id.clone(), "scroll-presentation").into(),
                scroll.0.borrow().base_handle.clone(),
                window,
                cx,
            );
            let mut decorated = viewport.presentation(rows);
            if let Some(fade) = self.scroll_fade {
                decorated = decorated.scroll_fade(fade);
            }
            for scrollbar in self.scrollbars {
                decorated = decorated.scrollbar(scrollbar);
            }
            body = body.child(decorated);
        } else if let Some(empty) = self.empty {
            body = body.child(empty_row(empty, sizing.len(), &self.appearance));
        }
        let root = table_root(
            self.id,
            self.row_count + 1 + usize::from(has_empty),
            sizing.len(),
            self.label,
            &self.appearance,
            runtime.clone(),
            [header, body.into_any_element()],
        );
        present(root.into_any_element(), runtime, self.presentation, active)
    }
}
