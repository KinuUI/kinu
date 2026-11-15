use super::*;
use crate::{Button, PopupDismissReason};
use gpui::{
    AccessibleAction, AppContext as _, Context, FocusHandle, InteractiveElement, IntoElement,
    KeyBinding, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};
use std::collections::BTreeMap;

gpui::actions!(popover_fixture, [FocusNext, FocusPrevious]);

struct Harness {
    open: bool,
    initial_focus: PopoverFocusTarget,
    final_focus: PopoverFocusTarget,
    accept: bool,
    interactive: bool,
    trigger_disabled: bool,
    close_disabled: bool,
    show_description: bool,
    requests: Vec<(bool, PopoverOpenChangeReason)>,
    inside_clicks: usize,
    outside_clicks: usize,
    first_focus: FocusHandle,
    second_focus: FocusHandle,
    after_focus: FocusHandle,
    alternate_focus: FocusHandle,
}
impl Harness {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            initial_focus: PopoverFocusTarget::Default,
            final_focus: PopoverFocusTarget::Default,
            accept: true,
            interactive: false,
            trigger_disabled: false,
            close_disabled: false,
            show_description: true,
            requests: Vec::new(),
            inside_clicks: 0,
            outside_clicks: 0,
            first_focus: cx.focus_handle(),
            second_focus: cx.focus_handle(),
            after_focus: cx.focus_handle(),
            alternate_focus: cx.focus_handle(),
        }
    }
}
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, &(open, reason), _, cx| {
            this.requests.push((open, reason));
            if this.accept {
                this.open = open;
                cx.notify();
            }
        });
        let mut trigger = PopoverTrigger::new("trigger")
            .w(px(160.))
            .h(px(32.))
            .disabled(self.trigger_disabled)
            .accessibility_label("Notifications")
            .child("Notifications");
        trigger.control.element = trigger
            .control
            .element
            .debug_selector(|| "popover-trigger".into());
        let mut popup = PopoverPopup::new("popup")
            .initial_focus(self.initial_focus.clone())
            .final_focus(self.final_focus.clone())
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(12.))
            .w(px(200.))
            .child(
                PopoverTitle::new("title")
                    .accessibility_label("Notifications")
                    .child("Notifications"),
            );
        popup.element = popup.element.debug_selector(|| "popover-popup".into());
        if self.show_description {
            popup = popup.child(
                PopoverDescription::new("description")
                    .accessibility_label("You are all caught up. Good job!")
                    .child("You are all caught up. Good job!"),
            );
        }
        if self.interactive {
            let mut first = Button::new("first")
                .w_full()
                .h(px(28.))
                .accessibility_label("First")
                .child("First")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.inside_clicks += 1;
                    cx.notify();
                }));
            first.control = first.control.track_focus(&self.first_focus);
            first.control.element = first.control.element.debug_selector(|| "first".into());
            let mut second = Button::new("second")
                .w_full()
                .h(px(28.))
                .accessibility_label("Second")
                .child("Second");
            second.control = second.control.track_focus(&self.second_focus);
            let mut close = PopoverClose::new("close")
                .w_full()
                .h(px(28.))
                .disabled(self.close_disabled)
                .accessibility_label("Close")
                .child("Close");
            close.control.element = close.control.element.debug_selector(|| "close".into());
            popup = popup.child(first).child(second).child(close);
        }
        let mut after = Button::new("after")
            .w(px(160.))
            .h(px(28.))
            .accessibility_label("After")
            .child("After")
            .on_click(cx.listener(|this, _, _, cx| {
                this.outside_clicks += 1;
                cx.notify();
            }));
        after.control = after.control.track_focus(&self.after_focus);
        after.control.element = after.control.element.debug_selector(|| "after".into());
        let mut alternate = Button::new("alternate")
            .w(px(160.))
            .h(px(28.))
            .accessibility_label("Alternate")
            .child("Alternate");
        alternate.control = alternate.control.track_focus(&self.alternate_focus);
        div()
            .id("fixture")
            .tab_group()
            .key_context("PopoverFixture")
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .p(px(40.))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .child(
                Popover::new("notifications", self.open)
                    .trigger(trigger)
                    .positioner(PopoverPositioner::new().side_offset(px(8.)))
                    .popup(popup)
                    .on_open_change(move |open, reason, window, cx| {
                        change(&(open, reason), window, cx)
                    }),
            )
            .child(div().h(px(200.)))
            .child(after)
            .child(alternate)
    }
}
fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
}
fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let target = cx
        .debug_bounds(selector)
        .expect("control is laid out")
        .center();
    cx.simulate_click(target, Modifiers::default());
    draw(cx);
}
fn key(cx: &mut VisualTestContext, text: &str) {
    let keystroke = Keystroke::parse(text).expect("valid keystroke");
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    draw(cx);
}
fn focus_trigger(cx: &mut VisualTestContext) -> FocusHandle {
    let focus = cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
        window
            .focused(cx)
            .expect("the rendered trigger is the first tab stop")
    });
    draw(cx);
    focus
}
fn tab_bindings(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("tab", FocusNext, Some("PopoverFixture")),
            KeyBinding::new("shift-tab", FocusPrevious, Some("PopoverFixture")),
        ])
    });
}
#[gpui::test]
fn pointer_requests_are_controlled_and_rejection_keeps_the_popup_closed(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    click(cx, "popover-trigger");
    view.read_with(cx, |view, _| {
        assert!(!view.open);
        assert_eq!(
            view.requests,
            vec![(true, PopoverOpenChangeReason::TriggerPress)]
        );
    });
    assert!(cx.debug_bounds("popover-popup").is_none());
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "popover-trigger");
    assert!(view.read_with(cx, |view, _| view.open));
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    key(cx, "escape");
    assert!(view.read_with(cx, |view, _| view.open));
    assert!(cx.debug_bounds("popover-popup").is_some());
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
}
#[gpui::test]
fn enter_and_space_use_the_button_activation_path(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    focus_trigger(cx);
    key(cx, "enter");
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
    key(cx, "space");
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.requests.len()), 3);
}

