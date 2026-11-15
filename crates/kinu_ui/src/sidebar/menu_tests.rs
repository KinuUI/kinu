use super::*;
use crate::test_support::{click, draw, key};
use gpui::{Context, Render, TestAppContext, VisualTestContext, px};
use std::cell::RefCell;

gpui::actions!(sidebar_menu_tooltip_fixture, [Next]);

fn descriptors(items: &[SidebarMenuItem]) -> Vec<Descriptor> {
    let mut rows = Vec::new();
    describe_items(items, &"root".into(), &[], false, true, &mut rows);
    rows.into_iter().filter(|row| row.visible).collect()
}
#[test]
fn tab_policy_uses_visible_enabled_current_rows_and_retains_all_tab_mode() {
    let rows = descriptors(&[
        SidebarMenuItem::new("a", "A").disabled(true),
        SidebarMenuItem::new("b", "B").selected(true),
        SidebarMenuItem::new("c", "C").expanded(false)
            .child(SidebarMenuItem::new("hidden", "Hidden").selected(true)),
        SidebarMenuItem::new("d", "D").selected(true),
    ]);
    assert_eq!(tab_stops(&rows, SidebarMenuNavigation::Roving), [false, true, false, true]);
    assert_eq!(tab_stops(&rows, SidebarMenuNavigation::Tab), [false, true, true, true]);
    let rows = descriptors(&[SidebarMenuItem::new("a", "A").disabled(true), SidebarMenuItem::new("b", "B"), SidebarMenuItem::new("c", "C")]);
    assert_eq!(tab_stops(&rows, SidebarMenuNavigation::Roving), [false, true, false]);
}
#[test]
fn collapse_and_removal_repair_focus_to_visible_owner_then_current_page() {
    let open = descriptors(&[
        SidebarMenuItem::new("branch", "Branch").expanded(true)
            .child(SidebarMenuItem::new("leaf", "Leaf")),
        SidebarMenuItem::new("current", "Current").selected(true),
    ]);
    let closed = descriptors(&[
        SidebarMenuItem::new("branch", "Branch").expanded(false)
            .child(SidebarMenuItem::new("leaf", "Leaf")),
        SidebarMenuItem::new("current", "Current").selected(true),
    ]);
    assert_eq!(repair_target(&open[1], &closed), Some(0));
    let removed = descriptors(&[SidebarMenuItem::new("current", "Current").selected(true)]);
    assert_eq!(repair_target(&open[1], &removed), Some(0));
}
#[test]
#[should_panic(expected = "IDs must be unique")]
fn duplicate_ids_are_rejected_even_when_hidden() {
    validate_items(&[
        SidebarMenuItem::new("branch", "Branch").expanded(false).child(SidebarMenuItem::new("same", "Hidden")),
        SidebarMenuItem::new("same", "Visible"),
    ], &mut HashSet::new());
}
#[test]
#[should_panic(expected = "no controlled expanded value")]
fn children_require_explicit_expansion_state() {
    validate_items(&[SidebarMenuItem::new("branch", "Branch").child(SidebarMenuItem::new("leaf", "Leaf"))], &mut HashSet::new());
}

