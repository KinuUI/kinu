use super::*;
use crate::test_support::{draw, key};
use gpui::{AppContext, Entity, Modifiers, Render, TestAppContext, VisualTestContext, point};

struct LinkProbe {
    records: std::cell::RefCell<Vec<String>>,
}
impl Global for LinkProbe {}
pub(super) fn record_runtime(event: &str, state: &Runtime, window: &Window, cx: &App) {
    if cx.has_global::<LinkProbe>() {
        cx.global::<LinkProbe>().records.borrow_mut().push(format!("{event}: open={} disabled={} pointer={} hover={} keyboard={} modality={} condition={} change={} mouse={:?} anchor={:?} popup={:?}", state.open, state.disabled, state.pointer_enabled, state.trigger_hovered, state.keyboard_focused, window.last_input_was_keyboard(), state.open_condition.as_ref().is_none_or(|condition| condition(window,cx)),state.change.is_some(), window.mouse_position(), state.trigger_bounds.get(), state.geometry.get().map(|geometry| geometry.position.bounds)));
        cx.global::<LinkProbe>().records.borrow_mut().push(format!("{event}: pending={} suppressed={} condition_active={} focus={:?}", state.pending.is_some(), state.suppressed, state.open_condition_active, state.focus));
    }
}
pub(super) fn record_bounds(bounds: Bounds<Pixels>, cx: &App) {
    if cx.has_global::<LinkProbe>() {
        cx.global::<LinkProbe>()
            .records
            .borrow_mut()
            .push(format!("wrapper: {bounds:?}"));
    }
}
fn probe(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| cx.global::<LinkProbe>().records.borrow().clone())
}

struct LinkFixture {
    open: bool,
    disabled: bool,
    clicks: usize,
    focus: FocusHandle,
    after: FocusHandle,
    tab_actions: usize,
    declared_tab_stop: bool,
    tracked_tab_stop: Option<bool>,
    allowed: Rc<Cell<bool>>,
}
impl Render for LinkFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let click = cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
            this.clicks += 1;
            cx.notify();
        });
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let allowed = self.allowed.clone();
        let next = cx.listener(|this, _: &Next, window, cx| {
            this.tab_actions += 1;
            window.focus_next(cx);
        });
        let mut link = Link::new("native-link", "https://example.com/docs")
            .disabled(self.disabled)
            .tab_stop(self.declared_tab_stop)
            .aria_label("Docs")
            .w(px(100.))
            .h(px(28.))
            .debug_selector(|| "native-link".into())
            .on_click(move |event, window, cx| click(event, window, cx))
            .child("Docs");
        if let Some(tab_stop) = self.tracked_tab_stop {
            link = link.track_focus(&self.focus.clone().tab_stop(tab_stop));
        }
        div()
            .p(px(40.))
            .key_context("TooltipFixture")
            .on_action(move |action: &Next, window, cx| next(action, window, cx))
            .child(
                Tooltip::new("link-tooltip", self.open)
                    .open_when(move |_, _| allowed.get())
                    .trigger_link(link, &self.focus)
                    .open_delay(Duration::ZERO)
                    .description("Full documentation name")
                    .content(
                        div()
                            .w(px(160.))
                            .h(px(28.))
                            .child("Full documentation name"),
                    )
                    .on_open_change(move |open, _, window, cx| change(&open, window, cx)),
            )
            .child(
                Button::new("after-link")
                    .track_focus(&self.after)
                    .child("After link"),
            )
    }
}
fn setup_link(cx: &mut TestAppContext) -> (Entity<LinkFixture>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(LinkProbe {
            records: std::cell::RefCell::new(Vec::new()),
        })
    });
    cx.update(|cx| cx.bind_keys([gpui::KeyBinding::new("tab", Next, Some("TooltipFixture"))]));
    let (view, cx) = cx.add_window_view(|_, cx| LinkFixture {
        open: false,
        disabled: false,
        clicks: 0,
        focus: cx.focus_handle(),
        after: cx.focus_handle(),
        tab_actions: 0,
        declared_tab_stop: true,
        tracked_tab_stop: None,
        allowed: Rc::new(Cell::new(true)),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    (view, cx)
}

#[gpui::test]
fn native_link_focus_query_preserves_an_explicit_callers_handle(cx: &mut TestAppContext) {
    let (view, cx) = setup_link(cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).focus.clone();
        let link = Link::new("queried-link", "https://example.com/docs").track_focus(&focus);
        assert_eq!(link.tracked_focus_handle(), Some(&focus));
        assert!(!focus.is_focused(window));
        assert!(
            Link::new("untracked-link", "https://example.com/")
                .tracked_focus_handle()
                .is_none()
        );
    });
}