#[derive(gpui::private::serde::Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct AccessibilityTree {
    nodes: BTreeMap<String, AccessibilityNode>,
}
#[derive(gpui::private::serde::Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct AccessibilityNode {
    accesskit_id: String,
    #[serde(default)]
    children: Vec<String>,
    aria: Semantics,
}
#[derive(gpui::private::serde::Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct Semantics {
    role: String,
    label: Option<String>,
    value: Option<String>,
    #[serde(default)]
    controls: Vec<String>,
    #[serde(default)]
    labelled_by: Vec<String>,
    #[serde(default)]
    described_by: Vec<String>,
}
fn accessibility(cx: &mut VisualTestContext) -> AccessibilityTree {
    let json = cx.update(|window, _| window.debug_a11y_tree_json().expect("active accessibility"));
    gpui::private::serde_json::from_str(&json).expect("valid accessibility tree")
}
fn ax_click(cx: &mut VisualTestContext, node: &AccessibilityNode) {
    let id = gpui::accesskit::NodeId(node.accesskit_id.parse().expect("native node id"));
    cx.update(|window, cx| {
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action: AccessibleAction::Click,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node: id,
                data: None,
            },
            cx,
        )
    });
    draw(cx);
}
#[gpui::test]
fn accessibility_click_and_relations_target_live_popup_nodes(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("activation callback")
    });
    draw(cx);
    let tree = accessibility(cx);
    let trigger = tree
        .nodes
        .values()
        .find(|node| {
            node.aria.role == "Button" && node.aria.label.as_deref() == Some("Notifications")
        })
        .expect("named trigger");
    ax_click(cx, trigger);
    assert!(view.read_with(cx, |view, _| view.open));
    let tree = accessibility(cx);
    let popup = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "Dialog")
        .expect("dialog");
    let trigger = tree
        .nodes
        .values()
        .find(|node| {
            node.aria.role == "Button" && node.aria.label.as_deref() == Some("Notifications")
        })
        .expect("named trigger");
    assert_eq!(trigger.aria.controls, vec![popup.accesskit_id.clone()]);
    assert_eq!(popup.aria.labelled_by.len(), 1);
    assert_eq!(popup.aria.described_by.len(), 1);
    let title = tree
        .nodes
        .values()
        .find(|node| node.accesskit_id == popup.aria.labelled_by[0])
        .expect("real title target");
    assert_eq!(title.aria.role, "Heading");
    assert_eq!(title.aria.label.as_deref(), Some("Notifications"));
    let description = tree
        .nodes
        .values()
        .find(|node| node.accesskit_id == popup.aria.described_by[0])
        .expect("real description target");
    assert_eq!(description.aria.role, "Label");
    view.update(cx, |view, cx| {
        view.show_description = false;
        cx.notify();
    });
    draw(cx);
    let tree = accessibility(cx);
    let popup = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "Dialog")
        .expect("dialog remains mounted");
    assert!(popup.aria.described_by.is_empty());
    key(cx, "escape");
    let tree = accessibility(cx);
    assert!(!tree.nodes.values().any(|node| node.aria.role == "Dialog"));
    assert!(
        tree.nodes
            .values()
            .find(|node| node.aria.role == "Button"
                && node.aria.label.as_deref() == Some("Notifications"))
            .expect("trigger remains mounted")
            .aria
            .controls
            .is_empty()
    );
}
#[gpui::test]
fn tab_traverses_content_returns_to_trigger_and_leaves_after_the_trigger(cx: &mut TestAppContext) {
    tab_bindings(cx);
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.interactive = true;
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let trigger = focus_trigger(cx);
    click(cx, "popover-trigger");
    let first = view.read_with(cx, |view, _| view.first_focus.clone());
    let second = view.read_with(cx, |view, _| view.second_focus.clone());
    let after = view.read_with(cx, |view, _| view.after_focus.clone());
    cx.update(|window, _| {
        assert!(
            first.is_focused(window),
            "opening focuses the first content button"
        )
    });
    key(cx, "shift-tab");
    cx.update(|window, _| {
        assert!(
            trigger.is_focused(window),
            "backward boundary returns to the trigger"
        )
    });
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "tab");
    cx.update(|window, _| {
        assert!(
            first.is_focused(window),
            "forward Tab from an open trigger re-enters its content"
        )
    });
    key(cx, "tab");
    cx.update(|window, _| assert!(second.is_focused(window), "internal Tab must not dismiss"));
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "tab");
    key(cx, "tab");
    cx.update(|window, _| {
        assert!(
            after.is_focused(window),
            "forward boundary uses the logical element after the trigger"
        )
    });
    assert!(!view.read_with(cx, |view, _| view.open));
}
#[gpui::test]
fn close_button_and_escape_restore_focus_but_outside_click_keeps_its_target(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.interactive = true;
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let trigger = focus_trigger(cx);
    click(cx, "popover-trigger");
    click(cx, "close");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.last().copied()),
        Some((false, PopoverOpenChangeReason::ClosePress))
    );
    cx.update(|window, _| assert!(trigger.is_focused(window)));
    key(cx, "enter");
    key(cx, "escape");
    cx.update(|window, _| assert!(trigger.is_focused(window)));
    click(cx, "popover-trigger");
    click(cx, "after");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.outside_clicks),
        1,
        "nonmodal outside click activates its target"
    );
    let after = view.read_with(cx, |view, _| view.after_focus.clone());
    cx.update(|window, _| assert!(after.is_focused(window)));
}
#[gpui::test]
fn disabled_trigger_and_close_suppress_all_activation_but_dismissal_stays_available(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.trigger_disabled = true;
        view.interactive = true;
        view.close_disabled = true;
        view
    });
    draw(cx);
    click(cx, "popover-trigger");
    assert!(view.read_with(cx, |view, _| view.requests.is_empty()));
    view.update(cx, |view, cx| {
        view.trigger_disabled = false;
        cx.notify();
    });
    draw(cx);
    click(cx, "popover-trigger");
    click(cx, "close");
    assert!(view.read_with(cx, |view, _| view.open));
    view.update(cx, |view, cx| {
        view.trigger_disabled = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
}
#[gpui::test]
fn moving_focus_inside_does_not_dismiss_and_real_external_focus_requests_one_close(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.interactive = true;
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    click(cx, "popover-trigger");
    let second = view.read_with(cx, |view, _| view.second_focus.clone());
    cx.update(|window, cx| second.focus(window, cx));
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.requests.len()), 1);
    let after = view.read_with(cx, |view, _| view.after_focus.clone());
    cx.update(|window, cx| after.focus(window, cx));
    draw(cx);
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.clone()),
        vec![
            (true, PopoverOpenChangeReason::TriggerPress),
            (
                false,
                PopoverOpenChangeReason::Dismiss(PopupDismissReason::FocusOut)
            )
        ]
    );
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct ArrowFrame {
    arrow: gpui::Bounds<gpui::Pixels>,
    local: gpui::Bounds<gpui::Pixels>,
    anchor: gpui::Bounds<gpui::Pixels>,
    popup: gpui::Bounds<gpui::Pixels>,
    planned_popup: gpui::Bounds<gpui::Pixels>,
    state: PopoverArrowState,
}
struct ArrowHarness {
    scale: f32,
    side: crate::PopupSide,
    top: gpui::Pixels,
    first: std::rc::Rc<std::cell::Cell<Option<ArrowFrame>>>,
    painted: std::rc::Rc<std::cell::Cell<Option<ArrowFrame>>>,
}

struct ScrollingPopoverHarness {
    scroll: gpui::ScrollHandle,
    geometry: std::rc::Rc<
        std::cell::Cell<Option<(gpui::Bounds<gpui::Pixels>, gpui::Bounds<gpui::Pixels>)>>,
    >,
}

impl Render for ScrollingPopoverHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui::StatefulInteractiveElement;
        let geometry = self.geometry.clone();
        div().size_full().child(
            div()
                .id("scrolling-popover-viewport")
                .w(px(600.))
                .h(px(400.))
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(
                    div().h(px(1600.)).pt(px(200.)).child(
                        Popover::new("scrolling-popover", true)
                            .trigger(
                                PopoverTrigger::new("trigger")
                                    .w(px(120.))
                                    .h(px(32.))
                                    .child("Open"),
                            )
                            .positioner(PopoverPositioner::new().side_offset(px(8.)))
                            .popup(
                                PopoverPopup::new("popup").w(px(200.)).h(px(80.)).child(
                                    gpui::canvas(
                                        move |_, window, _| {
                                            let current = window
                                                .element_context::<crate::popup::PopupGeometry>()
                                                .expect("An open popup registers its geometry");
                                            geometry.set(Some((
                                                current.anchor,
                                                current.position.bounds,
                                            )));
                                        },
                                        |_, _, _, _| {},
                                    )
                                    .size_full(),
                                ),
                            ),
                    ),
                ),
        )
    }
}

