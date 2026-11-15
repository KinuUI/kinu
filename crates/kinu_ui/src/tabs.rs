use crate::{
    Button, DisabledFocus, PanelRetention, Pressable, SelectionHandler, choice_entries,
    choice_navigation_control, choice_neighbor, collapsible::PanelElement,
};
use gpui::{
    AnyElement, App, Bounds, Div, Edges, Element, ElementId, FocusHandle, GlobalElementId,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, Orientation, ParentElement,
    Pixels, RenderOnce, Role, ScrollHandle, ScrollStrategy, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, prelude::FluentBuilder,
};
use std::{collections::HashMap, rc::Rc};

/// Whether arrow navigation also requests selection, or waits for Enter/Space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabActivation {
    Manual,
    Automatic,
}

/// A tab trigger and its corresponding application-styled panel.
/// IDs and values must be unique within their Tabs root.
pub struct TabItem<T> {
    id: ElementId,
    value: T,
    trigger: Pressable,
    panel: Div,
    linked_panel: Option<SharedString>,
    retention: PanelRetention,
}

impl<T> TabItem<T> {
    /// Composes the supplied presentation and activation handler with tab-owned
    /// semantics, focus traversal and selection behavior.
    pub fn new(id: impl Into<ElementId>, value: T, trigger: Button, panel: Div) -> Self {
        Self {
            id: id.into(),
            value,
            trigger: trigger.control,
            panel,
            linked_panel: None,
            retention: PanelRetention::Unmount,
        }
    }

    /// Links a tab to an existing collection instead of mounting another panel.
    pub fn linked(
        id: impl Into<ElementId>,
        value: T,
        trigger: Button,
        panel: impl Into<SharedString>,
    ) -> Self {
        let mut item = Self::new(id, value, trigger, div());
        item.linked_panel = Some(panel.into());
        item
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.trigger = self.trigger.disabled(disabled);
        self
    }

    pub fn retention(mut self, retention: PanelRetention) -> Self {
        self.retention = retention;
        self
    }
}

/// Controlled tabs with one Tab stop in the list and a linked active panel.
///
/// Horizontal lists use Left/Right; vertical lists use Up/Down. Navigation wraps,
/// skips disabled tabs and supports Home/End. Manual activation is the default.
/// The caller persists selection from `on_change`; rejecting it leaves the
/// selected panel unchanged. Inactive retained panels preserve keyed state but
/// take no layout space, input or accessibility nodes. Appearance is caller-owned.
#[derive(IntoElement)]
pub struct Tabs<T: Clone + Eq + 'static> {
    id: ElementId,
    element: Div,
    list: Div,
    selected: Option<T>,
    items: Vec<TabItem<T>>,
    disabled: bool,
    orientation: Orientation,
    activation: TabActivation,
    label: Option<SharedString>,
    change: Option<SelectionHandler<T>>,
    scroll_padding: Edges<Pixels>,
}

