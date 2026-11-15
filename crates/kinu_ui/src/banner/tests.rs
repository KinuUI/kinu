use super::*;
use crate::test_support::draw;
use gpui::{Context, Entity, Render, TestAppContext, VisualTestContext};

fn actual_node(window: &Window, label: &str) -> Option<gpui::accesskit::Node> {
    let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(
        &window.debug_a11y_tree_json().expect("completed AX frame"),
    )
    .expect("valid AX diagnostic JSON");
    let entry = tree["nodes"]
        .as_object()
        .expect("AX nodes")
        .values()
        .find(|node| node["aria"]["label"].as_str() == Some(label))?;
    let id = entry["accesskit_id"]
        .as_str()
        .expect("real AccessKit node ID")
        .parse::<u64>()
        .expect("numeric AccessKit node ID");
    window.debug_a11y_node(gpui::accesskit::NodeId(id))
}

fn motion() -> BannerMotion {
    BannerMotion {
        enter_row: gpui::Animation::new(Duration::from_millis(320)),
        enter_content: gpui::Animation::new(Duration::from_millis(240)),
        enter_delay: Duration::from_millis(80),
        exit_row: gpui::Animation::new(Duration::from_millis(240)),
        initial_scale: 0.4,
        exit_scale: 0.6,
        reduced_enter: gpui::Animation::new(Duration::from_millis(80)),
        reduced_exit: gpui::Animation::new(Duration::from_millis(60)),
    }
}

#[gpui::test]
fn initial_open_is_settled_and_reopening_preserves_sampled_values(cx: &mut gpui::TestAppContext) {
    let (now, focus) = cx.update(|cx| (cx.background_executor().now(), cx.focus_handle()));
    let mut state = BannerState::new(true, focus);
    let initial = state.sample(now);
    assert!(initial.done);
    assert_eq!((initial.row, initial.shown, initial.scale), (1., 1., 1.));
    state.update(false, false, false, &motion(), now);
    let interrupted = now + Duration::from_millis(48);
    let before = state.sample(interrupted);
    state.update(true, false, false, &motion(), interrupted);
    let after = state.sample(interrupted);
    assert_eq!(
        (after.row, after.shown, after.scale),
        (before.row, before.shown, before.scale)
    );
    assert!(!after.done);
    assert!(state.sample(interrupted + Duration::from_millis(400)).done);
}

#[gpui::test]
fn inline_exit_becomes_invisible_before_row_finishes_and_reduce_motion_keeps_only_fade(
    cx: &mut gpui::TestAppContext,
) {
    let (now, focus) = cx.update(|cx| (cx.background_executor().now(), cx.focus_handle()));
    let mut state = BannerState::new(true, focus.clone());
    state.update(false, false, false, &motion(), now);
    let partial = state.sample(now + Duration::from_millis(120));
    assert_eq!(partial.row, 0.5);
    assert_eq!(partial.shown, 0.);
    assert_eq!(partial.scale, 0.6);
    assert!(!partial.done);
    state = BannerState::new(true, focus);
    state.update(false, false, true, &motion(), now);
    let partial = state.sample(now + Duration::from_millis(30));
    assert_eq!(partial.row, 0.);
    assert_eq!(partial.shown, 0.5);
    assert_eq!(partial.scale, 1.);
    assert!(!partial.done);
    assert!(state.sample(now + Duration::from_millis(60)).done);
}

#[gpui::test]
fn changing_reduced_motion_during_entry_snaps_geometry_and_continues_only_opacity(
    cx: &mut gpui::TestAppContext,
) {
    let (now, focus) = cx.update(|cx| (cx.background_executor().now(), cx.focus_handle()));
    let mut state = BannerState::new(false, focus);
    state.update(true, false, false, &motion(), now);
    let changed = now + Duration::from_millis(40);
    assert!(state.sample(changed).row < 1.);
    state.update(true, false, true, &motion(), changed);
    let value = state.sample(changed);
    assert_eq!((value.row, value.shown, value.scale), (1., 0., 1.));
    let value = state.sample(changed + Duration::from_millis(40));
    assert_eq!((value.row, value.shown, value.scale), (1., 0.5, 1.));
    assert!(!value.done);
}

