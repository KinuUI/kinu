pub use kinu_gallery_theme as theme;
pub mod ui { pub use kinu_gallery_components::ui::*; }
mod subject { include!("../../../registry/skeleton.rs"); }
use gpui::{Context, IntoElement, Render, Styled, TestAppContext, Window, div, px};
struct Empty;
impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div() }
}
#[gpui::test]
fn pulse_and_shared_presentation_follow_the_common_theme(cx: &mut TestAppContext) {
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Empty);
    for scheme in [kinu_ui::ColorScheme::Light, kinu_ui::ColorScheme::Dark] {
        cx.update(|window, cx| {
            kinu_ui::ColorScheme::set_override(Some(scheme), cx);
            let theme = theme::Theme::current(window, cx);
            let tokens = ui::utils::presentation::ComponentTheme::current(cx);
            let expected = gpui::StyleRefinement::default().bg(theme.accent).rounded(px(tokens.shape.radii(&tokens).item));
            let actual = subject::presentation(window, cx);
            assert_eq!(actual.background, expected.background);
            assert_eq!(actual.corner_radii, expected.corner_radii);
            let settings = theme::MotionSettings::current(cx).animations.skeleton;
            for (phase, expected) in [(0.,1.),(0.25,0.75),(0.5,0.5),(0.75,0.75),(1.,1.)] {
                assert!((subject::pulse_opacity(phase,1.,settings)-expected).abs()<0.001);
            }
            assert!((subject::pulse_opacity(0.,0.8,settings)-0.8).abs()<0.001);
        });
    }
}
#[gpui::test]
fn complete_existing_example_keeps_avatar_and_text_dimensions(cx: &mut TestAppContext) {
    cx.update(|cx| { theme::install(cx).unwrap(); cx.set_reduce_motion(true); });
    let (_, cx) = cx.add_window_view(|_, _| kinu_gallery_components::skeleton::BasicSkeletonExample::new());
    for scheme in [kinu_ui::ColorScheme::Light, kinu_ui::ColorScheme::Dark] {
        cx.update(|window, cx| {
            kinu_ui::ColorScheme::set_override(Some(scheme), cx);
            window.draw(cx).clear(cx);
            let scale=window.scale_factor();
            let theme=theme::Theme::current(window,cx);
            let quads=window.painted_quads();
            let sizes: Vec<_>=quads.iter().filter(|q| q.background.as_solid()==Some(theme.accent.into())).map(|q| (q.bounds.size.width.0/scale,q.bounds.size.height.0/scale)).collect();
            for size in [(48.,48.),(250.,16.),(200.,16.)] { assert!(sizes.contains(&size), "missing {size:?} in {sizes:?}"); }
        });
    }
}