#[gpui::test]
fn default_popover_follows_scroll_past_viewport_without_pinning(cx: &mut TestAppContext) {
    let scroll = gpui::ScrollHandle::new();
    let geometry = std::rc::Rc::new(std::cell::Cell::new(None));
    let (view, cx) = cx.add_window_view({
        let scroll = scroll.clone();
        let geometry = geometry.clone();
        move |_, _| ScrollingPopoverHarness { scroll, geometry }
    });
    draw(cx);
    let (initial_anchor, initial_popup) = geometry.get().expect("Initial popup geometry");
    for offset in [-80., -280.] {
        view.update(cx, |_, cx| {
            scroll.set_offset(gpui::point(px(0.), px(offset)));
            cx.notify();
        });
        draw(cx);
        let (anchor, popup) = geometry.get().expect("Scrolled popup geometry");
        assert_eq!(anchor.top(), initial_anchor.top() + px(offset));
        assert_eq!(
            popup.top(),
            initial_popup.top() + px(offset),
            "The default popup follows its anchor instead of clamping to the viewport edge"
        );
        assert_eq!(popup.top(), anchor.bottom() + px(8.));
    }
}
impl Render for ArrowHarness {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let top = viewport.height / 2. + (self.top - viewport.height / 2.) / self.scale;
        let left = viewport.width / 2. + (px(160.) - viewport.width / 2.) / self.scale;
        let actual = std::rc::Rc::new(std::cell::Cell::new(None));
        let observed = actual.clone();
        let probe = div().size_full().on_prepainted(move |bounds, window, _| {
            observed.set(Some(window.element_to_window(bounds)))
        });
        let painted_actual = actual.clone();
        let first = self.first.clone();
        let painted = self.painted.clone();
        let shape = gpui::canvas(
            move |bounds, window, _| {
                let geometry = *window
                    .element_context::<crate::popup::PopupGeometry>()
                    .expect("real geometry");
                let frame = ArrowFrame {
                    arrow: window.element_to_window(bounds),
                    local: bounds,
                    anchor: geometry.anchor,
                    popup: actual.get().expect("surface probe precedes the arrow"),
                    planned_popup: geometry.position.bounds,
                    state: PopoverArrowState::current(window),
                };
                if first.get().is_none() {
                    first.set(Some(frame));
                }
                frame
            },
            move |bounds, before, window, _| {
                assert_eq!(bounds, before.local, "paint reuses the prepaint bounds");
                let geometry = *window
                    .element_context::<crate::popup::PopupGeometry>()
                    .expect("paint geometry");
                painted.set(Some(ArrowFrame {
                    arrow: before.arrow,
                    local: bounds,
                    anchor: geometry.anchor,
                    popup: painted_actual
                        .get()
                        .expect("surface prepaint precedes paint"),
                    planned_popup: geometry.position.bounds,
                    state: PopoverArrowState::current(window),
                }));
            },
        )
        .size_full();
        div().size_full().pt(top).pl(left).scale(self.scale).child(
            Popover::new("arrow-example", true)
                .trigger(
                    PopoverTrigger::new("trigger")
                        .w(px(120.))
                        .h(px(32.))
                        .accessibility_label("Open")
                        .child("Open"),
                )
                .positioner(
                    PopoverPositioner::new()
                        .side(self.side)
                        .side_offset(px(8.))
                        .arrow_padding(px(5.)),
                )
                .popup(
                    PopoverPopup::new("popup")
                        .w(px(200.))
                        .h(px(80.))
                        .child(probe)
                        .child(PopoverArrow::new("arrow").w(px(12.)).h(px(6.)).child(shape)),
                ),
        )
    }
}
#[gpui::test]
fn arrow_uses_resolved_geometry_in_the_first_prepaint_and_paint_after_flip_and_scale(
    cx: &mut TestAppContext,
) {
    for (scale, preferred, top, expected) in [
        (1., crate::PopupSide::Top, 40., crate::PopupSide::Bottom),
        (1.25, crate::PopupSide::Top, 40., crate::PopupSide::Bottom),
        (1., crate::PopupSide::Bottom, 1000., crate::PopupSide::Top),
        (1.25, crate::PopupSide::Bottom, 1000., crate::PopupSide::Top),
    ] {
        let first = std::rc::Rc::new(std::cell::Cell::new(None));
        let painted = std::rc::Rc::new(std::cell::Cell::new(None));
        let (_, cx) = cx.add_window_view({
            let first = first.clone();
            let painted = painted.clone();
            move |_, _| ArrowHarness {
                scale,
                side: preferred,
                top: px(top),
                first,
                painted,
            }
        });
        draw(cx);
        let first = first
            .get()
            .expect("the first real arrow prepaint is captured");
        assert_eq!(
            first.state.side, expected,
            "preferred={preferred:?}, scale={scale}, frame={first:?}"
        );
        assert_eq!(
            painted.get(),
            Some(first),
            "paint uses the same resolved state and bounds as the first prepaint"
        );
        assert!(
            (f32::from(first.arrow.center().x - first.anchor.center().x)).abs() < 0.01,
            "arrow center follows the actual scaled anchor"
        );
        let edge = if expected == crate::PopupSide::Bottom {
            first.arrow.bottom() - first.popup.top()
        } else {
            first.arrow.top() - first.popup.bottom()
        };
        assert!(
            f32::from(edge).abs() < 0.01,
            "arrow touches the resolved surface edge, frame={first:?}"
        );
        assert!((f32::from(first.arrow.size.width) - 12. * scale).abs() < 0.01);
        assert!((f32::from(first.arrow.size.height) - 6. * scale).abs() < 0.01);
    }
}
struct CachedRelations {
    renders: std::rc::Rc<std::cell::Cell<usize>>,
    title_label: gpui::SharedString,
    show_description: bool,
    activity: Option<RelationActivity>,
}
struct RelationActivity {
    focus: FocusHandle,
    clicks: std::rc::Rc<std::cell::Cell<usize>>,
}
impl Render for CachedRelations {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let mut body = div().relative().flex().flex_col().child(
            PopoverTitle::new("cached-title")
                .accessibility_label(self.title_label.clone())
                .child(div().w(px(45.)).h(px(31.))),
        );
        if self.show_description {
            body = body.child(
                PopoverDescription::new("cached-description")
                    .child(gpui::Text::new(
                        "description-text".into(),
                        "Cached description".into(),
                    ))
                    .h(px(17.)),
            );
        }
        if let Some(activity) = &self.activity {
            let clicks = activity.clicks.clone();
            let mut button = Button::new("relation-activity")
                .absolute()
                .left(px(100.))
                .top(px(0.))
                .w(px(40.))
                .h(px(14.))
                .accessibility_label("Lifetime action")
                .child("Action")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1));
            button.control = button.control.track_focus(&activity.focus);
            button.control.element = button
                .control
                .element
                .debug_selector(|| "relation-activity".into());
            body = body.child(button).child(
                gpui::canvas(
                    |_, _, _| (),
                    |bounds, _, window, _| {
                        window.paint_quad(gpui::fill(bounds, gpui::rgb(0x9b28e4)))
                    },
                )
                .absolute()
                .left(px(150.))
                .top(px(20.))
                .w(px(6.))
                .h(px(9.))
                .flex_none(),
            );
        }
        body
    }
}

