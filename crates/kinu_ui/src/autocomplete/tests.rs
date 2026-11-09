use super::*;
use crate::test_support::{click, draw, key};
use gpui::{
    Context, Entity, FocusHandle, InteractiveElement, KeyBinding, ParentElement,
    PlatformWindow as _, Render, Styled, TestAppContext, VisualTestContext, div, px,
};

gpui::actions!(autocomplete_fixture, [Next]);
struct Fixture {
    value: SharedString,
    open: bool,
    accept: bool,
    focus: FocusHandle,
    nested: FocusHandle,
    requests: Vec<(SharedString, AutocompleteValueChangeReason)>,
    disabled: bool,
    read_only: bool,
    nested_input: bool,
    submits: usize,
    long_list: bool,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let value = cx.listener(
            |view, request: &(SharedString, AutocompleteValueChangeReason), _, cx| {
                view.requests.push(request.clone());
                if view.accept {
                    view.value = request.0.clone();
                }
                cx.notify();
            },
        );
        let open = cx.listener(|view, open: &bool, _, cx| {
            if view.accept {
                view.open = *open;
            }
            cx.notify();
        });
        let mut content = if self.long_list {
            div()
                .w(px(220.))
                .min_h(px(100.))
                .max_h(px(140.))
                .p(px(6.))
                .border_2()
                .border_color(gpui::rgb(0x171717))
                .debug_selector(|| "long-auto-surface".into())
        } else {
            div().w(px(180.)).border_1()
        };
        if self.nested_input {
            content = content.child(
                Input::new("nested", "")
                    .track_focus(&self.nested)
                    .w(px(160.))
                    .h(px(28.)),
            );
        }
        let auto = Autocomplete::new("auto", self.value.clone(), self.open)
            .disabled(self.disabled)
            .read_only(self.read_only)
            .input(
                Input::new("input", self.value.clone())
                    .track_focus(&self.focus)
                    .accessibility_label("Fruit")
                    .on_submit(cx.listener(|view, _: &SharedString, _, cx| {
                        view.submits += 1;
                        cx.notify();
                    }))
                    .w(px(180.))
                    .h(px(28.)),
            )
            .content(content)
            .item(
                AutocompleteItem::new("gala", "Gala").content(
                    div()
                        .h(px(26.))
                        .debug_selector(|| "gala".into())
                        .child("Gala"),
                ),
            )
            .item(
                AutocompleteItem::new("fuji", "Fuji 富士").content(
                    div()
                        .h(px(26.))
                        .debug_selector(|| "fuji".into())
                        .child("Fuji 富士"),
                ),
            )
            .item(
                AutocompleteItem::new("disabled", "Fuji disabled")
                    .disabled(true)
                    .content(
                        div()
                            .h(px(26.))
                            .debug_selector(|| "disabled".into())
                            .child("Fuji disabled"),
                    ),
            )
            .on_value_change(move |text, reason, window, cx| {
                value(&(text.clone(), reason), window, cx)
            })
            .on_open_change(move |show, _, window, cx| open(&show, window, cx));
        let auto = if self.long_list {
            auto.items((0..40usize).map(|index| {
                AutocompleteItem::new(("long-choice", index), format!("Row {index:02}")).content(
                    div()
                        .h(px(26.))
                        .debug_selector(move || format!("auto-row-{index}"))
                        .child(format!("Row {index:02}")),
                )
            }))
        } else {
            auto
        };
        div()
            .p(px(40.))
            .on_action(|_: &Next, window, cx| window.focus_next(cx))
            .child(auto)
            .child(crate::Button::new("after").child("After"))
    }
}
fn setup(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut VisualTestContext) {
    cx.update(|cx| cx.bind_keys([KeyBinding::new("tab", Next, None)]));
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        value: "".into(),
        open: false,
        accept: true,
        focus: cx.focus_handle(),
        nested: cx.focus_handle(),
        requests: Vec::new(),
        disabled: false,
        read_only: false,
        nested_input: false,
        submits: 0,
        long_list: false,
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    draw(cx);
    (view, cx)
}
fn native<R>(
    cx: &mut VisualTestContext,
    inspect: impl FnOnce(&mut gpui::PlatformInputHandler) -> R,
) -> R {
    let handle = cx.update(|window, _| window.window_handle());
    let mut window = cx.cx.test_window(handle);
    let mut handler = window
        .take_input_handler()
        .expect("focused editable Input has native services");
    let result = inspect(&mut handler);
    window.set_input_handler(handler);
    draw(cx);
    result
}
fn activate(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    cx.run_until_parked();
    draw(cx);
}
fn tree(cx: &mut VisualTestContext) -> gpui::private::serde_json::Value {
    let text = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
    gpui::private::serde_json::from_str(&text).unwrap()
}
#[gpui::test]
fn free_text_survives_dismissal_and_highlight_only_commits_on_confirmation(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    cx.simulate_input("fu");
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.open));
    assert!(cx.debug_bounds("gala").is_none());
    let typed_requests = view.read_with(cx, |v, _| v.requests.len());
    key(cx, "down");
    assert_eq!(view.read_with(cx, |v, _| v.value.to_string()), "fu");
    assert_eq!(view.read_with(cx, |v, _| v.requests.len()), typed_requests);
    key(cx, "escape");
    assert!(!view.read_with(cx, |v, _| v.open));
    assert_eq!(view.read_with(cx, |v, _| v.value.to_string()), "fu");
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.value.to_string()), "Fuji 富士");
    assert_eq!(
        view.read_with(cx, |v, _| v.requests.last().unwrap().1),
        AutocompleteValueChangeReason::ItemPress
    );
    view.update(cx, |v, cx| {
        v.value = "unlisted text".into();
        v.open = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "tab");
    draw(cx);
    assert!(!view.read_with(cx, |v, _| v.open));
    assert_eq!(
        view.read_with(cx, |v, _| v.value.to_string()),
        "unlisted text"
    );
}
#[gpui::test]
fn controlled_rejection_pointer_and_accessibility_do_not_store_a_selection(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    activate(cx);
    view.update(cx, |v, cx| {
        v.open = true;
        v.accept = false;
        cx.notify();
    });
    draw(cx);
    click(cx, "fuji");
    assert_eq!(view.read_with(cx, |v, _| v.value.to_string()), "");
    assert!(view.read_with(cx, |v, _| v.open));
    assert_eq!(
        view.read_with(cx, |v, _| v.requests.last().unwrap().0.to_string()),
        "Fuji 富士"
    );
    view.update(cx, |v, cx| {
        v.accept = true;
        cx.notify();
    });
    draw(cx);
    let data = tree(cx);
    let option = data["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|n| n["aria"]["label"] == "Gala")
        .unwrap();
    let id = option["accesskit_id"].as_str().unwrap().parse().unwrap();
    cx.update(|window, cx| {
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action: gpui::accesskit::Action::Click,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node: gpui::accesskit::NodeId(id),
                data: None,
            },
            cx,
        )
    });
    draw(cx);
    assert_eq!(view.read_with(cx, |v, _| v.value.to_string()), "Gala");
    assert!(!view.read_with(cx, |v, _| v.open));
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
}
#[gpui::test]
fn native_preedit_commits_atomically_and_noneditable_controls_reject_suggestions(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    native(cx, |input| {
        input.replace_and_mark_text_in_range(None, "富", Some(1..1))
    });
    key(cx, "down");
    key(cx, "enter");
    assert!(view.read_with(cx, |v, _| v.requests.is_empty()));
    native(cx, |input| {
        assert_eq!(input.marked_text_range(), Some(0..1));
        input.replace_text_in_range(Some(0..1), "富士");
    });
    assert_eq!(
        view.read_with(cx, |v, _| v.requests.clone()),
        [("富士".into(), AutocompleteValueChangeReason::Input)]
    );
    assert!(cx.debug_bounds("gala").is_none());
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.value.to_string()), "Fuji 富士");
    for (disabled, read_only) in [(true, false), (false, true)] {
        view.update(cx, |v, cx| {
            v.disabled = disabled;
            v.read_only = read_only;
            v.open = true;
            v.value = "".into();
            v.requests.clear();
            cx.notify();
        });
        draw(cx);
        click(cx, "gala");
        key(cx, "down");
        key(cx, "enter");
        assert!(view.read_with(cx, |v, _| v.requests.is_empty()));
        assert_eq!(view.read_with(cx, |v, _| v.value.to_string()), "");
    }
}
#[gpui::test]
fn virtual_highlight_has_real_ax_relationship_and_nested_input_owns_its_keys(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    activate(cx);
    key(cx, "down");
    let data = tree(cx);
    let nodes = data["nodes"].as_object().unwrap();
    let input = nodes.get(data["gpui_focus"].as_str().unwrap()).unwrap();
    assert_eq!(input["aria"]["role"], "ComboBox");
    let highlighted = nodes
        .get(data["active_descendant_focus"].as_str().unwrap())
        .unwrap();
    assert_eq!(highlighted["aria"]["label"], "Gala");
    let list = nodes
        .values()
        .find(|n| n["aria"]["role"] == "ListBox")
        .unwrap();
    assert_eq!(
        input["aria"]["controls"],
        gpui::private::serde_json::json!([list["accesskit_id"]])
    );
    view.update(cx, |v, cx| {
        v.nested_input = true;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| view.read(cx).nested.clone().focus(window, cx));
    draw(cx);
    key(cx, "down");
    key(cx, "enter");
    cx.simulate_input("nested");
    draw(cx);
    assert!(view.read_with(cx, |v, _| v.requests.is_empty()));
    assert_eq!(view.read_with(cx, |v, _| v.value.to_string()), "");
    cx.update(|window, cx| assert!(view.read(cx).nested.is_focused(window)));
}

#[gpui::test]
fn suggestions_confirm_without_submitting_and_dismissed_or_closed_enter_submits(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.submits), 1);
    cx.simulate_input("fu");
    draw(cx);
    key(cx, "down");
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |view, _| view.value.to_string()),
        "Fuji 富士"
    );
    assert_eq!(view.read_with(cx, |view, _| view.submits), 1);
    assert!(!view.read_with(cx, |view, _| view.open));
    view.update(cx, |view, cx| {
        view.open = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "enter");
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.submits), 2);
    assert_eq!(
        view.read_with(cx, |view, _| view.value.to_string()),
        "Fuji 富士"
    );
}