impl<T: Clone + Eq + 'static> Tabs<T> {
    pub fn new(id: impl Into<ElementId>, selected: Option<T>) -> Self {
        Self {
            id: id.into(),
            element: div(),
            list: div(),
            selected,
            items: Vec::new(),
            disabled: false,
            orientation: Orientation::Horizontal,
            activation: TabActivation::Manual,
            label: None,
            change: None,
            scroll_padding: Edges::all(gpui::px(0.)),
        }
    }

    /// Supplies list presentation; Tabs inserts the triggers and list semantics.
    pub fn list(mut self, list: Div) -> Self {
        self.list = list;
        self
    }

    /// Reserves viewport-edge space when keyboard focus reveals a tab.
    /// This does not change layout or pointer scrolling.
    pub fn scroll_padding(mut self, padding: Edges<Pixels>) -> Self {
        self.scroll_padding = padding;
        self
    }

    pub fn item(mut self, item: TabItem<T>) -> Self {
        assert!(
            !self.items.iter().any(|other| other.value == item.value),
            "Tabs {}: duplicate item value",
            self.id
        );
        assert!(
            !self.items.iter().any(|other| other.id == item.id),
            "Tabs {}: duplicate item id {}",
            self.id,
            item.id
        );
        assert!(
            !self
                .items
                .iter()
                .any(|other| other.trigger.id == item.trigger.id),
            "Tabs {}: duplicate trigger id {}",
            self.id,
            item.trigger.id
        );
        self.items.push(item);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }
    pub fn activation(mut self, activation: TabActivation) -> Self {
        self.activation = activation;
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn on_change(mut self, change: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}

impl<T: Clone + Eq + 'static> Styled for Tabs<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl<T: Clone + Eq + 'static> RenderOnce for Tabs<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.disabled |= crate::fieldset::controls_disabled(window);
        let (identity, entries) = choice_entries(
            self.id.clone(),
            self.items.iter().map(|item| {
                (
                    item.id.clone(),
                    item.value.clone(),
                    self.disabled || item.trigger.disabled,
                )
            }),
            window,
            cx,
        );
        let entries = crate::with_choice_focus(
            &entries,
            self.items.iter().map(|item| item.trigger.focus.clone()),
        );
        let panels = window.use_keyed_state((self.id.clone(), "tab-panels"), cx, |_, _| {
            HashMap::<ElementId, FocusHandle>::new()
        });
        let panel_focus = panels.update(cx, |handles, cx| {
            handles.retain(|id, _| self.items.iter().any(|item| &item.id == id));
            self.items
                .iter()
                .map(|item| {
                    handles
                        .entry(item.id.clone())
                        .or_insert_with(|| cx.focus_handle())
                        .clone()
                })
                .collect::<Vec<_>>()
        });
        let selected_entry = entries
            .iter()
            .position(|item| !item.disabled && self.selected.as_ref() == Some(&item.value));
        let focused_entry = entries
            .iter()
            .position(|item| !item.disabled && item.focus.is_focused(window));
        let reveal = window.use_keyed_state((self.id.clone(), "tab-scroll-reveal"), cx, |_, _| {
            (ScrollHandle::new(), None::<FocusHandle>)
        });
        let (scroll_handle, reveal_focus) = reveal.update(cx, |(handle, previous), _| {
            let focused = focused_entry.map(|index| entries[index].focus.clone());
            let changed = *previous != focused;
            *previous = focused.clone();
            (handle.clone(), if changed { focused } else { None })
        });
        let tab_entry = focused_entry
            .or(selected_entry)
            .or_else(|| entries.iter().position(|item| !item.disabled));
        // Controlled selection can change while focus is inside the old panel.
        if panel_focus.iter().enumerate().any(|(i, focus)| {
            self.selected.as_ref() != Some(&entries[i].value) && focus.contains_focused(window, cx)
        }) {
            if let Some(index) = tab_entry {
                entries[index].focus.focus(window, cx);
            }
        }
        let total = entries.len();
        let mut triggers = Vec::new();
        let mut contents = Vec::new();
        for (index, item) in self.items.into_iter().enumerate() {
            let selected = self.selected.as_ref() == Some(&item.value);
            let panel_id = item
                .linked_panel
                .as_ref()
                .map(|id| id.to_string())
                .unwrap_or_else(|| {
                    format!(
                        "kinu-tabs-{identity:?}-{:?}-panel",
                        ElementId::from(&panel_focus[index])
                    )
                });
            let trigger_id = format!(
                "kinu-tabs-{identity:?}-{:?}-trigger",
                ElementId::from(&panel_focus[index])
            );
            let value = item.value;
            let change = self.change.clone();
            let mut trigger = item.trigger;
            let application_activation = trigger.activation.take();
            trigger = trigger
                .disabled(entries[index].disabled)
                .track_focus(&entries[index].focus)
                .tab_stop(tab_entry == Some(index))
                .on_click(move |event, window, cx| {
                    if let Some(activate) = &application_activation {
                        activate(event, window, cx);
                    }
                    if !selected && !window.default_prevented() {
                        if let Some(change) = &change {
                            change(&value, window, cx);
                        }
                    }
                });
            let navigation_entries = entries.clone();
            let change = self.change.clone();
            let current = self.selected.clone();
            let orientation = self.orientation;
            let activation = self.activation;
            trigger.element = trigger
                .element
                .role(Role::Tab)
                .accessibility_id(trigger_id.clone())
                .aria_selected(selected)
                .aria_controls(panel_id.clone())
                .aria_position_in_set(index + 1)
                .aria_size_of_set(total);
            trigger = choice_navigation_control(
                trigger,
                orientation,
                window,
                cx,
                move |direction, window, cx| {
                    if let Some(next) = choice_neighbor(&navigation_entries, index, direction) {
                        let entry = &navigation_entries[next];
                        entry.focus.focus(window, cx);
                        window.refresh();
                        if activation == TabActivation::Automatic
                            && current.as_ref() != Some(&entry.value)
                        {
                            if let Some(change) = &change {
                                change(&entry.value, window, cx);
                            }
                        }
                    }
                },
            );
            triggers.push(TabScrollReveal {
                element: trigger
                    .render(DisabledFocus::RetainCurrent, window, cx)
                    .into_any_element(),
                handle: scroll_handle.clone(),
                reveal: reveal_focus.as_ref() == Some(&entries[index].focus),
            });
            if item.linked_panel.is_none()
                && (selected || item.retention == PanelRetention::KeepMounted)
            {
                let content = item
                    .panel
                    .id((item.id.clone(), "panel"))
                    .role(Role::TabPanel)
                    .accessibility_id(panel_id)
                    .aria_labelled_by(trigger_id)
                    .track_focus(&panel_focus[index].clone().tab_index(0).tab_stop(true));
                let content = content.when(!selected, |content| content.hidden());
                contents.push(PanelElement {
                    element: content.into_any_element(),
                    open: selected,
                });
            }
        }
        let list = self
            .list
            .id("list")
            .track_scroll(&scroll_handle)
            .scroll_padding(self.scroll_padding)
            .role(Role::TabList)
            .aria_orientation(self.orientation)
            .when_some(self.label, |list, label| list.aria_label(label))
            .children(triggers);
        self.element.id(self.id).child(list).children(contents)
    }
}

