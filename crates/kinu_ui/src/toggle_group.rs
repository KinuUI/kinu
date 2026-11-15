use crate::{Selection, Toggle, choice_entries, roving_control};
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, Orientation, ParentElement,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled,
    Window, div,
};
use std::rc::Rc;

/// An application-styled toggle whose value belongs to a ToggleGroup.
pub struct ToggleGroupItem<T> {
    value: T,
    toggle: Toggle,
}
impl<T> ToggleGroupItem<T> {
    pub fn new(id: impl Into<ElementId>, value: T) -> Self {
        Self {
            value,
            toggle: Toggle::new(id, false),
        }
    }
    /// Reuses a toggle's presentation while the group owns selection and activation.
    /// The group derives pressed state from this item's value on every render.
    ///
    /// # Panics
    /// Panics when the supplied toggle already has a change handler.
    pub fn from_toggle(value: T, toggle: Toggle) -> Self {
        assert!(toggle.change.is_none(), "ToggleGroupItem presentation must not contain an independent change handler");
        Self { value, toggle }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.toggle = self.toggle.disabled(disabled);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.toggle = self.toggle.accessibility_label(label);
        self
    }
    /// Applies a timed transition to this item's computed visual style.
    pub fn transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.toggle = self.toggle.transition(transition);
        self
    }
    /// Composites this item's opacity after painting its contents.
    pub fn composite_opacity(mut self) -> Self {
        self.toggle = self.toggle.composite_opacity();
        self
    }
    pub fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.toggle = self.toggle.hover(style);
        self
    }
    pub fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.toggle = self.toggle.active(style);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.toggle = self.toggle.focus_visible(style);
        self
    }
}
impl<T> Styled for ToggleGroupItem<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.toggle.style()
    }
}
impl<T> ParentElement for ToggleGroupItem<T> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.toggle.extend(elements);
    }
}
type ChangeHandler<T> = Rc<dyn Fn(&Selection<T>, &mut Window, &mut App)>;

