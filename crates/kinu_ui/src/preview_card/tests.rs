use super::*;
use crate::test_support::{draw, key};
use gpui::{
    Bounds, Context, Entity, FocusHandle, InteractiveElement, Modifiers, ParentElement, Pixels,
    Render, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use std::{cell::RefCell, rc::Rc, time::Duration};

gpui::actions!(preview_card_fixture, [Next]);
struct Fixture {
    open: bool,
    accept: bool,
    shown: bool,
    requests: Vec<(bool, PreviewCardOpenChangeReason)>,
    trigger: FocusHandle,
    inside: FocusHandle,
    after: FocusHandle,
    inner_clicks: usize,
    bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div()
            .key_context("PreviewCardFixture")
            .p(px(40.))
            .flex()
            .flex_col()
            .on_action(|_: &Next, window, cx| window.focus_next(cx));
        if self.shown {
            let trigger = Button::new("trigger")
                .track_focus(&self.trigger)
                .w(px(100.))
                .h(px(28.))
                .accessibility_label("Preview link")
                .child("Preview link");
            let mut trigger = trigger;
            trigger.control.element = trigger.control.element.debug_selector(|| "trigger".into());
            let measured = self.bounds.clone();
            let content = div()
                .w(px(160.))
                .h(px(100.))
                .on_prepainted(move |bounds, window, _| {
                    *measured.borrow_mut() = Some(window.element_to_window(bounds))
                })
                .child(
                    Button::new("inside")
                        .track_focus(&self.inside)
                        .w(px(100.))
                        .h(px(28.))
                        .accessibility_label("Hidden control")
                        .child("Hidden control")
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.inner_clicks += 1;
                            cx.notify();
                        })),
                );
            let change = cx.listener(|view, value: &(bool, PreviewCardOpenChangeReason), _, cx| {
                view.requests.push(*value);
                if view.accept {
                    view.open = value.0;
                }
                cx.notify();
            });
            root = root.child(
                PreviewCard::new("preview", self.open)
                    .trigger(trigger)
                    .content(content)
                    .side_offset(px(8.))
                    .on_open_change(move |open, reason, window, cx| {
                        change(&(open, reason), window, cx)
                    }),
            );
        }
        root.child(
            Button::new("after")
                .track_focus(&self.after)
                .w(px(100.))
                .h(px(28.))
                .child("After"),
        )
    }
}
fn setup(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            "tab",
            Next,
            Some("PreviewCardFixture"),
        )])
    });
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        open: false,
        accept: true,
        shown: true,
        requests: Vec::new(),
        trigger: cx.focus_handle(),
        inside: cx.focus_handle(),
        after: cx.focus_handle(),
        inner_clicks: 0,
        bounds: Rc::new(RefCell::new(None)),
    });
    cx.update(|window, _| {
        window.activate_window();
        window.simulate_a11y_activation().unwrap();
    });
    cx.run_until_parked();
    draw(cx);
    (view, cx)
}
fn advance(cx: &mut VisualTestContext, duration: Duration) {
    cx.run_until_parked();
    cx.executor().advance_clock(duration);
    cx.run_until_parked();
    draw(cx);
}
#[gpui::test]
fn hover_preview_escape_preserves_external_focus(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
    draw(cx);
    let trigger = cx.debug_bounds("trigger").unwrap().center();
    cx.simulate_mouse_move(trigger, None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(600));
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| assert!(view.read(cx).after.is_focused(window)));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.last().copied()),
        Some((false, PreviewCardOpenChangeReason::Escape))
    );
}