struct Unrelated {
    renders: std::rc::Rc<std::cell::Cell<usize>>,
}
impl Render for Unrelated {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div().w(px(19.)).h(px(9.))
    }
}
struct RelationHarness {
    related: gpui::Entity<CachedRelations>,
    unrelated: gpui::Entity<Unrelated>,
    related_renders: std::rc::Rc<std::cell::Cell<usize>>,
    unrelated_renders: std::rc::Rc<std::cell::Cell<usize>>,
    secondary: bool,
    hidden: bool,
    deferred: bool,
    present: bool,
    open: bool,
    identity: &'static str,
}
impl RelationHarness {
    fn new(deferred: bool, cx: &mut Context<Self>) -> Self {
        let related_renders = std::rc::Rc::new(std::cell::Cell::new(0));
        let unrelated_renders = std::rc::Rc::new(std::cell::Cell::new(0));
        let related = cx.new(|_| CachedRelations {
            renders: related_renders.clone(),
            title_label: "Cached title".into(),
            show_description: true,
            activity: None,
        });
        let unrelated = cx.new(|_| Unrelated {
            renders: unrelated_renders.clone(),
        });
        Self {
            related,
            unrelated,
            related_renders,
            unrelated_renders,
            secondary: false,
            hidden: false,
            deferred,
            present: true,
            open: true,
            identity: "relations",
        }
    }
}
impl Render for RelationHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if !self.present {
            return gpui::Empty.into_any_element();
        }
        let mut popup = PopoverPopup::new("surface").flex().flex_col().w(px(200.));
        popup.element = popup.element.debug_selector(|| "relation-surface".into());
        if self.deferred {
            popup = popup.child(gpui::deferred(
                self.related
                    .clone()
                    .cached(gpui::StyleRefinement::default().w(px(200.)).h(px(48.))),
            ));
        } else {
            popup = popup.child(
                self.related
                    .clone()
                    .cached(gpui::StyleRefinement::default().w(px(200.)).h(px(48.))),
            );
        }
        popup = popup.child(
            self.unrelated
                .clone()
                .cached(gpui::StyleRefinement::default().w(px(19.)).h(px(9.))),
        );
        if self.secondary {
            // Keep geometry unchanged so this tests AX registration, not layout invalidation.
            let mut title = PopoverTitle::new("secondary-title")
                .absolute()
                .top(px(0.))
                .accessibility_label("Secondary title")
                .child(div().w(px(32.)).h(px(18.)));
            if self.hidden {
                title = title.hidden();
            }
            popup = popup.child(title);
        }
        div()
            .p(px(40.))
            .child(
                Popover::new(self.identity, self.open)
                    .trigger(
                        PopoverTrigger::new("trigger")
                            .w(px(120.))
                            .h(px(28.))
                            .accessibility_label("Open")
                            .child("Open"),
                    )
                    .popup(popup),
            )
            .into_any_element()
    }
}
fn labelled_title(tree: &AccessibilityTree) -> Option<&AccessibilityNode> {
    let popup = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "Dialog")
        .expect("dialog");
    assert!(
        popup.aria.labelled_by.len() <= 1,
        "only the last title supplies the name"
    );
    popup.aria.labelled_by.first().map(|id| {
        tree.nodes
            .values()
            .find(|node| &node.accesskit_id == id)
            .expect("live labelled-by target")
    })
}
#[gpui::test]
fn title_registration_tracks_cached_and_deferred_parts_without_rebuilding_unrelated_views(
    cx: &mut TestAppContext,
) {
    for deferred in [false, true] {
        let (view, cx) = cx.add_window_view(move |_, cx| RelationHarness::new(deferred, cx));
        cx.update(|window, _| {
            window
                .simulate_a11y_activation()
                .expect("activation callback")
        });
        draw(cx);
        let tree = accessibility(cx);
        assert_eq!(
            labelled_title(&tree)
                .expect("initial title")
                .aria
                .label
                .as_deref(),
            Some("Cached title")
        );
        let popup = tree
            .nodes
            .values()
            .find(|node| node.aria.role == "Dialog")
            .expect("dialog");
        let description = tree
            .nodes
            .values()
            .find(|node| popup.aria.described_by.contains(&node.accesskit_id))
            .expect("real description target");
        let text = tree
            .nodes
            .values()
            .find(|node| node.aria.value.as_deref() == Some("Cached description"))
            .expect("the explicit Text child has an actual accessibility node");
        assert!(
            description
                .children
                .iter()
                .any(|id| tree.nodes[id].accesskit_id == text.accesskit_id),
            "the description owns its text node"
        );
        let initial = view.read_with(cx, |view, _| {
            (view.related_renders.get(), view.unrelated_renders.get())
        });
        assert_eq!(
            cx.debug_bounds("relation-surface").expect("surface").size,
            gpui::size(px(200.), px(57.)),
            "the relation wrapper adds no layout box"
        );
        view.update(cx, |view, cx| {
            view.secondary = true;
            cx.notify();
        });
        draw(cx);
        let tree = accessibility(cx);
        assert_eq!(
            labelled_title(&tree)
                .expect("last title")
                .aria
                .label
                .as_deref(),
            Some("Secondary title")
        );
        let updated = view.read_with(cx, |view, _| {
            (view.related_renders.get(), view.unrelated_renders.get())
        });
        assert_eq!(
            updated.0, initial.0,
            "a stable owner must replay cached name registration without rendering the title view again"
        );
        assert_eq!(
            updated.1, initial.1,
            "a cached child that does not read context must stay cached"
        );
        view.update(cx, |view, cx| {
            view.secondary = false;
            cx.notify();
        });
        draw(cx);
        let tree = accessibility(cx);
        assert_eq!(
            labelled_title(&tree)
                .expect("remaining cached title")
                .aria
                .label
                .as_deref(),
            Some("Cached title")
        );
        view.update(cx, |view, cx| {
            view.secondary = true;
            view.hidden = true;
            cx.notify();
        });
        draw(cx);
        let tree = accessibility(cx);
        assert!(
            labelled_title(&tree).is_none(),
            "a hidden final title has no live accessibility target and does not fall back to a different title"
        );
    }
}

