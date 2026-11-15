use super::*;

#[test]
fn collapse_keeps_first_last_link_and_current_page() {
    let widths = [50., 70., 90., 60., 80., 100.].map(px);
    assert_eq!(hidden_count(&widths, px(500.), Some(px(44.))), 0);
    assert_eq!(hidden_count(&widths, px(430.), Some(px(44.))), 1);
    assert_eq!(hidden_count(&widths, px(300.), Some(px(44.))), 3);
    assert_eq!(hidden_count(&widths, px(20.), Some(px(44.))), 3);
    assert_eq!(hidden_count(&widths, px(20.), None), 0);
}

#[test]
fn measured_ellipsis_and_half_pixel_tolerance_control_the_exact_boundary() {
    let widths = [40., 60., 60., 40.].map(px);
    assert_eq!(hidden_count(&widths, px(199.5), Some(px(20.))), 0);
    assert_eq!(hidden_count(&widths, px(199.4), Some(px(20.))), 1);
    for count in 0..=3 {
        assert_eq!(hidden_count(&widths[..count], px(0.), Some(px(20.))), 0);
    }
}

mod widget {
    use super::*;
    use gpui::{Context, Render, TestAppContext};
    use std::{cell::RefCell, rc::Rc};

    struct NaturalFixture {
        middle: bool,
        width: Rc<std::cell::Cell<Pixels>>,
        hidden: Rc<RefCell<Vec<usize>>>,
    }
    impl Render for NaturalFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let width = self.width.clone();
            let hidden = self.hidden.clone();
            let mut trail = Breadcrumb::new(
                "natural-trail",
                0..6,
                |_, _, _| div().w(px(50.)).h(px(28.)),
                move |parts, _, _| {
                    *hidden.borrow_mut() = parts.hidden;
                    div()
                        .id("natural-content")
                        .w_full()
                        .h(px(28.))
                        .on_prepainted(move |bounds, _, _| width.set(bounds.size.width))
                },
            )
            .w_auto();
            if self.middle {
                trail = trail.collapse_middle(|_, _| div().w(px(20.)).h(px(28.)));
            }
            div().w(px(700.)).flex().justify_center().child(trail)
        }
    }
    #[gpui::test]
    fn expanded_trail_retains_its_natural_width_inside_a_centered_preview(cx: &mut TestAppContext) {
        let width = Rc::new(std::cell::Cell::new(px(0.)));
        let hidden = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view(|_, _| NaturalFixture {
            middle: false,
            width: width.clone(),
            hidden: hidden.clone(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(width.get(), px(300.));
        assert!(hidden.borrow().is_empty());
    }
    #[gpui::test]
    fn controlled_middle_collapse_measures_only_the_first_last_two_and_ellipsis(
        cx: &mut TestAppContext,
    ) {
        let width = Rc::new(std::cell::Cell::new(px(0.)));
        let hidden = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view(|_, _| NaturalFixture {
            middle: true,
            width: width.clone(),
            hidden: hidden.clone(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(width.get(), px(170.));
        assert_eq!(*hidden.borrow(), [1, 2, 3]);
    }
    struct Fixture {
        width: Pixels,
        shown: Rc<RefCell<Vec<usize>>>,
        hidden: Rc<RefCell<Vec<usize>>>,
    }
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let shown = self.shown.clone();
            let hidden = self.hidden.clone();
            div().w(self.width).child(
                Breadcrumb::new(
                    "trail",
                    0..6,
                    |_, _, _| div().w(px(50.)).h(px(28.)),
                    move |parts, _, _| {
                        *hidden.borrow_mut() = parts.hidden;
                        *shown.borrow_mut() =
                            parts.leading.into_iter().chain(parts.trailing).collect();
                        div().h(px(28.))
                    },
                )
                .collapse(|_, _| div().w(px(20.)).h(px(28.))),
            )
        }
    }
    #[gpui::test]
    fn first_prepaint_and_resize_receive_the_resolved_owned_collection(cx: &mut TestAppContext) {
        let shown = Rc::new(RefCell::new(Vec::new()));
        let hidden = Rc::new(RefCell::new(Vec::new()));
        let (view, cx) = cx.add_window_view(|_, _| Fixture {
            width: px(210.),
            shown: shown.clone(),
            hidden: hidden.clone(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(*shown.borrow(), [0, 4, 5]);
        assert_eq!(*hidden.borrow(), [1, 2, 3]);
        view.update(cx, |view, cx| {
            view.width = px(400.);
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(*shown.borrow(), [0, 1, 2, 3, 4, 5]);
        assert!(hidden.borrow().is_empty());
    }

    struct LabelFixture {
        width: Pixels,
        handle: Option<BreadcrumbLabelHandle>,
    }
    impl Render for LabelFixture {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let label = BreadcrumbLabel::new(
                "measured-label",
                "A longer documentation step name",
                window,
                cx,
            );
            self.handle = Some(label.handle());
            div().w(self.width).child(label)
        }
    }
    #[gpui::test]
    fn label_cut_registration_uses_allocated_width_and_clears_after_resize(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, _| LabelFixture {
            width: px(24.),
            handle: None,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(view.read_with(cx, |view, cx| {
            view.handle.as_ref().expect("label handle").is_truncated(cx)
        }));
        view.update(cx, |view, cx| {
            view.width = px(1200.);
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(!view.read_with(cx, |view, cx| {
            view.handle.as_ref().expect("label handle").is_truncated(cx)
        }));
    }
}
