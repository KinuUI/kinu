use crate::{
    CheckState, DisabledFocus, Pressable, checkbox_semantics, choice_entries, toggled_values,
};
use gpui::{
    AnyElement, App, Div, ElementId, EntityId, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, div,
};
use std::rc::Rc;

/// A checkbox value registered with CheckboxGroup, directly or through Field.
/// Rendering an unregistered item is an error.
pub struct CheckboxGroupItem<T> {
    value: T,
    control: Pressable,
    prepared: Option<CheckState>,
}
impl<T> CheckboxGroupItem<T> {
    pub fn new(id: impl Into<ElementId>, value: T) -> Self {
        Self {
            value,
            control: Pressable::new(id),
            prepared: None,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.control = self.control.accessibility_label(label);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus_visible(style);
        self
    }
    pub fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.hover(style);
        self
    }
    pub fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.active(style);
        self
    }
}
impl<T> Styled for CheckboxGroupItem<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}
impl<T> ParentElement for CheckboxGroupItem<T> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(elements);
    }
}

/// An optional parent checkbox controlling the group's enabled values.
#[derive(IntoElement)]
pub struct CheckboxGroupParent {
    control: Pressable,
    prepared: Option<CheckState>,
}
impl CheckboxGroupParent {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            control: Pressable::new(id),
            prepared: None,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.control = self.control.accessibility_label(label);
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.focus_visible(style);
        self
    }
    pub fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.hover(style);
        self
    }
    pub fn active(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.control = self.control.active(style);
        self
    }
}
impl Styled for CheckboxGroupParent {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}
impl ParentElement for CheckboxGroupParent {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(elements);
    }
}

impl<T: Clone + Eq + 'static> IntoElement for CheckboxGroupItem<T> {
    type Element = gpui::ViewElement<Self>;
    fn into_element(self) -> Self::Element {
        gpui::ViewElement::new(self)
    }
}
impl<T: Clone + Eq + 'static> crate::FieldControl for CheckboxGroupItem<T> {
    type Value = CheckState;
    fn field_value(&self) -> CheckState {
        self.prepared
            .expect("CheckboxGroupItem must be registered with CheckboxGroup before rendering")
    }
    fn field_filled(&self) -> bool {
        self.field_value() == CheckState::Checked
    }
    fn field_disabled(&self) -> bool {
        self.control.disabled
    }
    fn field_label_behavior(&self) -> crate::FieldLabelBehavior {
        crate::FieldLabelBehavior::Activate
    }
    fn with_field(mut self, binding: crate::FieldControlBinding) -> Self {
        self.control = self.control.with_field(binding);
        self
    }
}
impl<T: Clone + Eq + 'static> RenderOnce for CheckboxGroupItem<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self
            .prepared
            .expect("CheckboxGroupItem must be registered with CheckboxGroup before rendering");
        checkbox_semantics(self.control, state).render(DisabledFocus::RetainCurrent, window, cx)
    }
}
impl crate::FieldControl for CheckboxGroupParent {
    type Value = CheckState;
    fn field_value(&self) -> CheckState {
        self.prepared
            .expect("CheckboxGroupParent must be registered with CheckboxGroup before rendering")
    }
    fn field_filled(&self) -> bool {
        self.field_value() == CheckState::Checked
    }
    fn field_disabled(&self) -> bool {
        self.control.disabled
    }
    fn field_label_behavior(&self) -> crate::FieldLabelBehavior {
        crate::FieldLabelBehavior::Activate
    }
    fn with_field(mut self, binding: crate::FieldControlBinding) -> Self {
        self.control = self.control.with_field(binding);
        self
    }
}
impl RenderOnce for CheckboxGroupParent {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self
            .prepared
            .expect("CheckboxGroupParent must be registered with CheckboxGroup before rendering");
        checkbox_semantics(self.control, state).render(DisabledFocus::RetainCurrent, window, cx)
    }
}