#[gpui::test]
fn link_open_condition_gates_tooltip_requests_without_disabling_navigation(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup_link(cx);
    view.update(cx, |view, cx| {
        view.allowed.set(false);
        cx.notify();
    });
    draw(cx);
    let bounds = cx.debug_bounds("native-link").expect("native link bounds");
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::ZERO);
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.simulate_click(bounds.center(), Modifiers::default());
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.clicks), 1);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
    view.update(cx, |view, cx| {
        view.allowed.set(true);
        cx.notify();
    });
    draw(cx);
    cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::ZERO);
    assert!(view.read_with(cx, |view, _| view.open));
    view.update(cx, |view, cx| {
        view.allowed.set(false);
        cx.notify();
    });
    draw(cx);
    cx.run_until_parked();
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn link_tooltip_preserves_native_url_callback_and_trigger_dimensions(cx: &mut TestAppContext) {
    let (view, cx) = setup_link(cx);
    let bounds = cx.debug_bounds("native-link").expect("native link bounds");
    assert_eq!(bounds.size, gpui::size(px(100.), px(28.)));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::ZERO);
    assert!(view.read_with(cx, |view, _| view.open), "{:?}", probe(cx));
    cx.simulate_click(bounds.center(), Modifiers::default());
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.clicks), 1);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn link_tooltip_uses_the_callers_focus_and_does_not_activate_a_disabled_link(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup_link(cx);
    cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
    draw(cx);
    cx.update(|window, cx| {
        let fixture = view.read(cx);
        assert!(
            fixture.after.is_focused(window),
            "external button must own focus before Tab: {:?}",
            window.focused(cx)
        );
        assert_eq!(window.focused(cx), Some(fixture.after.clone()));
    });
    key(cx, "tab");
    cx.run_until_parked();
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.tab_actions),
        1,
        "Tab action must reach the fixture"
    );
    cx.update(|window, cx| {
        let fixture = view.read(cx);
        assert!(fixture.focus.is_focused(window), "Tab action completed, but native Link did not become focused: actual={:?} link={:?} external={:?}; trace={:?}", window.focused(cx), fixture.focus, fixture.after, cx.global::<LinkProbe>().records.borrow());
    });
    assert!(view.read_with(cx, |view, _| view.open), "{:?}", probe(cx));
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    draw(cx);
    advance(cx, Duration::ZERO);
    assert!(!view.read_with(cx, |view, _| view.open));
    let bounds = cx
        .debug_bounds("native-link")
        .expect("disabled link bounds");
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    advance(cx, Duration::ZERO);
    cx.simulate_click(bounds.center(), Modifiers::default());
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.clicks), 0);
    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn link_tooltip_preserves_declared_non_tab_policy_and_an_existing_non_tab_handle(
    cx: &mut TestAppContext,
) {
    for (declared, tracked) in [(false, None), (true, Some(false))] {
        let (view, cx) = setup_link(cx);
        view.update(cx, |view, cx| {
            view.declared_tab_stop = declared;
            view.tracked_tab_stop = tracked;
            cx.notify();
        });
        draw(cx);
        cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
        draw(cx);
        key(cx, "tab");
        cx.run_until_parked();
        draw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.tab_actions), 1);
        cx.update(|window, cx| {
            assert!(
                view.read(cx).after.is_focused(window),
                "non-tab link must be skipped: declared={declared} tracked={tracked:?} actual={:?}",
                window.focused(cx)
            );
            assert!(!view.read(cx).focus.clone().tab_stop);
        });
        assert!(!view.read_with(cx, |view, _| view.open));
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        cx.run_until_parked();
        draw(cx);
        cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
        assert!(
            view.read_with(cx, |view, _| view.open),
            "programmatic focus remains valid: {:?}",
            probe(cx)
        );
    }
}

gpui::actions!(tooltip_fixture, [Next]);

struct PassiveFixture {
    open: bool,
    focus: FocusHandle,
}