struct Fixture {
    open: bool,
    accept: bool,
    hover_enabled: bool,
    dynamic_suffix: bool,
    dynamic_icon: bool,
    icon_facts: Rc<RefCell<Vec<SidebarMenuRowFacts>>>,
    navigation_link: bool,
    tooltip_enabled: bool,
    outside_focus: FocusHandle,
    tab_actions: usize,
    tooltip_open: HashSet<ElementId>,
    overlay_suffix: bool,
    list_gap: Pixels,
    branch_list_gap: Pixels,
    reverse: bool,
    remove_leaf: bool,
    navigation: SidebarMenuNavigation,
    display: SidebarMenuDisplay,
    transition: PanelTransition,
    exit_transition: PanelTransition,
    current: &'static str,
    events: Vec<&'static str>,
    seen: Rc<RefCell<Vec<SidebarMenuRowFacts>>>,
    lists: Rc<RefCell<Vec<SidebarMenuListPresentation>>>,
}
impl Fixture {
    fn new(cx: &mut App) -> Self {
        Self { outside_focus: cx.focus_handle(), tab_actions: 0, open: true, accept: true, hover_enabled: true, dynamic_suffix: false, dynamic_icon: false, icon_facts: Rc::new(RefCell::new(Vec::new())), navigation_link: false, tooltip_enabled: false, tooltip_open: HashSet::new(), overlay_suffix: false, list_gap: px(0.), branch_list_gap: px(0.), reverse: false, remove_leaf: false,
            navigation: SidebarMenuNavigation::Roving, display: SidebarMenuDisplay::Full, transition: PanelTransition::Instant, exit_transition: PanelTransition::Instant, current: "leaf-a", events: Vec::new(),
            seen: Rc::new(RefCell::new(Vec::new())), lists: Rc::new(RefCell::new(Vec::new())) }
    }
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.seen.borrow_mut().clear();
        self.icon_facts.borrow_mut().clear();
        let mut suffix = Button::new("row-action").child("Action").on_click(cx.listener(|this, _, _, cx| {
            this.events.push("suffix"); cx.notify();
        }));
        suffix.control.element = suffix.control.element.debug_selector(|| "row-action".into());
        let mut branch = SidebarMenuItem::new("branch", "Branch").expanded(self.open).suffix(suffix)
            .on_click(cx.listener(|this, _, _, cx| {
                this.events.push("branch");
                if this.accept { this.open = !this.open; }
                cx.notify();
            }));
        if self.dynamic_icon {
            let seen = self.icon_facts.clone();
            branch = branch.icon_with(move |facts, _, _| {
                seen.borrow_mut().push(facts.clone());
                div().id("dynamic-leading-icon").size(px(16.)).into_any_element()
            });
        }
        if self.navigation_link { branch = branch.navigation_link(); }
        if self.dynamic_suffix {
            branch = branch.suffix_spacing(SidebarMenuSuffixSpacing { resting: px(36.), revealed: px(92.) });
            let conditional = self.overlay_suffix;
            let activate = cx.listener(|this, _, _, cx| { this.events.push("dynamic-suffix"); cx.notify(); });
            branch = branch.suffix_with(move |facts, _, _| {
                let mut action = Button::new("dynamic-row-action").child(if conditional { "E" } else { "Dynamic action" }).on_click(activate);
                if conditional { action = action.w(px(24.)).h(px(24.)); }
                action.control.element = action.control.element.debug_selector(|| "dynamic-row-action".into());
                let mut content = div().flex().items_center();
                if !conditional || facts.hovered || facts.focus_within {
                    content = content.child(div().id("dynamic-action-visibility").opacity(if facts.hovered || facts.focus_within { 1. } else { 0. }).child(action));
                }
                content.child(div().id("dynamic-badge").child("12")).into_any_element()
            });
        }
        for id in if self.reverse { ["leaf-b", "leaf-a"] } else { ["leaf-a", "leaf-b"] } {
            if self.remove_leaf && id == "leaf-a" { continue; }
            branch = branch.child(SidebarMenuItem::new(id, id).selected(self.current == id)
                .on_click(cx.listener(move |this, _, _, cx| { this.events.push(id); if this.accept { this.current = id; } cx.notify(); })));
        }
        branch = branch.child(SidebarMenuItem::new("disabled", "Disabled").disabled(true)
            .on_click(cx.listener(|this, _, _, _| this.events.push("disabled"))));
        let seen = self.seen.clone();
        let lists = self.lists.clone();
        let mut menu = SidebarMenu::new("native-sidebar-menu")
            .accessibility_label("Workspace navigation")
            .navigation(self.navigation)
            .hover_enabled(self.hover_enabled)
            .list_style(StyleRefinement::default().gap(self.list_gap))
            .branch_list_style(StyleRefinement::default().gap(self.branch_list_gap))
            .display(self.display)
            .branch_transition(self.transition)
            .branch_exit_transition(self.exit_transition)
            .w(px(240.))
            .item(branch)
            .item(SidebarMenuItem::new("after", "After").selected(self.current == "after")
                .on_click(cx.listener(|this, _, _, cx| { this.events.push("after"); if this.accept { this.current = "after"; } cx.notify(); })))
            .row_presentation(move |facts, mut button, _, _| {
                if facts.visible { seen.borrow_mut().push(facts.clone()); }
                let id = facts.id.to_string();
                button.control.element = button.control.element.debug_selector(move || id.clone());
                button.h(px(32.)).w_full()
            });
        if self.overlay_suffix {
            menu = menu.row_layout(|_, primary, suffix| {
                let mut strip = div().relative().w_full().child(primary);
                if let Some(suffix) = suffix {
                    strip = strip.child(div().absolute().top_0().right_0().bottom_0().child(suffix));
                }
                strip.into_any_element()
            });
        }
        menu = menu.presentation(SidebarMenuPresentation::new()
            .decorative_active_row(|facts| {
                if facts.focus_visible { return facts.focused_id.clone(); }
                let pointer = facts.pointer_position?;
                facts.rows.iter().find(|row| row.enabled && row.bounds.is_some_and(|bounds| bounds.contains(&pointer)))
                    .map(|row| row.id.clone())
            })
            .behind(move |facts, _, _| {
            lists.borrow_mut().push(facts.clone());
            div().into_any_element()
        }));
        if self.tooltip_enabled {
            let opened = self.tooltip_open.clone();
            let view = cx.entity().downgrade();
            menu = menu.row_tooltip(move |facts, owner, primary| {
                let id = facts.id.clone(); let view = view.clone();
                crate::tooltip::Tooltip::new(owner.accessibility_id.clone(), opened.contains(&id))
                    .focused_passive_trigger(div().id((facts.id.clone(), "tooltip-anchor")).child(primary), &owner.focus, owner.accessibility_id.clone())
                    .actions(&owner.actions).description(facts.label.clone()).content(div().child(facts.label.clone())).open_delay(std::time::Duration::ZERO)
                    .disabled(facts.disabled)
                    .on_open_change(move |open, _, _, cx| {
                        if let Some(view) = view.upgrade() { view.update(cx, |view, cx| {
                            if open { view.tooltip_open.insert(id.clone()); } else { view.tooltip_open.remove(&id); }
                            cx.notify();
                        }); }
                    }).into_any_element()
            });
        }
        div().tab_group().key_context("SidebarMenuTooltipFixture")
            .on_action(cx.listener(|this, _: &Next, window, cx| {
                this.tab_actions += 1;
                window.focus_next(cx);
            }))
            .child(menu)
            .child(Button::new("outside").track_focus(&self.outside_focus).h(px(32.)).child("Outside").on_click(|_, _, _| {}))
    }
}
fn focused(view: &gpui::Entity<Fixture>, cx: &VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.seen.borrow().iter().find(|facts| facts.focused).map(|facts| facts.id.to_string()))
}
fn mount(cx: &mut TestAppContext) -> (gpui::Entity<Fixture>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Fixture::new(cx));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (view, cx)
}
#[gpui::test]
fn arrows_cross_visible_nested_rows_skip_disabled_and_do_not_activate(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    click(cx, "branch");
    // The click is a controlled activation. Re-open to isolate focus movement.
    view.update(cx, |view, cx| { view.open = true; view.events.clear(); cx.notify(); });
    draw(cx);
    key(cx, "right");
    assert_eq!(focused(&view, cx).as_deref(), Some("leaf-a"));
    key(cx, "down");
    assert_eq!(focused(&view, cx).as_deref(), Some("leaf-b"));
    key(cx, "right");
    assert_eq!(focused(&view, cx).as_deref(), Some("after"));
    key(cx, "down");
    assert_eq!(focused(&view, cx).as_deref(), Some("branch"));
    key(cx, "end");
    assert_eq!(focused(&view, cx).as_deref(), Some("after"));
    key(cx, "home");
    assert_eq!(focused(&view, cx).as_deref(), Some("branch"));
    assert!(view.read_with(cx, |view, _| view.events.is_empty()));
    assert!(view.read_with(cx, |view, _| view.open));
}
#[gpui::test]
fn reordering_preserves_identity_and_closing_hidden_focus_repairs_to_parent(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    click(cx, "leaf-a");
    view.update(cx, |view, cx| { view.reverse = true; cx.notify(); });
    draw(cx);
    assert_eq!(focused(&view, cx).as_deref(), Some("leaf-a"));
    key(cx, "left");
    assert_eq!(focused(&view, cx).as_deref(), Some("leaf-b"));
    view.update(cx, |view, cx| { view.open = false; cx.notify(); });
    draw(cx);
    assert_eq!(focused(&view, cx).as_deref(), Some("branch"));
    assert!(cx.debug_bounds("leaf-b").is_none());
}
#[gpui::test]
fn rejected_selection_and_expansion_stay_caller_owned(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| { view.accept = false; cx.notify(); });
    draw(cx);
    click(cx, "after");
    assert_eq!(view.read_with(cx, |view, _| view.current), "leaf-a");
    click(cx, "branch");
    assert!(view.read_with(cx, |view, _| view.open));
    key(cx, "space");
    assert!(view.read_with(cx, |view, _| view.open));
    assert_eq!(view.read_with(cx, |view, _| view.events.clone()), ["after", "branch", "branch"]);
}
#[gpui::test]
fn native_presentation_measures_only_row_strips_and_omits_collapsed_rows(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    let snapshot = view.read_with(cx, |view, _| view.lists.borrow().last().cloned().unwrap());
    assert_eq!(snapshot.rows.len(), 5);
    assert!(snapshot.rows.iter().all(|row| row.bounds.is_some_and(|bounds| bounds.size.height == px(32.))));
    assert!(snapshot.rows.iter().any(|row| row.id == ElementId::from("leaf-a") && row.depth == 1 && row.selected));
    view.update(cx, |view, cx| { view.open = false; cx.notify(); });
    draw(cx);
    let snapshot = view.read_with(cx, |view, _| view.lists.borrow().last().cloned().unwrap());
    assert_eq!(snapshot.rows.len(), 2);
    assert!(snapshot.rows.iter().all(|row| row.depth == 0));
}
#[gpui::test]
fn accessibility_exposes_current_links_and_controlled_expansion_not_menu_roles(cx: &mut TestAppContext) {
    let (_, cx) = mount(cx);
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        let branch = nodes.values().find(|node| node["aria"]["label"] == "Branch").expect("branch AX");
        assert_eq!(branch["aria"]["role"], "Button");
        assert_eq!(branch["aria"]["expanded"], true);
        let leaf = nodes.values().find(|node| node["aria"]["label"] == "leaf-a").expect("leaf AX");
        assert_eq!(leaf["aria"]["role"], "Link");
        assert_eq!(leaf["aria"]["current"], "Page");
        assert!(!nodes.values().any(|node| matches!(node["aria"]["role"].as_str(), Some("Menu" | "MenuItem" | "ListBox" | "ListBoxOption"))));
    });
}