#[gpui::test]
fn pointer_crosses_the_gap_and_keeps_the_preview_until_leaving(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let trigger = cx.debug_bounds("trigger").unwrap();
    cx.simulate_mouse_move(trigger.center(), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(599));
    assert!(!view.read_with(cx, |view, _| view.open));
    advance(cx, Duration::from_millis(1));
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| assert!(!view.read(cx).trigger.is_focused(window)));
    let popup = view.read_with(cx, |view, _| view.bounds.borrow().unwrap());
    cx.simulate_mouse_move(
        point(trigger.center().x, trigger.bottom() + px(4.)),
        None,
        Modifiers::default(),
    );
    advance(cx, Duration::from_millis(299));
    assert!(view.read_with(cx, |view, _| view.open));
    cx.simulate_mouse_move(popup.center(), None, Modifiers::default());
    advance(cx, Duration::from_millis(300));
    assert!(view.read_with(cx, |view, _| view.open));
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
    advance(cx, Duration::from_millis(299));
    assert!(view.read_with(cx, |view, _| view.open));
    advance(cx, Duration::from_millis(1));
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.clone()),
        [
            (true, PreviewCardOpenChangeReason::Hover),
            (false, PreviewCardOpenChangeReason::Hover)
        ]
    );
}
#[gpui::test]
fn focus_is_delayed_but_preview_content_never_enters_tab_or_accessibility_navigation(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
    key(cx, "tab");
    draw(cx);
    advance(cx, Duration::from_millis(599));
    assert!(!view.read_with(cx, |view, _| view.open));
    advance(cx, Duration::from_millis(1));
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| {
        assert!(view.read(cx).trigger.is_focused(window));
        let tree = window.debug_a11y_tree_json().unwrap();
        assert!(tree.contains("Preview link"));
        assert!(!tree.contains("Hidden control"));
    });
    key(cx, "escape");
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| assert!(view.read(cx).trigger.is_focused(window)));
    key(cx, "tab");
    key(cx, "tab");
    advance(cx, Duration::from_millis(600));
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "tab");
    draw(cx);
    cx.update(|window, cx| {
        assert!(view.read(cx).after.is_focused(window));
        assert!(!view.read(cx).inside.is_focused(window));
        assert!(!view.read(cx).open);
        assert_eq!(view.read(cx).inner_clicks, 0);
    });
}
#[gpui::test]
fn rejected_open_and_unmounted_pending_open_leave_application_state_unchanged(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    let trigger = cx.debug_bounds("trigger").unwrap().center();
    cx.simulate_mouse_move(trigger, None, Modifiers::default());
    advance(cx, Duration::from_millis(600));
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.clone()),
        [(true, PreviewCardOpenChangeReason::Hover)]
    );
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
    advance(cx, Duration::from_millis(300));
    view.update(cx, |view, cx| {
        view.accept = true;
        view.shown = false;
        cx.notify();
    });
    draw(cx);
    view.update(cx, |view, cx| {
        view.shown = true;
        cx.notify();
    });
    draw(cx);
    let trigger = cx.debug_bounds("trigger").unwrap().center();
    cx.simulate_mouse_move(trigger, None, Modifiers::default());
    advance(cx, Duration::from_millis(300));
    view.update(cx, |view, cx| {
        view.shown = false;
        cx.notify();
    });
    draw(cx);
    advance(cx, Duration::from_millis(600));
    assert_eq!(view.read_with(cx, |view, _| view.requests.len()), 1);
    assert!(!view.read_with(cx, |view, _| view.open));
}
mod inline_position_regressions {
    use super::*;
    use crate::{PopupSide, Tooltip, popup::PopupGeometry};
    use gpui::{AnyElement, Hsla, Styled, canvas, rgb, size};

