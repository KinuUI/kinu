pub use kinu_gallery_theme as theme;
use kinu_gallery_components::ui::marker::{Marker, MarkerVariant};
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px};
#[gpui::test]
fn separator_keeps_the_supplied_icon_size_and_gives_both_rules_equal_space(
    cx: &mut TestAppContext,
) {
    struct Harness;
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Marker::new(
                "marker",
                div()
                    .w(px(40.))
                    .h(px(20.))
                    .debug_selector(|| "marker-content".into()),
            )
            .variant(MarkerVariant::Separator)
            .w(px(300.))
            .icon(div().size(px(18.)).debug_selector(|| "marker-icon".into()))
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Harness);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let icon = cx.debug_bounds("marker-icon").unwrap();
    let content = cx.debug_bounds("marker-content").unwrap();
    assert_eq!(icon.size.width, px(18.));
    assert!(icon.right() <= content.left());
    cx.update(|window, cx| {
        let color = gpui::Hsla::from(theme::Theme::current(window, cx).border);
        let scale = window.scale_factor();
        let lines = window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                quad.background.as_solid() == Some(color) && quad.bounds.size.height.0 / scale == 1.
            })
            .collect::<Vec<_>>();
        assert_eq!(lines.len(), 2, "two decorative separator rules");
        assert!(lines[0].bounds.size.width.0 > 0.);
        assert_eq!(lines[0].bounds.size.width, lines[1].bounds.size.width);
    });
}

#[gpui::test]
fn marker_hides_decorative_icon_semantics_without_hiding_its_content(cx: &mut TestAppContext) {
    use gpui::StatefulInteractiveElement;
    struct Harness;
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Marker::new(
                "marker",
                div()
                    .id("content")
                    .role(gpui::Role::Label)
                    .aria_label("Visible marker content")
                    .child("Explored 4 files"),
            )
            .icon(
                div()
                    .id("decorative-icon")
                    .role(gpui::Role::Button)
                    .aria_label("Decorative icon must stay hidden")
                    .size(px(16.)),
            )
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Harness);
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let tree: serde_json::Value =
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["label"] == "Visible marker content")
        );
        assert!(
            !nodes
                .values()
                .any(|node| node["aria"]["label"] == "Decorative icon must stay hidden")
        );
    });
}
