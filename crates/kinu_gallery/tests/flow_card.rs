pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::components::*;
    }
}

include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../registry/tests/card.rs"
));

#[cfg(target_os = "macos")]
mod actual_preview_layout {
    use gpui::{
        AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Pixels, Render,
        ScaledPixels, Styled, TestAppContext, Window, div, px, size,
    };
    use std::{cell::Cell, rc::Rc, sync::Arc};

    mod basic {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/components/card.rs"));
    }
    mod links {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/components/card_links.rs"
        ));
    }

    enum Example {
        Basic(Entity<basic::CardPreview>),
        Links(Entity<links::CardLinksPreview>),
    }
    enum ExampleKind {
        Basic,
        Links,
    }
    struct Host {
        example: Example,
        available: Rc<Cell<Bounds<Pixels>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let available = self.available.clone();
            let example = match &self.example {
                Example::Basic(view) => view.clone().into_any_element(),
                Example::Links(view) => view.clone().into_any_element(),
            };
            div().w(px(600.)).p(px(40.)).child(
                div()
                    .w(px(520.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .on_prepainted(move |bounds, _, _| available.set(bounds))
                    .child(example),
            )
        }
    }
    #[derive(Debug)]
    struct Layout {
        available: Bounds<Pixels>,
        first_divider: Option<Bounds<ScaledPixels>>,
        glyph_count: usize,
    }

    #[gpui::test]
    fn actual_links_preview_uses_the_same_available_width_as_the_basic_card_group(
        cx: &mut TestAppContext,
    ) {
    cx.update(crate::verification::install_theme);
        let mut cx = TestAppContext::build_with_text_system(
            cx.dispatcher.clone(),
            cx.test_function_name(),
            Arc::new(gpui_apple::AppleTextSystem::new()),
        );
        cx.update(|cx| {
            kinu_gallery::theme::install(cx).unwrap();
            crate::verification::install_theme(cx);
            crate::ui::utils::presentation::install_fonts(cx).unwrap();
        });
        let mut layouts = Vec::new();
        for kind in [ExampleKind::Basic, ExampleKind::Links] {
            let (host, visual) = cx.add_window_view(|_, cx| Host {
                example: match kind {
                    ExampleKind::Basic => Example::Basic(cx.new(basic::CardPreview::new)),
                    ExampleKind::Links => Example::Links(cx.new(links::CardLinksPreview::new)),
                },
                available: Rc::new(Cell::new(Bounds::default())),
            });
            visual.update(|window, _| window.activate_window());
            visual.run_until_parked();
            visual.simulate_resize(size(px(900.), px(1800.)));
            visual.simulate_scale_factor_change(1.);
            visual.run_until_parked();
            visual.update(|window, cx| window.draw(cx).clear(cx));
            visual.run_until_parked();
            visual.update(|window, cx| window.draw(cx).clear(cx));
            layouts.push(visual.update(|window, cx| {
                let divider_color = crate::verification::tokens()
                    .light_theme
                    .border
                    .opacity(0.6);
                let first_divider = window
                    .painted_quads()
                    .into_iter()
                    .filter(|quad| {
                        quad.bounds.size.height == px(1.).scale(window.scale_factor())
                            && quad.background.as_solid() == Some(divider_color)
                    })
                    .min_by(|left, right| {
                        left.bounds.origin.y.0.total_cmp(&right.bounds.origin.y.0)
                    })
                    .map(|quad| quad.bounds);
                Layout {
                    available: host.read(cx).available.get(),
                    first_divider,
                    glyph_count: window.painted_monochrome_sprites().len()
                        + window.painted_subpixel_sprites().len(),
                }
            }));
        }
        let basic = &layouts[0];
        let links = &layouts[1];
        assert_eq!(basic.available.size.width, px(520.));
        assert_eq!(links.available.size.width, basic.available.size.width);
        assert!(
            basic.glyph_count > 0 && links.glyph_count > 0,
            "Both actual previews must paint Apple glyphs: {layouts:?}"
        );
        let basic_divider = basic.first_divider.expect("Basic card divider");
        assert_eq!(basic_divider.size.width, px(520.).scale(1.));
        let links_divider = links.first_divider.unwrap_or_else(|| {
            panic!("Links card divider missing after real text layout: {layouts:?}")
        });
        assert_eq!(
            links_divider.size.width, basic_divider.size.width,
            "The same centered gallery parent must not collapse Links: {layouts:?}"
        );
        let basic_first_row = basic_divider.bottom().0 - f32::from(basic.available.origin.y);
        let links_first_row = links_divider.bottom().0 - f32::from(links.available.origin.y);
        assert!(
            links_first_row <= basic_first_row + 20.,
            "Documentation must not wrap to a vertical letter column: {layouts:?}"
        );
    }
}