#[gpui::test]
fn raw_shift_tab_returns_to_the_open_trigger_without_an_app_tab_binding(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.interactive = true;
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let trigger = focus_trigger(cx);
    click(cx, "popover-trigger");
    key(cx, "shift-tab");
    cx.update(|window, cx| {
        assert!(
            trigger.is_focused(window),
            "expected trigger {trigger:?}, actual {:?}",
            window.focused(cx)
        )
    });
    assert!(view.read_with(cx, |view, _| view.open));
}
struct NestedHarness {
    outer: bool,
    inner: bool,
    accept_inner_close: bool,
    outer_requests: Vec<bool>,
    inner_requests: Vec<bool>,
}
impl Render for NestedHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let outer = cx.listener(|this, &open, _, cx| {
            this.outer_requests.push(open);
            this.outer = open;
            cx.notify();
        });
        let inner = cx.listener(|this, &open, _, cx| {
            this.inner_requests.push(open);
            if open || this.accept_inner_close {
                this.inner = open;
                cx.notify();
            }
        });
        let mut outer_trigger = PopoverTrigger::new("outer-trigger")
            .w(px(160.))
            .h(px(28.))
            .accessibility_label("Outer")
            .child("Outer");
        outer_trigger.control.element = outer_trigger
            .control
            .element
            .debug_selector(|| "outer-trigger".into());
        let mut inner_trigger = PopoverTrigger::new("inner-trigger")
            .w(px(140.))
            .h(px(28.))
            .accessibility_label("Inner")
            .child("Inner");
        inner_trigger.control.element = inner_trigger
            .control
            .element
            .debug_selector(|| "inner-trigger".into());
        let inner = Popover::new("inner", self.inner)
            .trigger(inner_trigger)
            .positioner(
                PopoverPositioner::new()
                    .side(crate::PopupSide::Right)
                    .side_offset(px(8.)),
            )
            .popup(
                PopoverPopup::new("inner-popup")
                    .w(px(160.))
                    .h(px(80.))
                    .child(
                        PopoverTitle::new("inner-title")
                            .accessibility_label("Inner title")
                            .child("Inner title"),
                    )
                    .child(
                        PopoverDescription::new("inner-description")
                            .accessibility_label("Inner description")
                            .child("Inner description"),
                    )
                    .child(
                        Button::new("inside-inner")
                            .w(px(140.))
                            .h(px(28.))
                            .accessibility_label("Inner action")
                            .child("Inner action"),
                    ),
            )
            .on_open_change(move |open, _, window, cx| inner(&open, window, cx));
        div().p(px(100.)).child(
            Popover::new("outer", self.outer)
                .trigger(outer_trigger)
                .positioner(PopoverPositioner::new().side_offset(px(8.)))
                .popup(
                    PopoverPopup::new("outer-popup")
                        .flex()
                        .flex_col()
                        .w(px(240.))
                        .h(px(180.))
                        .p(px(12.))
                        .child(
                            PopoverTitle::new("outer-title")
                                .accessibility_label("Outer title")
                                .child("Outer title"),
                        )
                        .child(
                            PopoverDescription::new("outer-description")
                                .accessibility_label("Outer description")
                                .child("Outer description"),
                        )
                        .child(inner),
                )
                .on_open_change(move |open, _, window, cx| outer(&open, window, cx)),
        )
    }
}
#[gpui::test]
fn nested_popover_escape_only_dismisses_the_top_layer_and_respects_controlled_rejection(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, _| NestedHarness {
        outer: false,
        inner: false,
        accept_inner_close: false,
        outer_requests: Vec::new(),
        inner_requests: Vec::new(),
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    click(cx, "outer-trigger");
    let inner_trigger = cx.update(|window, cx| {
        window
            .focused(cx)
            .expect("outer initial focus is the nested trigger")
    });
    click(cx, "inner-trigger");
    key(cx, "escape");
    view.read_with(cx, |view, _| {
        assert!(view.outer && view.inner);
        assert_eq!(view.outer_requests, vec![true]);
        assert_eq!(view.inner_requests, vec![true, false]);
    });
    view.update(cx, |view, cx| {
        view.accept_inner_close = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "escape");
    view.read_with(cx, |view, _| {
        assert!(view.outer);
        assert!(!view.inner);
        assert_eq!(view.outer_requests, vec![true]);
    });
    cx.update(|window, _| {
        assert!(
            inner_trigger.is_focused(window),
            "inner close restores its trigger in the still-open parent"
        )
    });
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.outer));
}
#[gpui::test]
fn content_buttons_keep_their_own_enter_activation_and_close_supports_keyboard_and_accessibility(
    cx: &mut TestAppContext,
) {
    tab_bindings(cx);
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.interactive = true;
        view
    });
    cx.update(|window, _| {
        window.activate_window();
        window
            .simulate_a11y_activation()
            .expect("activation callback");
    });
    draw(cx);
    click(cx, "popover-trigger");
    key(cx, "enter");
    view.read_with(cx, |view, _| {
        assert!(view.open);
        assert_eq!(view.inside_clicks, 1, "the content button owns Enter");
        assert_eq!(view.requests.len(), 1);
    });
    key(cx, "tab");
    key(cx, "tab");
    key(cx, "enter");
    assert!(!view.read_with(cx, |view, _| view.open));
    let tree = accessibility(cx);
    let trigger = tree
        .nodes
        .values()
        .find(|node| {
            node.aria.role == "Button" && node.aria.label.as_deref() == Some("Notifications")
        })
        .expect("named trigger");
    ax_click(cx, trigger);
    let tree = accessibility(cx);
    let close = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "Button" && node.aria.label.as_deref() == Some("Close"))
        .expect("named close button");
    ax_click(cx, close);
    assert!(!view.read_with(cx, |view, _| view.open));
    view.update(cx, |view, cx| {
        view.close_disabled = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "popover-trigger");
    let tree = accessibility(cx);
    let close = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "Button" && node.aria.label.as_deref() == Some("Close"))
        .expect("disabled close is still accessible");
    ax_click(cx, close);
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn initial_none_preserves_trigger_focus_without_a_temporary_content_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.interactive = true;
        view.initial_focus = PopoverFocusTarget::None;
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let trigger = focus_trigger(cx);
    let generation = cx.update(|window, _| window.debug_focus_generation());
    click(cx, "popover-trigger");
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, _| {
        assert!(trigger.is_focused(window));
        assert_eq!(
            window.debug_focus_generation(),
            generation,
            "initial None must not focus a content element and move back"
        );
    });
}
#[gpui::test]
fn initial_handle_focuses_the_requested_control_and_rejected_close_does_not_restore(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.interactive = true;
        view.initial_focus = PopoverFocusTarget::Handle(view.second_focus.clone());
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let trigger = focus_trigger(cx);
    click(cx, "popover-trigger");
    let second = view.read_with(cx, |view, _| view.second_focus.clone());
    cx.update(|window, _| assert!(second.is_focused(window)));
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    let generation = cx.update(|window, _| window.debug_focus_generation());
    key(cx, "escape");
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, _| {
        assert!(second.is_focused(window));
        assert_eq!(window.debug_focus_generation(), generation);
    });
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "escape");
    cx.update(|window, _| assert!(trigger.is_focused(window)));
}
#[gpui::test]
fn final_none_releases_only_the_detached_popup_leaf_and_preserves_real_outside_focus(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.interactive = true;
        view.final_focus = PopoverFocusTarget::None;
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    click(cx, "popover-trigger");
    click(cx, "close");
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| {
        assert!(
            window.focused(cx).is_none(),
            "None must not leave the removed popup leaf logically focused"
        )
    });
    click(cx, "popover-trigger");
    click(cx, "after");
    let after = view.read_with(cx, |view, _| view.after_focus.clone());
    cx.update(|window, _| {
        assert!(
            after.is_focused(window),
            "None must not blur a real outside focus destination"
        )
    });
}
#[gpui::test]
fn final_handle_is_explicit_for_close_and_outside_press_but_not_for_tab_or_focus_out(
    cx: &mut TestAppContext,
) {
    tab_bindings(cx);
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.interactive = true;
        view.final_focus = PopoverFocusTarget::Handle(view.alternate_focus.clone());
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    click(cx, "popover-trigger");
    click(cx, "close");
    let alternate = view.read_with(cx, |view, _| view.alternate_focus.clone());
    let after = view.read_with(cx, |view, _| view.after_focus.clone());
    cx.update(|window, _| assert!(alternate.is_focused(window)));
    click(cx, "popover-trigger");
    click(cx, "after");
    cx.update(|window, _| {
        assert!(
            alternate.is_focused(window),
            "an explicit final Handle overrides an outside press destination"
        )
    });
    click(cx, "popover-trigger");
    cx.update(|window, cx| after.focus(window, cx));
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.update(|window, _| {
        assert!(
            after.is_focused(window),
            "a real FocusOut must keep its external destination"
        )
    });
    click(cx, "popover-trigger");
    key(cx, "tab");
    key(cx, "tab");
    key(cx, "tab");
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.update(|window, _| {
        assert!(
            after.is_focused(window),
            "Tab exits to the control after the trigger, regardless of final Handle"
        )
    });
}
#[gpui::test]
fn an_external_initial_handle_is_not_rejected_and_focus_out_does_not_pull_it_back(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.interactive = true;
        view.initial_focus = PopoverFocusTarget::Handle(view.after_focus.clone());
        view.final_focus = PopoverFocusTarget::Handle(view.alternate_focus.clone());
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    focus_trigger(cx);
    key(cx, "enter");
    let after = view.read_with(cx, |view, _| view.after_focus.clone());
    cx.update(|window, _| {
        assert!(
            after.is_focused(window),
            "the external Handle is a valid focus target"
        )
    });
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.last().copied()),
        Some((
            false,
            PopoverOpenChangeReason::Dismiss(PopupDismissReason::FocusOut)
        ))
    );
}

#[gpui::test]
fn cached_name_registration_follows_close_reopen_and_owner_removal(cx: &mut TestAppContext) {
    for deferred in [false, true] {
        let (view, cx) = cx.add_window_view(move |_, cx| RelationHarness::new(deferred, cx));
        cx.update(|window, _| {
            window
                .simulate_a11y_activation()
                .expect("activation callback")
        });
        draw(cx);
        assert_eq!(
            labelled_title(&accessibility(cx))
                .expect("initial actual title")
                .aria
                .label
                .as_deref(),
            Some("Cached title")
        );
        view.update(cx, |view, cx| {
            view.open = false;
            cx.notify();
        });
        draw(cx);
        let tree = accessibility(cx);
        assert!(
            !tree
                .nodes
                .values()
                .any(|node| node.aria.role == "Dialog" || node.aria.role == "Heading")
        );
        view.update(cx, |view, cx| {
            view.open = true;
            cx.notify();
        });
        draw(cx);
        let tree = accessibility(cx);
        assert_eq!(
            labelled_title(&tree)
                .expect("reopened actual title")
                .aria
                .label
                .as_deref(),
            Some("Cached title")
        );
        let dialog = tree
            .nodes
            .values()
            .find(|node| node.aria.role == "Dialog")
            .unwrap();
        assert_eq!(dialog.aria.described_by.len(), 1);
        assert!(
            tree.nodes
                .values()
                .any(|node| node.accesskit_id == dialog.aria.described_by[0]
                    && node.aria.role == "Label")
        );
        view.update(cx, |view, cx| {
            view.present = false;
            cx.notify();
        });
        draw(cx);
        assert!(
            !accessibility(cx)
                .nodes
                .values()
                .any(|node| node.aria.role == "Dialog" || node.aria.role == "Heading")
        );
        view.update(cx, |view, cx| {
            view.present = true;
            view.identity = "replacement-owner";
            cx.notify();
        });
        draw(cx);
        let tree = accessibility(cx);
        assert_eq!(
            tree.nodes
                .values()
                .filter(|node| node.aria.role == "Dialog")
                .count(),
            1
        );
        assert_eq!(
            labelled_title(&tree)
                .expect("new owner actual title")
                .aria
                .label
                .as_deref(),
            Some("Cached title")
        );
        cx.update(|window, _| {
            assert!(
                window.a11y_owner::<Popover>().is_none(),
                "owner scope must return to the caller"
            )
        });
    }
}

