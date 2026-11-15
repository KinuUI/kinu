pub use kinu_gallery_theme as theme;

#[path = "support/view.rs"]
pub mod verification;

pub mod ui {
    pub use kinu_gallery_components::ui::*;
    pub mod components {
        pub use kinu_gallery::ui::components::*;
        pub mod checkbox_group {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../registry/checkbox_group.rs"
            ));
            mod tests {
                include!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../registry/tests/checkbox_group.rs"
                ));
            }
        }
    }
}

struct InheritedLabelLayout {
    white_space: gpui::WhiteSpace,
    height: std::rc::Rc<std::cell::Cell<gpui::Pixels>>,
}
impl gpui::Render for InheritedLabelLayout {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{InteractiveElement, ParentElement, Styled};
        let height = self.height.clone();
        let label = kinu_gallery_components::ui::utils::selection::choice_label(
            "One two three four".into(),
            false,
            false,
            kinu_gallery_components::ui::utils::presentation::ComponentTheme::current(cx),
            window,
            cx,
        );
        let mut root = gpui::div()
            .w(gpui::px(45.))
            .flex()
            .flex_col()
            .child(label)
            .on_prepainted(move |bounds, _, _| height.set(bounds.size.height));
        root.text_style().white_space = Some(self.white_space);
        gpui::div().flex().items_start().child(root)
    }
}

#[gpui::test]
fn shared_choice_labels_preserve_wrapping_for_groups_and_single_lines_for_time(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        kinu_gallery_theme::install(cx).unwrap();
    });
    let mut heights = Vec::new();
    for white_space in [gpui::WhiteSpace::Normal, gpui::WhiteSpace::Nowrap] {
        let height = std::rc::Rc::new(std::cell::Cell::new(gpui::px(0.)));
        let measured = height.clone();
        let (_, window) = cx.add_window_view(|_, _| InheritedLabelLayout {
            white_space,
            height: measured,
        });
        window.update(|window, cx| window.draw(cx).clear(cx));
        heights.push(height.get());
    }
    assert!(
        heights[0] > heights[1],
        "Group labels retain multiple lines while an explicit single-line parent is respected: {heights:?}"
    );
    assert!(heights[1] > gpui::px(0.));
}
