use super::*;
use gpui::{
    AccessibleAction, Context, FocusHandle, KeyBinding, KeyDownEvent, KeyUpEvent, Keystroke,
    Modifiers, Render, TestAppContext, VisualTestContext, px,
};
use std::collections::BTreeMap;

gpui::actions!(dialog_fixture, [FocusNext, FocusPrevious]);

struct Harness {
    kind: DialogKind,
    open: bool,
    accept: bool,
    trigger_disabled: bool,
    prevent_trigger: bool,
    requests: Vec<(bool, DialogOpenChangeReason)>,
    actions: PopupActions,
    trigger_focus: FocusHandle,
    first_focus: FocusHandle,
    close_focus: FocusHandle,
    inside_clicks: usize,
    outside_clicks: usize,
    trigger_clicks: usize,
    confirmations: usize,
}
impl Harness {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            kind: DialogKind::Dialog,
            open: false,
            accept: true,
            trigger_disabled: false,
            prevent_trigger: false,
            requests: Vec::new(),
            actions: PopupActions::new(),
            trigger_focus: cx.focus_handle(),
            first_focus: cx.focus_handle(),
            close_focus: cx.focus_handle(),
            inside_clicks: 0,
            outside_clicks: 0,
            trigger_clicks: 0,
            confirmations: 0,
        }
    }
}
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut trigger = Button::new("trigger")
            .track_focus(&self.trigger_focus)
            .disabled(self.trigger_disabled)
            .w(px(140.))
            .h(px(32.))
            .accessibility_label("Edit notifications")
            .child("Edit notifications")
            .on_click(cx.listener(|this, _, window, _| {
                this.trigger_clicks += 1;
                if this.prevent_trigger {
                    window.prevent_default();
                }
            }));
        trigger.control.element = trigger.control.element.debug_selector(|| "trigger".into());
        let kind = self.kind;
        let cancel_action = self.actions.clone();
        let cancel = cx.listener(|this, _, _, cx| {
            this.inside_clicks += 1;
            cx.notify();
        });
        let first_label = match kind {
            DialogKind::Dialog => "Daily",
            DialogKind::Alert => "Cancel",
        };
        let mut first = Button::new("first")
            .track_focus(&self.first_focus)
            .w(px(180.))
            .h(px(30.))
            .accessibility_label(first_label)
            .child(first_label)
            .on_click(move |event, window, cx| {
                cancel(event, window, cx);
                if matches!(kind, DialogKind::Alert) {
                    cancel_action
                        .close(window, cx)
                        .expect("mounted alert actions");
                }
            });
        first.control.element = first.control.element.debug_selector(|| "first".into());
        let actions = self.actions.clone();
        let confirm = cx.listener(move |this, _, _, cx| {
            if matches!(kind, DialogKind::Alert) {
                this.confirmations += 1;
                cx.notify();
            }
        });
        let close_label = match kind {
            DialogKind::Dialog => "Done",
            DialogKind::Alert => "Delete",
        };
        let mut close = Button::new("close")
            .track_focus(&self.close_focus)
            .w(px(180.))
            .h(px(30.))
            .accessibility_label(close_label)
            .child(close_label)
            .on_click(move |event, window, cx| {
                confirm(event, window, cx);
                actions.close(window, cx).expect("mounted dialog actions");
            });
        close.control.element = close.control.element.debug_selector(|| "close".into());
        let content = div()
            .debug_selector(|| "content".into())
            .flex()
            .flex_col()
            .w(px(240.))
            .h(px(180.))
            .p(px(12.))
            .gap(px(8.))
            .child("Notification settings")
            .child(first)
            .child(close);
        let change = cx.listener(|this, &(open, reason), _, cx| {
            this.requests.push((open, reason));
            if this.accept {
                this.open = open;
                cx.notify();
            }
        });
        let mut outside = Button::new("outside")
            .w(px(140.))
            .h(px(32.))
            .accessibility_label("Background")
            .child("Background")
            .on_click(cx.listener(|this, _, _, cx| {
                this.outside_clicks += 1;
                cx.notify();
            }));
        outside.control.element = outside.control.element.debug_selector(|| "outside".into());
        macro_rules! configure {
            ($dialog:expr) => {
                $dialog
                    .trigger(trigger)
                    .content(content)
                    .title("Notification settings")
                    .description("Choose your notification frequency.")
                    .actions(self.actions.clone())
                    .on_open_change(move |open, reason, window, cx| {
                        change(&(open, reason), window, cx)
                    })
                    .into_any_element()
            };
        }
        let dialog = match kind {
            DialogKind::Dialog => configure!(Dialog::new("dialog", self.open)),
            DialogKind::Alert => configure!(AlertDialog::new("dialog", self.open)),
        };
        div()
            .id("fixture")
            .key_context("DialogFixture")
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .p(px(20.))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .child(dialog)
            .child(outside)
            .child(
                crate::Input::new("outside-input", "Background value")
                    .accessibility_label("Background input")
                    .w(px(180.))
                    .h(px(30.)),
            )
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
    let center = cx
        .debug_bounds(selector)
        .expect("laid out control")
        .center();
    cx.simulate_click(center, Modifiers::default());
    draw(cx);
}
fn key(cx: &mut VisualTestContext, text: &str) {
    let keystroke = Keystroke::parse(text).expect("valid key");
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    draw(cx);
}
#[gpui::test]
fn controlled_open_and_close_rejections_preserve_the_dialog_and_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    cx.update(|window, _| window.activate_window());
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    click(cx, "trigger");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert!(cx.debug_bounds("content").is_none());
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.clone()),
        vec![(true, DialogOpenChangeReason::TriggerPress)]
    );
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "trigger");
    let (first, trigger) = view.read_with(cx, |view, _| {
        (view.first_focus.clone(), view.trigger_focus.clone())
    });
    cx.update(|window, _| assert!(first.is_focused(window), "opening enters the content"));
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    key(cx, "escape");
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, _| assert!(first.is_focused(window), "rejected Escape preserves focus"));
    let actions = view.read_with(cx, |view, _| view.actions.clone());
    cx.update(|window, cx| actions.close(window, cx).expect("mounted dialog"));
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, _| assert!(first.is_focused(window)));
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| actions.close(window, cx).expect("mounted dialog"));
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.last().copied()),
        Some((
            false,
            DialogOpenChangeReason::Dismiss(PopupDismissReason::Programmatic)
        ))
    );
    cx.update(|window, _| {
        assert!(
            trigger.is_focused(window),
            "accepted close restores the trigger"
        )
    });
    assert!(cx.debug_bounds("content").is_none());
}
#[gpui::test]
fn trigger_uses_button_keys_and_preserves_caller_activation_and_disabled_policy(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let focus = view.read_with(cx, |view, _| view.trigger_focus.clone());
    cx.update(|window, cx| focus.focus(window, cx));
    key(cx, "enter");
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "escape");
    key(cx, "space");
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "escape");
    assert_eq!(view.read_with(cx, |view, _| view.trigger_clicks), 2);
    view.update(cx, |view, cx| {
        view.prevent_trigger = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "trigger");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.trigger_clicks), 3);
    view.update(cx, |view, cx| {
        view.trigger_disabled = true;
        cx.notify();
    });
    draw(cx);
    click(cx, "trigger");
    key(cx, "enter");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.trigger_clicks), 3);
}
#[gpui::test]
fn modal_tab_cycles_and_outside_press_does_not_activate_the_background(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("tab", FocusNext, Some("DialogFixture")),
            KeyBinding::new("shift-tab", FocusPrevious, Some("DialogFixture")),
        ])
    });
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    click(cx, "trigger");
    let (first, close) = view.read_with(cx, |view, _| {
        (view.first_focus.clone(), view.close_focus.clone())
    });
    key(cx, "shift-tab");
    cx.update(|window, _| assert!(close.is_focused(window), "backward boundary wraps"));
    key(cx, "tab");
    cx.update(|window, _| assert!(first.is_focused(window), "forward boundary wraps"));
    key(cx, "tab");
    cx.update(|window, _| assert!(close.is_focused(window)));
    assert!(view.read_with(cx, |view, _| view.open));
    click(cx, "first");
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.inside_clicks), 1);
    click(cx, "outside");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.outside_clicks), 0);
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.last().copied()),
        Some((
            false,
            DialogOpenChangeReason::Dismiss(PopupDismissReason::OutsidePress)
        ))
    );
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
    aria: Semantics,
}
#[derive(gpui::private::serde::Deserialize)]
#[serde(crate = "gpui::private::serde")]
struct Semantics {
    role: String,
    label: Option<String>,
    description: Option<String>,
}
fn accessibility(cx: &mut VisualTestContext) -> AccessibilityTree {
    let json = cx.update(|window, _| window.debug_a11y_tree_json().expect("active accessibility"));
    gpui::private::serde_json::from_str(&json).expect("valid AX tree")
}
fn ax_click(cx: &mut VisualTestContext, node: &AccessibilityNode) {
    let id = gpui::accesskit::NodeId(node.accesskit_id.parse().expect("node id"));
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
fn accessibility_names_the_live_dialog_and_routes_trigger_and_close_activation(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
    draw(cx);
    let tree = accessibility(cx);
    assert!(!tree.nodes.values().any(|node| node.aria.role == "Dialog"));
    let trigger = tree
        .nodes
        .values()
        .find(|node| node.aria.label.as_deref() == Some("Edit notifications"))
        .expect("trigger");
    ax_click(cx, trigger);
    assert!(view.read_with(cx, |view, _| view.open));
    let tree = accessibility(cx);
    let content = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "Dialog")
        .expect("live dialog");
    assert_eq!(content.aria.label.as_deref(), Some("Notification settings"));
    assert_eq!(
        content.aria.description.as_deref(),
        Some("Choose your notification frequency.")
    );
    assert!(
        !tree
            .nodes
            .values()
            .any(|node| node.aria.label.as_deref() == Some("Edit notifications")),
        "the trigger is outside the active modal AX subtree"
    );
    let close = tree
        .nodes
        .values()
        .find(|node| node.aria.label.as_deref() == Some("Done"))
        .expect("close");
    ax_click(cx, close);
    assert!(!view.read_with(cx, |view, _| view.open));
    let tree = accessibility(cx);
    assert!(!tree.nodes.values().any(|node| node.aria.role == "Dialog"));
}
#[test]
fn modal_surface_preserves_the_original_box_semantics() {
    let content = div()
        .id("content")
        .role(Role::Dialog)
        .aria_label("Settings")
        .aria_description("Frequency");
    let surface = ModalSurface(content);
    let mut node = gpui::accesskit::Node::new(Role::Dialog);
    surface.write_a11y_info(&mut node);
    assert!(node.is_modal());
    assert_eq!(node.label(), Some("Settings"));
    assert_eq!(node.description(), Some("Frequency"));
    assert_eq!(surface.id(), Some("content".into()));
}