type ChangeHandler<T> = Rc<dyn Fn(&Vec<T>, &mut Window, &mut App)>;
#[derive(Clone, Copy)]
enum ParentPhase {
    Mixed,
    On,
    Off,
}
#[derive(Clone, Copy)]
enum SelectionSource {
    Child,
    Parent,
}
#[derive(Clone)]
struct Proposal<T> {
    values: Vec<T>,
    phase: ParentPhase,
    source: SelectionSource,
}
fn same_values<T: Eq>(left: &[T], right: &[T]) -> bool {
    left.len() == right.len() && left.iter().all(|value| right.contains(value))
}
struct ParentHistory<T> {
    accepted: Vec<T>,
    partial: Vec<T>,
    phase: ParentPhase,
    pending: Option<Proposal<T>>,
}
impl<T: Clone + Eq> ParentHistory<T> {
    fn new(values: &[T]) -> Self {
        Self {
            accepted: values.to_vec(),
            partial: values.to_vec(),
            phase: ParentPhase::Mixed,
            pending: None,
        }
    }
    fn reconciled(&self, values: &[T]) -> Self {
        if same_values(&self.accepted, values) {
            return Self {
                accepted: self.accepted.clone(),
                partial: self.partial.clone(),
                phase: self.phase,
                pending: None,
            };
        }
        if let Some(proposal) = &self.pending {
            if same_values(&proposal.values, values) {
                return Self {
                    accepted: values.to_vec(),
                    partial: match proposal.source {
                        SelectionSource::Child => values.to_vec(),
                        SelectionSource::Parent => self.partial.clone(),
                    },
                    phase: proposal.phase,
                    pending: None,
                };
            }
        }
        Self::new(values)
    }
}
fn request_change<T: Clone + Eq + 'static>(
    history: &gpui::Entity<ParentHistory<T>>,
    proposal: Proposal<T>,
    change: &ChangeHandler<T>,
    window: &mut Window,
    cx: &mut App,
) {
    if same_values(&history.read(cx).accepted, &proposal.values) {
        return;
    }
    history.update(cx, |history, _| history.pending = Some(proposal.clone()));
    change(&proposal.values, window, cx);
    window.refresh();
}

