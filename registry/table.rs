use crate::ui::utils::{
    table_style::{scheme, table_parts},
    presentation::ComponentTheme,
};
use gpui::{App, ElementId, IntoElement, Window, div, prelude::*, px};
use kinu_ui::{Table, TableEmpty};

/// A semantic native table with editable Flow colors, typography and row presentation.
pub fn table_with_tokens(id: impl Into<ElementId>, tokens: ComponentTheme, window: &Window, cx: &App) -> Table {
    let id = id.into();
    let (appearance, presentation) = table_parts(id.clone(), tokens, window, cx);
    Table::new(id)
        .appearance(appearance)
        .presentation(presentation)
}

/// Empty table content with an optional action, retaining the table's row-height reservation.
pub fn table_empty_with_tokens(
    title: impl Into<gpui::SharedString>,
    description: impl Into<gpui::SharedString>,
    action: impl IntoElement,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> TableEmpty {
    let colors = tokens.extras(scheme(window, cx));
    TableEmpty::new(
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .child(
                div()
                    .text_color(gpui::Hsla::from(colors.foreground))
                    .font_weight(tokens.typography.semibold.weight)
                    .font_variations(tokens.typography.semibold.variations())
                    .child(title.into()),
            )
            .child(div().text_color(gpui::Hsla::from(colors.muted_foreground)).child(description.into()))
            .child(div().mt(px(8.)).child(action)),
    )
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn table(
    id: impl Into<ElementId>,
    window: &Window,
    cx: &App,
) -> Table {
    table_with_tokens(id, ComponentTheme::current(cx), window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn table_empty(
    title: impl Into<gpui::SharedString>,
    description: impl Into<gpui::SharedString>,
    action: impl IntoElement,
    window: &Window,
    cx: &App,
) -> TableEmpty {
    table_empty_with_tokens(title, description, action, ComponentTheme::current(cx), window, cx)
}
