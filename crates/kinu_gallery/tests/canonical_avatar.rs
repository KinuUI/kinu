pub use kinu_gallery_theme as theme;
use gpui::{Context, IntoElement, Render, StyleRefinement, Styled, TestAppContext, Window};
#[gpui::test]
fn portrait_image_keeps_square_avatar_layout(cx: &mut TestAppContext) {
    struct Portrait;
    impl Render for Portrait {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let source = std::sync::Arc::new(gpui::Image::from_bytes(
                gpui::ImageFormat::Jpeg,
                include_bytes!(
                    "../../gpui/examples/image/exif-orientation-rotate-180.jpg"
                )
                .to_vec(),
            ));
            kinu_gallery_components::ui::avatar::Avatar::new("portrait-layout")
                .image(source)
                .image_style(StyleRefinement::default().bg(gpui::red()))
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Portrait);
    for _ in 0..5 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    cx.update(|window, _| {
        let image = window
            .painted_quads()
            .into_iter()
            .find(|quad| quad.background.as_solid() == Some(gpui::red()))
            .expect("loaded image background must paint");
        let side = gpui::px(32.).scale(window.scale_factor());
        assert_eq!(image.bounds.size, gpui::size(side, side));
    });
}

#[gpui::test]
fn fallback_sizes_keep_square_geometry_and_one_accessible_name(cx: &mut TestAppContext) {
    use gpui::{ParentElement, div};
    use kinu_gallery_components::ui::avatar::{Avatar, AvatarSize};
    struct Sizes;
    impl Render for Sizes {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().gap(gpui::px(12.)).children([
                ("small", AvatarSize::Sm), ("default", AvatarSize::Default), ("large", AvatarSize::Lg),
            ].map(|(id, size)| Avatar::new(id).size(size).accessibility_label(id).fallback("O")))
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Sizes);
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.run_until_parked();
    for scheme in [kinu_ui::ColorScheme::Light, kinu_ui::ColorScheme::Dark] {
        cx.update(|window, cx| {
            kinu_ui::ColorScheme::set_override(Some(scheme), cx);
            window.draw(cx).clear(cx);
            let color = gpui::Hsla::from(theme::Theme::current(window, cx).muted);
            let scale = window.scale_factor();
            let mut sizes = window.painted_quads().into_iter().filter(|q| q.background.as_solid() == Some(color)).map(|q| {
                assert_eq!(q.bounds.size.width, q.bounds.size.height);
                q.bounds.size.width.0 / scale
            }).collect::<Vec<_>>();
            sizes.sort_by(f32::total_cmp);
            assert_eq!(sizes, vec![24.,32.,40.]);
            let tree: serde_json::Value = serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
            for name in ["small", "default", "large"] {
                assert_eq!(tree["nodes"].as_object().unwrap().values().filter(|n| n["aria"]["label"] == name).count(), 1);
            }
        });
    }
}