#[gpui::test]
fn alert_outside_press_keeps_open_without_a_request_and_escape_stays_controlled(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.kind = DialogKind::Alert;
        view
    });
    cx.update(|window, _| {
        window.activate_window();
        window.simulate_a11y_activation().expect("AX activation");
    });
    draw(cx);
    click(cx, "trigger");
    let tree = accessibility(cx);
    let alert = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "AlertDialog")
        .expect("live alert dialog");
    assert_eq!(alert.aria.label.as_deref(), Some("Notification settings"));
    assert_eq!(
        alert.aria.description.as_deref(),
        Some("Choose your notification frequency.")
    );
    assert!(!tree.nodes.values().any(|node| node.aria.role == "Dialog"));
    let first = view.read_with(cx, |view, _| view.first_focus.clone());
    cx.update(|window, _| assert!(first.is_focused(window)));
    click(cx, "outside");
    view.read_with(cx, |view, _| {
        assert!(view.open);
        assert_eq!(view.outside_clicks, 0);
        assert_eq!(view.confirmations, 0);
        assert_eq!(
            view.requests,
            vec![(true, DialogOpenChangeReason::TriggerPress)]
        );
    });
    cx.update(|window, _| {
        assert!(
            first.is_focused(window),
            "outside press cannot move modal focus"
        )
    });
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    key(cx, "escape");
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.last().copied()),
        Some((
            false,
            DialogOpenChangeReason::Dismiss(PopupDismissReason::EscapeKey)
        ))
    );
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
    let trigger = view.read_with(cx, |view, _| view.trigger_focus.clone());
    cx.update(|window, _| assert!(trigger.is_focused(window)));
    assert!(
        !accessibility(cx)
            .nodes
            .values()
            .any(|node| node.aria.role == "AlertDialog")
    );
}