struct ShrinkingLabelFixture {
    handle: Option<crate::BreadcrumbLabelHandle>,
}
impl Render for ShrinkingLabelFixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label =
            crate::BreadcrumbLabel::new("current-label", "A long current page name", window, cx);
        self.handle = Some(label.handle());
        div().w(px(24.)).child(
            Tooltip::new("current-label-tooltip", false)
                .min_w_0()
                .passive_trigger(
                    div()
                        .id("shrinking-current-page")
                        .min_w_0()
                        .role(Role::Link)
                        .aria_disabled(true)
                        .debug_selector(|| "shrinking-current-page".into())
                        .child(label),
                ),
        )
    }
}
#[gpui::test]
fn passive_tooltip_keeps_current_page_label_shrinkable(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| ShrinkingLabelFixture { handle: None });
    draw(cx);
    assert!(
        cx.debug_bounds("shrinking-current-page")
            .expect("current page bounds")
            .size
            .width
            <= px(24.)
    );
    assert!(view.read_with(cx, |view, cx| {
        view.handle.as_ref().expect("label handle").is_truncated(cx)
    }));
}
impl Render for PassiveFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        div()
            .flex()
            .flex_col()
            .child(
                Button::new("other-focus")
                    .track_focus(&self.focus)
                    .child("Other"),
            )
            .child(
                Tooltip::new("passive-tooltip", self.open)
                    .passive_trigger(
                        div()
                            .id("current-page")
                            .role(Role::Link)
                            .aria_label("Current page")
                            .aria_disabled(true)
                            .aria_current(gpui::accesskit::AriaCurrent::Page)
                            .w(px(100.))
                            .h(px(28.))
                            .debug_selector(|| "current-page".into())
                            .child("Current page"),
                    )
                    .open_delay(Duration::ZERO)
                    .content(div().w(px(160.)).h(px(28.)).child("Long current page name"))
                    .on_open_change(move |open, _, window, cx| change(&open, window, cx)),
            )
    }
}
#[gpui::test]
fn passive_current_page_can_show_a_description_without_becoming_focusable(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| PassiveFixture {
        open: false,
        focus: cx.focus_handle(),
    });
    draw(cx);
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    draw(cx);
    let bounds = cx
        .debug_bounds("current-page")
        .expect("passive page bounds");
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::ZERO);
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
    assert_eq!(cx.opened_url(), None);
}

