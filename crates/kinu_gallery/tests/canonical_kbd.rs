pub use kinu_gallery_theme as theme;
use kinu_gallery_components::ui::kbd::{Kbd, KbdGroup};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, canvas, px};
#[gpui::test]
fn keyboard_hint_icons_have_a_default_size_and_preserve_explicit_sizes(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};
    struct Icons {
        default: Rc<Cell<Option<gpui::Size<gpui::Pixels>>>>,
        explicit: Rc<Cell<Option<gpui::Size<gpui::Pixels>>>>,
    }
    impl Render for Icons {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let default = self.default.clone();
            let explicit = self.explicit.clone();
            KbdGroup::new()
                .child(Kbd::new().icon(canvas(
                    move |bounds, _, _| {
                        default.set(Some(bounds.size));
                    },
                    |_, _, _, _| {},
                )))
                .child(
                    Kbd::new().icon(
                        canvas(
                            move |bounds, _, _| {
                                explicit.set(Some(bounds.size));
                            },
                            |_, _, _, _| {},
                        )
                        .size(px(18.)),
                    ),
                )
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let default = Rc::new(Cell::new(None));
    let explicit = Rc::new(Cell::new(None));
    let (_, cx) = cx.add_window_view({
        let default = default.clone();
        let explicit = explicit.clone();
        move |_, _| Icons { default, explicit }
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.focus_next(cx);
        assert!(window.focused(cx).is_none());
    });
    assert_eq!(default.get(), Some(gpui::size(px(12.), px(12.))));
    assert_eq!(explicit.get(), Some(gpui::size(px(18.), px(18.))));
}
