use gpui::{
    AppContext, Context, IntoElement, Render, TestAppContext, VisualTestContext, Window, div,
    prelude::*, px,
};
use kinu_gallery_components::ui::{
    utils::presentation::{ControlSize, ComponentTheme},
    table::table_with_tokens as table,
};
use kinu_ui::{TableColumn, TableRow};
#[path = "support/view.rs"]
mod view;

fn nodes(cx: &mut VisualTestContext, role: &str) -> Vec<gpui::accesskit::Node> {
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
            &window.debug_a11y_tree_json().expect("Table AX JSON"),
        )
        .expect("Valid table AX JSON");
        tree["nodes"]
            .as_object()
            .expect("AX nodes")
            .values()
            .filter(|node| node["aria"]["role"] == role)
            .map(|node| {
                gpui::accesskit::NodeId(
                    node["accesskit_id"]
                        .as_str()
                        .expect("Node ID")
                        .parse()
                        .expect("Numeric node ID"),
                )
            })
            .map(|id| window.debug_a11y_node(id).expect("Actual table node"))
            .collect()
    })
}

#[gpui::test]
fn basic_reference_example_has_one_table_with_shared_auto_columns(cx: &mut TestAppContext) {
    cx.update(|cx| view::install_theme(cx));
    let (_, cx) =
        view::host_with_width(cx, || kinu_gallery_components::table::TablePreview, px(566.));
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("Table AX activation")
    });
    view::draw(cx);
    let tables = nodes(cx, "Table");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].label(), Some("Members"));
    let headers = nodes(cx, "ColumnHeader");
    assert_eq!(headers.len(), 3);
    let cells = nodes(cx, "Cell");
    assert_eq!(cells.len(), 9);
    let mut widths = headers
        .iter()
        .map(|node| node.bounds().expect("Header bounds").width())
        .collect::<Vec<_>>();
    widths.sort_by(f64::total_cmp);
    assert!(
        widths[2] > widths[0],
        "Auto columns must retain content-dependent widths"
    );
    for header in &headers {
        let column = header.column_index().expect("Header column");
        let bounds = header.bounds().unwrap();
        for cell in cells
            .iter()
            .filter(|cell| cell.column_index() == Some(column))
        {
            let cell = cell.bounds().unwrap();
            assert!(
                (cell.x0 - bounds.x0).abs() < 0.01,
                "Header/body column left edges must match: header={bounds:?}, cell={cell:?}"
            );
            assert!(
                (cell.width() - bounds.width()).abs() < 0.01,
                "Header/body column widths must match: header={bounds:?}, cell={cell:?}"
            );
        }
    }
    let scale = cx.update(|window, _| window.scale_factor() as f64);
    for row in nodes(cx, "Row") {
        assert!(
            (row.bounds().expect("Row bounds").height() / scale - 37.).abs() < 0.01,
            "Default row must contain a 20px line box, 16px padding and a 1px rule: row={row:?}"
        );
    }
}

struct DensityFixture {
    compact: bool,
}
impl Render for DensityFixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        if self.compact {
            tokens.size = ControlSize::Compact;
        }
        div().w_full().child(
            table("density", tokens, window, cx)
                .columns([
                    TableColumn::new("name", "Name"),
                    TableColumn::new("role", "Role"),
                ])
                .rows([TableRow::new("alice", ["Alice", "Engineer"])]),
        )
    }
}
#[gpui::test]
fn compact_uses_the_same_column_and_semantic_contract_at_29px(cx: &mut TestAppContext) {
    cx.update(|cx| view::install_theme(cx));
    let (_, cx) = view::host_with_width(cx, || DensityFixture { compact: true }, px(566.));
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("Table AX activation")
    });
    view::draw(cx);
    let scale = cx.update(|window, _| window.scale_factor() as f64);
    for row in nodes(cx, "Row") {
        assert!(
            (row.bounds().expect("Row bounds").height() / scale - 29.).abs() < 0.01,
            "Compact row must contain an 18px line box, 10px padding and a 1px rule: row={row:?}"
        );
    }
}
#[gpui::test]
fn empty_reference_example_spans_columns_and_keeps_its_action(cx: &mut TestAppContext) {
    cx.update(|cx| view::install_theme(cx));
    let (_, cx) = view::host_with_width(
        cx,
        || kinu_gallery_components::table_empty::TableEmptyPreview,
        px(566.),
    );
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("Table AX activation")
    });
    view::draw(cx);
    let table = nodes(cx, "Table");
    assert_eq!(table[0].row_count(), Some(2));
    let cells = nodes(cx, "Cell");
    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0].column_span(), Some(3));
    let table_bounds = table[0].bounds().unwrap();
    let empty = cells[0].bounds().unwrap();
    assert!((empty.width() - table_bounds.width()).abs() < 0.01);
    assert!(empty.height() >= 111.);
    assert!(
        nodes(cx, "Button")
            .iter()
            .any(|button| button.label() == Some("Invite people"))
    );
}