#[gpui::test]
fn long_list_native_commit_filters_then_reveals_without_selecting_free_text(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx);
    view.update(cx, |v, cx| {
        v.long_list = true;
        cx.notify();
    });
    draw(cx);
    native(cx, |input| {
        input.replace_and_mark_text_in_range(None, "Row 3", Some(5..5))
    });
    key(cx, "down");
    assert!(
        view.read_with(cx, |v, _| v.requests.is_empty()),
        "preedit must not change controlled text or navigation"
    );
    native(cx, |input| input.unmark_text());
    assert_eq!(view.read_with(cx, |v, _| v.value.to_string()), "Row 3");
    assert!(cx.debug_bounds("auto-row-29").is_none());
    for _ in 0..10 {
        key(cx, "down");
    }
    let row = cx.debug_bounds("auto-row-39").unwrap();
    let viewport = cx.debug_bounds("long-auto-surface").unwrap();
    assert_eq!(viewport.size, gpui::size(px(220.), px(140.)));
    assert!(
        row.top() >= viewport.top() + px(2.) && row.bottom() <= viewport.bottom() - px(2.),
        "filtered keyboard highlight must be visible: {row:?} in {viewport:?}"
    );
    assert_eq!(
        view.read_with(cx, |v, _| v.value.to_string()),
        "Row 3",
        "highlight is not selection"
    );
    cx.update(|w, cx| assert!(view.read(cx).focus.is_focused(w)));
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.value.to_string()), "Row 39");
    assert!(!view.read_with(cx, |v, _| v.open));
}
