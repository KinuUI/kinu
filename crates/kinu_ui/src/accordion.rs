use crate::{Button, CollapsiblePanel, DisabledFocus, Pressable, collapsible::Disclosure};
use gpui::InteractiveElement;
use gpui::StatefulInteractiveElement;
use gpui::{
    App, Div, ElementId, IntoElement, ParentElement, RenderOnce, Role, StyleRefinement, Styled,
    Window, div,
};
use std::rc::Rc;

pub use crate::Selection as AccordionSelection;

pub struct AccordionItem<T> {
    id: ElementId,
    value: T,
    trigger: Pressable,
    panel: CollapsiblePanel,
    style: StyleRefinement,
}
impl<T> AccordionItem<T> {
    pub fn new(
        id: impl Into<ElementId>,
        value: T,
        trigger: Button,
        panel: CollapsiblePanel,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            trigger: trigger.control,
            panel,
            style: StyleRefinement::default(),
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.trigger = self.trigger.disabled(disabled);
        self
    }
}
impl<T> Styled for AccordionItem<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
type SelectionHandler<T> = Rc<dyn Fn(&AccordionSelection<T>, &mut Window, &mut App)>;

/// A controlled set of disclosure headings sharing single/multiple selection.
/// All enabled triggers and open panel controls participate in normal Tab order.
/// Accordion owns selection and heading semantics; internal disclosure mechanics
/// coordinate trigger focus, motion and panel retention.
#[derive(IntoElement)]
pub struct Accordion<T: Clone + Eq + 'static> {
    id: ElementId,
    element: Div,
    selected: AccordionSelection<T>,
    items: Vec<AccordionItem<T>>,
    disabled: bool,
    heading_level: usize,
    change: Option<SelectionHandler<T>>,
}
impl<T: Clone + Eq + 'static> Accordion<T> {
    pub fn new(id: impl Into<ElementId>, selected: AccordionSelection<T>) -> Self {
        if let AccordionSelection::Multiple(values) = &selected {
            assert!(
                values
                    .iter()
                    .enumerate()
                    .all(|(i, value)| !values[..i].contains(value)),
                "Accordion selection contains duplicate values"
            );
        }
        Self {
            id: id.into(),
            element: div(),
            selected,
            items: Vec::new(),
            disabled: false,
            heading_level: 3,
            change: None,
        }
    }
    pub fn item(mut self, item: AccordionItem<T>) -> Self {
        assert!(
            !self.items.iter().any(|other| other.value == item.value),
            "Accordion {}: duplicate item value",
            self.id
        );
        assert!(
            !self.items.iter().any(|other| other.id == item.id),
            "Accordion {}: duplicate item id {}",
            self.id,
            item.id
        );
        self.items.push(item);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Reports item border boxes after layout without discovering descendant controls.
    pub fn on_children_prepainted(
        mut self,
        listener: impl Fn(Vec<gpui::Bounds<gpui::Pixels>>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.element = self.element.on_children_prepainted(listener);
        self
    }

    pub fn heading_level(mut self, level: usize) -> Self {
        assert!(
            level > 0,
            "Accordion {}: heading level must be positive",
            self.id
        );
        self.heading_level = level;
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&AccordionSelection<T>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}
impl<T: Clone + Eq + 'static> Styled for Accordion<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl<T: Clone + Eq + 'static> RenderOnce for Accordion<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let children = window.with_element_namespace(self.id.clone(), |window| {
            self.items
                .into_iter()
                .map(|item| {
                    let open = self.selected.is_open(&item.value);
                    let next = self.selected.toggled(&item.value);
                    let change = self.change.clone();
                    let mut trigger = item.trigger;
                    trigger.element = trigger.element.role(Role::Button);
                    let mut disclosure = Disclosure::new(item.id, open, trigger, item.panel)
                        .heading_level(self.heading_level)
                        .disabled(self.disabled)
                        .on_open_change(move |_, window, cx| {
                            if let Some(change) = &change {
                                change(&next, window, cx);
                            }
                        });
                    *disclosure.style() = item.style;
                    disclosure.render(DisabledFocus::RetainCurrent, window, cx)
                })
                .collect::<Vec<_>>()
        });
        self.element
            .id(self.id)
            .role(Role::Group)
            .children(children)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PanelRetention;
    use gpui::{Context, InteractiveElement, Modifiers, Render, TestAppContext, px};

    struct Harness {
        selection: AccordionSelection<u8>,
        disabled: bool,
    }
    fn item(value: u8) -> AccordionItem<u8> {
        let mut trigger = Button::new(("trigger", value as usize))
            .h(px(32.))
            .w(px(200.))
            .child(format!("Item {value}"));
        trigger.control.element = trigger
            .control
            .element
            .debug_selector(move || format!("trigger-{value}"));
        AccordionItem::new(
            ("item", value as usize),
            value,
            trigger,
            CollapsiblePanel::new(PanelRetention::KeepMounted).child(
                div()
                    .id("content")
                    .debug_selector(move || format!("content-{value}"))
                    .h(px(24.))
                    .child("Content"),
            ),
        )
        .disabled(value == 2)
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Accordion::new("accordion", self.selection.clone())
                .disabled(self.disabled)
                .item(item(0))
                .item(item(1))
                .item(item(2))
                .on_change(
                    cx.listener(|this, selection: &AccordionSelection<u8>, _, cx| {
                        this.selection = selection.clone();
                        cx.notify();
                    }),
                )
        }
    }
    struct SiblingAccordions {
        selections: [AccordionSelection<u8>; 2],
    }

    impl Render for SiblingAccordions {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("siblings")
                .flex()
                .flex_col()
                .children((0..2).map(|index| {
                    let label = if index == 0 {
                        "First accordion"
                    } else {
                        "Second accordion"
                    };
                    let selector = if index == 0 {
                        "sibling-first"
                    } else {
                        "sibling-second"
                    };
                    let content = if index == 0 {
                        "sibling-first-content"
                    } else {
                        "sibling-second-content"
                    };
                    let mut trigger = Button::new("trigger")
                        .accessibility_label(label)
                        .w(px(200.))
                        .h(px(32.))
                        .child(label);
                    trigger.control.element = trigger
                        .control
                        .element
                        .debug_selector(move || selector.into());
                    Accordion::new(("accordion", index), self.selections[index].clone())
                        .item(AccordionItem::new(
                            "shared-item",
                            0,
                            trigger,
                            CollapsiblePanel::new(PanelRetention::KeepMounted).child(
                                div()
                                    .debug_selector(move || content.into())
                                    .h(px(24.))
                                    .child("Content"),
                            ),
                        ))
                        .on_change(cx.listener(
                            move |view, selection: &AccordionSelection<u8>, _, cx| {
                                view.selections[index] = selection.clone();
                                cx.notify();
                            },
                        ))
                }))
        }
    }

    #[gpui::test]
    fn sibling_roots_scope_shared_item_ids_for_focus_and_accessibility(cx: &mut TestAppContext) {
        #[derive(gpui::private::serde::Deserialize)]
        #[serde(crate = "gpui::private::serde")]
        struct Tree {
            nodes: std::collections::BTreeMap<String, Node>,
        }
        #[derive(gpui::private::serde::Deserialize)]
        #[serde(crate = "gpui::private::serde")]
        struct Node {
            accesskit_id: String,
            aria: Aria,
        }
        #[derive(gpui::private::serde::Deserialize)]
        #[serde(crate = "gpui::private::serde")]
        struct Aria {
            label: Option<String>,
            #[serde(default)]
            controls: Vec<String>,
            #[serde(default)]
            labelled_by: Vec<String>,
        }
        let (view, cx) = cx.add_window_view(|_, _| SiblingAccordions {
            selections: [
                AccordionSelection::Single(Some(0)),
                AccordionSelection::Single(Some(0)),
            ],
        });
        cx.update(|window, _| {
            window
                .simulate_a11y_activation()
                .expect("test accessibility activation")
        });
        cx.run_until_parked();
        crate::test_support::draw(cx);
        let tree: Tree = cx.update(|window, _| {
            gpui::private::serde_json::from_str(
                &window
                    .debug_a11y_tree_json()
                    .expect("active accessibility tree"),
            )
            .expect("valid accessibility JSON")
        });
        let first = tree
            .nodes
            .values()
            .find(|node| node.aria.label.as_deref() == Some("First accordion"))
            .expect("first trigger node");
        let second = tree
            .nodes
            .values()
            .find(|node| node.aria.label.as_deref() == Some("Second accordion"))
            .expect("second trigger node");
        assert_eq!(first.aria.controls.len(), 1);
        assert_eq!(second.aria.controls.len(), 1);
        assert_ne!(
            first.aria.controls, second.aria.controls,
            "sibling roots must control different panels"
        );
        for trigger in [first, second] {
            let panel = tree
                .nodes
                .values()
                .find(|node| node.accesskit_id == trigger.aria.controls[0])
                .expect("controlled panel node");
            assert_eq!(panel.aria.labelled_by, vec![trigger.accesskit_id.clone()]);
        }
        crate::test_support::click(cx, "sibling-first");
        let first_focus = cx.update(|window, cx| window.focused(cx).expect("first trigger focus"));
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).selections,
                [
                    AccordionSelection::Single(None),
                    AccordionSelection::Single(Some(0))
                ]
            );
        });
        assert!(cx.debug_bounds("sibling-first-content").is_none());
        assert!(cx.debug_bounds("sibling-second-content").is_some());
        crate::test_support::click(cx, "sibling-second");
        let second_focus =
            cx.update(|window, cx| window.focused(cx).expect("second trigger focus"));
        assert_ne!(
            first_focus, second_focus,
            "sibling roots must own different focus handles"
        );
        crate::test_support::key(cx, "space");
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).selections,
                [
                    AccordionSelection::Single(None),
                    AccordionSelection::Single(Some(0))
                ]
            )
        });
    }

    #[gpui::test]
    fn single_multiple_and_disabled_items_use_shared_disclosure_behavior(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Harness {
            selection: AccordionSelection::Single(None),
            disabled: false,
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        for value in [0, 1] {
            let bounds = cx
                .debug_bounds(if value == 0 { "trigger-0" } else { "trigger-1" })
                .unwrap();
            cx.simulate_click(bounds.center(), Modifiers::default());
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                assert_eq!(
                    view.read(cx).selection,
                    AccordionSelection::Single(Some(value))
                );
            });
        }
        assert!(cx.debug_bounds("content-0").is_none());
        assert!(cx.debug_bounds("content-1").is_some());
        cx.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.selection = AccordionSelection::Multiple(vec![1]);
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        let bounds = cx.debug_bounds("trigger-0").unwrap();
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        assert!(cx.debug_bounds("content-0").is_some());
        assert!(cx.debug_bounds("content-1").is_some());
        let bounds = cx.debug_bounds("trigger-2").unwrap();
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(
                view.read(cx).selection,
                AccordionSelection::Multiple(vec![1, 0])
            );
        });
        assert!(cx.debug_bounds("content-2").is_none());
    }
    #[gpui::test]
    fn disabled_root_blocks_pointer_and_keyboard_without_losing_selection(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Harness {
            selection: AccordionSelection::Single(None),
            disabled: false,
        });
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
        });
        let first = cx.debug_bounds("trigger-0").unwrap().center();
        cx.simulate_click(first, Modifiers::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let focus = cx.update(|w, cx| w.focused(cx));
        assert!(focus.is_some());
        view.update(cx, |v, cx| {
            v.disabled = true;
            cx.notify();
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        for key in ["enter", "space"] {
            cx.simulate_key_press(key);
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                assert_eq!(view.read(cx).selection, AccordionSelection::Single(Some(0)));
            });
        }
        let second = cx.debug_bounds("trigger-1").unwrap().center();
        cx.simulate_click(second, Modifiers::default());
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert_eq!(view.read(cx).selection, AccordionSelection::Single(Some(0)));
            assert_eq!(w.focused(cx), focus);
        });
        view.update(cx, |v, cx| {
            v.disabled = false;
            cx.notify();
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_click(second, Modifiers::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).selection, AccordionSelection::Single(Some(1))));
    }
}