#[gpui::test]
fn icon_display_omits_labels_actions_and_children_but_preserves_root_names(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    click(cx, "leaf-a");
    view.update(cx, |view, cx| { view.display = SidebarMenuDisplay::Icons; cx.notify(); });
    draw(cx);
    assert_eq!(focused(&view, cx).as_deref(), Some("branch"));
    assert!(cx.debug_bounds("leaf-a").is_none());
    assert!(cx.debug_bounds("row-action").is_none());
    let rows = view.read_with(cx, |view, _| view.seen.borrow().clone());
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.display == SidebarMenuDisplay::Icons));
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let nodes = tree["nodes"].as_object().unwrap();
        let branch = nodes.values().find(|node| node["aria"]["label"] == "Branch").expect("icon keeps its navigation name");
        assert_eq!(branch["aria"]["role"], "Button");
        assert_eq!(branch["aria"]["expanded"], false);
        assert!(!nodes.values().any(|node| node["aria"]["label"] == "leaf-a"));
        assert!(!nodes.values().any(|node| node["aria"]["label"] == "Action"));
    });
}

#[gpui::test]
fn tab_mode_and_secondary_actions_do_not_enter_roving_navigation(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| { view.navigation = SidebarMenuNavigation::Tab; cx.notify(); });
    draw(cx);
    click(cx, "leaf-a");
    key(cx, "down");
    assert_eq!(focused(&view, cx).as_deref(), Some("leaf-a"));
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    assert_eq!(focused(&view, cx).as_deref(), Some("leaf-b"));
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    assert_eq!(focused(&view, cx).as_deref(), Some("after"));
    view.update(cx, |view, cx| { view.navigation = SidebarMenuNavigation::Roving; view.events.clear(); cx.notify(); });
    draw(cx);
    click(cx, "row-action");
    key(cx, "right");
    assert!(focused(&view, cx).is_none());
    assert_eq!(view.read_with(cx, |view, _| view.events.clone()), ["suffix"]);
}


