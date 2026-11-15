use super::*;

#[test]
fn shared_measurement_and_visible_boxes_follow_both_size_steps() {
    for (size, height, left, right, cap) in [
        (ControlSize::Default, 28., 8., 6., 192.),
        (ControlSize::Compact, 24., 6., 4., 160.),
    ] {
        let tokens = ComponentTheme {
            size,
            ..crate::verification::tokens()
        };
        let mut step = Step::link("docs", "https://example.com/docs", "Docs");
        let style = step_style(tokens.clone(), &step);
        assert_eq!(style.size.height, Some(px(height).into()));
        assert_eq!(style.padding.left, Some(px(left).into()));
        assert_eq!(style.padding.right, Some(px(right).into()));
        assert_eq!(style.max_size.width, Some(px(cap).into()));
        step.last = true;
        assert_eq!(
            step_style(tokens.clone(), &step).padding.right,
            Some(px(left).into())
        );
    }
}

#[test]
fn destinations_preserve_current_page_and_caller_owned_links() {
    let trail = Breadcrumb::new("trail")
        .step(Step::link("home", "https://example.com/", "Home"))
        .step(Step::current("current", "Breadcrumb"));
    assert!(matches!(trail.steps[0].destination, Destination::Link(_)));
    assert!(matches!(trail.steps[1].destination, Destination::Current));
    assert_eq!(trail.steps[0].label.as_ref(), "Home");
    assert_eq!(trail.steps[1].label.as_ref(), "Breadcrumb");
}

#[test]
#[should_panic(expected = "Breadcrumb step IDs must be unique")]
fn duplicate_step_ids_are_rejected_before_registering_hover_targets() {
    let _ = Breadcrumb::new("trail")
        .step(Step::link("same", "https://example.com/", "Home"))
        .step(Step::current("same", "Current"));
}

mod widget {
    use super::*;
    use gpui::{Context, Render, TestAppContext};