#[gpui::test]
fn alert_cancel_and_confirm_are_caller_buttons_and_imperative_close_remains_controlled(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut view = Harness::new(cx);
        view.kind = DialogKind::Alert;
        view
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    click(cx, "trigger");
    click(cx, "first");
    view.read_with(cx, |view, _| {
        assert!(!view.open);
        assert_eq!(view.inside_clicks, 1);
        assert_eq!(view.confirmations, 0);
    });
    click(cx, "trigger");
    key(cx, "tab");
    let confirm = view.read_with(cx, |view, _| view.close_focus.clone());
    cx.update(|window, _| assert!(confirm.is_focused(window)));
    key(cx, "enter");
    view.read_with(cx, |view, _| {
        assert!(!view.open);
        assert_eq!(view.confirmations, 1);
    });
    view.update(cx, |view, cx| {
        view.open = true;
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    let actions = view.read_with(cx, |view, _| view.actions.clone());
    cx.update(|window, cx| actions.close(window, cx).expect("mounted alert"));
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.last().copied()),
        Some((
            false,
            DialogOpenChangeReason::Dismiss(PopupDismissReason::Programmatic)
        ))
    );
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| actions.close(window, cx).expect("mounted alert"));
    draw(cx);
    view.read_with(cx, |view, _| {
        assert!(!view.open);
        assert_eq!(view.confirmations, 1, "imperative dismissal cannot confirm");
    });
}

