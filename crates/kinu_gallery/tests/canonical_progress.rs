pub use kinu_gallery_theme as theme;
pub mod ui {
    pub use kinu_gallery_components::ui::*;
}
use gpui::{Context, IntoElement, Render, TestAppContext, Window, div, prelude::*, px};
use kinu_ui::{ColorScheme, ProgressState};

mod subject {
    include!("../../../registry/progress.rs");
    pub fn semantics(progress: Progress, window: &mut Window, cx: &mut App) -> gpui::accesskit::Node {
        use gpui::Element as _;
        let element = progress.primitive.render(window, cx).into_element();
        let mut node = gpui::accesskit::Node::new(gpui::Role::ProgressIndicator);
        element.write_a11y_info(&mut node);
        node
    }
}
struct RangeExample;
impl Render for RangeExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ui::progress::Progress::new("range", ProgressState::new(Some(60.), 20., 100.))
            .label("Upload progress")
            .value_label("50%")
            .w(px(400.))
    }
}
#[gpui::test]
fn range_width_and_shared_theme_colors_reach_the_rendered_bar(cx: &mut TestAppContext) {
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| RangeExample);
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.executor().advance_clock(std::time::Duration::from_millis(200));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| {
            let colors = theme::Theme::current(window, cx);
            let scale = window.scale_factor();
            let quads = window.painted_quads();
            let track = quads.iter().find(|quad| quad.background.as_solid() == Some(colors.tint())).unwrap();
            let indicator = quads.iter().find(|quad| quad.background.as_solid() == Some(colors.brand.into())).unwrap();
            assert_eq!(track.bounds.size.width.0, 400. * scale);
            assert_eq!(indicator.bounds.size.width.0, 200. * scale);
            assert_eq!(track.bounds.size.height.0, 4. * scale);
            assert_eq!(track.bounds.origin, indicator.bounds.origin);
        });
    }
}
#[gpui::test]
fn existing_label_and_numeric_accessibility_contracts_are_preserved(cx: &mut TestAppContext) {
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| RangeExample);
    cx.update(|window, cx| {
        for value in [Some(60.), None] {
            let node = subject::semantics(
                subject::Progress::new("upload", ProgressState::new(value, 20., 100.))
                    .label("Upload progress").value_text("Uploading records"),
                window, cx,
            );
            assert_eq!(node.label(), Some("Upload progress"));
            assert_eq!(node.numeric_value(), value);
            assert_eq!(node.min_numeric_value(), Some(20.));
            assert_eq!(node.max_numeric_value(), Some(100.));
            assert_eq!(node.value(), Some("Uploading records"));
            assert!(!node.supports_action(gpui::accesskit::Action::Click));
            assert!(!node.supports_action(gpui::accesskit::Action::Focus));
        }
    });
}
