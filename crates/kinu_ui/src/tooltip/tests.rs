use super::*;
use crate::test_support::{draw, key};
use gpui::{AppContext, Entity, Modifiers, Render, TestAppContext, VisualTestContext, point};

gpui::actions!(tooltip_fixture, [Next]);
struct Fixture {
    open: bool,
    accept: bool,
    disabled: bool,
    shown: bool,
    requests: Vec<(bool, TooltipOpenChangeReason)>,
    focus: FocusHandle,
    after: FocusHandle,
    modal_open: bool,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div()
            .key_context("TooltipFixture")
            .p(px(40.))
            .flex()
            .flex_col()
            .on_action(|_: &Next, window, cx| window.focus_next(cx));
        if self.shown {
            let mut trigger = Button::new("trigger")
                .track_focus(&self.focus)
                .w(px(100.))
                .h(px(28.))
                .accessibility_label("Trigger")
                .child("Trigger");
            trigger.control.element = trigger.control.element.debug_selector(|| "trigger".into());
            let change = cx.listener(|this, value: &(bool, TooltipOpenChangeReason), _, cx| {
                this.requests.push(*value);
                if this.accept {
                    this.open = value.0;
                }
                cx.notify();
            });
            root = root.child(
                Tooltip::new("tooltip", self.open)
                    .description("Tooltip details")
                    .disabled(self.disabled)
                    .trigger(trigger)
                    .content(div().w(px(140.)).h(px(28.)).child("Tooltip details"))
                    .close_delay(Duration::from_millis(40))
                    .on_open_change(move |open, reason, window, cx| {
                        change(&(open, reason), window, cx)
                    }),
            );
        }
        let modal = cx.listener(|view, open: &bool, _, cx| {
            view.modal_open = *open;
            cx.notify();
        });
        root.child(
            Button::new("after")
                .track_focus(&self.after)
                .w(px(100.))
                .h(px(28.))
                .child("After"),
        )
        .children(self.modal_open.then(|| {
            crate::Dialog::new("escape-modal", self.modal_open)
                .trigger(Button::new("modal-trigger").child("Modal"))
                .content(
                    div()
                        .w(px(200.))
                        .h(px(100.))
                        .child(Button::new("modal-child").child("Inside")),
                )
                .on_open_change(move |open, _, window, cx| modal(&open, window, cx))
        }))
    }
}
fn setup(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut VisualTestContext) {
    cx.update(|cx| cx.bind_keys([gpui::KeyBinding::new("tab", Next, Some("TooltipFixture"))]));
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        open: false,
        accept: true,
        disabled: false,
        shown: true,
        requests: Vec::new(),
        focus: cx.focus_handle(),
        after: cx.focus_handle(),
        modal_open: false,
    });
    cx.update(|window, _| window.activate_window());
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
fn hover_delays_open_and_close_without_moving_focus(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let trigger = cx.debug_bounds("trigger").unwrap().center();
    cx.simulate_mouse_move(trigger, None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(599));
    assert!(!view.read_with(cx, |view, _| view.open));
    advance(cx, Duration::from_millis(1));
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| assert!(!view.read(cx).focus.is_focused(window)));
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
    advance(cx, Duration::from_millis(39));
    assert!(view.read_with(cx, |view, _| view.open));
    advance(cx, Duration::from_millis(1));
    assert!(!view.read_with(cx, |view, _| view.open));
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.requests,
            [
                (true, TooltipOpenChangeReason::Hover),
                (false, TooltipOpenChangeReason::Hover)
            ]
        )
    });
}
#[gpui::test]
fn hover_tooltip_escape_uses_top_owner_without_taking_external_focus(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
    draw(cx);
    let trigger = cx.debug_bounds("trigger").unwrap().center();
    cx.simulate_mouse_move(trigger, None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(600));
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| assert!(view.read(cx).after.is_focused(window)));
    key(cx, "escape");
    assert!(
        !view.read_with(cx, |view, _| view.open),
        "Escape must close a hover tooltip while a different control owns focus"
    );
    cx.update(|window, cx| assert!(view.read(cx).after.is_focused(window)));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.last().copied()),
        Some((false, TooltipOpenChangeReason::Escape))
    );
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_move(trigger, None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(600));
    view.update(cx, |view, cx| {
        view.modal_open = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open && view.modal_open));
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.modal_open));
    assert!(
        view.read_with(cx, |view, _| view.open),
        "a non-top tooltip must not take the modal owner's Escape"
    );
}