struct Fixture {
    open: bool,
    accept: bool,
    disabled: bool,
    shown: bool,
    requests: Vec<(bool, TooltipOpenChangeReason)>,
    focus: FocusHandle,
    after: FocusHandle,
    modal_open: bool,
    pointer_enabled: bool,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div()
            .pointer_events(self.pointer_enabled)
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
        pointer_enabled: true,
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

struct GroupFixture {
    open: [bool; 3],
    accept_close: bool,
    show_first: bool,
    group: Option<TooltipGroup>,
    requests: Vec<(usize, bool, TooltipOpenChangeReason)>,
}
impl Render for GroupFixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shared = TooltipGroup::new("shared", Duration::from_millis(300), window, cx);
        let isolated = TooltipGroup::new("isolated", Duration::from_millis(300), window, cx);
        self.group = Some(shared.clone());
        let mut root = div().w_full().h_full();
        for index in 0..3 {
            if index == 0 && !self.show_first {
                continue;
            }
            let mut trigger = Button::new(("group-trigger", index))
                .w(px(100.))
                .h(px(30.))
                .child(format!("Trigger {index}"));
            trigger.control.element = trigger.control.element.debug_selector(move || {
                ["group-trigger-a", "group-trigger-b", "group-trigger-c"][index].into()
            });
            let change = cx.listener(
                move |state, change: &(bool, TooltipOpenChangeReason), _, cx| {
                    state.requests.push((index, change.0, change.1));
                    if change.0 || state.accept_close {
                        state.open[index] = change.0;
                    }
                    cx.notify();
                },
            );
            root = root.child(
                div()
                    .absolute()
                    .left(px(40. + index as f32 * 150.))
                    .top(px(200.))
                    .child(
                        Tooltip::new(("group-tooltip", index), self.open[index])
                            .group(if index == 2 { &isolated } else { &shared })
                            .open_delay(Duration::from_millis(200))
                            .trigger(trigger)
                            .content(
                                div()
                                    .w(px(110.))
                                    .h(px(24.))
                                    .child(format!("Details {index}")),
                            )
                            .on_open_change(move |open, reason, window, cx| {
                                change(&(open, reason), window, cx)
                            }),
                    ),
            );
        }
        root
    }
}
fn group_setup(cx: &mut TestAppContext) -> (Entity<GroupFixture>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, _| GroupFixture {
        open: [false; 3],
        accept_close: true,
        show_first: true,
        group: None,
        requests: Vec::new(),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    (view, cx)
}
fn group_hover(cx: &mut VisualTestContext, label: &'static str) {
    let center = cx.debug_bounds(label).unwrap().center();
    cx.simulate_mouse_move(center, None, Modifiers::default());
    draw(cx);
    cx.run_until_parked();
    draw(cx);
}
#[gpui::test]
fn tooltip_group_switches_once_and_skips_only_the_recent_close_window(cx: &mut TestAppContext) {
    let (view, cx) = group_setup(cx);
    group_hover(cx, "group-trigger-a");
    advance(cx, Duration::from_millis(199));
    assert_eq!(view.read_with(cx, |state, _| state.open), [false; 3]);
    advance(cx, Duration::from_millis(1));
    assert_eq!(
        view.read_with(cx, |state, _| state.open),
        [true, false, false],
        "requests={:?}",
        view.read_with(cx, |state, _| state.requests.clone())
    );
    group_hover(cx, "group-trigger-b");
    assert_eq!(
        view.read_with(cx, |state, _| state.open),
        [false, true, false]
    );
    view.update(cx, |state, cx| {
        state.open[1] = false;
        cx.notify();
    });
    draw(cx);
    advance(cx, Duration::from_millis(301));
    group_hover(cx, "group-trigger-a");
    assert_eq!(view.read_with(cx, |state, _| state.open), [false; 3]);
    advance(cx, Duration::from_millis(200));
    assert_eq!(
        view.read_with(cx, |state, _| state.open),
        [true, false, false]
    );
}
#[gpui::test]
fn tooltip_group_respects_a_rejected_controlled_close(cx: &mut TestAppContext) {
    let (view, cx) = group_setup(cx);
    group_hover(cx, "group-trigger-a");
    advance(cx, Duration::from_millis(200));
    view.update(cx, |state, cx| {
        state.accept_close = false;
        cx.notify();
    });
    draw(cx);
    group_hover(cx, "group-trigger-b");
    advance(cx, Duration::from_millis(500));
    assert_eq!(
        view.read_with(cx, |state, _| state.open),
        [true, false, false]
    );
    assert!(view.read_with(cx, |state, _| state.requests.contains(&(
        0,
        false,
        TooltipOpenChangeReason::GroupSwitch
    ))));
}
#[gpui::test]
fn tooltip_group_does_not_share_recent_timing_with_another_group(cx: &mut TestAppContext) {
    let (view, cx) = group_setup(cx);
    group_hover(cx, "group-trigger-a");
    advance(cx, Duration::from_millis(200));
    view.update(cx, |state, cx| {
        state.open[0] = false;
        cx.notify();
    });
    draw(cx);
    group_hover(cx, "group-trigger-c");
    assert!(!view.read_with(cx, |state, _| state.open[2]));
    advance(cx, Duration::from_millis(200));
    assert!(view.read_with(cx, |state, _| state.open[2]));
}
#[gpui::test]
fn tooltip_group_releases_a_removed_active_member_without_retaining_its_runtime(
    cx: &mut TestAppContext,
) {
    let (view, cx) = group_setup(cx);
    group_hover(cx, "group-trigger-a");
    advance(cx, Duration::from_millis(200));
    let weak = view.read_with(cx, |state, cx| {
        state
            .group
            .as_ref()
            .unwrap()
            .state
            .read(cx)
            .active
            .clone()
            .unwrap()
    });
    view.update(cx, |state, cx| {
        state.show_first = false;
        cx.notify();
    });
    for _ in 0..4 {
        draw(cx);
        cx.run_until_parked();
    }
    assert!(weak.upgrade().is_none());
    view.read_with(cx, |state, cx| {
        let group = state.group.as_ref().unwrap().state.read(cx);
        assert!(group.active.is_none());
        assert!(group.last_closed.is_some());
    });
    group_hover(cx, "group-trigger-b");
    assert!(view.read_with(cx, |state, _| state.open[1]));
}
#[gpui::test]
#[should_panic(expected = "TooltipGroup belongs to another window")]
fn tooltip_group_rejects_a_handle_from_another_window(cx: &mut TestAppContext) {
    let (view, first) = group_setup(cx);
    let group = view.read_with(first, |state, _| state.group.clone().unwrap());
    let (_, second) = cx.add_window_view(|_, _| ForeignGroup { group });
    draw(second);
}
struct ForeignGroup {
    group: TooltipGroup,
}
impl Render for ForeignGroup {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tooltip::new("foreign-tooltip", false)
            .group(&self.group)
            .trigger(Button::new("foreign-trigger").child("Foreign"))
            .content(div().child("Foreign details"))
    }
}

