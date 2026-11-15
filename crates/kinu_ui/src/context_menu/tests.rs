use super::*;
use crate::test_support::{draw, key};
use crate::{Button, PopupDismissReason};
use gpui::{
    Bounds, Context, Entity, FocusHandle, Modifiers, MouseButton, ParentElement, Point, Render,
    Styled, InteractiveElement as _, StatefulInteractiveElement as _, TestAppContext, VisualTestContext, canvas, div, point, px,
};
use std::{cell::RefCell, rc::Rc};

struct Fixture {
    open: bool,
    accept: bool,
    disabled: bool,
    scale: f32,
    pin_edge: bool,
    requests: Vec<(bool, ContextMenuOpenChangeReason)>,
    invoked: Vec<u8>,
    ordinary: usize,
    origin: FocusHandle,
    target: FocusHandle,
    region: Rc<RefCell<Option<Bounds<Pixels>>>>,
    surface: Rc<RefCell<Option<Bounds<Pixels>>>>,
    row: Rc<RefCell<Option<Bounds<Pixels>>>>,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let region_bounds = self.region.clone();
        let region = div()
            .w(px(240.))
            .h(px(160.))
            .relative()
            .child(
                canvas(
                    move |bounds, window, _| {
                        *region_bounds.borrow_mut() = Some(window.element_to_window(bounds));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right_0(),
            )
            .child(
                Button::new("origin")
                    .track_focus(&self.origin)
                    .w(px(100.))
                    .h(px(28.))
                    .child("Origin")
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.ordinary += 1;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("target")
                    .track_focus(&self.target)
                    .w(px(100.))
                    .h(px(28.))
                    .child("Target"),
            );
        let surface = self.surface.clone();
        let row = self.row.clone();
        let menu = ContextMenu::new("context", self.open)
            .region(region)
            .disabled(self.disabled)
            .content(
                div()
                    .w(px(160.))
                    .border_1()
                    .relative()
                    // The one-pixel negative inset measures this fixture's border box independently of Menu's callback.
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                *surface.borrow_mut() = Some(window.element_to_window(bounds));
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top(px(-1.))
                        .bottom(px(-1.))
                        .left(px(-1.))
                        .right(px(-1.)),
                    ),
            )
            .item(MenuItem::new("copy", 1, "Copy").content(
                div().w(px(158.)).h(px(28.)).child("Copy").on_prepainted(
                    move |bounds, window, _| {
                        *row.borrow_mut() = Some(window.element_to_window(bounds))
                    },
                ),
            ))
            .item(
                MenuItem::new("paste", 2, "Paste")
                    .disabled(true)
                    .content(div().w(px(158.)).h(px(28.)).child("Paste")),
            )
            .item(
                MenuItem::new("delete", 3, "Delete")
                    .content(div().w(px(158.)).h(px(28.)).child("Delete")),
            )
            .on_invoke(cx.listener(|view, value: &u8, _, cx| {
                view.invoked.push(*value);
                cx.notify();
            }));
        let change = cx.listener(|view, value: &(bool, ContextMenuOpenChangeReason), _, cx| {
            view.requests.push(*value);
            if view.accept {
                view.open = value.0;
            }
            cx.notify();
        });
        let shell = if self.pin_edge {
            div().size_full().flex().justify_end().items_end()
        } else {
            div().w(px(400.)).h(px(320.)).p(px(20.))
        };
        shell.relative().scale(self.scale).child(
            menu.on_open_change(move |open, reason, window, cx| {
                change(&(open, reason), window, cx)
            }),
        )
    }
}
fn setup(
    cx: &mut TestAppContext,
    scale: f32,
    pin_edge: bool,
) -> (Entity<Fixture>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        open: false,
        accept: true,
        disabled: false,
        scale,
        pin_edge,
        requests: Vec::new(),
        invoked: Vec::new(),
        ordinary: 0,
        origin: cx.focus_handle(),
        target: cx.focus_handle(),
        region: Rc::new(RefCell::new(None)),
        surface: Rc::new(RefCell::new(None)),
        row: Rc::new(RefCell::new(None)),
    });
    cx.update(|window, _| {
        window.activate_window();
        window.simulate_a11y_activation().unwrap();
    });
    cx.run_until_parked();
    draw(cx);
    cx.update(|window, cx| view.read(cx).origin.clone().focus(window, cx));
    draw(cx);
    (view, cx)
}
fn press(cx: &mut VisualTestContext, position: Point<Pixels>, button: MouseButton) {
    cx.simulate_mouse_down(position, button, Modifiers::default());
    cx.simulate_mouse_up(position, button, Modifiers::default());
    draw(cx);
}
#[gpui::test]
fn pointer_anchor_and_actual_row_hit_keep_the_menu_engine_and_restore_focus(
    cx: &mut TestAppContext,
) {
    for scale in [1., 1.25] {
        let (view, cx) = setup(cx, scale, false);
        let position = view.read_with(cx, |view, _| view.region.borrow().unwrap().center());
        press(cx, position, MouseButton::Right);
        assert!(view.read_with(cx, |view, _| view.open));
        assert_eq!(
            view.read_with(cx, |view, _| view.requests.clone()),
            [(true, ContextMenuOpenChangeReason::Pointer)]
        );
        let surface = view.read_with(cx, |view, _| view.surface.borrow().unwrap());
        // Border boxes are pixel-snapped; the point just inside the requested corner must remain inside at either scale.
        assert!(
            surface.contains(&(position + point(px(1.), px(1.)))),
            "scale={scale} anchor={position:?} surface={surface:?}"
        );
        cx.update(|window, _| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let nodes = tree["nodes"].as_object().unwrap();
            assert!(nodes.values().any(|node| node["aria"]["role"] == "Menu"));
            assert_eq!(
                nodes
                    .values()
                    .filter(|node| node["aria"]["role"] == "MenuItem")
                    .count(),
                3
            );
        });
        let row = view.read_with(cx, |view, _| view.row.borrow().unwrap().center());
        press(cx, row, MouseButton::Left);
        assert_eq!(
            view.read_with(cx, |view, _| view.invoked.clone()),
            [1],
            "scale={scale} requests={:?}",
            view.read_with(cx, |view, _| view.requests.clone())
        );
        assert!(!view.read_with(cx, |view, _| view.open));
        cx.update(|window, cx| assert!(view.read(cx).origin.is_focused(window)));
    }
}
#[gpui::test]
fn keyboard_context_keys_preserve_normal_activation_and_escape_focus(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, 1., false);
    key(cx, "enter");
    key(cx, "space");
    draw(cx);
    assert_eq!(view.read_with(cx, |view, _| view.ordinary), 2);
    assert!(!view.read_with(cx, |view, _| view.open));
    for binding in ["shift-f10", "menu"] {
        key(cx, binding);
        cx.run_until_parked();
        draw(cx);
        assert!(view.read_with(cx, |view, _| view.open));
        key(cx, "end");
        key(cx, "escape");
        draw(cx);
        assert!(!view.read_with(cx, |view, _| view.open));
        cx.update(|window, cx| assert!(view.read(cx).origin.is_focused(window)));
    }
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.clone()),
        [
            (true, ContextMenuOpenChangeReason::Keyboard),
            (
                false,
                ContextMenuOpenChangeReason::Dismiss(PopupDismissReason::EscapeKey)
            ),
            (true, ContextMenuOpenChangeReason::Keyboard),
            (
                false,
                ContextMenuOpenChangeReason::Dismiss(PopupDismissReason::EscapeKey)
            ),
        ]
    );
}
#[gpui::test]
fn region_reposition_has_no_close_request_and_region_left_click_dismisses_once(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx, 1., false);
    let bounds = view.read_with(cx, |view, _| view.region.borrow().unwrap());
    let first = bounds.center();
    press(cx, first, MouseButton::Right);
    let second = point(bounds.right() - px(8.), bounds.top() + px(8.));
    press(cx, second, MouseButton::Right);
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.requests.len()), 1);
    let surface = view.read_with(cx, |view, _| view.surface.borrow().unwrap());
    assert!(
        surface.contains(&(second + point(px(1.), px(1.)))),
        "region={bounds:?} requested={second:?} surface={surface:?}"
    );
    let target = point(bounds.left() + px(50.), bounds.top() + px(42.));
    press(cx, target, MouseButton::Left);
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.clone()),
        [
            (true, ContextMenuOpenChangeReason::Pointer),
            (
                false,
                ContextMenuOpenChangeReason::Dismiss(PopupDismissReason::OutsidePress)
            ),
        ]
    );
    cx.update(|window, cx| assert!(view.read(cx).target.is_focused(window)));
}
#[gpui::test]
fn collision_controlled_rejection_and_disabled_region_keep_their_contracts(
    cx: &mut TestAppContext,
) {
    let (view, cx) = setup(cx, 1., true);
    let bounds = view.read_with(cx, |view, _| view.region.borrow().unwrap());
    let position = point(bounds.right() - px(2.), bounds.bottom() - px(2.));
    view.update(cx, |view, cx| {
        view.accept = false;
        cx.notify();
    });
    draw(cx);
    press(cx, position, MouseButton::Right);
    assert!(!view.read_with(cx, |view, _| view.open));
    let viewport = cx.update(|window, _| window.viewport_size());
    assert_eq!(
        view.read_with(cx, |view, _| view.requests.clone()),
        [(true, ContextMenuOpenChangeReason::Pointer)],
        "region={bounds:?} pointer={position:?} viewport={viewport:?}"
    );
    view.update(cx, |view, cx| {
        view.accept = true;
        cx.notify();
    });
    draw(cx);
    press(cx, position, MouseButton::Right);
    let surface = view.read_with(cx, |view, _| view.surface.borrow().unwrap());
    cx.update(|window, _| {
        let viewport = Bounds::new(point(px(0.), px(0.)), window.viewport_size());
        assert!(viewport.contains(&surface.origin));
        assert!(surface.right() <= viewport.right());
        assert!(surface.bottom() <= viewport.bottom());
    });
    key(cx, "escape");
    draw(cx);
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    draw(cx);
    let count = view.read_with(cx, |view, _| view.requests.len());
    press(cx, position, MouseButton::Right);
    key(cx, "shift-f10");
    assert_eq!(view.read_with(cx, |view, _| view.requests.len()), count);
    assert!(!view.read_with(cx, |view, _| view.open));
}

