use gpui::{IntoElement, div, prelude::*, px, relative};
use kinu_ui::{Progress, ProgressState};

pub fn anatomy() -> impl IntoElement {
    let state = ProgressState::new(Some(20.), 0., 100.);
    Progress::new("export", state)
        .accessibility_label("Export data")
        .value_text("20%")
        .child(div().child("Export data"))
        .child(div().child("20%"))
        .child(
            div()
                .w(px(240.))
                .h(px(4.))
                .child(div().h_full().w(relative(0.2))),
        )
}