struct CursorFixture {
    axis: Option<TooltipCursorAxis>,
    side: PopupSide,
    scale: f32,
    preview: bool,
    focus: FocusHandle,
    geometry: Rc<Cell<Option<PopupGeometry>>>,
    trigger: Rc<Cell<Option<Bounds<Pixels>>>>,
}
impl Render for CursorFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let geometry = self.geometry.clone();
        let trigger_bounds = self.trigger.clone();
        let mut tooltip = Tooltip::new("cursor-tooltip", true)
            .side(self.side)
            .side_offset(px(8.))
            .trigger(
                Button::new("cursor-trigger")
                    .track_focus(&self.focus)
                    .w(px(200.))
                    .h(px(100.))
                    .child("Cursor trigger"),
            )
            .content(
                div().w(px(80.)).h(px(24.)).child(
                    gpui::canvas(
                        move |_, window, _| {
                            geometry.set(Some(*window.element_context::<PopupGeometry>().unwrap()));
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                ),
            );
        if self.preview {
            tooltip = tooltip.into_preview_card();
        } else if let Some(axis) = self.axis {
            tooltip = tooltip.follow_cursor(axis);
        }
        div().w_full().h_full().child(
            div()
                .absolute()
                .left(px(240.))
                .top(px(240.))
                .scale(self.scale)
                .on_prepainted(move |bounds, window, _| {
                    trigger_bounds.set(Some(window.element_to_window(bounds)))
                })
                .child(tooltip),
        )
    }
}
#[gpui::test]
fn tooltip_cursor_tracks_only_the_requested_axis_and_keeps_the_full_trigger_region(
    cx: &mut TestAppContext,
) {
    for (axis, side, scale) in [
        (TooltipCursorAxis::Horizontal, PopupSide::Top, 1.),
        (TooltipCursorAxis::Horizontal, PopupSide::Left, 1.25),
        (TooltipCursorAxis::Vertical, PopupSide::Right, 1.25),
        (TooltipCursorAxis::Vertical, PopupSide::Bottom, 1.),
    ] {
        let geometry = Rc::new(Cell::new(None));
        let trigger = Rc::new(Cell::new(None));
        let (view, cx) = cx.add_window_view(|_, cx| CursorFixture {
            axis: Some(axis),
            side,
            scale,
            preview: false,
            focus: cx.focus_handle(),
            geometry: geometry.clone(),
            trigger: trigger.clone(),
        });
        cx.update(|window, _| window.activate_window());
        draw(cx);
        let original = geometry.get().unwrap();
        let full_trigger = trigger.get().unwrap();
        let pointer = point(full_trigger.left() + px(35.), full_trigger.top() + px(25.));
        cx.simulate_mouse_move(pointer, None, Modifiers::default());
        draw(cx);
        let followed = geometry.get().unwrap();
        let expected_delta = match axis {
            TooltipCursorAxis::Horizontal => point(pointer.x - full_trigger.center().x, px(0.)),
            TooltipCursorAxis::Vertical => point(px(0.), pointer.y - full_trigger.center().y),
        };
        assert_eq!(
            followed.position.bounds.origin,
            original.position.bounds.origin + expected_delta
        );
        assert_eq!(followed.anchor.size, full_trigger.size);
        assert_eq!(followed.anchor.origin, full_trigger.origin + expected_delta);
        cx.update(|_, cx| {
            let state = view.read(cx);
            let full = state.trigger.get().unwrap();
            assert_eq!(full, full_trigger);
        });
        // A keyboard-origin focus starts from the measured trigger center again.
        cx.simulate_keystrokes("tab");
        cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
        draw(cx);
        assert_eq!(
            geometry.get().unwrap().position.bounds,
            original.position.bounds
        );
    }
}
#[gpui::test]
fn preview_card_without_cursor_configuration_keeps_its_original_anchor(cx: &mut TestAppContext) {
    let geometry = Rc::new(Cell::new(None));
    let trigger = Rc::new(Cell::new(None));
    let (_, cx) = cx.add_window_view(|_, cx| CursorFixture {
        axis: None,
        side: PopupSide::Bottom,
        scale: 1.,
        preview: true,
        focus: cx.focus_handle(),
        geometry: geometry.clone(),
        trigger: trigger.clone(),
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    let before = geometry.get().unwrap();
    let full = trigger.get().unwrap();
    cx.simulate_mouse_move(
        point(full.left() + px(20.), full.top() + px(15.)),
        None,
        Modifiers::default(),
    );
    draw(cx);
    assert_eq!(geometry.get().unwrap().anchor, before.anchor);
    assert_eq!(
        geometry.get().unwrap().position.bounds,
        before.position.bounds
    );
}

#[gpui::test]
fn ancestor_pointer_suppression_closes_hover_tooltip_and_cancels_delayed_open(
    cx: &mut TestAppContext,
) {
    for opened in [false, true] {
        let (view, cx) = setup(cx);
        let center = cx.debug_bounds("trigger").unwrap().center();
        cx.simulate_mouse_move(center, None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(if opened { 600 } else { 300 }));
        assert_eq!(view.read_with(cx, |state, _| state.open), opened);
        view.update(cx, |state, cx| {
            state.pointer_enabled = false;
            cx.notify();
        });
        draw(cx);
        advance(cx, Duration::from_millis(700));
        assert!(!view.read_with(cx, |state, _| state.open));
        if !opened {
            assert!(view.read_with(cx, |state, _| state.requests.is_empty()));
        }
        view.update(cx, |state, cx| {
            state.pointer_enabled = true;
            cx.notify();
        });
        draw(cx);
        cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(center, None, Modifiers::default());
        draw(cx);
        advance(cx, Duration::from_millis(600));
        assert!(view.read_with(cx, |state, _| state.open));
    }
}

#[gpui::test]
fn ancestor_pointer_suppression_preserves_keyboard_focus_tooltip_and_accessibility(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    cx.update(|window, cx| {
        window.simulate_a11y_activation().unwrap();
        view.read(cx).after.clone().focus(window, cx);
    });
    key(cx, "tab");
    draw(cx);
    cx.update(|window, cx| {
        assert!(view.read(cx).focus.is_focused(window));
    });
    draw(cx);
    assert!(view.read_with(cx, |state, _| state.open));
    view.update(cx, |state, cx| {
        state.pointer_enabled = false;
        cx.notify();
    });
    draw(cx);
    advance(cx, Duration::from_millis(700));
    assert!(view.read_with(cx, |state, _| state.open));
    cx.update(|window, cx| {
        assert!(view.read(cx).focus.is_focused(window));
        let tree = window.debug_a11y_tree_json().unwrap();
        assert!(tree.contains("Tooltip details"));
        assert!(tree.contains("Trigger"));
    });
}

struct FocusedPassiveFixture {
    open: bool,
    focus: FocusHandle,
    after: FocusHandle,
    actions: TooltipActions,
    activations: usize,
    tab_actions: usize,
    reasons: Vec<TooltipOpenChangeReason>,
}
impl Render for FocusedPassiveFixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actions = self.actions.clone();
        let mut trigger = Button::new("existing-row").accessibility_label("Existing row")
            .track_focus(&self.focus).w(px(120.)).h(px(32.)).child("Existing row")
            .on_click(cx.listener(move |this, _, window, cx| {
                this.activations += 1;
                actions.trigger_press(window, cx).expect("Mounted native trigger activation");
                cx.notify();
            }));
        trigger.control.element = trigger.control.element.accessibility_id("existing-row-owner").debug_selector(|| "existing-row".into());
        let trigger = trigger.render_with_role(Role::Link, window, cx);
        let changed = cx.listener(|this, change: &(bool, TooltipOpenChangeReason), _, cx| {
            this.open = change.0; this.reasons.push(change.1); cx.notify();
        });
        div().flex().gap(px(8.)).p(px(16.))
            .key_context("TooltipFixture")
            .on_action(cx.listener(|this, _: &Next, window, cx| { this.tab_actions += 1; window.focus_next(cx); }))
            .child(Tooltip::new("existing-row-tooltip", self.open)
                .focused_passive_trigger(div().id("existing-row-anchor").child(trigger), &self.focus, "existing-row-owner")
                .actions(&self.actions).description("Existing row").content(div().child("Existing row"))
                .open_delay(Duration::ZERO)
                .on_open_change(move |open, reason, window, cx| changed(&(open, reason), window, cx)))
            .child(Button::new("after-existing-row").track_focus(&self.after).child("After"))
    }
}
fn setup_focused_passive(cx: &mut TestAppContext) -> (Entity<FocusedPassiveFixture>, &mut VisualTestContext) {
    cx.update(|cx| cx.bind_keys([gpui::KeyBinding::new("tab", Next, Some("TooltipFixture"))]));
    let (view, cx) = cx.add_window_view(|_, cx| FocusedPassiveFixture {
        open: false, focus: cx.focus_handle(), after: cx.focus_handle(), actions: TooltipActions::new(), activations: 0, tab_actions: 0, reasons: Vec::new(),
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
    draw(cx);
    cx.update(|window, cx| assert!(view.read(cx).after.is_focused(window), "The external button must own focus before the Tab transition"));
    (view, cx)
}
#[gpui::test]
fn focused_passive_anchor_keeps_real_focus_link_activation_and_trigger_press_suppression(cx: &mut TestAppContext) {
    let (view, cx) = setup_focused_passive(cx);
    key(cx, "tab");
    assert_eq!(view.read_with(cx, |view, _| view.tab_actions), 1, "Tab must dispatch the existing Next action on the focused fixture path");
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window), "Tab must reach the real existing link owner before opening its Tooltip"));
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "space");
    assert_eq!(view.read_with(cx, |view, _| view.activations), 0);
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.activations), 1);
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.reasons.last().copied()), Some(TooltipOpenChangeReason::TriggerPress));
    advance(cx, Duration::from_secs(1));
    assert!(!view.read_with(cx, |view, _| view.open), "An activation must suppress reopening while focus stays on the same row");
    key(cx, "tab");
    cx.update(|window, cx| assert!(view.read(cx).after.is_focused(window), "The passive wrapper must not add a tab stop"));
    assert!(cx.opened_url().is_none(), "Application-owned links never open a placeholder URL");
}
#[gpui::test]
fn focused_passive_anchor_describes_the_real_control_without_an_extra_ax_owner(cx: &mut TestAppContext) {
    let (view, cx) = setup_focused_passive(cx);
    key(cx, "tab");
    assert_eq!(view.read_with(cx, |view, _| view.tab_actions), 1, "The AX test must reach the same actual keyboard focus path");
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window), "The described owner must really receive keyboard focus"));
    assert!(view.read_with(cx, |view, _| view.open), "The AX relation is required while the Tooltip is open");
    cx.update(|window, _| window.simulate_a11y_activation().unwrap()); draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        let control = nodes.values().find(|node| node["aria"]["label"] == "Existing row" && node["aria"]["role"] == "Link").expect("Original link owner");
        assert_eq!(nodes.values().filter(|node| node["aria"]["label"] == "Existing row" && node["aria"]["role"] == "Link").count(), 1);
        let descriptions = control["aria"]["described_by"].as_array().expect("Real owner description relation");
        assert_eq!(descriptions.len(), 1, "The wrapper must not add a second described owner");
        let tooltip = nodes.values().find(|node| node["aria"]["role"] == "Tooltip").expect("Tooltip AX node");
        assert_eq!(descriptions[0], tooltip["accesskit_id"]);
    });
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
}
#[gpui::test]
fn tooltip_activation_capability_reports_unmounted_owners(cx: &mut TestAppContext) {
    let (_, cx) = setup_focused_passive(cx);
    cx.update(|window, cx| assert_eq!(TooltipActions::new().trigger_press(window, cx), Err(TooltipActionError::Unmounted)));
}