#[gpui::test]
fn pointer_open_without_prior_focus_exposes_one_popup_focus_owner(cx: &mut TestAppContext) {
    struct PointerMenu {
        open: bool,
    }
    impl Render for PointerMenu {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let change = cx.listener(|view, open: &bool, _, cx| {
                view.open = *open;
                cx.notify();
            });
            ContextMenu::new("pointer-context", self.open)
                .region(div().w(px(240.)).h(px(160.)).child("Right click here"))
                .motion(crate::PopupMotion {
                    enter: gpui::Animation::new(std::time::Duration::from_millis(100)),
                    exit: gpui::Animation::new(std::time::Duration::from_millis(100)),
                    initial_opacity: 0.,
                    initial_scale: 0.95,
                    enter_offset: px(8.),
                    exit_offset: px(0.),
                    origin: crate::PopupTransformOrigin::Aligned,
                })
                .content(div().w(px(144.)).p(px(4.)))
                .group(
                    crate::MenuGroup::new("navigation")
                        .item(MenuItem::new("back", 1u8, "Back"))
                        .item(MenuItem::new("forward", 2u8, "Forward").disabled(true))
                        .item(MenuItem::new("reload", 3u8, "Reload")),
                )
                .on_open_change(move |open, _, window, cx| change(&open, window, cx))
        }
    }
    let (view, cx) = cx.add_window_view(|_, _| PointerMenu { open: false });
    cx.update(|window, _| {
        window.activate_window();
        window.simulate_a11y_activation().unwrap();
    });
    cx.run_until_parked();
    draw(cx);
    press(cx, point(px(80.), px(80.)), MouseButton::Right);
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    draw(cx);
    cx.update(|window, _| {
        window.debug_a11y_tree_json().unwrap();
    });
}