#[gpui::test]
fn closing_branch_retains_only_inert_drawing_and_excludes_hidden_rows_immediately(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| { view.transition = PanelTransition::Timed(std::time::Duration::from_secs(1)); view.exit_transition = view.transition; cx.notify(); });
    draw(cx);
    let leaf_position = cx.debug_bounds("leaf-a").expect("open leaf position").center();
    click(cx, "leaf-a");
    view.update(cx, |view, cx| { view.open = false; view.events.clear(); cx.notify(); });
    draw(cx);
    assert_eq!(focused(&view, cx).as_deref(), Some("branch"));
    let snapshot = view.read_with(cx, |view, _| view.lists.borrow().last().cloned().unwrap());
    assert_eq!(snapshot.rows.len(), 2, "closing rows leave navigation and public list facts immediately");
    assert!(snapshot.bounds.size.height > px(64.), "the closing panel must retain drawing height rather than unmount immediately");
    key(cx, "down");
    assert_eq!(focused(&view, cx).as_deref(), Some("after"));
    cx.simulate_click(leaf_position, gpui::Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.events.is_empty()), "a closing leaf cannot activate");
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        assert!(!tree["nodes"].as_object().unwrap().values().any(|node| node["aria"]["label"] == "leaf-a"), "closing drawing must not remain in accessibility");
    });
}