#[gpui::test]
fn modal_dialog_and_alert_hide_background_ax_until_accepted_close(cx: &mut TestAppContext) {
    let mut leaks = Vec::new();
    for kind in [DialogKind::Dialog, DialogKind::Alert] {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let mut view = Harness::new(cx);
            view.kind = kind;
            view
        });
        cx.update(|window, _| {
            window.activate_window();
            window.simulate_a11y_activation().expect("AX activation");
        });
        draw(cx);
        let labels = ["Background", "Background input"];
        let closed = accessibility(cx);
        for label in labels {
            assert!(
                closed
                    .nodes
                    .values()
                    .any(|node| node.aria.label.as_deref() == Some(label)),
                "closed background {label} must be present"
            );
        }
        click(cx, "trigger");
        let role = match kind {
            DialogKind::Dialog => "Dialog",
            DialogKind::Alert => "AlertDialog",
        };
        let tree = accessibility(cx);
        let content = tree
            .nodes
            .values()
            .find(|node| node.aria.role == role)
            .expect("modal content must remain in AX");
        assert_eq!(content.aria.label.as_deref(), Some("Notification settings"));
        assert_eq!(
            content.aria.description.as_deref(),
            Some("Choose your notification frequency.")
        );
        let close_label = match kind {
            DialogKind::Dialog => "Done",
            DialogKind::Alert => "Delete",
        };
        assert!(
            tree.nodes.values().any(|node| node.aria.role == "Button"
                && node.aria.label.as_deref() == Some(close_label)),
            "modal close must remain in AX"
        );
        let first_label = match kind {
            DialogKind::Dialog => "Daily",
            DialogKind::Alert => "Cancel",
        };
        assert!(
            tree.nodes.values().any(|node| node.aria.role == "Button"
                && node.aria.label.as_deref() == Some(first_label)),
            "modal content action must remain in AX"
        );
        for node in tree
            .nodes
            .values()
            .filter(|node| labels.contains(&node.aria.label.as_deref().unwrap_or("")))
        {
            leaks.push(format!(
                "{role}: node={} role={} name={:?}",
                node.accesskit_id, node.aria.role, node.aria.label
            ));
        }
        let background = closed
            .nodes
            .values()
            .find(|node| node.aria.label.as_deref() == Some("Background"))
            .unwrap();
        ax_click(cx, background);
        assert!(
            view.read_with(cx, |view, _| view.open),
            "an old background AX Click must not dismiss the modal"
        );
        assert_eq!(view.read_with(cx, |view, _| view.outside_clicks), 0);
        let background_input = closed
            .nodes
            .values()
            .find(|node| node.aria.label.as_deref() == Some("Background input"))
            .unwrap();
        cx.update(|window, cx| {
            window.simulate_a11y_action(
                gpui::accesskit::ActionRequest {
                    action: AccessibleAction::Focus,
                    target_tree: gpui::accesskit::TreeId::ROOT,
                    target_node: gpui::accesskit::NodeId(
                        background_input.accesskit_id.parse().unwrap(),
                    ),
                    data: None,
                },
                cx,
            )
        });
        draw(cx);
        cx.update(|window, cx| {
            assert!(
                view.read(cx).first_focus.is_focused(window),
                "an old background AX Focus must not steal modal focus"
            )
        });
        click(cx, "close");
        assert!(!view.read_with(cx, |view, _| view.open));
        let closed = accessibility(cx);
        assert!(
            !closed.nodes.values().any(|node| node.aria.role == role),
            "closed modal content must be absent"
        );
        for label in labels {
            assert!(
                closed
                    .nodes
                    .values()
                    .any(|node| node.aria.label.as_deref() == Some(label)),
                "accepted close must restore background {label}"
            );
        }
    }
    assert!(
        leaks.is_empty(),
        "open modal background AX nodes must be absent: {}",
        leaks.join("; ")
    );
}

