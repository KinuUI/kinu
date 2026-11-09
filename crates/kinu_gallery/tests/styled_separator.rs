use gpui::{
    Context, IntoElement, Orientation, Render, RenderOnce, TestAppContext, Window, div, prelude::*,
    px,
};
pub use kinu_gallery::theme;
use kinu_gallery::{theme::Theme, ui::separator::Separator};
use kinu_ui::{ColorScheme, SeparatorKind};

mod separator_source {
    include!("../../../registry/separator.rs");
    pub fn primitive(separator: Separator, window: &Window, cx: &App) -> kinu_ui::Separator {
        separator.into_primitive(window, cx)
    }
}
#[derive(Clone, Copy)]
enum Presentation {
    Standard,
    Customized,
}
struct Geometry {
    orientation: Orientation,
    kind: SeparatorKind,
    presentation: Presentation,
}
impl Render for Geometry {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let separator = match self.presentation {
            Presentation::Standard => Separator::new("separator"),
            Presentation::Customized => Separator::new("separator")
                .w(px(13.))
                .h(px(7.))
                .self_center()
                .bg(gpui::rgb(0x345678)),
        }
        .orientation(self.orientation)
        .kind(self.kind);
        div()
            .w(px(120.))
            .h(px(40.))
            .flex()
            .items_center()
            .child(separator)
            .child(div().w(px(20.)).h(px(1.)).flex_none())
    }
}
fn setup(cx: &mut TestAppContext) -> (gpui::Entity<Geometry>, &mut gpui::VisualTestContext) {
    cx.update(|cx| {
        theme::install(cx).expect("Valid bundled theme");
        ColorScheme::set_override(Some(ColorScheme::Light), cx);
    });
    let (view, cx) = cx.add_window_view(|_, _| Geometry {
        orientation: Orientation::Horizontal,
        kind: SeparatorKind::Semantic,
        presentation: Presentation::Standard,
    });
    draw(cx);
    (view, cx)
}
fn draw(cx: &mut gpui::VisualTestContext) {
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.run_until_parked();
}
fn quad(cx: &mut gpui::VisualTestContext) -> gpui::Quad {
    cx.update(|w, _| {
        let quads = w.painted_quads();
        assert_eq!(quads.len(), 1, "Only the separator paints a surface");
        quads[0]
    })
}
#[test]
fn cli_and_gallery_share_the_complete_editable_source() {
    let original = include_str!("../../../registry/separator.rs");
    let environment = kinu_cli::SourceEnvironment::new("nova", "neutral", "theme", "ui").unwrap();
    assert_eq!(
        kinu_cli::component_sources("separator", &environment).unwrap(),
        vec![original.to_owned()]
    );
    let custom =
        kinu_cli::SourceEnvironment::new("nova", "neutral", "appearance::theme", "widgets")
            .unwrap();
    let sources = kinu_cli::component_sources("separator", &custom).unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(
        sources[0],
        original.replacen(
            "use crate::theme::Theme;",
            "use crate::appearance::theme::Theme;",
            1
        )
    );
    use kinu_gallery::previews::components::separator as examples;
    for (source, compiled) in [
        (
            examples::HORIZONTAL_SOURCE,
            include_str!("../src/previews/components/separator/horizontal.rs"),
        ),
        (
            examples::VERTICAL_SOURCE,
            include_str!("../src/previews/components/separator/vertical.rs"),
        ),
        (
            examples::VERTICAL_MENU_SOURCE,
            include_str!("../src/previews/components/separator/vertical_menu.rs"),
        ),
        (
            examples::IN_LIST_SOURCE,
            include_str!("../src/previews/components/separator/in_list.rs"),
        ),
    ] {
        assert_eq!(source, compiled);
    }
    let _ = examples::anatomy::anatomy();
}
#[gpui::test]
fn border_token_geometry_shrink_and_stretch_follow_both_color_schemes(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            view.update(cx, |view, cx| {
                view.orientation = orientation;
                cx.notify();
            });
            draw(cx);
            let quad = quad(cx);
            let scale = cx.update(|w, _| w.scale_factor());
            let expected: gpui::Hsla = cx.update(|w, cx| Theme::current(w, cx).border.into());
            assert_eq!(quad.background.as_solid(), Some(expected));
            let (width, height) = match orientation {
                Orientation::Horizontal => (120., 1.),
                Orientation::Vertical => (1., 40.),
            };
            assert_eq!(quad.bounds.size.width.0, width * scale);
            assert_eq!(quad.bounds.size.height.0, height * scale);
        }
    }
    cx.update(|_, cx| {
        let mut palette = theme::ThemePalette::current(cx).clone();
        palette.light.border = gpui::Oklcha::new(0.7, 0.1, 250., 1.).into();
        palette.dark.border = gpui::Oklcha::new(0.6, 0.12, 150., 1.).into();
        palette.apply(cx);
    });
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        cx.update(|_, cx| ColorScheme::set_override(Some(scheme), cx));
        draw(cx);
        let expected: gpui::Hsla = cx.update(|w, cx| Theme::current(w, cx).border.into());
        assert_eq!(quad(cx).background.as_solid(), Some(expected));
    }
}
#[gpui::test]
fn styled_overrides_win_after_orientation_defaults(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    for orientation in [Orientation::Horizontal, Orientation::Vertical] {
        view.update(cx, |view, cx| {
            view.orientation = orientation;
            view.presentation = Presentation::Customized;
            cx.notify();
        });
        draw(cx);
        let quad = quad(cx);
        let scale = cx.update(|w, _| w.scale_factor());
        assert_eq!(quad.bounds.size.width.0, 13. * scale);
        assert_eq!(quad.bounds.size.height.0, 7. * scale);
        assert_eq!(quad.background.as_solid(), Some(gpui::rgb(0x345678).into()));
    }
}
#[gpui::test]
fn default_semantics_and_decorative_kind_keep_native_separator_contract(cx: &mut TestAppContext) {
    use gpui::Element as _;
    let (_, cx) = setup(cx);
    cx.update(|window, cx| {
        let element =
            separator_source::primitive(separator_source::Separator::new("default"), window, cx)
                .render(window, cx)
                .into_element();
        assert_eq!(element.a11y_role(), Some(gpui::Role::Splitter));
        let mut node = gpui::accesskit::Node::new(gpui::Role::Unknown);
        element.write_a11y_info(&mut node);
        assert_eq!(node.orientation(), Some(Orientation::Horizontal));
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            for kind in [SeparatorKind::Semantic, SeparatorKind::Decorative] {
                let element = separator_source::primitive(
                    separator_source::Separator::new("configured")
                        .orientation(orientation)
                        .kind(kind),
                    window,
                    cx,
                )
                .render(window, cx)
                .into_element();
                let mut node = gpui::accesskit::Node::new(gpui::Role::Unknown);
                element.write_a11y_info(&mut node);
                match kind {
                    SeparatorKind::Semantic => {
                        assert_eq!(element.a11y_role(), Some(gpui::Role::Splitter));
                        assert_eq!(node.orientation(), Some(orientation));
                    }
                    SeparatorKind::Decorative => assert_eq!(element.a11y_role(), None),
                }
                assert_eq!(node.numeric_value(), None);
                for action in [
                    gpui::accesskit::Action::Click,
                    gpui::accesskit::Action::Focus,
                    gpui::accesskit::Action::SetValue,
                ] {
                    assert!(!node.supports_action(action));
                }
            }
        }
    });
}