#[gpui::test]
fn nested_popover_names_and_descriptions_belong_to_their_own_live_dialog(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| NestedHarness {
        outer: true,
        inner: true,
        accept_inner_close: true,
        outer_requests: Vec::new(),
        inner_requests: Vec::new(),
    });
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("activation callback")
    });
    draw(cx);
    let tree = accessibility(cx);
    let mut names = Vec::new();
    for dialog in tree
        .nodes
        .values()
        .filter(|node| node.aria.role == "Dialog")
    {
        assert_eq!(dialog.aria.labelled_by.len(), 1);
        assert_eq!(dialog.aria.described_by.len(), 1);
        let title = tree
            .nodes
            .values()
            .find(|node| node.accesskit_id == dialog.aria.labelled_by[0])
            .expect("real heading target");
        let description = tree
            .nodes
            .values()
            .find(|node| node.accesskit_id == dialog.aria.described_by[0])
            .expect("real description target");
        assert_eq!(title.aria.role, "Heading");
        assert_eq!(description.aria.role, "Label");
        names.push((
            title.aria.label.clone().unwrap(),
            description.aria.label.clone().unwrap(),
        ));
    }
    names.sort();
    assert_eq!(
        names,
        vec![
            ("Inner title".into(), "Inner description".into()),
            ("Outer title".into(), "Outer description".into())
        ]
    );
    view.update(cx, |view, cx| {
        view.inner = false;
        cx.notify();
    });
    draw(cx);
    let tree = accessibility(cx);
    assert_eq!(
        tree.nodes
            .values()
            .filter(|node| node.aria.role == "Dialog")
            .count(),
        1
    );
    assert_eq!(
        labelled_title(&tree)
            .expect("outer title remains after inner removal")
            .aria
            .label
            .as_deref(),
        Some("Outer title")
    );
    cx.update(|window, _| assert!(window.a11y_owner::<Popover>().is_none()));
}

struct CachedClose {
    disabled: bool,
    selector: &'static str,
    label: &'static str,
    renders: std::rc::Rc<std::cell::Cell<usize>>,
}
impl Render for CachedClose {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let mut close = PopoverClose::new("close")
            .disabled(self.disabled)
            .accessibility_label(self.label)
            .w(px(140.))
            .h(px(28.))
            .child(self.label);
        let selector = self.selector;
        close.control.element = close
            .control
            .element
            .debug_selector(move || selector.into());
        close
    }
}
struct CachedCloseHarness {
    close: gpui::Entity<CachedClose>,
    renders: std::rc::Rc<std::cell::Cell<usize>>,
    deferred: bool,
    open: bool,
    accept: bool,
    requests: Vec<(bool, PopoverOpenChangeReason)>,
}
impl CachedCloseHarness {
    fn new(deferred: bool, cx: &mut Context<Self>) -> Self {
        let renders = std::rc::Rc::new(std::cell::Cell::new(0));
        Self {
            close: cx.new(|_| CachedClose {
                disabled: false,
                selector: "close",
                label: "Close",
                renders: renders.clone(),
            }),
            renders,
            deferred,
            open: false,
            accept: false,
            requests: Vec::new(),
        }
    }
}
impl Render for CachedCloseHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, &(open, reason), _, cx| {
            this.requests.push((open, reason));
            if this.accept || open {
                this.open = open;
                cx.notify();
            }
        });
        let mut trigger = PopoverTrigger::new("trigger")
            .accessibility_label("Open")
            .w(px(140.))
            .h(px(28.))
            .child("Open");
        trigger.control.element = trigger
            .control
            .element
            .debug_selector(|| "popover-trigger".into());
        let close = self
            .close
            .clone()
            .cached(gpui::StyleRefinement::default().w(px(140.)).h(px(28.)));
        let close = if self.deferred {
            gpui::deferred(close).into_any_element()
        } else {
            close.into_any_element()
        };
        div().p(px(40.)).child(
            Popover::new("cached-close-owner", self.open)
                .trigger(trigger)
                .popup(
                    PopoverPopup::new("popup")
                        .w(px(160.))
                        .h(px(48.))
                        .child(close),
                )
                .on_open_change(move |open, reason, window, cx| {
                    change(&(open, reason), window, cx)
                }),
        )
    }
}

#[gpui::test]
fn cached_and_deferred_close_activates_its_live_owner_without_rebuilding_on_parent_notify(
    cx: &mut TestAppContext,
) {
    for deferred in [false, true] {
        let (view, cx) = cx.add_window_view(move |_, cx| CachedCloseHarness::new(deferred, cx));
        cx.update(|window, _| {
            window.activate_window();
            window
                .simulate_a11y_activation()
                .expect("activation callback");
        });
        draw(cx);
        let trigger = focus_trigger(cx);
        click(cx, "popover-trigger");
        let close_focus = cx.update(|window, cx| window.focused(cx).expect("initial close focus"));
        let initial_renders = view.read_with(cx, |view, _| view.renders.get());
        view.update(cx, |_, cx| cx.notify());
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.renders.get()),
            initial_renders
        );
        cx.update(|window, _| {
            assert!(window.is_action_available_in(&super::parts::PopoverClosePress, &close_focus));
        });
        let mut expected_requests = 1;
        for activation in ["pointer", "enter", "space", "accessibility"] {
            match activation {
                "pointer" => click(cx, "close"),
                "enter" | "space" => key(cx, activation),
                "accessibility" => {
                    cx.update(|window, cx| trigger.focus(window, cx));
                    draw(cx);
                    let tree = accessibility(cx);
                    let close = tree
                        .nodes
                        .values()
                        .find(|node| {
                            node.aria.role == "Button"
                                && node.aria.label.as_deref() == Some("Close")
                        })
                        .expect("live named close");
                    ax_click(cx, close);
                }
                _ => unreachable!(),
            }
            expected_requests += 1;
            view.read_with(cx, |view, _| {
                assert!(
                    view.open,
                    "a rejected {activation} request must remain controlled"
                );
                assert_eq!(view.requests.len(), expected_requests, "{activation}");
                assert_eq!(
                    view.requests.last(),
                    Some(&(false, PopoverOpenChangeReason::ClosePress))
                );
            });
        }
        let close = view.read_with(cx, |view, _| view.close.clone());
        cx.update(|window, cx| close_focus.focus(window, cx));
        close.update(cx, |close, cx| {
            close.disabled = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "enter");
        key(cx, "space");
        click(cx, "close");
        let tree = accessibility(cx);
        let close_node = tree
            .nodes
            .values()
            .find(|node| node.aria.role == "Button" && node.aria.label.as_deref() == Some("Close"))
            .expect("disabled close remains a named button");
        ax_click(cx, close_node);
        view.read_with(cx, |view, _| {
            assert!(view.open);
            assert_eq!(view.requests.len(), expected_requests);
        });
        close.update(cx, |close, cx| {
            close.disabled = false;
            cx.notify();
        });
        draw(cx);
        let before_accept = view.read_with(cx, |view, _| view.renders.get());
        view.update(cx, |view, cx| {
            view.accept = true;
            cx.notify();
        });
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.renders.get()),
            before_accept
        );
        cx.update(|window, cx| close_focus.focus(window, cx));
        key(cx, "enter");
        view.read_with(cx, |view, _| {
            assert!(!view.open);
            assert_eq!(view.requests.len(), expected_requests + 1);
        });
        cx.update(|window, _| {
            assert!(trigger.is_focused(window));
            assert!(!window.is_action_available_in(&super::parts::PopoverClosePress, &close_focus));
        });
        key(cx, "space");
        assert!(view.read_with(cx, |view, _| view.open));
        click(cx, "close");
        assert!(!view.read_with(cx, |view, _| view.open));
        cx.update(|window, _| assert!(trigger.is_focused(window)));
    }
}

