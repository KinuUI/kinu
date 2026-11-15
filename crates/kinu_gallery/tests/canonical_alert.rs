pub use kinu_gallery_theme as theme;
use kinu_gallery_components::ui::alert::Alert;
use gpui::{Context, IntoElement, Render, Styled, TestAppContext, Window, div, px};
use std::{cell::Cell, rc::Rc};
struct IconProbe {
    bounds: Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
}
impl Render for IconProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let measured = self.bounds.clone();
        Alert::new("native-alert")
            .title("Ready")
            .description("Your settings have been saved.")
            .icon(
                div()
                    .size(px(18.))
                    .on_prepainted(move |bounds, _, _| measured.set(Some(bounds))),
            )
            .w(px(320.))
    }
}
#[gpui::test]
fn alert_exposes_alert_role_preserves_icon_override_and_adds_no_focus_stop(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| theme::install(cx).unwrap());
    let bounds = Rc::new(Cell::new(None));
    let probe = bounds.clone();
    let (_, cx) = cx.add_window_view(|_, _| IconProbe { bounds: probe });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(
            window
                .debug_a11y_tree_json()
                .unwrap()
                .to_lowercase()
                .contains("alert")
        );
        window.focus_next(cx);
        assert!(window.focused(cx).is_none());
    });
    assert_eq!(bounds.get().unwrap().size, gpui::size(px(18.), px(18.)));
}

#[gpui::test]
fn alert_density_and_action_flow_follow_the_common_design_system(cx: &mut TestAppContext) {
    use gpui::{ParentElement, InteractiveElement};
    use theme::{ThemePalette, SizeSetting};
    struct Layout;
    impl Render for Layout {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(320.)).child(Alert::new("density-alert")
                .icon(div().debug_selector(|| "density-icon".into()))
                .title(div().h(px(20.)).debug_selector(|| "density-title".into()))
                .description(div().h(px(40.)).debug_selector(|| "density-description".into()))
                .action(div().w(px(100.)).h(px(28.)).debug_selector(|| "density-action".into())))
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Layout);
    for (size, inset, icon_size, gap, action_gap) in [
        (SizeSetting::Default,16.,20.,12.,8.),
        (SizeSetting::Compact,12.,16.,10.,6.),
    ] {
        cx.update(|_, cx| {
            let mut palette=ThemePalette::current(cx).clone();
            std::sync::Arc::make_mut(palette.components.as_mut().unwrap()).size=size;
            palette.apply(cx);
        });
        cx.update(|window,cx| window.draw(cx).clear(cx));
        let icon=cx.debug_bounds("density-icon").unwrap();
        let title=cx.debug_bounds("density-title").unwrap();
        let description=cx.debug_bounds("density-description").unwrap();
        let action=cx.debug_bounds("density-action").unwrap();
        assert_eq!(icon.size,gpui::size(px(icon_size),px(icon_size)));
        assert_eq!(icon.left(),px(inset));
        assert_eq!(title.left(),px(inset+icon_size+gap));
        assert_eq!(action.left(),title.left());
        assert_eq!(action.top()-description.bottom(),px(action_gap));
        assert!(action.right() <= px(320.-inset));
    }
}

#[gpui::test]
fn error_without_an_icon_keeps_its_semantic_fill_and_has_no_missing_title_gap(cx: &mut TestAppContext) {
    use gpui::{ParentElement, InteractiveElement};
    use kinu_gallery_components::ui::alert::AlertVariant;
    struct Message;
    impl Render for Message {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(320.)).child(Alert::new("error-without-icon")
                .variant(AlertVariant::Destructive)
                .description(div().h(px(20.)).debug_selector(|| "only-description".into())))
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Message);
    for scheme in [kinu_ui::ColorScheme::Light, kinu_ui::ColorScheme::Dark] {
        cx.update(|window,cx| {
            kinu_ui::ColorScheme::set_override(Some(scheme),cx);
            window.draw(cx).clear(cx);
            let fill=gpui::Hsla::from(theme::Theme::current(window,cx).destructive).opacity(0.12);
            assert!(window.painted_quads().iter().any(|q| q.background.as_solid()==Some(fill)));
        });
        let body=cx.debug_bounds("only-description").unwrap();
        assert_eq!(body.top(),px(16.));
        assert_eq!(body.left(),px(16.));
    }
}