struct Fixture {
    open: bool,
    width: Pixels,
    before: FocusHandle,
    primary: Rc<std::cell::RefCell<Option<FocusHandle>>>,
    quiet: Rc<std::cell::RefCell<Option<FocusHandle>>>,
    after: FocusHandle,
    clicks: Rc<std::cell::Cell<usize>>,
}

fn action(
    id: &'static str,
    focus: Rc<std::cell::RefCell<Option<FocusHandle>>>,
    priority: BannerActionPriority,
    clicks: Rc<std::cell::Cell<usize>>,
) -> BannerAction {
    BannerAction::new(id, priority, move |facts, _, _| {
        focus.replace(Some(facts.focus.clone()));
        let clicks = clicks.clone();
        let mut button = Button::new(id)
            .track_focus(&facts.focus)
            .accessibility_label(id)
            .w(px(24.))
            .h(px(20.))
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1));
        button.control.element = button.control.element.debug_selector(move || id.into());
        button.into_any_element()
    })
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        let banner = Banner::new("notice", self.open)
            .title_slot(|_, _| div().w(px(40.)).h(px(20.)).into_any_element())
            .actions_breakpoint(px(384.))
            .appearance(BannerAppearance {
                actions_below: StyleRefinement::default().mt(px(8.)),
                ..BannerAppearance::default()
            })
            .action(action(
                "primary",
                self.primary.clone(),
                BannerActionPriority::Primary,
                self.clicks.clone(),
            ))
            .action(action(
                "quiet",
                self.quiet.clone(),
                BannerActionPriority::Quiet,
                self.clicks.clone(),
            ))
            .dismiss_icon(|_, _| div().size(px(10.)).into_any_element())
            .on_open_change(move |open, _, cx| {
                owner
                    .update(cx, |view, cx| {
                        view.open = open;
                        cx.notify();
                    })
                    .expect("mounted Banner fixture");
            });
        let mut before = Button::new("before")
            .track_focus(&self.before)
            .w(px(20.))
            .h(px(20.));
        before.control.element = before.control.element.debug_selector(|| "before".into());
        let mut after = Button::new("after")
            .track_focus(&self.after)
            .w(px(20.))
            .h(px(20.));
        after.control.element = after.control.element.debug_selector(|| "after".into());
        div()
            .flex()
            .flex_col()
            .w(self.width)
            .child(before)
            .child(banner)
            .child(after)
    }
}
fn fixture(cx: &mut TestAppContext) -> (Entity<Fixture>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Fixture {
        open: true,
        width: px(500.),
        before: cx.focus_handle(),
        primary: Rc::new(std::cell::RefCell::new(None)),
        quiet: Rc::new(std::cell::RefCell::new(None)),
        after: cx.focus_handle(),
        clicks: Rc::new(std::cell::Cell::new(0)),
    });
    draw(cx);
    (view, cx)
}