    gpui::actions!(preview_placement, [Next]);
    #[derive(Clone, Copy, Debug)]
    enum Kind {
        Tooltip,
        Preview,
    }
    #[derive(Clone, Debug, Default)]
    struct Trace {
        trigger: Option<Bounds<Pixels>>,
        anchor: Option<Bounds<Pixels>>,
        resolved: Option<Bounds<Pixels>>,
        prepaint: Option<Bounds<Pixels>>,
        paint_scope: Option<Bounds<Pixels>>,
    }
    struct Harness {
        kind: Kind,
        inline: bool,
        open: bool,
        trace: Rc<RefCell<Trace>>,
        after: FocusHandle,
    }
    fn marker() -> Hsla {
        rgb(0x1a97e4).into()
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let trigger_trace = self.trace.clone();
            let trigger_probe = canvas(
                move |bounds, window, _| {
                    trigger_trace.borrow_mut().trigger = Some(window.element_to_window(bounds));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0();
            let trigger = Button::new("typography")
                .relative()
                .w(px(86.))
                .h(px(24.))
                .p(px(0.))
                .accessibility_label("typography")
                .child("typography")
                .child(trigger_probe);
            let prepaint_trace = self.trace.clone();
            let paint_trace = self.trace.clone();
            let content_probe = canvas(
                move |bounds, window, _| {
                    let geometry = window
                        .element_context::<PopupGeometry>()
                        .expect("popup geometry in prepaint")
                        .clone();
                    let mut trace = prepaint_trace.borrow_mut();
                    trace.anchor = Some(geometry.anchor);
                    trace.resolved = Some(geometry.position.bounds);
                    trace.prepaint = Some(window.element_to_window(bounds));
                },
                move |_, _, window, _| {
                    paint_trace.borrow_mut().paint_scope = Some(
                        window
                            .element_context::<PopupGeometry>()
                            .expect("popup geometry in paint")
                            .position
                            .bounds,
                    );
                },
            )
            .absolute()
            .inset_0();
            let content = div()
                .relative()
                .w(px(242.))
                .h(px(180.))
                .bg(marker())
                .child(content_probe);
            let change = cx.listener(|view, open: &bool, _, cx| {
                view.open = *open;
                cx.notify();
            });
            let preview: AnyElement = match self.kind {
                Kind::Tooltip => Tooltip::new("placement", self.open)
                    .trigger(trigger)
                    .content(content)
                    .side(PopupSide::Bottom)
                    .side_offset(px(8.))
                    .on_open_change(move |open, _, window, cx| change(&open, window, cx))
                    .into_any_element(),
                Kind::Preview => PreviewCard::new("placement", self.open)
                    .trigger(trigger)
                    .content(content)
                    .side_offset(px(8.))
                    .on_open_change(move |open, _, window, cx| change(&open, window, cx))
                    .into_any_element(),
            };
            let mut paragraph = div()
                .absolute()
                .left(px(400.))
                .top(px(240.))
                .w(px(700.))
                .flex()
                .text_size(px(16.))
                .line_height(px(24.));
            if self.inline {
                paragraph = paragraph.flex_wrap().items_baseline();
            } else {
                paragraph = paragraph.flex_col();
            }
            div()
                .w_full()
                .h_full()
                .key_context("PreviewPlacement")
                .on_action(|_: &Next, window, cx| window.focus_next(cx))
                .child(
                    paragraph
                        .child("The principles of good ")
                        .child(preview)
                        .child(" remain in the digital age."),
                )
                .child(
                    Button::new("after")
                        .track_focus(&self.after)
                        .absolute()
                        .left(px(5.))
                        .top(px(5.))
                        .size(px(20.))
                        .child("After"),
                )
        }
    }
    #[gpui::test]
    fn preview_inline_paragraph_uses_the_same_anchor_and_content_width_as_tooltip(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            cx.bind_keys([gpui::KeyBinding::new("tab", Next, Some("PreviewPlacement"))])
        });
        let mut results = Vec::new();
        for kind in [Kind::Tooltip, Kind::Preview] {
            for inline in [false, true] {
                let trace = Rc::new(RefCell::new(Trace::default()));
                let (view, cx) = cx.add_window_view(|_, cx| Harness {
                    kind,
                    inline,
                    open: false,
                    trace: trace.clone(),
                    after: cx.focus_handle(),
                });
                cx.update(|window, _| window.activate_window());
                draw(cx);
                cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
                key(cx, "tab");
                advance(cx, Duration::from_millis(600));
                let painted = cx.update(|window, _| {
                    let factor = window.scale_factor();
                    let quad = window
                        .painted_quads()
                        .into_iter()
                        .find(|quad| quad.background.as_solid() == Some(marker()))
                        .expect("painted content marker");
                    Bounds::new(
                        quad.bounds.origin.map(|v| px(v.0 / factor)),
                        size(
                            px(quad.bounds.size.width.0 / factor),
                            px(quad.bounds.size.height.0 / factor),
                        ),
                    )
                });
                let trace = trace.borrow().clone();

                results.push((kind, inline, trace, painted));
            }
        }
        for (kind, inline, trace, painted) in results {
            let trigger = trace.trigger.expect("trigger measurement");
            let anchor = trace.anchor.expect("resolved anchor");
            let resolved = trace.resolved.expect("positioner measurement");
            let prepaint = trace.prepaint.expect("content prepaint");
            assert_eq!(
                anchor, trigger,
                "{kind:?} inline={inline}: actual trigger anchor"
            );
            assert_eq!(trace.paint_scope, Some(resolved));
            assert!(
                (resolved.size.width - px(242.)).abs() < px(0.1),
                "{kind:?} inline={inline}: resolver must measure the visible content width: {resolved:?}"
            );
            assert!(
                (prepaint.center().x - anchor.center().x).abs() < px(0.1),
                "{kind:?} inline={inline}: {prepaint:?} vs {anchor:?}"
            );
            assert!((prepaint.top() - anchor.bottom() - px(8.)).abs() < px(0.1));
            assert!((painted.left() - prepaint.left()).abs() < px(1.));
            assert!((painted.top() - prepaint.top()).abs() < px(1.));
        }
    }
}