#[gpui::test]
fn reduced_motion_closes_branch_without_retained_transition_height(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    view.update(cx, |view, cx| {
        view.transition = PanelTransition::Timed(std::time::Duration::from_secs(1)); view.exit_transition = view.transition;
        view.open = false; cx.notify();
    });
    draw(cx);
    assert!(cx.debug_bounds("leaf-a").is_none());
    let snapshot = view.read_with(cx, |view, _| view.lists.borrow().last().cloned().unwrap());
    assert_eq!(snapshot.rows.len(), 2);
    assert_eq!(snapshot.bounds.size.height, px(64.));
}

fn branch_fade() -> crate::PopupFade {
    crate::PopupFade {
        enter: gpui::Animation::new(std::time::Duration::from_millis(100)),
        exit: gpui::Animation::new(std::time::Duration::from_millis(100)),
        initial_opacity: 0.,
    }
}
#[test]
fn branch_fade_starts_at_zero_on_open_and_reverses_from_current_opacity() {
    let now = Instant::now();
    let fade = branch_fade();
    let mut branch = BranchOpacity::new(false);
    branch.update(false, Some(&fade), false, now);
    assert!(!branch.animating(now));
    branch.update(true, Some(&fade), false, now);
    assert_eq!(branch.sample(now, false), 0.);
    let halfway = now + std::time::Duration::from_millis(50);
    let current = branch.sample(halfway, false);
    assert!(current > 0. && current < 1.);
    branch.update(false, Some(&fade), false, halfway);
    assert_eq!(branch.sample(halfway, false), current, "closing must not jump to full opacity");
    let reverse = halfway + std::time::Duration::from_millis(25);
    let current = branch.sample(reverse, false);
    branch.update(true, Some(&fade), false, reverse);
    assert_eq!(branch.sample(reverse, false), current, "reopening preserves the current presentation");
    let end = reverse + std::time::Duration::from_millis(100);
    branch.update(true, Some(&fade), false, end);
    assert_eq!(branch.sample(end, false), 1.);
    assert!(!branch.animating(end));
}
#[test]
fn initially_open_branch_and_same_open_remeasurement_do_not_fade() {
    let now = Instant::now();
    let fade = branch_fade();
    let mut branch = BranchOpacity::new(true);
    branch.update(true, Some(&fade), false, now);
    assert_eq!(branch.sample(now, false), 1.);
    branch.update(true, Some(&fade), false, now + std::time::Duration::from_millis(30));
    assert!(!branch.animating(now));
    assert_eq!(branch.sample(now, false), 1.);
}
#[test]
fn reduced_motion_settles_branch_opacity_without_requesting_more_frames() {
    let now = Instant::now();
    let fade = branch_fade();
    let mut branch = BranchOpacity::new(false);
    branch.update(true, Some(&fade), false, now);
    assert!(branch.animating(now));
    let halfway = now + std::time::Duration::from_millis(50);
    branch.update(true, Some(&fade), true, halfway);
    assert_eq!(branch.sample(halfway, false), 1.);
    assert!(!branch.animating(halfway));
    branch.update(false, Some(&fade), true, halfway);
    assert_eq!(branch.sample(halfway, false), 0.);
    assert!(!branch.animating(halfway));
}