#[gpui::test]
fn responsive_action_visual_order_does_not_change_native_tab_order_and_dismiss_hands_focus_forward(
    cx: &mut TestAppContext,
) {
    let (view, cx) = fixture(cx);
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    let initial_primary = view.read_with(cx, |view, _| view.primary.borrow().clone());
    for width in [px(500.), px(300.)] {
        view.update(cx, |view, cx| {
            view.width = width;
            cx.notify();
        });
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.primary.borrow().clone()),
            initial_primary,
            "responsive branches share the native owner's focus handle"
        );
        if width == px(300.) {
            cx.update(|window, _| assert!(initial_primary.as_ref().unwrap().is_focused(window)));
        }
        cx.update(|window, _| {
            let tree: gpui::private::serde_json::Value =
                gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap())
                    .unwrap();
            let nodes = tree["nodes"].as_object().unwrap();
            assert_eq!(
                nodes
                    .values()
                    .filter(|node| node["aria"]["label"] == "primary")
                    .count(),
                1,
                "only the selected branch may publish the duplicated action"
            );
        });
        let primary = cx.debug_bounds("primary").unwrap();
        let before = view.read_with(cx, |view, _| view.clicks.get());
        cx.simulate_click(primary.center(), gpui::Modifiers::default());
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.clicks.get()),
            before + 1,
            "only one native action accepts each click"
        );
    }
    view.update(cx, |view, cx| {
        view.width = px(500.);
        cx.notify();
    });
    draw(cx);
    let primary = cx.debug_bounds("primary").expect("primary layout");
    let quiet = cx.debug_bounds("quiet").expect("quiet layout");
    assert!(
        quiet.left() < primary.left(),
        "strongest trailing action sits at the edge"
    );
    cx.update(|window, cx| {
        let view = view.read(cx);
        assert_eq!(
            window.next_tabbable(&view.before),
            view.primary.borrow().clone()
        );
        assert_eq!(
            window.next_tabbable(view.primary.borrow().as_ref().unwrap()),
            view.quiet.borrow().clone()
        );
    });
    view.update(cx, |view, cx| {
        view.width = px(300.);
        cx.notify();
    });
    draw(cx);
    let primary = cx.debug_bounds("primary").expect("narrow primary");
    let quiet = cx.debug_bounds("quiet").expect("narrow quiet");
    assert!(
        primary.left() < quiet.left(),
        "strongest action leads below the text"
    );
    cx.update(|window, cx| {
        let view = view.read(cx);
        assert_eq!(
            window.next_tabbable(&view.before),
            view.primary.borrow().clone()
        );
        let primary = view.primary.borrow().as_ref().unwrap().clone();
        primary.focus(window, cx);
    });
    view.update(cx, |view, cx| {
        view.open = false;
        cx.notify();
    });
    draw(cx);
    cx.update(|window, cx| assert!(view.read(cx).after.is_focused(window)));
    assert!(cx.debug_bounds("primary").is_none());
}

struct TransformFixture {
    clicks: Rc<std::cell::Cell<usize>>,
}
impl Render for TransformFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        let mut child = Button::new("moving-action")
            .accessibility_label("Moving action")
            .w(px(100.))
            .h(px(40.))
            .bg(gpui::rgb(0x9b28e4))
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1));
        child.control.element = child
            .control
            .element
            .debug_selector(|| "moving-action".into());
        div().p(px(40.)).child(BannerTransform {
            child: child.into_any_element(),
            scale: 0.5,
            slide: -0.25,
        })
    }
}