/// Queues current-frame descendant geometry before the native viewport prepaints.
/// It forwards the same layout and element without adding a layout or AX node.
struct TabScrollReveal {
    element: AnyElement,
    handle: ScrollHandle,
    reveal: bool,
}
impl IntoElement for TabScrollReveal {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for TabScrollReveal {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let layout = self.element.request_layout(window, cx);
        if self.reveal {
            self.handle
                .scroll_to_layout(layout, ScrollStrategy::Nearest);
        }
        (layout, ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.element.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.element.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render, TestAppContext, px,
    };

    struct Harness {
        selected: Option<u8>,
        activation: TabActivation,
        orientation: Orientation,
        reject: bool,
        disabled: bool,
        reorder: bool,
        changes: usize,
        panel_clicks: usize,
        after_clicks: usize,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut tabs = Tabs::new("tabs", self.selected)
                .activation(self.activation)
                .orientation(self.orientation)
                .disabled(self.disabled)
                .accessibility_label("Sections")
                .list(div().flex())
                .on_change(cx.listener(|this, value: &u8, _, cx| {
                    this.changes += 1;
                    if !this.reject {
                        this.selected = Some(*value);
                    }
                    cx.notify();
                }));
            for value in if self.reorder { [2, 1, 0] } else { [0, 1, 2] } {
                let mut trigger = Button::new(("trigger", value as usize))
                    .w(px(80.))
                    .h(px(32.))
                    .child(format!("Tab {value}"));
                trigger.control.element = trigger
                    .control
                    .element
                    .debug_selector(move || format!("tab-{value}"));
                tabs = tabs.item(
                    TabItem::new(
                        ("item", value as usize),
                        value,
                        trigger,
                        div()
                            .debug_selector(move || format!("panel-{value}"))
                            .child(
                                Button::new(("inside", value as usize))
                                    .w(px(80.))
                                    .h(px(32.))
                                    .child("Inside")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.panel_clicks += 1;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .retention(PanelRetention::KeepMounted)
                    .disabled(value == 1),
                );
            }
            div().id("root").tab_group().child(tabs).child(
                Button::new("after")
                    .w(px(80.))
                    .h(px(32.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.after_clicks += 1;
                        cx.notify();
                    })),
            )
        }
    }
    fn harness() -> Harness {
        Harness {
            selected: Some(0),
            activation: TabActivation::Manual,
            orientation: Orientation::Horizontal,
            reject: false,
            disabled: false,
            reorder: false,
            changes: 0,
            panel_clicks: 0,
            after_clicks: 0,
        }
    }
    fn draw(cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }
    fn key(cx: &mut gpui::VisualTestContext, key: &str) {
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
        draw(cx);
    }
    fn click(cx: &mut gpui::VisualTestContext, selector: &'static str) {
        let position = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_click(position, Modifiers::default());
        draw(cx);
    }