#[gpui::test]
fn keyboard_focus_escape_and_tab_preserve_trigger_ownership_and_real_description(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    cx.update(|window, _| {
        window.simulate_a11y_activation().unwrap();
    });
    cx.run_until_parked();
    cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
    key(cx, "tab");
    cx.run_until_parked();
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| {
        assert!(view.read(cx).focus.is_focused(window));
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        let tip = nodes
            .values()
            .find(|node| node["aria"]["role"] == "Tooltip")
            .unwrap();
        let trigger = nodes
            .values()
            .find(|node| node["aria"]["label"] == "Trigger")
            .unwrap();
        assert_eq!(tip["aria"]["label"], "Tooltip details");
        assert_eq!(
            trigger["aria"]["described_by"],
            gpui::private::serde_json::json!([tip["accesskit_id"]])
        );
    });
    key(cx, "escape");
    cx.run_until_parked();
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    key(cx, "tab");
    cx.update(|window, cx| assert!(view.read(cx).after.is_focused(window)));
}
#[gpui::test]
fn rejection_disabled_and_root_removal_cancel_pending_requests(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    let trigger = cx.debug_bounds("trigger").unwrap().center();
    cx.simulate_mouse_move(trigger, None, Modifiers::default());
    advance(cx, Duration::from_millis(600));
    view.read_with(cx, |view, _| {
        assert!(!view.open);
        assert_eq!(view.requests, [(true, TooltipOpenChangeReason::Hover)]);
    });
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
    draw(cx);
    view.update(cx, |view, cx| {
        view.accept = true;
        view.requests.clear();
        cx.notify();
    });
    draw(cx);
    cx.simulate_mouse_move(trigger, None, Modifiers::default());
    draw(cx);
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    draw(cx);
    advance(cx, Duration::from_millis(600));
    assert!(view.read_with(cx, |view, _| view.requests.is_empty()));
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
    view.update(cx, |view, cx| {
        view.disabled = false;
        cx.notify();
    });
    draw(cx);
    cx.simulate_mouse_move(trigger, None, Modifiers::default());
    draw(cx);
    view.update(cx, |view, cx| {
        view.shown = false;
        cx.notify();
    });
    draw(cx);
    advance(cx, Duration::from_millis(600));
    assert!(view.read_with(cx, |view, _| view.requests.is_empty()));
}

struct InferredPanel {
    open: [bool; 3],
}
impl Render for InferredPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut panel = div().flex();
        for (index, label) in ["Bold", "Italic", "Underline"].into_iter().enumerate() {
            let mut trigger = Button::new(label).size(px(32.)).child(label);
            trigger.control.element = trigger.control.element.debug_selector(move || label.into());
            let change = cx.listener(move |panel, open: &bool, _, cx| {
                panel.open[index] = *open;
                cx.notify();
            });
            panel = panel.child(
                Tooltip::new(label, self.open[index])
                    .trigger(trigger)
                    .description(label)
                    .content(div().w(px(100.)).h(px(24.)).child(label))
                    .on_open_change(move |open, _, window, cx| change(&open, window, cx)),
            );
        }
        panel
    }
}
struct CachedPanel {
    panel: Entity<InferredPanel>,
}
impl Render for CachedPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("TooltipFixture")
            .p(px(40.))
            .on_action(|_: &Next, window, cx| window.focus_next(cx))
            .child(self.panel.clone().cached(StyleRefinement::default()))
    }
}
#[gpui::test]
fn cached_three_inferred_triggers_open_on_hover_and_keyboard_focus(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys([gpui::KeyBinding::new("tab", Next, Some("TooltipFixture"))]));
    let (host, cx) = cx.add_window_view(|_, cx| CachedPanel {
        panel: cx.new(|_| InferredPanel { open: [false; 3] }),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    let bold = cx.debug_bounds("Bold").unwrap().center();
    cx.simulate_mouse_move(bold, None, Modifiers::default());
    advance(cx, Duration::from_millis(600));
    host.read_with(cx, |host, cx| assert!(host.panel.read(cx).open[0]));
    cx.simulate_click(bold, Modifiers::default());
    draw(cx);
    key(cx, "tab");
    cx.run_until_parked();
    draw(cx);
    host.read_with(cx, |host, cx| assert!(host.panel.read(cx).open[1]));
}