struct NativeOwnerFixture {
    open: bool,
    allowed: Rc<Cell<bool>>,
    focus: FocusHandle,
    clicks: usize,
    hovered: bool,
    anchor: Bounds<Pixels>,
}
impl Render for NativeOwnerFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let allowed = self.allowed.clone();
        let focus = self.focus.clone();
        let hovered = cx.listener(|state: &mut Self, hovered: &bool, _, cx| {
            if state.hovered != *hovered { state.hovered = *hovered; cx.notify(); }
        });
        let changed = cx.listener(|state: &mut Self, open: &bool, _, cx| { state.open = *open; cx.notify(); });
        let owner = div().id("native-tooltip-owner").debug_selector(|| "native-tooltip-owner".into())
            .accessibility_id("native-tooltip-owner-ax")
            .role(Role::TextInput).aria_label("Native tooltip owner")
            .track_focus(&self.focus).w(px(180.)).h(px(36.))
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |state, _, window, cx| {
                state.clicks += 1;
                window.focus(&focus, cx);
                cx.notify();
            }));
        div().p(px(40.)).child(
            Tooltip::new("native-owner-tooltip", self.open)
                .native_owner_trigger(owner, &self.focus, "native-tooltip-owner-ax")
                .window_anchor(self.anchor)
                .side(PopupSide::Bottom).align(PopupAlign::Start).side_offset(px(4.))
                .open_delay(Duration::from_millis(20))
                .open_when(move |_, _| allowed.get())
                .on_trigger_hover(move |value, window, cx| hovered(&value, window, cx))
                .description("Native owner description")
                .content(div().debug_selector(|| "native-owner-content".into()).w(px(80.)).h(px(24.)).child("Description"))
                .on_open_change(move |value, _, window, cx| changed(&value, window, cx)),
        )
    }
}
fn setup_native_owner(cx: &mut TestAppContext) -> (Entity<NativeOwnerFixture>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| NativeOwnerFixture {
        open: false, allowed: Rc::new(Cell::new(false)), focus: cx.focus_handle(),
        clicks: 0, hovered: false,
        anchor: Bounds::new(point(px(220.), px(120.)), gpui::size(px(40.), px(20.))),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    (view, cx)
}

#[gpui::test]
fn condition_becoming_true_while_pointer_stays_inside_reuses_hover_delay(cx: &mut TestAppContext) {
    let (view, cx) = setup_native_owner(cx);
    let bounds = cx.debug_bounds("native-tooltip-owner").unwrap();
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(30));
    assert!(!view.read_with(cx, |view, _| view.open));
    view.update(cx, |view, cx| { view.allowed.set(true); cx.notify(); });
    draw(cx);
    advance(cx, Duration::from_millis(10));
    assert!(!view.read_with(cx, |view, _| view.open), "allowing a hovered owner must keep its configured delay");
    advance(cx, Duration::from_millis(11));
    assert!(view.read_with(cx, |view, _| view.open));
    assert!(view.read_with(cx, |view, _| view.hovered));
}