#[gpui::test]
fn branch_exit_height_can_animate_while_opening_stays_instant(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| {
        view.transition = PanelTransition::Instant;
        view.exit_transition = PanelTransition::CubicBezier(std::time::Duration::from_secs(1), [0., 0., 0.58, 1.]);
        view.open = false;
        cx.notify();
    });
    draw(cx);
    let closing = view.read_with(cx, |view, _| view.lists.borrow().last().cloned().unwrap());
    assert!(closing.bounds.size.height > px(64.), "the independent exit transition retains closing height");
    assert_eq!(closing.rows.len(), 2, "closing rows are immediately excluded from navigation");
    view.update(cx, |view, cx| { view.open = true; cx.notify(); });
    draw(cx);
    let open = view.read_with(cx, |view, _| view.lists.borrow().last().cloned().unwrap());
    assert_eq!(open.rows.len(), 5);
    assert_eq!(open.bounds.size.height, px(160.), "the configured instant entry must not inherit the exit tween");
}

fn latest_menu_snapshot(view: &gpui::Entity<Fixture>, cx: &VisualTestContext) -> SidebarMenuListPresentation {
    view.read_with(cx, |view, _| view.lists.borrow().last().cloned().expect("menu presentation snapshot"))
}

#[gpui::test]
fn disabled_hover_freezes_pointer_projection_across_row_remeasurement(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    let pointer = cx.debug_bounds("leaf-a").expect("initial leaf bounds").center();
    cx.simulate_mouse_move(pointer, None, gpui::Modifiers::default());
    draw(cx);
    assert_eq!(latest_menu_snapshot(&view, cx).decorative_active_id, Some("leaf-a".into()));
    view.update(cx, |view, cx| {
        view.hover_enabled = false;
        view.reverse = true;
        cx.notify();
    });
    draw(cx);
    draw(cx);
    let frozen = latest_menu_snapshot(&view, cx);
    assert!(frozen.rows.iter().any(|row| row.id == ElementId::from("leaf-b") && row.bounds.is_some_and(|bounds| bounds.contains(&pointer))),
        "remeasurement must place a different row beneath the frozen pointer");
    assert_eq!(frozen.decorative_active_id, Some("leaf-a".into()),
        "an anchored popup must freeze pointer projection even when rows reflow");
    let after = cx.debug_bounds("after").expect("last row bounds").center();
    cx.simulate_mouse_move(after, None, gpui::Modifiers::default());
    draw(cx);
    assert_eq!(latest_menu_snapshot(&view, cx).decorative_active_id, Some("leaf-a".into()),
        "mouse movement must remain frozen while the caller disables hover");
    view.update(cx, |view, cx| { view.hover_enabled = true; cx.notify(); });
    draw(cx);
    cx.simulate_mouse_move(after, None, gpui::Modifiers::default());
    draw(cx);
    assert_eq!(latest_menu_snapshot(&view, cx).decorative_active_id, Some("after".into()),
        "pointer projection resumes after the popup closes");
}

#[gpui::test]
fn disabled_pointer_hover_keeps_keyboard_focus_and_projection_live(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    click(cx, "leaf-a");
    view.update(cx, |view, cx| { view.hover_enabled = false; cx.notify(); });
    draw(cx);
    key(cx, "down");
    draw(cx);
    let snapshot = latest_menu_snapshot(&view, cx);
    assert!(snapshot.focus_visible);
    assert_eq!(snapshot.focused_id, Some("leaf-b".into()));
    assert_eq!(snapshot.decorative_active_id, Some("leaf-b".into()),
        "freezing pointer tracking must not freeze keyboard-owned projection");
    key(cx, "end");
    draw(cx);
    let snapshot = latest_menu_snapshot(&view, cx);
    assert_eq!(snapshot.focused_id, Some("after".into()));
    assert_eq!(snapshot.decorative_active_id, Some("after".into()));
}

#[gpui::test]
fn dynamic_suffix_uses_own_row_hover_and_excludes_expanded_children(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| { view.dynamic_suffix = true; cx.notify(); });
    draw(cx);
    let parent = cx.debug_bounds("branch").expect("parent row").center();
    cx.simulate_mouse_move(parent, None, gpui::Modifiers::default());
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.seen.borrow().iter().find(|row| row.id == ElementId::from("branch")).unwrap().hovered));
    let child = cx.debug_bounds("leaf-a").expect("expanded child row").center();
    cx.simulate_mouse_move(child, None, gpui::Modifiers::default());
    draw(cx);
    let rows = view.read_with(cx, |view, _| view.seen.borrow().clone());
    assert!(!rows.iter().find(|row| row.id == ElementId::from("branch")).unwrap().hovered,
        "hovering an expanded child must not reveal its parent's actions");
    assert!(rows.iter().find(|row| row.id == ElementId::from("leaf-a")).unwrap().hovered);
    assert!(cx.debug_bounds("dynamic-row-action").is_some(), "opacity-hidden actions preserve keyboard accessibility");
}