#[gpui::test]
fn banner_transform_paint_pointer_and_accessibility_use_the_same_top_origin(
    cx: &mut TestAppContext,
) {
    for scale in [1., 2.] {
        let clicks = Rc::new(std::cell::Cell::new(0));
        let (_view, cx) = cx.add_window_view(|_, _| TransformFixture {
            clicks: clicks.clone(),
        });
        let handle = cx.update(|window, _| window.window_handle());
        cx.simulate_window_scale_factor_change(handle, scale);
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        let expected =
            gpui::Bounds::new(gpui::point(px(65.), px(30.)), gpui::size(px(50.), px(20.)));
        assert_eq!(
            cx.debug_bounds("moving-action"),
            Some(gpui::Bounds::new(
                gpui::point(px(40.), px(40.)),
                gpui::size(px(100.), px(40.))
            )),
            "debug selectors expose layout coordinates; visual checks use paint, AX, and input below"
        );
        cx.update(|window, _| {
            let marker: gpui::Hsla = gpui::rgb(0x9b28e4).into();
            let quad = window
                .painted_quads()
                .into_iter()
                .find(|quad| quad.background.as_solid() == Some(marker))
                .expect("scaled translated action is painted");
            assert_eq!(quad.bounds.origin.x.0, 65. * scale);
            assert_eq!(quad.bounds.origin.y.0, 30. * scale);
            assert_eq!(quad.bounds.size.width.0, 50. * scale);
            assert_eq!(quad.bounds.size.height.0, 20. * scale);
            let node = actual_node(window, "Moving action").expect("native action AX node");
            let bounds = node.bounds().expect("action AX bounds");
            assert_eq!(
                (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
                (
                    65. * f64::from(scale),
                    30. * f64::from(scale),
                    115. * f64::from(scale),
                    50. * f64::from(scale)
                )
            );
        });
        cx.simulate_click(gpui::point(px(90.), px(60.)), gpui::Modifiers::default());
        draw(cx);
        assert_eq!(
            clicks.get(),
            0,
            "the untransformed layout must not retain a pointer target"
        );
        cx.simulate_click(expected.center(), gpui::Modifiers::default());
        draw(cx);
        assert_eq!(clicks.get(), 1, "the painted action remains clickable");
    }
}

struct SemanticFixture {
    open: bool,
    role: Role,
    custom: bool,
    clicks: Rc<std::cell::Cell<usize>>,
}
impl Render for SemanticFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        let mut banner = Banner::new("semantic-notice", self.open)
            .role(self.role)
            .motion(motion())
            .title("Saved")
            .description("Your changes were saved.")
            .appearance(BannerAppearance {
                surface: StyleRefinement::default().bg(gpui::rgb(0x9b28e4)),
                ..BannerAppearance::default()
            })
            .action(BannerAction::new(
                "action",
                BannerActionPriority::Primary,
                move |facts, _, _| {
                    let clicks = clicks.clone();
                    Button::new(facts.id.clone())
                        .track_focus(&facts.focus)
                        .accessibility_label("Notice action")
                        .w(px(30.))
                        .h(px(20.))
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                        .into_any_element()
                },
            ));
        if self.custom {
            banner = banner
                .title_slot(|_, _| div().h(px(20.)).into_any_element())
                .description_slot(|_, _| div().h(px(20.)).into_any_element())
                .accessibility_label("Custom notice")
                .accessibility_description("Custom detail");
        }
        div().w(px(500.)).child(banner)
    }
}

#[gpui::test]
fn notice_owns_live_semantics_and_removes_retained_closing_content_from_ax_and_input(
    cx: &mut TestAppContext,
) {
    for (role, live, custom, label, description) in [
        (
            Role::Status,
            gpui::accesskit::Live::Polite,
            false,
            "Saved",
            "Your changes were saved.",
        ),
        (
            Role::Alert,
            gpui::accesskit::Live::Assertive,
            true,
            "Custom notice",
            "Custom detail",
        ),
    ] {
        let clicks = Rc::new(std::cell::Cell::new(0));
        let (view, cx) = cx.add_window_view(|_, _| SemanticFixture {
            open: true,
            role,
            custom,
            clicks: clicks.clone(),
        });
        cx.update(|window, _| window.simulate_a11y_activation().unwrap());
        draw(cx);
        let action_bounds = cx.update(|window, _| {
            let notice = actual_node(window, label).expect("notice name is owner-provided");
            assert_eq!(notice.role(), role);
            assert_eq!(notice.live(), Some(live));
            assert_eq!(notice.description(), Some(description));
            actual_node(window, "Notice action")
                .expect("open notice action")
                .bounds()
                .unwrap()
        });
        view.update(cx, |view, cx| {
            view.open = false;
            cx.notify();
        });
        draw(cx);
        cx.update(|window, _| {
            assert!(actual_node(window, label).is_none());
            assert!(actual_node(window, "Notice action").is_none());
            let marker: gpui::Hsla = gpui::rgb(0x9b28e4).into();
            assert!(
                window
                    .painted_quads()
                    .iter()
                    .any(|quad| quad.background.as_solid() == Some(marker)),
                "exit keeps painting after its native input and AX are removed"
            );
        });
        cx.simulate_click(
            gpui::point(
                px(((action_bounds.x0 + action_bounds.x1) / 2.) as f32),
                px(((action_bounds.y0 + action_bounds.y1) / 2.) as f32),
            ),
            gpui::Modifiers::default(),
        );
        draw(cx);
        assert_eq!(
            clicks.get(),
            0,
            "retained closing content cannot reactivate actions"
        );
    }
}