struct NestedCloseHarness {
    inner_close: gpui::Entity<CachedClose>,
    deferred: bool,
    outer: bool,
    inner: bool,
    accept_inner_close: bool,
    outer_requests: Vec<(bool, PopoverOpenChangeReason)>,
    inner_requests: Vec<(bool, PopoverOpenChangeReason)>,
}
impl Render for NestedCloseHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let outer = cx.listener(|this, &(open, reason), _, cx| {
            this.outer_requests.push((open, reason));
            this.outer = open;
            cx.notify();
        });
        let inner = cx.listener(|this, &(open, reason), _, cx| {
            this.inner_requests.push((open, reason));
            if open || this.accept_inner_close {
                this.inner = open;
                cx.notify();
            }
        });
        let mut outer_trigger = PopoverTrigger::new("outer-trigger")
            .w(px(160.))
            .h(px(28.))
            .accessibility_label("Outer")
            .child("Outer");
        outer_trigger.control.element = outer_trigger
            .control
            .element
            .debug_selector(|| "outer-trigger".into());
        let mut inner_trigger = PopoverTrigger::new("inner-trigger")
            .w(px(140.))
            .h(px(28.))
            .accessibility_label("Inner")
            .child("Inner");
        inner_trigger.control.element = inner_trigger
            .control
            .element
            .debug_selector(|| "inner-trigger".into());
        let mut outer_close = PopoverClose::new("close")
            .w(px(140.))
            .h(px(28.))
            .accessibility_label("Outer close")
            .child("Outer close");
        outer_close.control.element = outer_close
            .control
            .element
            .debug_selector(|| "outer-close".into());
        let inner_close = self
            .inner_close
            .clone()
            .cached(gpui::StyleRefinement::default().w(px(140.)).h(px(28.)));
        let inner_close = if self.deferred {
            gpui::deferred(inner_close).into_any_element()
        } else {
            inner_close.into_any_element()
        };
        let inner = Popover::new("inner", self.inner)
            .trigger(inner_trigger)
            .positioner(
                PopoverPositioner::new()
                    .side(crate::PopupSide::Right)
                    .side_offset(px(8.)),
            )
            .popup(
                PopoverPopup::new("inner-popup")
                    .w(px(160.))
                    .h(px(48.))
                    .child(inner_close),
            )
            .on_open_change(move |open, reason, window, cx| inner(&(open, reason), window, cx));
        div().p(px(100.)).child(
            Popover::new("outer", self.outer)
                .trigger(outer_trigger)
                .popup(
                    PopoverPopup::new("outer-popup")
                        .flex()
                        .flex_col()
                        .w(px(240.))
                        .h(px(100.))
                        .child(outer_close)
                        .child(inner),
                )
                .on_open_change(move |open, reason, window, cx| outer(&(open, reason), window, cx)),
        )
    }
}

#[gpui::test]
fn nested_cached_close_with_the_same_local_id_only_requests_its_nearest_popup(
    cx: &mut TestAppContext,
) {
    for deferred in [false, true] {
        let (view, cx) = cx.add_window_view(move |_, cx| NestedCloseHarness {
            inner_close: cx.new(|_| CachedClose {
                disabled: false,
                selector: "inner-close",
                label: "Inner close",
                renders: std::rc::Rc::new(std::cell::Cell::new(0)),
            }),
            deferred,
            outer: false,
            inner: false,
            accept_inner_close: false,
            outer_requests: Vec::new(),
            inner_requests: Vec::new(),
        });
        cx.update(|window, _| {
            window.activate_window();
            window
                .simulate_a11y_activation()
                .expect("activation callback");
        });
        draw(cx);
        click(cx, "outer-trigger");
        click(cx, "inner-trigger");
        let inner_close_focus =
            cx.update(|window, cx| window.focused(cx).expect("initial inner Close focus"));
        for activation in ["pointer", "enter"] {
            if activation == "pointer" {
                click(cx, "inner-close");
            } else {
                key(cx, "enter");
            }
            view.read_with(cx, |view, _| {
                assert!(view.outer && view.inner);
                assert_eq!(
                    view.outer_requests,
                    vec![(true, PopoverOpenChangeReason::TriggerPress)]
                );
                assert_eq!(
                    view.inner_requests.last(),
                    Some(&(false, PopoverOpenChangeReason::ClosePress))
                );
            });
        }
        let tree = accessibility(cx);
        let outer_close = tree
            .nodes
            .values()
            .find(|node| {
                node.aria.role == "Button" && node.aria.label.as_deref() == Some("Outer close")
            })
            .expect("outer close");
        ax_click(cx, outer_close);
        view.read_with(cx, |view, _| {
            assert!(view.outer && view.inner);
            assert_eq!(
                view.outer_requests.len(),
                1,
                "a lower layer must not close while its child is topmost"
            );
            assert_eq!(view.inner_requests.len(), 4);
            assert_eq!(
                view.inner_requests.last(),
                Some(&(
                    false,
                    PopoverOpenChangeReason::Dismiss(PopupDismissReason::OutsidePress)
                ))
            );
        });
        let before = view.read_with(cx, |view, cx| view.inner_close.read(cx).renders.get());
        view.update(cx, |view, cx| {
            view.accept_inner_close = true;
            cx.notify();
        });
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, cx| view.inner_close.read(cx).renders.get()),
            before
        );
        cx.update(|window, cx| inner_close_focus.focus(window, cx));
        draw(cx);
        cx.update(|window, _| {
            assert!(inner_close_focus.is_focused(window));
            assert!(
                window.is_action_available_in(&super::parts::PopoverClosePress, &inner_close_focus)
            );
        });
        key(cx, "space");
        view.read_with(cx, |view, _| {
            assert!(view.outer && !view.inner);
            assert_eq!(view.outer_requests.len(), 1);
            assert_eq!(view.inner_requests.len(), 5);
        });
        click(cx, "outer-close");
        view.read_with(cx, |view, _| {
            assert!(!view.outer && !view.inner);
            assert_eq!(
                view.outer_requests.last(),
                Some(&(false, PopoverOpenChangeReason::ClosePress))
            );
        });
    }
}