    struct Example {
        clicks: usize,
    }
    impl Render for Example {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Breadcrumb::new("trail")
                .step(Step::link_element(
                    "home",
                    "Home",
                    Link::new("home", "https://example.com/")
                        .aria_label("Home")
                        .debug_selector(|| "home-link".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.clicks += 1;
                            cx.notify();
                        })),
                ))
                .step(Step::current("current", "Breadcrumb"))
        }
    }

    #[gpui::test]
    fn navigation_exposes_a_native_link_and_an_explicit_current_page(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (_, cx) = cx.add_window_view(|_, _| Example { clicks: 0 });
        cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let json = cx.update(|window, _| window.debug_a11y_tree_json().expect("AX tree"));
        let tree: gpui::private::serde_json::Value =
            gpui::private::serde_json::from_str(&json).expect("valid AX tree");
        let nodes = tree["nodes"].as_object().expect("nodes");
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["role"] == "Navigation"
                    && node["aria"]["label"] == "Breadcrumb")
        );
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["role"] == "Link" && node["aria"]["label"] == "Home")
        );
        assert!(nodes.values().any(|node| node["aria"]["role"] == "Link" && node["aria"]["label"] == "Breadcrumb"));
    }

    #[gpui::test]
    fn trailing_separator_is_inside_the_native_link_activation_target(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = cx.add_window_view(|_, _| Example { clicks: 0 });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let bounds = cx.debug_bounds("home-link").expect("native link bounds");
        cx.simulate_click(
            gpui::point(bounds.right() - px(8.), bounds.center().y),
            gpui::Modifiers::default(),
        );
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(view.read_with(cx, |view, _| view.clicks), 1);
        assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/"));
    }
    fn ax_tree(cx: &mut gpui::VisualTestContext) -> gpui::private::serde_json::Value {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, _| {
            gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().expect("AX tree"))
                .expect("valid AX tree")
        })
    }

    fn activate_named(cx: &mut gpui::VisualTestContext, label: &str) {
        let tree = ax_tree(cx);
        let node = tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .find(|node| node["aria"]["label"] == label)
            .expect("named activation target");
        let target_node =
            gpui::accesskit::NodeId(node["accesskit_id"].as_str().unwrap().parse().unwrap());
        cx.update(|window, cx| {
            window.simulate_a11y_action(
                gpui::accesskit::ActionRequest {
                    action: gpui::accesskit::Action::Click,
                    target_tree: gpui::accesskit::TreeId::ROOT,
                    target_node,
                    data: None,
                },
                cx,
            )
        });
        cx.run_until_parked();
    }

    struct ExpandExample {
        expanded: bool,
    }
    impl Render for ExpandExample {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let expand = cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                this.expanded = true;
                cx.notify();
            });
            let trail = Breadcrumb::new("expand-trail")
                .step(Step::link("home", "https://example.com/", "Home"))
                .step(Step::link(
                    "docs",
                    "https://example.com/docs",
                    "Documentation",
                ))
                .step(Step::link(
                    "blocks",
                    "https://example.com/blocks",
                    "Building blocks",
                ))
                .step(Step::link(
                    "components",
                    "https://example.com/components",
                    "Components",
                ))
                .step(Step::current("current", "Breadcrumb"));
            if self.expanded {
                trail
            } else {
                trail.collapsed(move |_, _, _| {
                    CollapsedStep::action(
                        "show-path",
                        "Show full path",
                        move |event, window, cx| expand(event, window, cx),
                    )
                })
            }
        }
    }

    #[gpui::test]
    fn accessible_expand_restores_hidden_links_without_measurement_nodes(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = cx.add_window_view(|_, _| ExpandExample { expanded: false });
        cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
        cx.run_until_parked();
        let before = ax_tree(cx);
        assert!(
            !before["nodes"]
                .as_object()
                .unwrap()
                .values()
                .any(|node| node["aria"]["label"] == "Documentation")
        );
        activate_named(cx, "Show full path");
        assert!(view.read_with(cx, |view, _| view.expanded));
        let after = ax_tree(cx);
        for label in ["Documentation", "Building blocks"] {
            assert!(
                after["nodes"]
                    .as_object()
                    .unwrap()
                    .values()
                    .any(|node| node["aria"]["role"] == "Link" && node["aria"]["label"] == label)
            );
        }
    }

    struct MenuExample {
        open: bool,
        trigger_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    }
    impl Render for MenuExample {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let open = self.open;
            let change = cx.listener(|this, open: &bool, _, cx| {
                this.open = *open;
                cx.notify();
            });
            let trigger_bounds = self.trigger_bounds.clone();
            Breadcrumb::new("menu-trail")
                .step(Step::link("home", "https://example.com/", "Home"))
                .step(Step::menu(
                    "section",
                    "Components",
                    open,
                    move |trigger, _, _| {
                        kinu_ui::Menu::<()>::new("section-menu", open)
                            .trigger(trigger.on_prepainted(move |bounds, window, _| {
                                trigger_bounds.set(Some(window.element_to_window(bounds)));
                            }))
                            .open_on_hover(true)
                            .content(div().w(px(160.)).p(px(4.)))
                            .item(kinu_ui::MenuItem::new("systems", (), "Systems"))
                            .on_open_change(move |open, _, window, cx| change(&open, window, cx))
                    },
                ).tooltip("Choose a section"))
                .step(Step::current("page", "Breadcrumb"))
        }
    }

    #[gpui::test]
    fn accessible_menu_activation_retains_the_prepared_native_trigger(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = cx.add_window_view(|_, _| MenuExample { open: false, trigger_bounds: Rc::new(Cell::new(None)) });
        cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
        cx.run_until_parked();
        activate_named(cx, "Components");
        assert!(view.read_with(cx, |view, _| view.open));
        let tree = ax_tree(cx);
        let nodes = tree["nodes"].as_object().unwrap();
        assert!(nodes.values().any(|node| node["aria"]["role"] == "Menu"));
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["label"] == "Systems")
        );
    }
    struct LongExample;
    impl Render for LongExample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Breadcrumb::new("long-trail")
                .step(Step::link_element(
                    "report",
                    "Quarterly revenue by region and product line, 2026",
                    Link::new("report", "https://example.com/reports/q3")
                        .aria_label("Quarterly revenue by region and product line, 2026")
                        .debug_selector(|| "report-link".into()),
                ))
                .step(Step::current("current", "Summary"))
        }
    }

    fn advance(cx: &mut gpui::VisualTestContext, duration: Duration) {
        cx.run_until_parked();
        cx.executor().advance_clock(duration);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    #[gpui::test]
    fn truncated_flow_link_shows_full_name_and_preserves_navigation(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (_, cx) = cx.add_window_view(|_, _| LongExample);
        cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let bounds = cx.debug_bounds("report-link").expect("report link bounds");
        assert!(bounds.size.width <= px(192.5));
        cx.simulate_mouse_move(bounds.center(), None, gpui::Modifiers::default());
        advance(cx, Duration::from_millis(201));
        let tree = ax_tree(cx);
        assert!(tree["nodes"].as_object().unwrap().values().any(|node|
            node["aria"]["role"] == "Tooltip"
        ));
        cx.simulate_click(bounds.center(), gpui::Modifiers::default());
        assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/reports/q3"));
    }

    #[gpui::test]
    fn flow_hover_menu_opens_and_suppresses_its_descriptive_tooltip(cx: &mut TestAppContext) {
    cx.update(crate::verification::install_theme);
        let (view, cx) = cx.add_window_view(|_, _| MenuExample { open: false, trigger_bounds: Rc::new(Cell::new(None)) });
        cx.update(|window, _| window.simulate_a11y_activation().expect("AX activation"));
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let bounds = view.read_with(cx, |view, _| view.trigger_bounds.get().expect("section trigger bounds"));
        cx.simulate_mouse_move(bounds.center(), None, gpui::Modifiers::default());
        advance(cx, Duration::from_millis(201));
        advance(cx, Duration::from_millis(201));
        assert!(view.read_with(cx, |view, _| view.open));
        let tree = ax_tree(cx);
        let nodes = tree["nodes"].as_object().unwrap();
        assert!(nodes.values().any(|node| node["aria"]["role"] == "Menu"));
        assert!(!nodes.values().any(|node| node["aria"]["role"] == "Tooltip"));
    }

}