#[gpui::test]
fn dynamic_suffix_focus_stays_with_its_strip_and_does_not_enter_roving_scope(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| { view.dynamic_suffix = true; cx.notify(); });
    draw(cx);
    click(cx, "dynamic-row-action");
    let rows = view.read_with(cx, |view, _| view.seen.borrow().clone());
    let parent = rows.iter().find(|row| row.id == ElementId::from("branch")).unwrap();
    assert!(parent.focus_within, "secondary action focus must keep its own row revealed");
    assert!(!parent.focused, "the action is not the navigation button");
    key(cx, "right");
    assert!(focused(&view, cx).is_none(), "the suffix remains outside row arrow-key ownership");
    click(cx, "leaf-a");
    let rows = view.read_with(cx, |view, _| view.seen.borrow().clone());
    assert!(!rows.iter().find(|row| row.id == ElementId::from("branch")).unwrap().focus_within,
        "an expanded child's focus must not retain parent action reveal");
    assert!(rows.iter().find(|row| row.id == ElementId::from("leaf-a")).unwrap().focus_within);
}

#[gpui::test]
fn root_and_branch_gap_styles_reach_their_actual_lists_independently(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| {
        view.list_gap = px(8.);
        view.branch_list_gap = px(4.);
        cx.notify();
    });
    draw(cx);
    let branch = cx.debug_bounds("branch").expect("root branch bounds");
    let leaf_a = cx.debug_bounds("leaf-a").expect("first child bounds");
    let leaf_b = cx.debug_bounds("leaf-b").expect("second child bounds");
    let disabled = cx.debug_bounds("disabled").expect("last child bounds");
    let after = cx.debug_bounds("after").expect("next root bounds");
    assert_eq!(leaf_a.origin.y, branch.bottom(), "root gap must not leak between a branch trigger and its panel");
    assert_eq!(leaf_b.origin.y - leaf_a.bottom(), px(4.), "nested list receives its own gap");
    assert_eq!(disabled.origin.y - leaf_b.bottom(), px(4.));
    assert_eq!(after.origin.y - disabled.bottom(), px(8.), "root list gap follows the complete branch item");
}

#[gpui::test]
fn overlay_suffix_preserves_full_primary_hit_area_and_row_geometry(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| {
        view.dynamic_suffix = true;
        view.overlay_suffix = true;
        cx.notify();
    });
    draw(cx);
    cx.run_until_parked();
    draw(cx);
    let child = cx.debug_bounds("leaf-a").expect("expanded child row").center();
    cx.simulate_mouse_move(child, None, gpui::Modifiers::default());
    draw(cx);
    cx.run_until_parked();
    draw(cx);
    let before = cx.debug_bounds("branch").expect("primary row before hover");
    let initial = view.read_with(cx, |view, _| view.seen.borrow().iter().find(|row| row.id == ElementId::from("branch")).unwrap().clone());
    assert_eq!(initial.suffix_inset, Some(px(36.)), "initial row facts: {initial:?}");
    let before_row = view.read_with(cx, |view, _| {
        view.lists.borrow().last().unwrap().rows.iter()
            .find(|row| row.id == ElementId::from("branch")).unwrap().bounds.unwrap()
    });
    cx.simulate_mouse_move(before.center(), None, gpui::Modifiers::default());
    draw(cx);
    cx.run_until_parked();
    draw(cx);
    let after = cx.debug_bounds("branch").expect("primary row after hover");
    assert_eq!(view.read_with(cx, |view, _| view.seen.borrow().iter().find(|row| row.id == ElementId::from("branch")).unwrap().suffix_inset), Some(px(92.)));
    let after_row = view.read_with(cx, |view, _| {
        view.lists.borrow().last().unwrap().rows.iter()
            .find(|row| row.id == ElementId::from("branch")).unwrap().bounds.unwrap()
    });
    assert_eq!(before, after, "revealing independent actions cannot reduce primary hit bounds");
    assert_eq!(before_row, after_row, "background geometry remains stable on reveal");
    assert_eq!(after.size.width, px(240.));
    assert_eq!(after_row, after, "background covers the whole row, including actions");
    click(cx, "dynamic-row-action");
    assert_eq!(view.read_with(cx, |view, _| view.events.clone()), ["dynamic-suffix"], "secondary activation must not activate the primary row");
    assert!(view.read_with(cx, |view, _| view.open));
    let facts = view.read_with(cx, |view, _| view.seen.borrow().clone());
    assert!(facts.iter().find(|row| row.id == ElementId::from("branch")).unwrap().focus_within);
}