#[gpui::test]
fn lazy_list_context_menu_open_after_a_focused_sibling_keeps_one_ax_focus(cx: &mut TestAppContext) {
    struct LazyMenu {
        open: bool,
        focus: FocusHandle,
        list: gpui::ListState,
    }
    impl Render for LazyMenu {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let open = self.open;
            let change = Rc::new(cx.listener(|view, open: &bool, _, cx| {
                view.open = *open;
                cx.notify();
            }));
            div()
                .flex()
                .flex_col()
                .w(px(400.))
                .h(px(400.))
                .child(
                    Button::new("outside")
                        .track_focus(&self.focus)
                        .h(px(32.))
                        .child("Outside"),
                )
                .child(
                    gpui::list(self.list.clone(), move |_, _, _| {
                        let change = change.clone();
                        ContextMenu::new("lazy-context", open)
                            .region(div().w(px(240.)).h(px(160.)).child("Right click here"))
                            .content(div().w(px(144.)))
                            .item(MenuItem::new("back", 1u8, "Back"))
                            .on_open_change(move |open, _, window, cx| change(&open, window, cx))
                            .into_any_element()
                    })
                    .h(px(300.)),
                )
        }
    }
    let (view, cx) = cx.add_window_view(|_, cx| LazyMenu {
        open: false,
        focus: cx.focus_handle(),
        list: gpui::ListState::new(1, gpui::ListAlignment::Top, px(0.)).measure_all(),
    });
    cx.update(|window, _| {
        window.activate_window();
        window.simulate_a11y_activation().unwrap();
    });
    draw(cx);
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    draw(cx);
    press(cx, point(px(80.), px(80.)), MouseButton::Right);
    assert!(view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| {
        assert!(window.focused(cx).is_some());
        assert!(!view.read(cx).focus.is_focused(window));
    });
    key(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.open));
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
}