#[gpui::test]
fn condition_reactivation_preserves_escape_suppression_until_real_hover_exit(cx: &mut TestAppContext) {
    let (view, cx) = setup_native_owner(cx);
    view.update(cx, |view, cx| { view.allowed.set(true); cx.notify(); });
    draw(cx);
    let bounds = cx.debug_bounds("native-tooltip-owner").unwrap();
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(21));
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "escape");
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    for allowed in [false, true] {
        view.update(cx, |view, cx| { view.allowed.set(allowed); cx.notify(); });
        draw(cx);
        advance(cx, Duration::from_millis(30));
        assert!(!view.read_with(cx, |view, _| view.open), "condition changes must not undo Escape suppression");
    }
    cx.simulate_mouse_move(point(px(450.), px(350.)), None, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(21));
    assert!(view.read_with(cx, |view, _| view.open), "a real hover re-entry releases suppression");
}

#[gpui::test]
fn explicit_window_anchor_keeps_native_root_geometry_focus_callbacks_and_ax_owner(cx: &mut TestAppContext) {
    let (view, cx) = setup_native_owner(cx);
    view.update(cx, |view, cx| { view.allowed.set(true); cx.notify(); });
    draw(cx);
    let bounds = cx.debug_bounds("native-tooltip-owner").unwrap();
    assert_eq!(bounds.size, gpui::size(px(180.), px(36.)));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(21));
    let popup = cx.debug_bounds("native-owner-content").unwrap();
    assert_eq!(popup.origin, point(px(220.), px(144.)));
    assert_eq!(cx.debug_bounds("native-tooltip-owner").unwrap(), bounds);
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.run_until_parked();
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let owners = tree["nodes"].as_object().unwrap().values()
            .filter(|node| node["aria"]["label"] == "Native tooltip owner").collect::<Vec<_>>();
        assert_eq!(owners.len(), 1);
        let id = owners[0]["accesskit_id"].as_str().unwrap().parse::<u64>().unwrap();
        assert_eq!(window.debug_a11y_node(gpui::accesskit::NodeId(id)).unwrap().role(), gpui::accesskit::Role::TextInput);
    });
    view.update(cx, |view, cx| {
        view.anchor = Bounds::new(point(px(260.), px(160.)), gpui::size(px(40.), px(20.)));
        cx.notify();
    });
    draw(cx);
    assert_eq!(cx.debug_bounds("native-owner-content").unwrap().origin, point(px(260.), px(184.)));
    assert_eq!(cx.debug_bounds("native-tooltip-owner").unwrap(), bounds);
    cx.simulate_mouse_down(bounds.center(), gpui::MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(bounds.center(), gpui::MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.clicks), 1);
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
}