    fn assert_panel_hidden(cx: &mut gpui::VisualTestContext, selector: &'static str) {
        if let Some(bounds) = cx.debug_bounds(selector) {
            assert_eq!(
                bounds.size.height,
                px(0.),
                "Hidden panel takes layout space: {bounds:?}"
            );
        }
    }

    #[gpui::test]
    fn manual_arrows_skip_disabled_and_wait_for_activation(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness());
        draw(cx);
        click(cx, "tab-0");
        key(cx, "right");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).selected, Some(0));
            assert_eq!(view.read(cx).changes, 0);
        });
        assert!(cx.debug_bounds("panel-0").is_some());
        assert_panel_hidden(cx, "panel-2");
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(2)));
        assert_panel_hidden(cx, "panel-0");
        assert!(cx.debug_bounds("panel-2").is_some());
        key(cx, "right");
        key(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(0)));
        key(cx, "end");
        key(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(2)));
        key(cx, "home");
        key(cx, "enter");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).selected, Some(0));
            assert_eq!(view.read(cx).changes, 4);
        });
        click(cx, "tab-1");
        cx.update(|_, cx| assert_eq!(view.read(cx).changes, 4));
    }

    #[gpui::test]
    fn automatic_vertical_navigation_rejection_and_reordering(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Harness {
            activation: TabActivation::Automatic,
            orientation: Orientation::Vertical,
            ..harness()
        });
        draw(cx);
        click(cx, "tab-0");
        key(cx, "right");
        cx.update(|_, cx| assert_eq!(view.read(cx).changes, 0));
        key(cx, "down");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).selected, Some(2));
            view.update(cx, |this, cx| {
                this.reject = true;
                this.reorder = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        key(cx, "down");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).selected, Some(2));
            assert_eq!(view.read(cx).changes, 2);
        });
        assert!(cx.debug_bounds("panel-2").is_some());
        assert_panel_hidden(cx, "panel-0");
    }

    #[gpui::test]
    fn tab_leaves_list_and_hidden_panels_have_no_input(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness());
        draw(cx);
        click(cx, "tab-0");
        key(cx, "right");
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        // The visible panel root is the next Tab stop, then its content button.
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).panel_clicks, 1);
            assert_eq!(view.read(cx).changes, 0);
        });
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).after_clicks, 1));
        click(cx, "tab-2");
        assert_panel_hidden(cx, "panel-0");
        cx.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.disabled = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        key(cx, "left");
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).changes, 1));
    }
    #[derive(IntoElement)]
    struct PanelStateProbe {
        initializations: Rc<std::cell::Cell<usize>>,
    }
    impl RenderOnce for PanelStateProbe {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let state = window.use_keyed_state("panel-local-state", cx, |_, _| {
                self.initializations.set(self.initializations.get() + 1);
                0usize
            });
            div().child(format!("{}", state.read(cx)))
        }
    }
    struct RetentionHarness {
        selected: Option<u8>,
        retention: PanelRetention,
        initializations: Rc<std::cell::Cell<usize>>,
    }
    impl Render for RetentionHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Tabs::new("retention", self.selected)
                .item(
                    TabItem::new(
                        "first",
                        0u8,
                        Button::new("first-trigger").child("First"),
                        div().child(PanelStateProbe {
                            initializations: self.initializations.clone(),
                        }),
                    )
                    .retention(self.retention),
                )
                .item(TabItem::new(
                    "second",
                    1u8,
                    Button::new("second-trigger").child("Second"),
                    div().child("Second panel"),
                ))
        }
    }
    #[gpui::test]
    fn retained_panels_preserve_local_state_and_unmounted_panels_reset_it(cx: &mut TestAppContext) {
        for retention in [PanelRetention::KeepMounted, PanelRetention::Unmount] {
            let initializations = Rc::new(std::cell::Cell::new(0));
            let (view, cx) = cx.add_window_view({
                let initializations = initializations.clone();
                move |_, _| RetentionHarness {
                    selected: Some(0),
                    retention,
                    initializations,
                }
            });
            draw(cx);
            assert_eq!(initializations.get(), 1);
            for selected in [Some(1), None, Some(0)] {
                cx.update(|window, cx| {
                    view.update(cx, |this, cx| {
                        this.selected = selected;
                        cx.notify();
                    });
                    window.draw(cx).clear(cx);
                });
            }
            assert_eq!(
                initializations.get(),
                match retention {
                    PanelRetention::KeepMounted => 1,
                    PanelRetention::Unmount => 2,
                }
            );
        }
    }
    #[gpui::test]
    fn panel_flex_style_participates_in_root_layout(cx: &mut TestAppContext) {
        struct Layout;
        impl Render for Layout {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                Tabs::new("layout", Some(0u8))
                    .flex()
                    .w(px(400.))
                    .list(div().w(px(80.)).flex_none())
                    .item(TabItem::new(
                        "first",
                        0u8,
                        Button::new("first-trigger").child("First"),
                        div()
                            .debug_selector(|| "flex-panel".into())
                            .flex_1()
                            .min_w_0()
                            .h(px(30.)),
                    ))
            }
        }
        let (_, cx) = cx.add_window_view(|_, _| Layout);
        draw(cx);
        assert_eq!(cx.debug_bounds("flex-panel").unwrap().size.width, px(320.));
    }
    struct ScrollRevealHarness {
        orientation: Orientation,
        activation: TabActivation,
        selected: usize,
        focus: [FocusHandle; 6],
        bounds: [Rc<std::cell::Cell<Bounds<Pixels>>>; 6],
        viewport: Rc<std::cell::Cell<Bounds<Pixels>>>,
    }
    impl ScrollRevealHarness {
        fn new(orientation: Orientation, cx: &mut Context<Self>) -> Self {
            Self {
                orientation,
                activation: TabActivation::Manual,
                selected: 0,
                focus: std::array::from_fn(|_| cx.focus_handle()),
                bounds: std::array::from_fn(|_| Rc::new(std::cell::Cell::new(Bounds::default()))),
                viewport: Rc::new(std::cell::Cell::new(Bounds::default())),
            }
        }
    }
    impl Render for ScrollRevealHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let viewport = self.viewport.clone();
            let vertical = self.orientation == Orientation::Vertical;
            let mut list = div()
                .flex()
                .p(px(4.))
                .w(px(148.))
                .h(px(if vertical { 100. } else { 40. }))
                .when(vertical, |list| list.flex_col())
                .on_prepainted(move |bounds, _, _| viewport.set(bounds));
            list.style().overflow.x = Some(if vertical {
                gpui::Overflow::Hidden
            } else {
                gpui::Overflow::Scroll
            });
            list.style().overflow.y = Some(if vertical {
                gpui::Overflow::Scroll
            } else {
                gpui::Overflow::Hidden
            });
            let mut tabs = Tabs::new("scrolling-tabs", Some(self.selected))
                .orientation(self.orientation)
                .activation(self.activation)
                .scroll_padding(Edges::all(px(4.)))
                .list(list)
                .on_change(cx.listener(|this, value: &usize, _, cx| {
                    this.selected = *value;
                    cx.notify();
                }));
            for index in 0..6 {
                let measured = self.bounds[index].clone();
                let trigger = Button::new(("scrolling-trigger", index))
                    .track_focus(&self.focus[index])
                    .relative()
                    .flex_none()
                    .w(px(if vertical { 140. } else { 80. }))
                    .h(px(32.))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .on_prepainted(move |bounds, _, _| measured.set(bounds)),
                    )
                    .child(format!("Section {index}"));
                tabs = tabs.item(
                    TabItem::new(("scrolling-item", index), index, trigger, div())
                        .disabled(index == 2),
                );
            }
            div().p(px(20.)).child(tabs)
        }
    }

    #[gpui::test]
    fn keyboard_focus_reveals_horizontal_tabs_without_selecting_them(cx: &mut TestAppContext) {
        let (view, cx) =
            cx.add_window_view(|_, cx| ScrollRevealHarness::new(Orientation::Horizontal, cx));
        cx.update(|window, cx| {
            window.activate_window();
            let focus = view.read(cx).focus[0].clone();
            focus.focus(window, cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        cx.simulate_key_press("end");
        draw(cx);
        draw(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.focus[5].is_focused(window));
            let tab = view.bounds[5].get();
            let viewport = view.viewport.get();
            assert!(
                tab.left() >= viewport.left() + px(4.) && tab.right() <= viewport.right() - px(4.),
                "tab={tab:?}, viewport={viewport:?}"
            );
            assert_eq!(view.selected, 0);
        });
        cx.simulate_key_press("home");
        draw(cx);
        draw(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.focus[0].is_focused(window));
            let tab = view.bounds[0].get();
            let viewport = view.viewport.get();
            assert!(
                tab.left() >= viewport.left() + px(4.) && tab.right() <= viewport.right() - px(4.)
            );
        });
    }

    #[gpui::test]
    fn vertical_automatic_navigation_reveals_the_focused_and_selected_tab(cx: &mut TestAppContext) {
        let (view, cx) =
            cx.add_window_view(|_, cx| ScrollRevealHarness::new(Orientation::Vertical, cx));
        view.update(cx, |view, cx| {
            view.activation = TabActivation::Automatic;
            cx.notify();
        });
        cx.update(|window, cx| {
            window.activate_window();
            let focus = view.read(cx).focus[0].clone();
            focus.focus(window, cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        cx.simulate_key_press("end");
        draw(cx);
        draw(cx);
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.focus[5].is_focused(window));
            assert_eq!(view.selected, 5);
            let tab = view.bounds[5].get();
            let viewport = view.viewport.get();
            assert!(
                tab.top() >= viewport.top() + px(4.) && tab.bottom() <= viewport.bottom() - px(4.),
                "tab={tab:?}, viewport={viewport:?}"
            );
        });
        cx.simulate_key_press("home");
        draw(cx);
        draw(cx);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.selected, 0);
            let tab = view.bounds[0].get();
            let viewport = view.viewport.get();
            assert!(
                tab.top() >= viewport.top() + px(4.) && tab.bottom() <= viewport.bottom() - px(4.)
            );
        });
    }
}
