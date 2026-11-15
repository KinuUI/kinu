use super::*;
use crate::{Field, FieldDescription, FieldLabel, test_support::key};
use gpui::{
    ClipboardItem, Context, FocusHandle, InteractiveElement, IntoElement, Modifiers, ParentElement,
    PlatformWindow as _, Render, TestAppContext, VisualTestContext, div, point, px,
};
use std::collections::BTreeMap;

struct Harness {
    value: SharedString,
    changes: Vec<SharedString>,
    reject: bool,
    disabled: bool,
    read_only: bool,
    focus: FocusHandle,
}
impl Harness {
    fn new(value: &str, cx: &mut Context<Self>) -> Self {
        Self {
            value: value.into(),
            changes: Vec::new(),
            reject: false,
            disabled: false,
            read_only: false,
            focus: cx.focus_handle(),
        }
    }
}
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut otp = OtpField::new("otp", self.value.clone(), 6)
            .disabled(self.disabled)
            .read_only(self.read_only)
            .accessibility_label("Verification code")
            .flex()
            .gap(px(8.))
            .slot_style(|style| style.size(px(40.)).text_size(px(16.)).line_height(px(24.)))
            .on_change(cx.listener(|view, value: &SharedString, _, cx| {
                view.changes.push(value.clone());
                if !view.reject {
                    view.value = value.clone();
                }
                cx.notify();
            }));
        otp.control = otp.control.track_focus(&self.focus);
        otp.control.element = otp.control.element.debug_selector(|| "otp".into());
        div().id("root").child(
            Field::new("code-field", otp)
                .label(FieldLabel::new("Verification code"))
                .description(FieldDescription::new("Enter the code sent to your device."))
                .flex()
                .flex_col(),
        )
    }
}
fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
    });
}
fn focus(view: &gpui::Entity<Harness>, cx: &mut VisualTestContext) {
    let handle = view.read_with(cx, |view, _| view.focus.clone());
    cx.update(|window, cx| handle.focus(window, cx));
    draw(cx);
}
fn native<R>(
    cx: &mut VisualTestContext,
    inspect: impl FnOnce(Option<&mut gpui::PlatformInputHandler>) -> R,
) -> R {
    let handle = cx.update(|window, _| window.window_handle());
    let mut test_window = cx.cx.test_window(handle);
    let mut handler = test_window.take_input_handler();
    let result = inspect(handler.as_mut());
    if let Some(handler) = handler {
        test_window.set_input_handler(handler);
    }
    draw(cx);
    result
}
fn primary(key: &str) -> String {
    format!(
        "{}-{key}",
        if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        }
    )
}
#[gpui::test]
fn numeric_editing_paste_deletion_and_navigation_share_one_document(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new("", cx));
    draw(cx);
    focus(&view, cx);
    cx.simulate_input("12a3");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "123");
    key(cx, &primary("a"));
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("45 x67-89".into())));
    key(cx, &primary("v"));
    assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "456789");
    key(cx, "home");
    key(cx, "delete");
    assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "56789");
    key(cx, "home");
    key(cx, "right");
    key(cx, "delete");
    assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "5789");
    native(cx, |handler| {
        let handler = handler.expect("one native editing document");
        let mut actual = None;
        assert_eq!(
            handler.text_for_range(0..4, &mut actual).as_deref(),
            Some("5789")
        );
    });
    native(cx, |handler| {
        handler
            .expect("native document")
            .set_selected_text_range(1..2);
    });
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("12".into())));
    key(cx, &primary("v"));
    assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "5129");
}
#[gpui::test]
fn controlled_rejection_restores_selection_and_read_only_disabled_block_edits(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new("123", cx));
    draw(cx);
    focus(&view, cx);
    native(cx, |handler| {
        handler
            .expect("native document")
            .set_selected_text_range(1..2)
    });
    view.update(cx, |view, cx| {
        view.reject = true;
        cx.notify();
    });
    draw(cx);
    cx.simulate_input("9");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "123");
    native(cx, |handler| {
        assert_eq!(
            handler
                .expect("native document")
                .selected_text_range(false)
                .unwrap()
                .range,
            1..2
        );
    });
    view.update(cx, |view, cx| {
        view.reject = false;
        view.read_only = true;
        cx.notify();
    });
    draw(cx);
    key(cx, "home");
    key(cx, "delete");
    cx.simulate_input("8");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "123");
    view.update(cx, |view, cx| {
        view.read_only = false;
        view.disabled = true;
        cx.notify();
    });
    draw(cx);
    cx.simulate_input("7");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.value.clone()), "123");
}
#[gpui::test]
fn ime_preedit_stays_in_the_document_and_commits_once(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new("", cx));
    draw(cx);
    focus(&view, cx);
    native(cx, |handler| {
        let handler = handler.expect("native document");
        handler.replace_and_mark_text_in_range(None, "１２", Some(2..2));
        assert_eq!(handler.marked_text_range(), Some(0..2));
    });
    view.read_with(cx, |view, _| {
        assert!(view.value.is_empty());
        assert!(view.changes.is_empty());
    });
    native(cx, |handler| {
        let handler = handler.expect("composition survives a controlled render");
        let mut actual = None;
        assert_eq!(
            handler.text_for_range(0..2, &mut actual).as_deref(),
            Some("１２")
        );
        handler.replace_text_in_range(None, "12");
    });
    view.read_with(cx, |view, _| {
        assert_eq!(view.value, "12");
        assert_eq!(view.changes, vec![SharedString::from("12")]);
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
    value: Option<String>,
}
#[gpui::test]
fn cell_hit_testing_and_native_bounds_match_the_single_accessible_input(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new("1234", cx));
    cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
    draw(cx);
    focus(&view, cx);
    let (first, second) = native(cx, |handler| {
        let handler = handler.expect("native document");
        (
            handler.bounds_for_range(0..1).expect("first cell"),
            handler.bounds_for_range(1..2).expect("second cell"),
        )
    });
    assert!((second.center().x - first.center().x - px(48.)).abs() < px(0.1));
    let root = cx.debug_bounds("otp").expect("root bounds");
    let fourth = point(root.left() + px(3. * 48. + 20.), root.center().y);
    cx.simulate_click(fourth, Modifiers::default());
    draw(cx);
    native(cx, |handler| {
        assert_eq!(
            handler
                .expect("single editor remains focused")
                .selected_text_range(false)
                .unwrap()
                .range,
            3..4
        );
    });
    let json = cx.update(|window, _| window.debug_a11y_tree_json().expect("live AX tree"));
    let tree: AccessibilityTree = gpui::private::serde_json::from_str(&json).expect("valid tree");
    let inputs = tree
        .nodes
        .values()
        .filter(|node| node.aria.role == "TextInput")
        .collect::<Vec<_>>();
    assert_eq!(
        inputs.len(),
        1,
        "cells do not create separate accessibility inputs"
    );
    assert_eq!(inputs[0].aria.label.as_deref(), Some("Verification code"));
    assert_eq!(inputs[0].aria.value.as_deref(), Some("1234"));
}
#[test]
#[should_panic(expected = "OtpField length must be positive")]
fn zero_length_is_an_explicit_configuration_error() {
    OtpField::new("otp", "", 0);
}