#[gpui::test]
fn triggerless_dialog_uses_viewport_anchor_and_restores_actual_previous_focus(
    cx: &mut TestAppContext,
) {
    struct Palette {
        open: bool,
        previous: FocusHandle,
        input: FocusHandle,
    }
    impl Render for Palette {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let close = cx.listener(|this, _, _, cx| {
                this.open = false;
                cx.notify();
            });
            div()
                .child(
                    Button::new("previous")
                        .track_focus(&self.previous)
                        .child("Previous"),
                )
                .child(
                    Dialog::new("palette", self.open)
                        .viewport_anchor(crate::popup::PopupViewportAnchor {
                            viewport: gpui::point(0.5, 1. / 3.),
                            surface: gpui::point(0.5, 0.),
                        })
                        .title("Command Palette")
                        .description("Search for a command to run...")
                        .content(
                            div()
                                .debug_selector(|| "palette".into())
                                .w(px(240.))
                                .h(px(120.))
                                .child(
                                    crate::Input::new("query", "")
                                        .track_focus(&self.input)
                                        .accessibility_label("Search commands"),
                                ),
                        )
                        .on_open_change(move |_, _, window, cx| close(&(), window, cx)),
                )
        }
    }
    let (view, cx) = cx.add_window_view(|_, cx| Palette {
        open: false,
        previous: cx.focus_handle(),
        input: cx.focus_handle(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
    draw(cx);
    let previous = view.read_with(cx, |view, _| view.previous.clone());
    cx.update(|window, cx| previous.focus(window, cx));
    view.update(cx, |view, cx| {
        view.open = true;
        cx.notify();
    });
    draw(cx);
    let bounds = cx.debug_bounds("palette").expect("visible palette");
    cx.update(|window, _| {
        let viewport = window.fully_visible_bounds();
        assert!((bounds.top() - (viewport.top() + viewport.size.height / 3.)).abs() < px(1.));
        assert!((bounds.center().x - viewport.center().x).abs() < px(1.));
    });
    let tree = accessibility(cx);
    let modal = tree
        .nodes
        .values()
        .find(|node| node.aria.role == "Dialog")
        .expect("modal dialog semantics");
    assert_eq!(modal.aria.label.as_deref(), Some("Command Palette"));
    assert_eq!(
        modal.aria.description.as_deref(),
        Some("Search for a command to run...")
    );
    let input = view.read_with(cx, |view, _| view.input.clone());
    cx.update(|window, _| assert!(input.is_focused(window)));
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.update(|window, _| assert!(previous.is_focused(window)));
}