#[gpui::test]
fn closed_owner_redraw_during_hover_delay_preserves_the_pending_request(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(LinkProbe { records: std::cell::RefCell::new(Vec::new()) }));
    let (view, cx) = setup_native_owner(cx);
    view.update(cx, |view, cx| { view.allowed.set(true); cx.notify(); });
    draw(cx);
    let bounds = cx.debug_bounds("native-tooltip-owner").unwrap();
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    draw(cx);
    advance(cx, Duration::from_millis(10));
    view.update(cx, |_, cx| cx.notify());
    draw(cx);
    advance(cx, Duration::from_millis(11));
    let open = view.read_with(cx, |view, _| view.open);
    assert!(open, "A closed owner's redraw must preserve its pending hover request: {:?}", probe(cx));
}

#[cfg(feature = "editor")]
struct EditorDiagnosticDelayProbe { state: Entity<crate::EditorState> }
#[cfg(feature = "editor")]
impl Render for EditorDiagnosticDelayProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::Editor::new(&self.state).w(px(400.)).h(px(180.)).text_size(px(14.)).line_height(px(20.))
            .diagnostic_content(|diagnostic, _, _| div().debug_selector(|| "diagnostic-probe-content".into())
                .w(px(180.)).h(px(40.)).child(diagnostic.message.clone()))
    }
}
#[cfg(feature = "editor")]
#[gpui::test]
fn editor_diagnostic_delay_uses_the_same_pending_condition_contract(cx: &mut TestAppContext) {
    use gpui::{EntityInputHandler as _, Focusable as _};
    cx.update(|cx| cx.set_global(LinkProbe { records: std::cell::RefCell::new(Vec::new()) }));
    let (view, cx) = cx.add_window_view(|window, cx| EditorDiagnosticDelayProbe {
        state: cx.new(|cx| crate::EditorState::new("one two three", window, cx)),
    });
    let state = view.read_with(cx, |view, _| view.state.clone());
    state.update(cx, |state, cx| state.set_diagnostics(0,
        vec![crate::EditorDiagnostic::new(4..7, "Diagnostic message")], cx).unwrap());
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    let bounds = state.read_with(cx, |state, _| state.scroll_handle().bounds());
    let word = state.update_in(cx, |state, window, cx| state.bounds_for_range(4..7, bounds, window, cx)).unwrap();
    let blank = point(word.center().x, bounds.bottom() - px(10.));
    cx.simulate_mouse_move(blank, None, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_move(word.center(), None, Modifiers::default());
    draw(cx);
    assert!(state.read_with(cx, |state, _| state.diagnostic_hover().is_some()), "pointer hit a real diagnostic");
    advance(cx, Duration::from_millis(650));
    assert!(cx.debug_bounds("diagnostic-probe-content").is_some(), "Editor tooltip pending trace: {:?}", probe(cx));
}