#[gpui::test]
fn slot_presentation_receives_boundaries_and_pointer_active_cell(cx: &mut TestAppContext) {
    use std::{cell::RefCell, rc::Rc};
    struct Probe {
        focus: FocusHandle,
        observed: Rc<RefCell<Vec<OtpSlotState>>>,
    }
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let observed = self.observed.clone();
            let mut otp = OtpField::new("presentation-probe", "12", 3)
                .accessibility_label("Code")
                .flex()
                .gap(px(0.))
                .caret_height(px(16.))
                .slot_presentation(move |state| {
                    observed.borrow_mut().push(state);
                    StyleRefinement::default().size(px(32.))
                });
            otp.control = otp.control.track_focus(&self.focus);
            otp
        }
    }
    let observed = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view(|_, cx| Probe {
        focus: cx.focus_handle(),
        observed: observed.clone(),
    });
    draw(cx);
    let initial = observed.borrow().clone();
    for index in 0..3 {
        assert!(
            initial
                .iter()
                .any(|state| state.index == index && state.length == 3 && !state.active)
        );
    }
    observed.borrow_mut().clear();
    cx.simulate_click(point(px(48.), px(16.)), Modifiers::default());
    draw(cx);
    let active = observed.borrow();
    assert!(
        active
            .iter()
            .any(|state| state.index == 1 && state.active && !state.focus_visible)
    );
    assert!(!active.iter().any(|state| state.index != 1 && state.active));
}