#[gpui::test]
fn closed_relation_owner_defers_part_updates_without_paint_input_or_live_accessibility(
    cx: &mut TestAppContext,
) {
    for deferred in [false, true] {
        let (view, cx) = cx.add_window_view(move |_, cx| RelationHarness::new(deferred, cx));
        let related = view.read_with(cx, |view, _| view.related.clone());
        let clicks = std::rc::Rc::new(std::cell::Cell::new(0));
        let focus = related.update(cx, |related, cx| {
            let focus = cx.focus_handle();
            related.activity = Some(RelationActivity {
                focus: focus.clone(),
                clicks: clicks.clone(),
            });
            cx.notify();
            focus
        });
        cx.update(|window, _| {
            window.activate_window();
            window
                .simulate_a11y_activation()
                .expect("activation callback");
        });
        draw(cx);
        let initial = accessibility(cx);
        let original_dialog = initial
            .nodes
            .values()
            .find(|node| node.aria.role == "Dialog")
            .unwrap();
        let old_owner = original_dialog.accesskit_id.clone();
        assert_eq!(original_dialog.aria.described_by.len(), 1);
        let stale_action = initial
            .nodes
            .values()
            .find(|node| {
                node.aria.role == "Button" && node.aria.label.as_deref() == Some("Lifetime action")
            })
            .expect("live probe action");
        let old_bounds = cx
            .debug_bounds("relation-activity")
            .expect("visible probe bounds");
        click(cx, "relation-activity");
        assert_eq!(clicks.get(), 1);
        let marker_is_painted = |window: &Window| {
            let scale = window.scale_factor();
            window.painted_quads().iter().any(|quad| {
                quad.bounds.size
                    == gpui::size(
                        gpui::ScaledPixels(6. * scale),
                        gpui::ScaledPixels(9. * scale),
                    )
            })
        };
        cx.update(|window, _| assert!(marker_is_painted(window)));
        view.update(cx, |view, cx| {
            view.open = false;
            cx.notify();
        });
        draw(cx);
        let closed_renders = view.read_with(cx, |view, _| view.related_renders.get());
        related.update(cx, |related, cx| {
            related.title_label = "Updated while closed".into();
            related.show_description = false;
            cx.notify();
        });
        draw(cx);
        view.update(cx, |_, cx| cx.notify());
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.related_renders.get()),
            closed_renders,
            "closed part updates must not traverse the visual subtree"
        );
        assert!(cx.debug_bounds("relation-activity").is_none());
        let closed = accessibility(cx);
        assert!(!closed.nodes.values().any(|node| {
            matches!(node.aria.role.as_str(), "Dialog" | "Heading")
                || node.aria.label.as_deref() == Some("Lifetime action")
                || node.aria.value.as_deref() == Some("Cached description")
        }));
        cx.update(|window, cx| {
            assert!(!marker_is_painted(window));
            assert!(!focus.is_focused(window));
            let current = window
                .focused(cx)
                .expect("closed owner retains its trigger focus");
            assert_ne!(window.next_tabbable(&current), Some(focus.clone()));
        });
        ax_click(cx, stale_action);
        cx.simulate_click(old_bounds.center(), Modifiers::default());
        draw(cx);
        assert_eq!(
            clicks.get(),
            1,
            "closed controls accept neither stale AX nor pointer input"
        );
        assert!(!view.read_with(cx, |view, _| view.open));
        cx.update(|window, _| assert!(!marker_is_painted(window)));

        // Inspect the first explicit reopened frame, before another draw settles focus.
        let reopened_json = cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.open = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
            window
                .debug_a11y_tree_json()
                .expect("first reopened AX tree")
        });
        let reopened: AccessibilityTree =
            gpui::private::serde_json::from_str(&reopened_json).unwrap();
        assert_eq!(
            labelled_title(&reopened).unwrap().aria.label.as_deref(),
            Some("Updated while closed")
        );
        let dialog = reopened
            .nodes
            .values()
            .find(|node| node.aria.role == "Dialog")
            .unwrap();
        assert_eq!(
            dialog.accesskit_id, old_owner,
            "the Root identity survives a closed interval"
        );
        assert!(
            dialog.aria.described_by.is_empty(),
            "removed description must not remain registered"
        );
        assert!(
            !reopened
                .nodes
                .values()
                .any(|node| node.aria.value.as_deref() == Some("Cached description"))
        );
        cx.update(|window, _| assert!(marker_is_painted(window)));
        draw(cx);
        click(cx, "relation-activity");
        assert_eq!(clicks.get(), 2);

        view.update(cx, |view, cx| {
            view.present = false;
            cx.notify();
        });
        draw(cx);
        assert!(
            !accessibility(cx)
                .nodes
                .values()
                .any(|node| node.aria.role == "Dialog")
        );
        related.update(cx, |related, cx| {
            related.title_label = "Replacement title".into();
            cx.notify();
        });
        let replacement_json = cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.present = true;
                view.identity = "replacement-owner";
                cx.notify();
            });
            window.draw(cx).clear(cx);
            window
                .debug_a11y_tree_json()
                .expect("replacement owner AX tree")
        });
        let replacement: AccessibilityTree =
            gpui::private::serde_json::from_str(&replacement_json).unwrap();
        let dialog = replacement
            .nodes
            .values()
            .find(|node| node.aria.role == "Dialog")
            .unwrap();
        assert_ne!(dialog.accesskit_id, old_owner);
        assert_eq!(
            labelled_title(&replacement).unwrap().aria.label.as_deref(),
            Some("Replacement title")
        );
        assert!(dialog.aria.described_by.is_empty());
        assert_eq!(
            replacement
                .nodes
                .values()
                .filter(|node| node.aria.role == "Dialog")
                .count(),
            1
        );
    }
}

#[gpui::test]
fn dropped_nested_relation_owners_do_not_reappear_in_the_parent_on_reopen(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| NestedHarness {
        outer: true,
        inner: true,
        accept_inner_close: true,
        outer_requests: Vec::new(),
        inner_requests: Vec::new(),
    });
    cx.update(|window, _| {
        window
            .simulate_a11y_activation()
            .expect("activation callback");
    });
    draw(cx);
    let initial = accessibility(cx);
    let old_inner_owner = initial
        .nodes
        .values()
        .find(|dialog| {
            dialog.aria.role == "Dialog"
                && initial.nodes.values().any(|title| {
                    dialog.aria.labelled_by.contains(&title.accesskit_id)
                        && title.aria.label.as_deref() == Some("Inner title")
                })
        })
        .expect("initial inner owner")
        .accesskit_id
        .clone();
    view.update(cx, |view, cx| {
        view.outer = false;
        cx.notify();
    });
    draw(cx);
    assert!(
        !accessibility(cx)
            .nodes
            .values()
            .any(|node| node.aria.role == "Dialog")
    );
    let parent_json = cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.outer = true;
            view.inner = false;
            cx.notify();
        });
        window.draw(cx).clear(cx);
        window.debug_a11y_tree_json().unwrap()
    });
    let parent: AccessibilityTree = gpui::private::serde_json::from_str(&parent_json).unwrap();
    assert!(
        parent
            .nodes
            .values()
            .all(|node| node.accesskit_id != old_inner_owner)
    );
    assert_eq!(
        parent
            .nodes
            .values()
            .filter(|node| node.aria.role == "Dialog")
            .count(),
        1
    );
    assert_eq!(
        labelled_title(&parent).unwrap().aria.label.as_deref(),
        Some("Outer title")
    );
    assert!(
        !parent
            .nodes
            .values()
            .any(|node| node.aria.label.as_deref() == Some("Inner title"))
    );
    let reopened_json = cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.inner = true;
            cx.notify();
        });
        window.draw(cx).clear(cx);
        window.debug_a11y_tree_json().unwrap()
    });
    let reopened: AccessibilityTree = gpui::private::serde_json::from_str(&reopened_json).unwrap();
    assert_eq!(
        reopened
            .nodes
            .values()
            .filter(|node| node.aria.role == "Dialog")
            .count(),
        2
    );
    let mut names = Vec::new();
    for dialog in reopened
        .nodes
        .values()
        .filter(|node| node.aria.role == "Dialog")
    {
        let title = reopened
            .nodes
            .values()
            .find(|node| dialog.aria.labelled_by.contains(&node.accesskit_id))
            .unwrap();
        let description = reopened
            .nodes
            .values()
            .find(|node| dialog.aria.described_by.contains(&node.accesskit_id))
            .unwrap();
        names.push((
            title.aria.label.clone().unwrap(),
            description.aria.label.clone().unwrap(),
        ));
    }
    names.sort();
    assert_eq!(
        names,
        vec![
            ("Inner title".to_owned(), "Inner description".to_owned()),
            ("Outer title".to_owned(), "Outer description".to_owned())
        ]
    );
}

#[gpui::test]
fn converted_button_activation_runs_once_and_can_prevent_open_change(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};
    struct CallerButton {
        cancel: bool,
        calls: Rc<Cell<usize>>,
        changes: Rc<Cell<usize>>,
    }
    impl Render for CallerButton {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let calls = self.calls.clone();
            let cancel = self.cancel;
            let mut trigger = PopoverTrigger::from(
                Button::new("caller-button")
                    .size(px(40.))
                    .child("Open")
                    .on_click(move |_, window, _| {
                        calls.set(calls.get() + 1);
                        if cancel {
                            window.prevent_default();
                        }
                    }),
            );
            trigger.control.element = trigger
                .control
                .element
                .debug_selector(|| "caller-button".into());
            let changes = self.changes.clone();
            Popover::new("caller-popover", false)
                .trigger(trigger)
                .popup(PopoverPopup::new("caller-popup").child("Details"))
                .on_open_change(move |_, _, _, _| changes.set(changes.get() + 1))
        }
    }
    let calls = Rc::new(Cell::new(0));
    let changes = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view({
        let calls = calls.clone();
        let changes = changes.clone();
        move |_, _| CallerButton {
            cancel: true,
            calls,
            changes,
        }
    });
    draw(cx);
    click(cx, "caller-button");
    assert_eq!(calls.get(), 1, "caller activation runs once");
    assert_eq!(
        changes.get(),
        0,
        "prevent_default cancels the opening request"
    );
    cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.cancel = false;
            cx.notify();
        })
    });
    draw(cx);
    click(cx, "caller-button");
    assert_eq!(calls.get(), 2, "one activation per click after rerender");
    assert_eq!(
        changes.get(),
        1,
        "uncancelled activation requests opening once"
    );
}