/// Controlled multiple-selection checkboxes without presentation styles.
///
/// Each enabled checkbox is a Tab stop. Pointer and Space request a selection
/// change; Enter does not. Read-only groups retain focus without changing values.
/// The optional parent cycles partial selection, all enabled values, no enabled
/// values, then the remembered partial selection. Disabled values and selected
/// values without a rendered item are preserved. A rejected change does not
/// advance the parent cycle. IDs and values must be unique within the group.
#[derive(IntoElement)]
pub struct CheckboxGroup<T: Clone + Eq + 'static> {
    id: ElementId,
    element: Stateful<Div>,
    selected: Vec<T>,
    items: Vec<crate::FieldControlItem<CheckboxGroupItem<T>>>,
    parent: Option<crate::FieldControlItem<CheckboxGroupParent>>,
    disabled: bool,
    read_only: bool,
    change: Option<ChangeHandler<T>>,
    field: Option<crate::FieldControlBinding>,
}
impl<T: Clone + Eq + 'static> CheckboxGroup<T> {
    pub fn new(id: impl Into<ElementId>, selected: Vec<T>) -> Self {
        let id = id.into();
        assert!(
            selected
                .iter()
                .enumerate()
                .all(|(index, value)| !selected[..index].contains(value)),
            "CheckboxGroup {id}: duplicate selected value"
        );
        Self {
            element: div().id(id.clone()),
            id,
            selected,
            items: Vec::new(),
            parent: None,
            disabled: false,
            read_only: false,
            change: None,
            field: None,
        }
    }
    pub fn item(mut self, item: impl Into<crate::FieldControlItem<CheckboxGroupItem<T>>>) -> Self {
        let item = item.into();
        assert!(
            !self
                .items
                .iter()
                .any(|other| other.control().value == item.control().value),
            "CheckboxGroup {}: duplicate item value",
            self.id
        );
        assert!(
            !self
                .items
                .iter()
                .any(|other| other.control().control.id == item.control().control.id)
                && self
                    .parent
                    .as_ref()
                    .is_none_or(|parent| parent.control().control.id != item.control().control.id),
            "CheckboxGroup {}: duplicate item id {}",
            self.id,
            item.control().control.id
        );
        self.items.push(item);
        self
    }
    pub fn parent(
        mut self,
        parent: impl Into<crate::FieldControlItem<CheckboxGroupParent>>,
    ) -> Self {
        let parent = parent.into();
        assert!(
            self.parent.is_none(),
            "CheckboxGroup {}: only one parent checkbox is permitted",
            self.id
        );
        assert!(
            !self
                .items
                .iter()
                .any(|item| item.control().control.id == parent.control().control.id),
            "CheckboxGroup {}: duplicate parent id {}",
            self.id,
            parent.control().control.id
        );
        self.parent = Some(parent);
        self
    }
    /// Computes the aggregate state of rendered values, including disabled ones.
    pub fn parent_state(&self) -> CheckState {
        let count = self
            .items
            .iter()
            .filter(|item| self.selected.contains(&item.control().value))
            .count();
        if count == 0 {
            CheckState::Unchecked
        } else if count == self.items.len() {
            CheckState::Checked
        } else {
            CheckState::Mixed
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
    pub fn on_change(mut self, change: impl Fn(&Vec<T>, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    fn parent_proposal(&self, history: &ParentHistory<T>) -> Proposal<T> {
        let unrendered = self
            .selected
            .iter()
            .filter(|value| {
                !self
                    .items
                    .iter()
                    .any(|item| &item.control().value == *value)
            })
            .cloned()
            .collect::<Vec<_>>();
        let fixed = self
            .items
            .iter()
            .filter(|item| item.disabled() && self.selected.contains(&item.control().value))
            .map(|item| item.control().value.clone())
            .chain(unrendered.iter().cloned())
            .collect::<Vec<_>>();
        let all = self
            .items
            .iter()
            .filter(|item| !item.disabled() || self.selected.contains(&item.control().value))
            .map(|item| item.control().value.clone())
            .chain(unrendered.iter().cloned())
            .collect::<Vec<_>>();
        if history.partial.len() == all.len() || history.partial.is_empty() {
            return Proposal {
                values: if self.selected.len() == all.len() {
                    fixed
                } else {
                    all
                },
                phase: ParentPhase::Mixed,
                source: SelectionSource::Parent,
            };
        }
        let (values, phase) = match history.phase {
            ParentPhase::Mixed => (all, ParentPhase::On),
            ParentPhase::On => (fixed, ParentPhase::Off),
            ParentPhase::Off => {
                let restored = self
                    .items
                    .iter()
                    .filter(|item| {
                        if item.disabled() {
                            self.selected.contains(&item.control().value)
                        } else {
                            history.partial.contains(&item.control().value)
                        }
                    })
                    .map(|item| item.control().value.clone())
                    .chain(unrendered.iter().cloned())
                    .collect();
                (restored, ParentPhase::Mixed)
            }
        };
        Proposal {
            values,
            phase,
            source: SelectionSource::Parent,
        }
    }
}
impl<T: Clone + Eq + 'static> Styled for CheckboxGroup<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
fn checkbox_control_id(identity: EntityId, focus: &FocusHandle) -> String {
    format!("kinu-checkbox-group-{identity:?}-{focus:?}")
}

impl<T: Clone + Eq + 'static> RenderOnce for CheckboxGroup<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.disabled |= crate::fieldset::controls_disabled(window);
        let (identity, entries) = choice_entries(
            self.id.clone(),
            self.items.iter().map(|item| {
                (
                    item.control().control.id.clone(),
                    item.control().value.clone(),
                    self.disabled || item.disabled(),
                )
            }),
            window,
            cx,
        );
        let history =
            window.use_keyed_state((self.id.clone(), "checkbox-parent-history"), cx, |_, _| {
                ParentHistory::new(&self.selected)
            });
        history.update(cx, |history, _| {
            *history = history.reconciled(&self.selected)
        });
        let parent_state = self.parent_state();
        let parent_proposal = self.parent_proposal(history.read(cx));
        let child_ids = entries
            .iter()
            .map(|entry| checkbox_control_id(identity, &entry.focus))
            .collect::<Vec<_>>();
        let mut children = Vec::new();
        if let Some(parent) = self.parent {
            let disabled = self.disabled || parent.disabled();
            let parent = parent.map_control(|mut parent| {
                parent.control = parent.control.disabled(disabled);
                parent.control.element = parent.control.element.aria_read_only(self.read_only);
                parent.control.field = self
                    .field
                    .as_ref()
                    .map(crate::FieldControlBinding::for_item);
                for id in &child_ids {
                    parent.control.element = parent.control.element.aria_controls(id.clone());
                }
                if !self.read_only {
                    if let Some(change) = self.change.clone() {
                        let history = history.clone();
                        parent.control = parent.control.on_click(move |_, window, cx| {
                            request_change(&history, parent_proposal.clone(), &change, window, cx)
                        });
                    }
                }
                parent.prepared = Some(parent_state);
                parent
            });
            children.push(parent.into_any_element());
        }
        for (index, item) in self.items.into_iter().enumerate() {
            let item = item.map_control(|mut item| {
                let state = if self.selected.contains(&item.value) {
                    CheckState::Checked
                } else {
                    CheckState::Unchecked
                };
                item.control = item
                    .control
                    .disabled(entries[index].disabled)
                    .track_focus(&entries[index].focus)
                    .tab_stop(true);
                item.control.field = self
                    .field
                    .as_ref()
                    .map(crate::FieldControlBinding::for_item);
                item.control.element = item
                    .control
                    .element
                    .accessibility_id(child_ids[index].clone())
                    .aria_read_only(self.read_only);
                if !self.read_only {
                    if let Some(change) = self.change.clone() {
                        let proposal = Proposal {
                            values: toggled_values(&self.selected, &item.value),
                            phase: ParentPhase::Mixed,
                            source: SelectionSource::Child,
                        };
                        let history = history.clone();
                        item.control = item.control.on_click(move |_, window, cx| {
                            request_change(&history, proposal.clone(), &change, window, cx)
                        });
                    }
                }
                item.prepared = Some(state);
                item
            });
            children.push(item.into_any_element());
        }
        self.element.role(Role::Group).children(children)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Button,
        test_support::{click, draw, key},
    };
    use gpui::{Context, Render, TestAppContext, px};
    struct Harness {
        selected: Vec<u8>,
        disabled: bool,
        read_only: bool,
        reject: bool,
        reversed: bool,
        proposals: Vec<Vec<u8>>,
        after: usize,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut parent = CheckboxGroupParent::new("all").size(px(40.)).child("All");
            parent.control.element = parent.control.element.debug_selector(|| "parent".into());
            let mut group = CheckboxGroup::new("apples", self.selected.clone())
                .disabled(self.disabled)
                .read_only(self.read_only)
                .parent(parent)
                .accessibility_label("Apples")
                .flex()
                .flex_col()
                .on_change(cx.listener(|view, selected: &Vec<u8>, _, cx| {
                    view.proposals.push(selected.clone());
                    if !view.reject {
                        view.selected = selected.clone();
                    }
                    cx.notify();
                }));
            for value in if self.reversed {
                [2u8, 1, 0]
            } else {
                [0u8, 1, 2]
            } {
                let mut item = CheckboxGroupItem::new(("apple", value as usize), value)
                    .disabled(value == 1)
                    .size(px(40.))
                    .child(format!("{value}"));
                item.control.element = item
                    .control
                    .element
                    .debug_selector(move || format!("item-{value}"));
                group = group.item(item);
            }
            div().id("root").tab_group().child(group).child(
                Button::new("after")
                    .size(px(40.))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.after += 1;
                        cx.notify();
                    })),
            )
        }
    }
    fn harness() -> Harness {
        Harness {
            selected: vec![0],
            disabled: false,
            read_only: false,
            reject: false,
            reversed: false,
            proposals: Vec::new(),
            after: 0,
        }
    }
    #[gpui::test]
    fn accessibility_ids_are_unique_and_stable_per_group_and_item(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness());
        let (other, _) = cx.add_window_view(|_, _| harness());
        cx.update(|_, cx| {
            let first = cx.focus_handle();
            let second = cx.focus_handle();
            let id = checkbox_control_id(view.entity_id(), &first);
            assert_ne!(id, checkbox_control_id(view.entity_id(), &second));
            assert_ne!(id, checkbox_control_id(other.entity_id(), &first));
            assert_eq!(id, checkbox_control_id(view.entity_id(), &first.clone()));
        });
    }
    #[gpui::test]
    fn child_pointer_space_enter_and_individual_tab_traversal(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness());
        draw(cx);
        click(cx, "item-0");
        key(cx, "enter");
        cx.update(|_, cx| {
            assert!(view.read(cx).selected.is_empty());
            assert_eq!(view.read(cx).proposals.len(), 1);
        });
        key(cx, "space");
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, vec![0, 2]));
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).after, 1));
        click(cx, "item-1");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, vec![0, 2]));
    }
    #[gpui::test]
    fn parent_cycles_preserve_disabled_values_and_rejected_changes(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness());
        draw(cx);
        for expected in [vec![0, 2], vec![], vec![0]] {
            click(cx, "parent");
            cx.update(|_, cx| assert_eq!(view.read(cx).selected, expected));
        }
        view.update(cx, |view, cx| {
            view.reject = true;
            cx.notify();
        });
        draw(cx);
        click(cx, "parent");
        click(cx, "parent");
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.selected, vec![0]);
            assert_eq!(view.proposals[3], vec![0, 2]);
            assert_eq!(view.proposals[4], vec![0, 2]);
        });
        view.update(cx, |view, cx| {
            view.reject = false;
            view.selected = vec![0, 1];
            cx.notify();
        });
        draw(cx);
        for expected in [vec![0, 1, 2], vec![1], vec![0, 1]] {
            click(cx, "parent");
            cx.update(|_, cx| assert_eq!(view.read(cx).selected, expected));
        }
    }
    #[gpui::test]
    fn read_only_disabled_and_reordered_ids_preserve_focus_and_values(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness());
        draw(cx);
        click(cx, "item-2");
        view.update(cx, |view, cx| {
            view.reversed = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, vec![0]));
        view.update(cx, |view, cx| {
            view.read_only = true;
            cx.notify();
        });
        draw(cx);
        click(cx, "parent");
        key(cx, "space");
        click(cx, "item-2");
        key(cx, "space");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).selected, vec![0]);
            assert_eq!(view.read(cx).proposals.len(), 2);
        });
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).after, 1));
    }
    #[test]
    fn aggregate_state_and_unique_values_are_enforced() {
        let group = |selected| {
            CheckboxGroup::new("g", selected)
                .item(CheckboxGroupItem::new("a", 0u8))
                .item(CheckboxGroupItem::new("b", 1u8))
        };
        assert_eq!(group(vec![]).parent_state(), CheckState::Unchecked);
        assert_eq!(group(vec![0]).parent_state(), CheckState::Mixed);
        assert_eq!(group(vec![0, 1]).parent_state(), CheckState::Checked);
        assert_eq!(group(vec![9]).parent_state(), CheckState::Unchecked);
        assert!(std::panic::catch_unwind(|| CheckboxGroup::new("g", vec![0u8, 0])).is_err());
        assert!(
            std::panic::catch_unwind(|| CheckboxGroup::new("g", vec![])
                .item(CheckboxGroupItem::new("a", 0u8))
                .item(CheckboxGroupItem::new("b", 0u8)))
            .is_err()
        );
        assert!(
            std::panic::catch_unwind(|| group(vec![]).parent(CheckboxGroupParent::new("a")))
                .is_err()
        );
        assert!(
            std::panic::catch_unwind(|| CheckboxGroup::new("g", vec![])
                .parent(CheckboxGroupParent::new("a"))
                .item(CheckboxGroupItem::new("a", 0u8)))
            .is_err()
        );
    }
    #[derive(Clone, Debug, PartialEq)]
    struct CheckboxReadOnlyNode {
        role: Role,
        label: Option<String>,
        checked: Option<gpui::accesskit::Toggled>,
        read_only: bool,
        disabled: bool,
    }
    type CheckboxReadOnlyObservation = Rc<std::cell::RefCell<[Option<CheckboxReadOnlyNode>; 3]>>;
    fn observe_checkbox_read_only(
        index: usize,
        observed: CheckboxReadOnlyObservation,
    ) -> impl FnOnce(&mut gpui::A11ySubtreeBuilder) {
        move |builder| {
            let node = builder.parent_node();
            observed.borrow_mut()[index] = Some(CheckboxReadOnlyNode {
                role: node.role(),
                label: node.label().map(str::to_owned),
                checked: node.toggled(),
                read_only: node.is_read_only(),
                disabled: node.is_disabled(),
            });
        }
    }
    struct CheckboxReadOnlyFixture {
        read_only: bool,
        selected: Vec<u8>,
        proposals: Vec<Vec<u8>>,
        observed: CheckboxReadOnlyObservation,
    }
    impl Render for CheckboxReadOnlyFixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut parent = CheckboxGroupParent::new("readonly-parent")
                .accessibility_label("All fruit")
                .size(px(32.));
            parent.control.element = parent
                .control
                .element
                .debug_selector(|| "readonly-parent".into())
                .a11y_synthetic_children(observe_checkbox_read_only(0, self.observed.clone()));
            let mut group = CheckboxGroup::new("readonly-group", self.selected.clone())
                .read_only(self.read_only)
                .parent(parent)
                .flex()
                .flex_col()
                .on_change(cx.listener(|view, values: &Vec<u8>, _, cx| {
                    view.proposals.push(values.clone());
                    view.selected = values.clone();
                    cx.notify();
                }));
            for (index, label) in [(0u8, "Apple"), (1u8, "Pear")] {
                let mut item = CheckboxGroupItem::new(("readonly-item", index as usize), index)
                    .accessibility_label(label)
                    .size(px(32.));
                item.control.element = item
                    .control
                    .element
                    .debug_selector(move || format!("readonly-item-{index}"))
                    .a11y_synthetic_children(observe_checkbox_read_only(
                        index as usize + 1,
                        self.observed.clone(),
                    ));
                group = group.item(item);
            }
            div().id("readonly-host").tab_group().child(group)
        }
    }
    #[gpui::test]
    fn read_only_is_exposed_on_parent_and_items_without_disabling_or_losing_focus(
        cx: &mut TestAppContext,
    ) {
        let observed: CheckboxReadOnlyObservation =
            Rc::new(std::cell::RefCell::new([None, None, None]));
        let (view, cx) = cx.add_window_view(|_, _| CheckboxReadOnlyFixture {
            read_only: false,
            selected: vec![0],
            proposals: Vec::new(),
            observed: observed.clone(),
        });
        draw(cx);
        cx.update(|window, _| {
            window.activate_window();
            window
                .simulate_a11y_activation()
                .expect("test accessibility activation");
        });
        cx.run_until_parked();
        for read_only in [false, true, false] {
            *observed.borrow_mut() = [None, None, None];
            view.update(cx, |view, cx| {
                view.read_only = read_only;
                cx.notify();
            });
            draw(cx);
            let nodes = observed.borrow().clone();
            for (index, (label, checked)) in [
                ("All fruit", gpui::accesskit::Toggled::Mixed),
                ("Apple", gpui::accesskit::Toggled::True),
                ("Pear", gpui::accesskit::Toggled::False),
            ]
            .into_iter()
            .enumerate()
            {
                assert_eq!(
                    nodes[index],
                    Some(CheckboxReadOnlyNode {
                        role: Role::CheckBox,
                        label: Some(label.to_owned()),
                        checked: Some(checked),
                        read_only,
                        disabled: false,
                    }),
                    "checkbox {label} must expose the current read-only fact independently of disabled"
                );
            }
            if read_only {
                click(cx, "readonly-item-0");
                key(cx, "space");
                let before = cx.update(|window, cx| {
                    window
                        .focused(cx)
                        .expect("read-only item remains focusable")
                });
                cx.update(|window, cx| window.focus_next(cx));
                draw(cx);
                cx.update(|window, cx| assert_ne!(window.focused(cx), Some(before)));
                key(cx, "space");
                let parent_id = cx.update(|window, _| {
                    let tree: gpui::private::serde_json::Value =
                        gpui::private::serde_json::from_str(
                            &window.debug_a11y_tree_json().expect("active AX tree"),
                        )
                        .unwrap();
                    tree["nodes"]
                        .as_object()
                        .unwrap()
                        .values()
                        .find(|node| node["aria"]["label"] == "All fruit")
                        .expect("real parent checkbox AX node")["accesskit_id"]
                        .as_str()
                        .unwrap()
                        .parse()
                        .unwrap()
                });
                cx.update(|window, cx| {
                    window.simulate_a11y_action(
                        gpui::accesskit::ActionRequest {
                            action: gpui::accesskit::Action::Click,
                            target_tree: gpui::accesskit::TreeId::ROOT,
                            target_node: gpui::accesskit::NodeId(parent_id),
                            data: None,
                        },
                        cx,
                    )
                });
                cx.run_until_parked();
                draw(cx);
                assert_eq!(view.read_with(cx, |view, _| view.selected.clone()), vec![0]);
                assert!(view.read_with(cx, |view, _| view.proposals.is_empty()));
            }
        }
        click(cx, "readonly-item-0");
        assert!(view.read_with(cx, |view, _| view.selected.is_empty()));
        key(cx, "space");
        assert_eq!(view.read_with(cx, |view, _| view.selected.clone()), vec![0]);
        assert_eq!(view.read_with(cx, |view, _| view.proposals.len()), 2);
    }
}

impl<T: Clone + Eq + 'static> crate::FieldControl for CheckboxGroup<T> {
    type Value = Vec<T>;
    fn field_value(&self) -> Self::Value {
        self.selected.clone()
    }
    fn field_filled(&self) -> bool {
        !self.selected.is_empty()
    }
    fn field_disabled(&self) -> bool {
        self.disabled
    }
    fn field_label_behavior(&self) -> crate::FieldLabelBehavior {
        crate::FieldLabelBehavior::Focus
    }
    fn with_field(mut self, binding: crate::FieldControlBinding) -> Self {
        self.disabled |= binding.disabled();
        self.element = binding.decorate(self.element);
        self.field = Some(binding);
        self
    }
}