/// Controlled single- or multiple-selection toggles without presentation styles.
///
/// Arrow keys move focus along the orientation, wrapping and skipping disabled
/// items. Home/End reach the first/last enabled item. Navigation does not change
/// selection; click, Enter and Space toggle the focused value. One item enters
/// Tab traversal. IDs retain focus across reordering; values and IDs must be unique.
#[derive(IntoElement)]
pub struct ToggleGroup<T: Clone + Eq + 'static> {
    id: ElementId,
    element: Stateful<Div>,
    selection: Selection<T>,
    items: Vec<ToggleGroupItem<T>>,
    disabled: bool,
    orientation: Orientation,
    change: Option<ChangeHandler<T>>,
}
impl<T: Clone + Eq + 'static> ToggleGroup<T> {
    pub fn new(id: impl Into<ElementId>, selection: Selection<T>) -> Self {
        let id = id.into();
        if let Selection::Multiple(values) = &selection {
            assert!(
                values
                    .iter()
                    .enumerate()
                    .all(|(index, value)| !values[..index].contains(value)),
                "ToggleGroup {id}: duplicate selected value"
            );
        }
        Self {
            element: div().id(id.clone()),
            id,
            selection,
            items: Vec::new(),
            disabled: false,
            orientation: Orientation::Horizontal,
            change: None,
        }
    }
    pub fn item(mut self, item: ToggleGroupItem<T>) -> Self {
        assert!(
            !self.items.iter().any(|other| other.value == item.value),
            "ToggleGroup {}: duplicate item value",
            self.id
        );
        assert!(
            !self
                .items
                .iter()
                .any(|other| other.toggle.control.id == item.toggle.control.id),
            "ToggleGroup {}: duplicate item id {}",
            self.id,
            item.toggle.control.id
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
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&Selection<T>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}
impl<T: Clone + Eq + 'static> Styled for ToggleGroup<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl<T: Clone + Eq + 'static> RenderOnce for ToggleGroup<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.disabled |= crate::fieldset::controls_disabled(window);
        let (_, entries) = choice_entries(
            self.id,
            self.items.iter().map(|item| {
                (
                    item.toggle.control.id.clone(),
                    item.value.clone(),
                    self.disabled || item.toggle.control.disabled,
                )
            }),
            window,
            cx,
        );
        let tab_entry = entries
            .iter()
            .position(|item| !item.disabled && item.focus.is_focused(window))
            .or_else(|| {
                entries
                    .iter()
                    .position(|item| !item.disabled && self.selection.contains(&item.value))
            })
            .or_else(|| entries.iter().position(|item| !item.disabled));
        let orientation = self.orientation;
        let children = self
            .items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let mut toggle = item.toggle;
                toggle.pressed = self.selection.contains(&item.value);
                let next = self.selection.toggled(&item.value);
                let change = self.change.clone();
                toggle = toggle.on_change(move |_, window, cx| {
                    if let Some(change) = &change {
                        change(&next, window, cx);
                    }
                });
                toggle.control = roving_control(
                    toggle.control,
                    entries.clone(),
                    index,
                    tab_entry,
                    orientation,
                    window,
                    cx,
                );
                toggle
            })
            .collect::<Vec<_>>();
        self.element
            .role(Role::Group)
            .aria_orientation(self.orientation)
            .children(children)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Button;
    use crate::test_support::click;
    use crate::test_support::draw;
    use crate::test_support::key;
    use gpui::{Context, Render, TestAppContext, px};
    struct Harness {
        selection: Selection<u8>,
        orientation: Orientation,
        disabled: bool,
        reject: bool,
        reversed: bool,
        changes: usize,
        after_clicks: usize,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut group = ToggleGroup::new("format", self.selection.clone())
                .disabled(self.disabled)
                .orientation(self.orientation)
                .flex()
                .accessibility_label("Formatting")
                .on_change(cx.listener(|this, selection: &Selection<u8>, _, cx| {
                    this.changes += 1;
                    if !this.reject {
                        this.selection = selection.clone();
                    }
                    cx.notify();
                }));
            for value in if self.reversed { [2, 1, 0] } else { [0, 1, 2] } {
                let mut item = ToggleGroupItem::new(("option", value as usize), value)
                    .disabled(value == 1)
                    .size(px(40.))
                    .child(format!("{value}"));
                item.toggle.control.element = item
                    .toggle
                    .control
                    .element
                    .debug_selector(move || format!("option-{value}"));
                group = group.item(item);
            }
            div().id("root").tab_group().child(group).child(
                Button::new("after")
                    .size(px(40.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.after_clicks += 1;
                        cx.notify();
                    })),
            )
        }
    }
    fn harness() -> Harness {
        Harness {
            selection: Selection::Single(None),
            orientation: Orientation::Horizontal,
            disabled: false,
            reject: false,
            reversed: false,
            changes: 0,
            after_clicks: 0,
        }
    }

    #[test]
    #[should_panic(expected = "independent change handler")]
    fn presentation_cannot_replace_an_independent_handler() {
        ToggleGroupItem::from_toggle(1, Toggle::new("independent", false).on_change(|_, _, _| {}));
    }

    #[gpui::test]
    fn single_selection_can_clear_and_navigation_does_not_select(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness());
        draw(cx);
        click(cx, "option-0");
        key(cx, "right");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).selection, Selection::Single(Some(0)));
            assert_eq!(view.read(cx).changes, 1);
        });
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).selection, Selection::Single(Some(2))));
        key(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).selection, Selection::Single(None)));
        key(cx, "right");
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).selection, Selection::Single(Some(0))));
        click(cx, "option-1");
        cx.update(|_, cx| assert_eq!(view.read(cx).changes, 4));
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).after_clicks, 1));
    }
    #[gpui::test]
    fn multiple_selection_vertical_navigation_rejection_and_reorder(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Harness {
            selection: Selection::Multiple(vec![]),
            orientation: Orientation::Vertical,
            ..harness()
        });
        draw(cx);
        click(cx, "option-0");
        key(cx, "right");
        key(cx, "down");
        cx.update(|_, cx| assert_eq!(view.read(cx).changes, 1));
        key(cx, "space");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).selection, Selection::Multiple(vec![0, 2]));
            view.update(cx, |this, cx| {
                this.reversed = true;
                this.reject = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        key(cx, "down");
        key(cx, "enter");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).selection, Selection::Multiple(vec![0, 2]));
            assert_eq!(view.read(cx).changes, 3);
            view.update(cx, |this, cx| {
                this.reject = false;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        key(cx, "home");
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).selection, Selection::Multiple(vec![0])));
        key(cx, "end");
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).selection, Selection::Multiple(vec![])));
    }
    #[gpui::test]
    fn disabled_group_has_no_activation_or_tab_stops(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Harness {
            disabled: true,
            ..harness()
        });
        draw(cx);
        click(cx, "option-0");
        key(cx, "right");
        key(cx, "space");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).changes, 0);
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).after_clicks, 1));
    }
    #[test]
    fn duplicate_item_ids_and_values_are_rejected() {
        assert!(
            std::panic::catch_unwind(|| ToggleGroup::new("group", Selection::Single(None))
                .item(ToggleGroupItem::new("a", 0u8))
                .item(ToggleGroupItem::new("b", 0u8)))
            .is_err()
        );
        assert!(
            std::panic::catch_unwind(|| ToggleGroup::new("group", Selection::Single(None))
                .item(ToggleGroupItem::new("a", 0u8))
                .item(ToggleGroupItem::new("a", 1u8)))
            .is_err()
        );
        assert!(
            std::panic::catch_unwind(|| ToggleGroup::new(
                "group",
                Selection::Multiple(vec![0u8, 0])
            ))
            .is_err()
        );
    }
}
