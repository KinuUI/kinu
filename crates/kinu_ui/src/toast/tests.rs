use super::*;
use crate::{
    Button,
    test_support::{click, draw},
};
use gpui::{Context, Element, Modifiers, Render, TestAppContext, VisualTestContext, point, px};
use std::collections::BTreeMap;

struct Harness {
    open: bool,
    shown: bool,
    accept: bool,
    timeout: ToastTimeout,
    requests: Vec<(bool, ToastOpenChangeReason)>,
    actions: ToastActions,
    trigger_focus: FocusHandle,
    close_focus: FocusHandle,
}
impl Harness {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            shown: true,
            accept: true,
            timeout: ToastTimeout::After(Duration::from_millis(100)),
            requests: Vec::new(),
            actions: ToastActions::new(),
            trigger_focus: cx.focus_handle(),
            close_focus: cx.focus_handle(),
        }
    }
}
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut trigger = Button::new("show")
            .track_focus(&self.trigger_focus)
            .w(px(140.))
            .h(px(32.))
            .accessibility_label("Create toast")
            .child("Create toast")
            .on_click(cx.listener(|view, _, _, cx| {
                view.open = true;
                cx.notify();
            }));
        trigger.control.element = trigger.control.element.debug_selector(|| "show".into());
        let mut root = div()
            .id("fixture")
            .flex()
            .flex_col()
            .items_start()
            .gap(px(20.))
            .p(px(20.))
            .child(trigger);
        if self.shown {
            let actions = self.actions.clone();
            let mut close = Button::new("dismiss")
                .track_focus(&self.close_focus)
                .w(px(90.))
                .h(px(32.))
                .accessibility_label("Dismiss")
                .child("Dismiss")
                .on_click(move |_, window, cx| actions.close(window, cx).expect("mounted toast"));
            close.control.element = close.control.element.debug_selector(|| "dismiss".into());
            let content = div()
                .debug_selector(|| "toast".into())
                .flex()
                .flex_col()
                .gap(px(8.))
                .w(px(240.))
                .p(px(12.))
                .child("Saved")
                .child("Your changes were saved.")
                .child(close);
            let change = cx.listener(|view, &(open, reason), _, cx| {
                view.requests.push((open, reason));
                if view.accept {
                    view.open = open;
                }
                cx.notify();
            });
            root = root.child(
                Toast::new("saved", self.open)
                    .content(content)
                    .title("Saved")
                    .description("Your changes were saved.")
                    .timeout(self.timeout)
                    .actions(self.actions.clone())
                    .on_open_change(move |open, reason, window, cx| {
                        change(&(open, reason), window, cx)
                    }),
            );
        }
        root
    }
}
fn setup(cx: &mut TestAppContext) -> (Entity<Harness>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    cx.update(|window, _| window.activate_window());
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
fn timeout_requests_are_controlled_and_opening_does_not_move_focus(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    click(cx, "show");
    let trigger = view.read_with(cx, |view, _| view.trigger_focus.clone());
    cx.update(|window, _| {
        assert!(
            trigger.is_focused(window),
            "appearing toast must not steal focus"
        )
    });
    advance(cx, Duration::from_millis(100));
    view.read_with(cx, |view, _| {
        assert!(view.open);
        assert_eq!(view.requests, vec![(false, ToastOpenChangeReason::Timeout)]);
    });
    assert!(cx.debug_bounds("toast").is_some());
    advance(cx, Duration::from_secs(5));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.len()),
        1,
        "rejected expiry does not spin"
    );
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "dismiss");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.last().copied()),
        Some((false, ToastOpenChangeReason::Programmatic))
    );
    assert!(cx.debug_bounds("toast").is_none());
    cx.update(|window, _| {
        assert!(
            trigger.is_focused(window),
            "closing focused content returns to its previous owner"
        )
    });
    click(cx, "show");
    advance(cx, Duration::from_millis(100));
    assert!(
        !view.read_with(cx, |view, _| view.open),
        "a new opening receives a new timeout"
    );
}
#[gpui::test]
fn hover_focus_and_window_pause_preserve_remaining_time(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    click(cx, "show");
    advance(cx, Duration::from_millis(30));
    let toast = cx.debug_bounds("toast").expect("toast bounds").center();
    cx.simulate_mouse_move(toast, None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(300));
    assert!(view.read_with(cx, |view, _| view.open));
    let close = view.read_with(cx, |view, _| view.close_focus.clone());
    cx.update(|window, cx| close.focus(window, cx));
    cx.run_until_parked();
    cx.simulate_mouse_move(point(px(3.), px(3.)), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(300));
    assert!(
        view.read_with(cx, |view, _| view.open),
        "leaving hover cannot override focus pause"
    );
    let trigger = view.read_with(cx, |view, _| view.trigger_focus.clone());
    cx.update(|window, cx| trigger.focus(window, cx));
    cx.run_until_parked();
    draw(cx);
    advance(cx, Duration::from_millis(40));
    cx.deactivate_window();
    advance(cx, Duration::from_millis(200));
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    advance(cx, Duration::from_millis(29));
    assert!(view.read_with(cx, |view, _| view.open));
    advance(cx, Duration::from_millis(1));
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.requests.len()), 1);
}
#[gpui::test]
fn persistent_toast_and_unmounted_owner_do_not_leave_a_live_timer(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| {
        view.timeout = ToastTimeout::Persistent;
        cx.notify();
    });
    draw(cx);
    click(cx, "show");
    advance(cx, Duration::from_secs(30));
    assert!(view.read_with(cx, |view, _| view.open));
    view.update(cx, |view, cx| {
        view.timeout = ToastTimeout::After(Duration::from_millis(100));
        cx.notify();
    });
    draw(cx);
    let actions = view.read_with(cx, |view, _| view.actions.clone());
    view.update(cx, |view, cx| {
        view.shown = false;
        cx.notify();
    });
    draw(cx);
    advance(cx, Duration::from_secs(1));
    assert!(
        view.read_with(cx, |view, _| view.requests.is_empty()),
        "dropping the root cancels expiration"
    );
    cx.update(|window, cx| {
        assert_eq!(actions.close(window, cx), Err(ToastActionError::NotMounted))
    });
}
#[derive(gpui::private::serde::Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct AccessibilityTree {
    nodes: BTreeMap<String, AccessibilityNode>,
}
#[derive(gpui::private::serde::Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct AccessibilityNode {
    aria: Semantics,
}
#[derive(gpui::private::serde::Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct Semantics {
    role: String,
    label: Option<String>,
    description: Option<String>,
}
#[gpui::test]
fn only_visible_toast_has_named_status_semantics(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
    draw(cx);
    let tree = |cx: &mut VisualTestContext| -> AccessibilityTree {
        let json = cx.update(|window, _| window.debug_a11y_tree_json().expect("AX tree"));
        gpui::private::serde_json::from_str(&json).expect("valid tree")
    };
    assert!(
        !tree(cx)
            .nodes
            .values()
            .any(|node| node.aria.role == "Status")
    );
    click(cx, "show");
    let active = tree(cx);
    let status = active
        .nodes
        .values()
        .find(|node| node.aria.role == "Status")
        .expect("live notification");
    assert_eq!(status.aria.label.as_deref(), Some("Saved"));
    assert_eq!(
        status.aria.description.as_deref(),
        Some("Your changes were saved.")
    );
    let actions = view.read_with(cx, |view, _| view.actions.clone());
    cx.update(|window, cx| actions.close(window, cx).expect("mounted owner"));
    draw(cx);
    assert!(
        !tree(cx)
            .nodes
            .values()
            .any(|node| node.aria.role == "Status")
    );
}
#[test]
fn live_surface_preserves_name_and_adds_polite_announcement() {
    let surface = crate::live_region::LiveRegion(div().id("notice").role(Role::Status).aria_label("Saved"), gpui::accesskit::Live::Polite);
    let mut node = gpui::accesskit::Node::new(Role::Status);
    surface.write_a11y_info(&mut node);
    assert_eq!(node.live(), Some(gpui::accesskit::Live::Polite));
    assert_eq!(node.label(), Some("Saved"));
}