#[gpui::test]
fn native_context_region_preserves_owner_geometry_focus_and_key_context(cx: &mut TestAppContext) {
    struct NativeRegion { open: bool, focus: FocusHandle, observed: Rc<RefCell<Option<Bounds<Pixels>>>> }
    impl Render for NativeRegion {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let observed = self.observed.clone();
            let owner = div().id("native-input-owner").debug_selector(|| "native-context-owner".into())
                .w(px(320.)).h(px(136.)).track_focus(&self.focus)
                .role(gpui::Role::MultilineTextInput).accessibility_id("native-input")
                .key_context("NativeContextInput").child("Native input")
                .on_prepainted(move |bounds, _, _| *observed.borrow_mut() = Some(bounds));
            let change = cx.listener(|view, open: &bool, _, cx| { view.open = *open; cx.notify(); });
            let (root, observer) = ContextMenu::new("native-context", self.open)
                .native_owner_region(owner, &self.focus, gpui::KeyContext::parse("NativeContextInput").unwrap())
                .content(div().w(px(120.))).item(MenuItem::new("copy", 1u8, "Copy"))
                .on_open_change(move |open, _, window, cx| change(&open, window, cx))
                .render_native_root(window, cx);
            crate::popup::ObserveBounds::new(root, observer)
        }
    }
    let (view, cx) = cx.add_window_view(|_, cx| NativeRegion { open: false, focus: cx.focus_handle(), observed: Rc::new(RefCell::new(None)) });
    draw(cx);
    let before = cx.debug_bounds("native-context-owner").unwrap();
    assert_eq!(before.size, gpui::size(px(320.), px(136.)));
    assert_eq!(view.read_with(cx, |view, _| *view.observed.borrow()), Some(before), "Context menu measurement must preserve the native owner's existing bounds observer");
    cx.update(|window, cx| view.read(cx).focus.clone().focus(window, cx));
    draw(cx);
    assert!(cx.update(|window, _| format!("{:?}", window.context_stack()).contains("NativeContextInput")));
    press(cx, before.center(), MouseButton::Right);
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(cx.debug_bounds("native-context-owner").unwrap(), before);
    key(cx, "escape");
    draw(cx);
    assert!(!view.read_with(cx, |view, _| view.open));
    assert_eq!(cx.debug_bounds("native-context-owner").unwrap(), before);
    cx.update(|window, cx| assert!(view.read(cx).focus.is_focused(window)));
}