#[gpui::test]
fn registered_row_tooltip_preserves_navigation_focus_and_closes_after_real_activation(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys([gpui::KeyBinding::new("tab", Next, Some("SidebarMenuTooltipFixture"))]));
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| { view.tooltip_enabled = true; view.display = SidebarMenuDisplay::Icons; cx.notify(); });
    draw(cx);
    cx.update(|window, cx| view.read(cx).outside_focus.clone().focus(window, cx));
    draw(cx);
    cx.update(|window, cx| assert!(view.read(cx).outside_focus.is_focused(window), "The external control must own focus before Tab enters the Sidebar"));
    key(cx, "tab");
    assert_eq!(view.read_with(cx, |view, _| view.tab_actions), 1, "Tab must dispatch through the focused fixture context");
    assert_eq!(focused(&view, cx).as_deref(), Some("branch"));
    assert!(view.read_with(cx, |view, _| view.tooltip_open.contains(&ElementId::from("branch"))));
    key(cx, "space");
    assert_eq!(view.read_with(cx, |view, _| view.events.clone()), ["branch"]);
    assert!(view.read_with(cx, |view, _| view.tooltip_open.is_empty()), "Activation is delivered to the registered Tooltip owner after the real row callback");
    assert_eq!(focused(&view, cx).as_deref(), Some("branch"));
}

#[gpui::test]
fn root_navigation_link_exposes_link_role_and_uses_enter_without_space_activation(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    view.update(cx, |view, cx| { view.navigation_link = true; cx.notify(); });
    draw(cx);
    click(cx, "branch");
    view.update(cx, |view, cx| { view.open = true; view.events.clear(); cx.notify(); });
    draw(cx);
    key(cx, "space");
    assert!(view.read_with(cx, |view, _| view.events.is_empty()), "Space must not activate a navigation link");
    key(cx, "enter");
    assert_eq!(view.read_with(cx, |view, _| view.events.clone()), ["branch"]);
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let node = tree["nodes"].as_object().unwrap().values().find(|node| node["aria"]["label"] == "Branch").expect("navigation link");
        assert_eq!(node["aria"]["role"], "Link");
    });
}

#[gpui::test]
fn dynamic_icon_receives_own_row_state_without_inheriting_child_hover(cx: &mut TestAppContext) {
    let (view, cx) = mount(cx);
    assert!(view.read_with(cx, |view, _| view.seen.borrow().iter().all(|facts| !facts.has_icon)), "Rows without leading content must report no configured icon");
    view.update(cx, |view, cx| { view.dynamic_icon = true; cx.notify(); });
    draw(cx);
    let branch = cx.debug_bounds("branch").expect("Root row bounds").center();
    cx.simulate_mouse_move(branch, None, gpui::Modifiers::default());
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.icon_facts.borrow().last().cloned().expect("Leading icon slot facts"));
    assert_eq!(facts.id, ElementId::from("branch"));
    assert!(facts.has_icon, "The renderer-backed icon is an explicit row fact");
    assert!(facts.hovered);
    assert!(!facts.selected);
    assert_eq!(facts.expanded, Some(true));
    let child = cx.debug_bounds("leaf-a").expect("Child row bounds").center();
    cx.simulate_mouse_move(child, None, gpui::Modifiers::default());
    draw(cx);
    let facts = view.read_with(cx, |view, _| view.icon_facts.borrow().last().cloned().unwrap());
    assert!(!facts.hovered, "A child row must not recolor its parent's leading icon");
    click(cx, "branch");
    let facts = view.read_with(cx, |view, _| view.icon_facts.borrow().last().cloned().unwrap());
    assert!(facts.focused, "Icon rendering receives the actual input owner's focus");
    assert_eq!(facts.expanded, Some(false));
}
