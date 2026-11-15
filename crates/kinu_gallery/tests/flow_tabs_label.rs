#![cfg(target_os = "macos")]

pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

use gpui::{Context, IntoElement, Render, Styled, TestAppContext, Window, div, px};
use kinu_gallery::ui::components::{
    tabs::{Tab, Tabs},
    tokens::ControlSize,
};
use std::sync::Arc;

struct LabelExample {
    active_label: bool,
    size: ControlSize,
}

impl Render for LabelExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = crate::verification::tokens();
        tokens.size = self.size;
        Tabs::new("shared-tab", Some(0_u8))
            .active_label(self.active_label)
            .tokens(tokens)
            .item(
                Tab::new("shared", 0, "Shared", div())
                    .icon(|size, _, _| div().size(size).into_any_element()),
            )
            .w(px(400.))
    }
}

#[gpui::test]
fn active_label_keeps_shared_glyphs_inside_the_vertical_clip(cx: &mut TestAppContext) {
    let mut cx = TestAppContext::build_with_text_system(
        cx.dispatcher.clone(),
        cx.test_function_name(),
        Arc::new(gpui_apple::AppleTextSystem::new()),
    );
    cx.update(|cx| {
        kinu_gallery::theme::install(cx).unwrap();
        crate::verification::install_theme(cx);
        kinu_gallery::ui::utils::presentation::install_fonts(cx).unwrap();
    });
    for size in [ControlSize::Default, ControlSize::Compact] {
        for active_label in [false, true] {
            let (_, visual) = cx.add_window_view(|_, _| LabelExample { active_label, size });
            for scale in [1., 2.] {
                visual.simulate_scale_factor_change(scale);
                visual.update(|window, cx| window.draw(cx).clear(cx));
                visual.run_until_parked();
                visual.update(|window, cx| {
                assert_eq!(window.scale_factor(), scale);
                window.draw(cx).clear(cx);
                let glyphs = window
                    .painted_monochrome_sprites()
                    .into_iter()
                    .map(|sprite| (sprite.bounds, sprite.content_mask.bounds))
                    .chain(
                        window
                            .painted_subpixel_sprites()
                            .into_iter()
                            .map(|sprite| (sprite.bounds, sprite.content_mask.bounds)),
                    )
                    .collect::<Vec<_>>();
                assert_eq!(glyphs.len(), 6, "Shared must paint six real glyphs");
                for (index, (bounds, mask)) in glyphs.into_iter().enumerate() {
                    assert!(
                        bounds.origin.y >= mask.origin.y && bounds.bottom() <= mask.bottom(),
                        "Shared glyph {index} is vertically clipped (active_label={active_label}, compact={}, scale={scale}): glyph={bounds:?}, clip={mask:?}",
                        size == ControlSize::Compact,
                    );
                }
            });
            }
        }
    }
}