#[gpui::test]
fn large_dataset_example_keeps_shared_columns_and_bounded_semantic_rows(cx: &mut TestAppContext) {
    cx.update(|cx| view::install_theme(cx));
    let (_, cx) = view::host_with_width(
        cx,
        || kinu_gallery_components::data_table::DataTablePreview,
        px(566.),
    );
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("DataTable AX activation")
    });
    view::draw(cx);
    let tables = nodes(cx, "Table");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].row_count(), Some(10_001));
    let rows = nodes(cx, "Row");
    assert!(
        rows.len() < 20,
        "Only viewport rows belong in the mounted AX tree"
    );
    let headers = nodes(cx, "ColumnHeader");
    let cells = nodes(cx, "Cell");
    assert_eq!(headers.len(), 3);
    assert!(!cells.is_empty() && cells.len() < 60);
    for header in &headers {
        let column = header.column_index().expect("Header column");
        let bounds = header.bounds().expect("Header bounds");
        for cell in cells
            .iter()
            .filter(|cell| cell.column_index() == Some(column))
        {
            let cell = cell.bounds().expect("Visible cell bounds");
            assert!((cell.x0 - bounds.x0).abs() < 0.01);
            assert!((cell.width() - bounds.width()).abs() < 0.01);
        }
    }
}

#[gpui::test]
fn virtual_selection_fill_stays_on_the_selected_rows_after_viewport_clipping(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| view::install_theme(cx));
    let (_, cx) = view::host_with_width(
        cx,
        || kinu_gallery_components::data_table::DataTablePreview,
        px(566.),
    );
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("DataTable AX activation")
    });
    view::draw(cx);
    let rows = nodes(cx, "Row");
    let first = rows
        .iter()
        .find(|row| row.row_index() == Some(4))
        .expect("First selected member")
        .bounds()
        .unwrap();
    let second = rows
        .iter()
        .find(|row| row.row_index() == Some(5))
        .expect("Second selected member")
        .bounds()
        .unwrap();
    let table = nodes(cx, "Table")[0].bounds().unwrap();
    let quads = cx.update(|window, _| window.painted_quads());
    let fill = quads
        .iter()
        .find(|quad| {
            (f64::from(quad.bounds.size.width.0) - table.width()).abs() < 0.1
                && (f64::from(quad.bounds.size.height.0) - (second.y1 - first.y0)).abs() < 0.1
                && quad.corner_radii.top_left.0 > 0.
        })
        .expect("Merged selected-row fill must be painted");
    assert!(
        (f64::from(fill.bounds.origin.y.0) - first.y0).abs() < 0.1,
        "Viewport clipping must preserve row coordinates: fill={:?}, selected={first:?}",
        fill.bounds
    );
}

#[gpui::test]
fn default_table_tracks_application_density_changes_without_an_explicit_token_argument(
    cx: &mut TestAppContext,
) {
    cx.update(view::install_theme);
    let (_, visual) = view::host_with_width(
        cx,
        || kinu_gallery_components::table::TablePreview,
        px(566.),
    );
    visual.update(|window, _| {
        window.simulate_a11y_activation().expect("Table AX activation");
    });
    view::draw(visual);
    let scale = visual.update(|window, _| window.scale_factor() as f64);
    let initial = nodes(visual, "Row");
    assert!(!initial.is_empty());
    assert!(initial.iter().all(|row| {
        (row.bounds().expect("Default row bounds").height() / scale - 37.).abs() < 0.01
    }));
    visual.update(|_, cx| {
        let mut palette = view::theme_palette();
        std::sync::Arc::make_mut(palette.components.as_mut().expect("Flow settings"))
            .size = kinu_gallery_theme::SizeSetting::Compact;
        palette.apply(cx);
    });
    view::draw(visual);
    let compact = nodes(visual, "Row");
    assert_eq!(compact.len(), initial.len());
    assert!(compact.iter().all(|row| {
        (row.bounds().expect("Updated row bounds").height() / scale - 29.).abs() < 0.01
    }), "Default Table must read the updated application density after theme.apply");
}
