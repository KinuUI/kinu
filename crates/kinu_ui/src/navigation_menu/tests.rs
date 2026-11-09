use super::*;
use crate::{
    Input,
    test_support::{click, draw, key},
};
use gpui::{Entity, Modifiers, Render, TestAppContext, VisualTestContext, point};

gpui::actions!(navigation_fixture, [Next, Previous]);
struct Fixture {
    open: Option<ElementId>,
    accept: bool,
    shown: bool,
    disabled: bool,
    include_input: bool,
    include_trigger_input: bool,
    text: SharedString,
    trigger: [FocusHandle; 2],
    input: FocusHandle,
    after: FocusHandle,
    requests: Vec<(Option<ElementId>, NavigationOpenChangeReason)>,
    navigated: Vec<u8>,
}
impl Fixture {
    fn input_control(&self, id: &'static str, cx: &Context<Self>) -> Input {
        Input::new((ElementId::from(id), "input"), self.text.clone())
            .track_focus(&self.input)
            .h(px(28.))
            .w(px(160.))
            .on_change(cx.listener(|view, value: &SharedString, _, cx| {
                view.text = value.clone();
                cx.notify();
            }))
    }
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div()
            .p(px(40.))
            .key_context("NavigationFixture")
            .on_action(|_: &Next, window, cx| window.focus_next(cx))
            .on_action(|_: &Previous, window, cx| window.focus_prev(cx));
        if self.shown {
            let change = cx.listener(
                |view, value: &(Option<ElementId>, NavigationOpenChangeReason), _, cx| {
                    view.requests.push(value.clone());
                    if view.accept {
                        view.open = value.0.clone();
                    }
                    cx.notify();
                },
            );
            let navigate = cx.listener(|view, value: &u8, _, cx| {
                view.navigated.push(*value);
                cx.notify();
            });
            let mut navigation = NavigationMenu::new("navigation", self.open.clone())
                .accessibility_label("Documentation")
                .flex()
                .gap(px(8.))
                .side_offset(px(4.))
                .on_open_change(move |open, reason, window, cx| {
                    change(&(open.clone(), reason), window, cx)
                })
                .on_navigate(move |target, window, cx| navigate(target, window, cx));
            for (index, (id, label, selector, first_id, second_id, first_selector)) in [
                (
                    "overview",
                    "Overview",
                    "overview-trigger",
                    "quick",
                    "install",
                    "quick",
                ),
                (
                    "handbook",
                    "Handbook",
                    "handbook-trigger",
                    "styling",
                    "themes",
                    "styling",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let mut trigger = Button::new((ElementId::from(id), "trigger"))
                    .track_focus(&self.trigger[index])
                    .accessibility_label(label)
                    .disabled(self.disabled && index == 0)
                    .w(px(110.))
                    .h(px(30.))
                    .child(label);
                trigger.control.element = trigger
                    .control
                    .element
                    .debug_selector(move || selector.into());
                if self.include_trigger_input && index == 0 {
                    trigger = trigger.child(self.input_control(id, cx));
                }
                let mut content = div().w(px(200.)).flex().flex_col();
                if self.include_input {
                    content = content.child(self.input_control(id, cx));
                }
                navigation = navigation.panel(
                    NavigationPanel::new(id, trigger, content)
                        .link(
                            NavigationLink::new(first_id, (index * 2 + 1) as u8, "Quick start")
                                .content(
                                    div()
                                        .h(px(30.))
                                        .debug_selector(move || first_selector.into())
                                        .child("Quick start"),
                                ),
                        )
                        .link(
                            NavigationLink::new(second_id, (index * 2 + 2) as u8, "Installation")
                                .content(div().h(px(30.)).child("Installation")),
                        ),
                );
            }
            navigation = navigation.link(
                NavigationLink::new("about", 9, "About").content(
                    div()
                        .w(px(90.))
                        .h(px(30.))
                        .debug_selector(|| "about".into())
                        .child("About"),
                ),
            );
            root = root.child(navigation);
        }
        root.child(
            Button::new("after")
                .track_focus(&self.after)
                .w(px(110.))
                .h(px(30.))
                .child("After"),
        )
    }
}
fn setup(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("tab", Next, Some("NavigationFixture")),
            KeyBinding::new("shift-tab", Previous, Some("NavigationFixture")),
        ])
    });
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        open: None,
        accept: true,
        shown: true,
        disabled: false,
        include_input: false,
        include_trigger_input: false,
        text: "hello".into(),
        trigger: std::array::from_fn(|_| cx.focus_handle()),
        input: cx.focus_handle(),
        after: cx.focus_handle(),
        requests: Vec::new(),
        navigated: Vec::new(),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    (view, cx)
}
fn focus(view: &Entity<Fixture>, cx: &mut VisualTestContext, index: usize) {
    cx.update(|window, cx| view.read(cx).trigger[index].clone().focus(window, cx));
    draw(cx);
}
fn advance(cx: &mut VisualTestContext, delay: Duration) {
    cx.run_until_parked();
    cx.executor().advance_clock(delay);
    cx.run_until_parked();
    draw(cx);
}
#[gpui::test]
fn disclosure_keys_keep_trigger_focus_and_headers_do_not_wrap(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    focus(&view, cx, 0);
    key(cx, "left");
    cx.update(|window, cx| assert!(view.read(cx).trigger[0].is_focused(window)));
    key(cx, "right");
    cx.update(|window, cx| assert!(view.read(cx).trigger[1].is_focused(window)));
    key(cx, "right");
    key(cx, "right");
    assert!(view.read_with(cx, |view, _| view.open.is_none()));
    key(cx, "left");
    for key_name in ["down", "enter", "space"] {
        view.update(cx, |view, cx| {
            view.open = None;
            cx.notify();
        });
        draw(cx);
        focus(&view, cx, 0);
        key(cx, key_name);
        cx.run_until_parked();
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.open.clone()),
            Some("overview".into())
        );
        cx.update(|window, cx| assert!(view.read(cx).trigger[0].is_focused(window)));
    }
    view.update(cx, |view, cx| {
        view.open = None;
        view.disabled = true;
        cx.notify();
    });
    draw(cx);
    focus(&view, cx, 0);
    key(cx, "down");
    key(cx, "enter");
    assert!(view.read_with(cx, |view, _| view.open.is_none()));
}
#[gpui::test]
fn ordinary_tab_links_enter_activation_escape_and_outside_focus(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    focus(&view, cx, 0);
    key(cx, "down");
    key(cx, "tab");
    key(cx, "space");
    assert!(view.read_with(cx, |view, _| view.navigated.is_empty()));
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.navigated.clone()), [1]);
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("overview".into())
    );
    key(cx, "tab");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.navigated.clone()), [1, 2]);
    key(cx, "shift-tab");
    key(cx, "shift-tab");
    cx.update(|window, cx| assert!(view.read(cx).trigger[0].is_focused(window)));
    key(cx, "escape");
    cx.run_until_parked();
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open.is_none()));
    cx.update(|window, cx| assert!(view.read(cx).trigger[0].is_focused(window)));
    click(cx, "handbook-trigger");
    cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
    cx.run_until_parked();
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.open.is_none()));
    cx.update(|window, cx| assert!(view.read(cx).after.is_focused(window)));
}
#[gpui::test]
fn hover_rejection_delay_cancellation_and_root_drop_do_not_move_focus(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.update(|window, cx| view.read(cx).after.clone().focus(window, cx));
    draw(cx);
    let trigger = cx.debug_bounds("overview-trigger").unwrap().center();
    cx.simulate_mouse_move(trigger, None, Modifiers::default());
    advance(cx, Duration::from_millis(49));
    assert!(view.read_with(cx, |view, _| view.open.is_none()));
    advance(cx, Duration::from_millis(1));
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("overview".into())
    );
    cx.update(|window, cx| assert!(view.read(cx).after.is_focused(window)));
    let content = cx.debug_bounds("quick").unwrap().center();
    cx.simulate_mouse_move(content, None, Modifiers::default());
    advance(cx, Duration::from_millis(50));
    assert!(view.read_with(cx, |view, _| view.open.is_some()));
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    let sibling = cx.debug_bounds("handbook-trigger").unwrap().center();
    cx.simulate_mouse_move(sibling, None, Modifiers::default());
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.open.clone()),
        Some("overview".into())
    );
    assert!(view.read_with(cx, |view, _| {
        view.requests
            .iter()
            .any(|request| request.0 == Some("handbook".into()))
    }));
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
    advance(cx, Duration::from_millis(50));
    assert!(view.read_with(cx, |view, _| view.open.is_some()));
    view.update(cx, |view, cx| {
        view.accept = true;
        view.open = None;
        view.requests.clear();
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
    advance(cx, Duration::from_millis(100));
    assert!(view.read_with(cx, |view, _| view.requests.is_empty()));
}
#[gpui::test]
fn navigation_roles_relations_and_arbitrary_input_are_not_command_menu_semantics(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    cx.update(|window, _| {
        window.simulate_a11y_activation().unwrap();
    });
    cx.run_until_parked();
    draw(cx);
    focus(&view, cx, 0);
    key(cx, "down");
    cx.update(|window, cx| {
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        let trigger = nodes
            .values()
            .find(|node| node["aria"]["label"] == "Overview")
            .unwrap();
        assert_eq!(trigger["aria"]["role"], "Button");
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["role"] == "Navigation")
        );
        let link = nodes
            .values()
            .find(|node| node["aria"]["role"] == "Link" && node["aria"]["label"] == "Quick start")
            .unwrap();
        let request = gpui::accesskit::ActionRequest {
            action: gpui::accesskit::Action::Click,
            target_tree: gpui::accesskit::TreeId::ROOT,
            target_node: gpui::accesskit::NodeId(
                link["accesskit_id"].as_str().unwrap().parse().unwrap(),
            ),
            data: None,
        };
        window.simulate_a11y_action(request, cx);
        assert!(
            !nodes
                .values()
                .any(|node| node["aria"]["role"] == "Menu" || node["aria"]["role"] == "MenuItem")
        );
    });
    cx.run_until_parked();
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.navigated.clone()), [1]);
    view.update(cx, |view, cx| {
        view.include_input = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| view.read(cx).input.clone().focus(window, cx));
    draw(cx);
    key(cx, "home");
    key(cx, "right");
    cx.simulate_input("X");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.text.clone()), "hXello");
    assert_eq!(view.read_with(cx, |view, _| view.navigated.clone()), [1]);
    view.update(cx, |view, cx| {
        view.open = None;
        view.include_input = false;
        view.include_trigger_input = true;
        view.requests.clear();
        cx.notify();
    });
    draw(cx);
    focus(&view, cx, 0);
    cx.update(|window, cx| {
        view.read(cx).input.clone().focus(window, cx);
        let keystroke = gpui::Keystroke::parse("down").unwrap();
        window.dispatch_event(
            gpui::PlatformInput::KeyDown(gpui::KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui::PlatformInput::KeyUp(gpui::KeyUpEvent { keystroke }),
            cx,
        );
    });
    draw(cx);
    assert!(
        view.read_with(cx, |view, _| view.open.is_none()),
        "a same-frame focus move into an arbitrary trigger child must not open its ancestor's disclosure"
    );
    assert!(view.read_with(cx, |view, _| view.requests.is_empty()));
}
