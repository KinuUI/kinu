use super::parts::{
    MeasuredElement, SelectEntry, SelectGroup, SelectItem, SelectItemState, SelectList,
    SelectPopup, SelectPositioner, SelectScrollDownArrow, SelectScrollUpArrow, SelectSeparator,
    SelectTrigger, TextContext, TextMeasurement, ValueContext, ValueOwner, item_text_scope,
    text_scope,
};
use crate::{
    DisabledFocus, FieldControl, FieldControlBinding, FieldLabelBehavior, Selection,
    collection::{CollectionItem, CollectionNavigation, Typeahead, navigation_target},
    input::{Buffer, from_utf16, to_utf16},
    popup::{
        PopupActions, PopupDismissReason, PopupExit, PopupFocusOptions, PopupFocusPolicy,
        PopupFocusTarget, PopupHandle, PopupModality, PopupScrollAlignment, PopupVisibility,
    },
    scroll_area::{ScrollDirection, ScrollViewport},
};
use gpui::{
    AccessibleAction, AnyElement, App, Bounds, Div, Element, ElementContextScope, ElementId,
    Entity, FocusHandle, GlobalElementId, InputHandler, InspectorElementId, InteractiveElement,
    IntoElement, KeyBinding, LayoutId, MouseButton, ParentElement, Pixels, Point, Refineable,
    RenderOnce, Role, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Subscription, UTF16Selection, Window, div, px,
};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    rc::Rc,
    time::{Duration, Instant},
};

const TYPEAHEAD_TIMEOUT: Duration = Duration::from_millis(750);
const POINTER_SELECTION_DELAY: Duration = Duration::from_millis(400);

gpui::actions!(
    select_keyboard,
    [
        SelectPrevious,
        SelectNext,
        SelectFirst,
        SelectLast,
        SelectActivate,
        SelectSpace,
        SelectDismiss,
        SelectTabForward,
        SelectTabBackward,
    ]
);

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct SelectTypeahead {
    text: String,
}

fn typeahead_key_action(text: &str) -> Option<SelectTypeahead> {
    let mut characters = text.chars();
    let character = characters.next()?;
    if characters.next().is_some() || character.is_control() || character == ' ' {
        return None;
    }
    Some(SelectTypeahead {
        text: character.to_string(),
    })
}

struct SelectKeyboardBindings;
impl gpui::Global for SelectKeyboardBindings {}

fn ensure_keyboard_bindings(cx: &mut App) {
    if cx.has_global::<SelectKeyboardBindings>() {
        return;
    }
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, Some("KinuSelect")),
        KeyBinding::new("shift-up", SelectPrevious, Some("KinuSelect")),
        KeyBinding::new("down", SelectNext, Some("KinuSelect")),
        KeyBinding::new("shift-down", SelectNext, Some("KinuSelect")),
        KeyBinding::new("home", SelectFirst, Some("KinuSelect && KinuSelectOpen")),
        KeyBinding::new(
            "shift-home",
            SelectFirst,
            Some("KinuSelect && KinuSelectOpen"),
        ),
        KeyBinding::new("end", SelectLast, Some("KinuSelect && KinuSelectOpen")),
        KeyBinding::new(
            "shift-end",
            SelectLast,
            Some("KinuSelect && KinuSelectOpen"),
        ),
        KeyBinding::new("enter", SelectActivate, Some("KinuSelect")),
        KeyBinding::new("shift-enter", SelectActivate, Some("KinuSelect")),
        KeyBinding::new("space", SelectSpace, Some("KinuSelect")),
        KeyBinding::new("shift-space", SelectSpace, Some("KinuSelect")),
        KeyBinding::new("escape", SelectDismiss, Some("KinuSelectOpen")),
        KeyBinding::new("tab", SelectTabForward, Some("KinuSelectOpen")),
        KeyBinding::new("shift-tab", SelectTabBackward, Some("KinuSelectOpen")),
    ]);
    cx.set_global(SelectKeyboardBindings);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectOpenChangeReason {
    Pointer,
    Keyboard,
    Accessibility,
    Dismiss(PopupDismissReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectValueChangeReason {
    Pointer,
    Keyboard,
    Typeahead,
    Accessibility,
}

type OpenChange = Rc<dyn Fn(bool, SelectOpenChangeReason, &mut Window, &mut App)>;
type ValueChange<T> = Rc<dyn Fn(&Selection<T>, SelectValueChangeReason, &mut Window, &mut App)>;
type ItemEquality<T> = Rc<dyn Fn(&T, &T) -> bool>;

fn selection_contains_item<T>(
    selected: &Selection<T>,
    item: &T,
    compare: &ItemEquality<T>,
) -> bool {
    match selected {
        Selection::Single(value) => value.as_ref().is_some_and(|value| compare(item, value)),
        Selection::Multiple(values) => values.iter().any(|value| compare(item, value)),
    }
}

fn toggled_matching_values<T: Clone>(
    selected: &[T],
    item: &T,
    compare: &ItemEquality<T>,
) -> Vec<T> {
    if selected.iter().any(|value| compare(item, value)) {
        selected
            .iter()
            .filter(|value| !compare(item, value))
            .cloned()
            .collect()
    } else {
        selected
            .iter()
            .cloned()
            .chain(std::iter::once(item.clone()))
            .collect()
    }
}

struct Runtime {
    trigger_focus: FocusHandle,
    handles: HashMap<ElementId, FocusHandle>,
    text_bounds: HashMap<ElementId, Rc<TextMeasurement>>,
    row_bounds: HashMap<ElementId, Rc<TextMeasurement>>,
    scroll: ScrollHandle,
    pending_reveal: Option<ElementId>,
    value_bounds: Rc<TextMeasurement>,
    highlighted: Option<ElementId>,
    typing: Typeahead,
    ime: Option<ImeSession>,
    ime_blur: Option<Subscription>,
    clock_origin: Instant,
    accepted_open: bool,
    multiple: bool,
    requested_navigation: CollectionNavigation,
    pointer_origin: Option<Point<Pixels>>,
    opened_at: Option<Instant>,
    pressed_item: Option<ElementId>,
}

struct ImeSession {
    focus: FocusHandle,
    buffer: Buffer,
}

struct OptionInfo<T> {
    id: ElementId,
    value: T,
    label: SharedString,
    enabled: bool,
}

struct Behavior<T> {
    state: Entity<Runtime>,
    popup: PopupHandle,
    items: Rc<Vec<OptionInfo<T>>>,
    selected: Selection<T>,
    is_item_equal_to_value: ItemEquality<T>,
    open: bool,
    disabled: bool,
    read_only: bool,
    text_input_enabled: bool,
    highlight_item_on_hover: bool,
    on_open_change: Option<OpenChange>,
    on_value_change: Option<ValueChange<T>>,
    field: Option<FieldControlBinding>,
}

impl<T: Clone + PartialEq + 'static> Behavior<T> {
    fn native_enabled(&self) -> bool {
        self.text_input_enabled
    }

    fn is_composing(&self, window: &Window, cx: &App) -> bool {
        self.state
            .read(cx)
            .ime
            .as_ref()
            .is_some_and(|ime| ime.focus.is_focused(window) && ime.buffer.marked.is_some())
    }

    fn prepare_ime(&self, focus: &FocusHandle, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            if state.ime.as_ref().is_some_and(|ime| ime.focus == *focus) {
                return;
            }
            let owner = focus.clone();
            state.ime_blur = Some(cx.on_blur(focus, window, move |state, _, cx| {
                if state.ime.as_ref().is_some_and(|ime| ime.focus == owner) {
                    state.ime = None;
                    cx.notify();
                }
            }));
            state.ime = Some(ImeSession {
                focus: focus.clone(),
                buffer: Buffer::new("".into()),
            });
        });
    }

    fn native_input(self: &Rc<Self>, child: impl IntoElement, focus: FocusHandle) -> AnyElement {
        TypeaheadElement {
            child: child.into_any_element(),
            behavior: self.clone(),
            focus,
        }
        .into_any_element()
    }

    fn entries(&self) -> Vec<CollectionItem<'_>> {
        self.items
            .iter()
            .map(|item| CollectionItem {
                text: &item.label,
                enabled: item.enabled,
            })
            .collect()
    }

    fn request_open(
        &self,
        open: bool,
        reason: SelectOpenChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.disabled || open == self.open {
            return;
        }
        if let Some(callback) = &self.on_open_change {
            callback(open, reason, window, cx);
        }
    }

    fn commit(
        &self,
        index: usize,
        reason: SelectValueChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.disabled || self.read_only || !self.items[index].enabled {
            return;
        }
        let value = match &self.selected {
            Selection::Single(_) => Selection::Single(Some(self.items[index].value.clone())),
            Selection::Multiple(values) => Selection::Multiple(toggled_matching_values(
                values,
                &self.items[index].value,
                &self.is_item_equal_to_value,
            )),
        };
        if value != self.selected
            && let Some(callback) = &self.on_value_change
        {
            if let Some(field) = &self.field {
                field.interacted(window, cx);
            }
            callback(&value, reason, window, cx);
        }
        if self.open && matches!(self.selected, Selection::Single(_)) {
            self.popup
                .dismiss(PopupDismissReason::Selection, window, cx);
        }
    }

    fn highlight(&self, index: usize, window: &mut Window, cx: &mut App) {
        if self.disabled || !self.items[index].enabled {
            return;
        }
        let id = self.items[index].id.clone();
        let focus = self.state.update(cx, |state, cx| {
            if state.highlighted.as_ref() != Some(&id) {
                state.highlighted = Some(id.clone());
                cx.notify();
            }
            state
                .handles
                .get(&id)
                .expect("registered select option must own a focus handle")
                .clone()
        });
        focus.focus(window, cx);
    }

    fn with_keyboard(
        self: &Rc<Self>,
        mut element: Stateful<Div>,
        focus: &FocusHandle,
        window: &Window,
    ) -> Stateful<Div> {
        let owns_control_keys = !self.disabled && focus.is_focused(window);
        let context = match (owns_control_keys, self.open) {
            (false, false) => return element,
            (true, false) => "KinuSelect",
            (true, true) => "KinuSelect KinuSelectOpen",
            (false, true) => "KinuSelectOpen",
        };
        element = element.key_context(context);
        if owns_control_keys {
            let previous = self.clone();
            let next = self.clone();
            let activate = self.clone();
            let space = self.clone();
            element = element
                .on_action(move |_: &SelectPrevious, window, cx| {
                    previous.navigate_by_key(CollectionNavigation::Previous, window, cx)
                })
                .on_action(move |_: &SelectNext, window, cx| {
                    next.navigate_by_key(CollectionNavigation::Next, window, cx)
                })
                .on_action(move |_: &SelectActivate, window, cx| activate.activate(window, cx))
                .on_action(move |_: &SelectSpace, window, cx| {
                    let runtime = space.state.read(cx);
                    if runtime
                        .typing
                        .is_typing(runtime.clock_origin.elapsed(), TYPEAHEAD_TIMEOUT)
                    {
                        space.type_character(' ', window, cx);
                    } else {
                        space.activate(window, cx);
                    }
                });
            if self.native_enabled() {
                let typing = self.clone();
                element = element.key_text_action(typeahead_key_action).on_action(
                    move |action: &SelectTypeahead, window, cx| {
                        typing.type_text(&action.text, window, cx);
                    },
                );
            }
            if self.open {
                let first = self.clone();
                let last = self.clone();
                element = element
                    .on_action(move |_: &SelectFirst, window, cx| {
                        first.navigate_by_key(CollectionNavigation::First, window, cx)
                    })
                    .on_action(move |_: &SelectLast, window, cx| {
                        last.navigate_by_key(CollectionNavigation::Last, window, cx)
                    });
            }
        }
        if self.open {
            let dismiss = self.clone();
            let forward = self.clone();
            let backward = self.clone();
            element = element
                .on_action(move |_: &SelectDismiss, window, cx| {
                    if dismiss.is_composing(window, cx) {
                        return;
                    }
                    window.prevent_default();
                    dismiss
                        .popup
                        .dismiss(PopupDismissReason::EscapeKey, window, cx);
                })
                .on_action(move |_: &SelectTabForward, window, cx| {
                    if forward.is_composing(window, cx) {
                        return;
                    }
                    window.prevent_default();
                    forward
                        .popup
                        .dismiss(PopupDismissReason::TabForward, window, cx);
                })
                .on_action(move |_: &SelectTabBackward, window, cx| {
                    if backward.is_composing(window, cx) {
                        return;
                    }
                    window.prevent_default();
                    backward
                        .popup
                        .dismiss(PopupDismissReason::TabBackward, window, cx);
                });
        }
        element
    }

    fn navigate_by_key(&self, navigation: CollectionNavigation, window: &mut Window, cx: &mut App) {
        if self.is_composing(window, cx) {
            return;
        }
        if self.disabled {
            cx.propagate();
            return;
        }
        window.prevent_default();
        if self.open {
            if let Some(index) =
                navigation_target(&self.entries(), self.active_index(cx), navigation)
            {
                self.navigate(index, window, cx);
            }
        } else {
            self.state.update(cx, |state, _| {
                state.requested_navigation = navigation;
                state.pointer_origin = None;
            });
            self.request_open(true, SelectOpenChangeReason::Keyboard, window, cx);
        }
    }

    fn activate(&self, window: &mut Window, cx: &mut App) {
        if self.is_composing(window, cx) {
            return;
        }
        if self.disabled {
            cx.propagate();
            return;
        }
        window.prevent_default();
        if self.open {
            if let Some(index) = self.active_index(cx) {
                self.commit(index, SelectValueChangeReason::Keyboard, window, cx);
            }
        } else {
            self.state.update(cx, |state, _| {
                state.requested_navigation = CollectionNavigation::First;
                state.pointer_origin = None;
            });
            self.request_open(true, SelectOpenChangeReason::Keyboard, window, cx);
        }
    }

    fn type_character(&self, character: char, window: &mut Window, cx: &mut App) {
        let mut bytes = [0; 4];
        self.type_text(character.encode_utf8(&mut bytes), window, cx);
    }

    fn type_text(&self, text: &str, window: &mut Window, cx: &mut App) {
        if self.is_composing(window, cx) || text.is_empty() || text.chars().any(char::is_control) {
            return;
        }
        if !self.native_enabled() {
            return;
        }
        let selected = self.items.iter().position(|item| {
            selection_contains_item(&self.selected, &item.value, &self.is_item_equal_to_value)
        });
        let active = self.active_index(cx);
        let matched = self.state.update(cx, |state, _| {
            let entries = self.entries();
            let now = state.clock_origin.elapsed();
            let mut characters = text.chars();
            let character = characters
                .next()
                .expect("nonempty committed typeahead text");
            let result = if characters.next().is_none() {
                state.typing.search(
                    &entries,
                    selected,
                    active,
                    character,
                    now,
                    TYPEAHEAD_TIMEOUT,
                )
            } else {
                state
                    .typing
                    .search_text(&entries, selected, active, text, now, TYPEAHEAD_TIMEOUT)
            };
            state.typing = result.state;
            result.matched
        });
        window.prevent_default();
        cx.stop_propagation();
        if let Some(index) = matched {
            if self.open {
                self.navigate(index, window, cx);
            } else {
                self.commit(index, SelectValueChangeReason::Typeahead, window, cx);
            }
        }
    }

    fn active_index(&self, cx: &App) -> Option<usize> {
        let id = self.state.read(cx).highlighted.as_ref()?;
        self.items.iter().position(|item| &item.id == id)
    }

    fn clear_highlight(&self, cx: &mut App) {
        self.state.update(cx, |runtime, cx| {
            let changed = runtime.highlighted.is_some()
                || runtime.pressed_item.is_some()
                || runtime.pending_reveal.is_some();
            runtime.highlighted = None;
            runtime.pressed_item = None;
            runtime.pending_reveal = None;
            if changed {
                cx.notify();
            }
        });
    }

    fn navigate(&self, index: usize, window: &mut Window, cx: &mut App) {
        if self.disabled || !self.items[index].enabled {
            return;
        }
        self.state.update(cx, |state, cx| {
            state.pending_reveal = Some(self.items[index].id.clone());
            cx.notify();
        });
        self.highlight(index, window, cx);
    }
}

/// A controlled, unstyled select with typed values and application-owned parts.
/// The caller accepts or rejects value and open requests. Focus and highlight are
/// independent of the selected value. IDs and values must be unique within the root.
#[derive(IntoElement)]
pub struct Select<T: Clone + PartialEq + 'static> {
    id: ElementId,
    element: Div,
    selected: Selection<T>,
    is_item_equal_to_value: ItemEquality<T>,
    open: bool,
    disabled: bool,
    read_only: bool,
    highlight_item_on_hover: bool,
    trigger: Option<SelectTrigger>,
    positioner: SelectPositioner,
    popup: SelectPopup,
    list: SelectList,
    scroll_up_arrow: Option<SelectScrollUpArrow>,
    scroll_down_arrow: Option<SelectScrollDownArrow>,
    entries: Vec<SelectEntry<T>>,
    label: Option<SharedString>,
    on_open_change: Option<OpenChange>,
    on_value_change: Option<ValueChange<T>>,
    field: Option<FieldControlBinding>,
    modality: PopupModality,
    exit: PopupExit,
    actions: Option<PopupActions>,
}

impl<T: Clone + PartialEq + 'static> Select<T> {
    pub fn new(id: impl Into<ElementId>, selected: Selection<T>, open: bool) -> Self {
        Self {
            id: id.into(),
            element: div(),
            selected,
            is_item_equal_to_value: Rc::new(|item, value| item == value),
            open,
            disabled: false,
            read_only: false,
            highlight_item_on_hover: true,
            trigger: None,
            positioner: SelectPositioner::new(),
            popup: SelectPopup::new("select-popup"),
            list: SelectList::new("select-list"),
            scroll_up_arrow: None,
            scroll_down_arrow: None,
            entries: Vec::new(),
            label: None,
            on_open_change: None,
            on_value_change: None,
            field: None,
            modality: PopupModality::Modal,
            exit: PopupExit::Immediate,
            actions: None,
        }
    }
    /// Matches a registered item to a controlled value. Arguments are item, then value.
    /// Multiple-selection dirty state also compares current and initial entries in order.
    /// Defaults to `PartialEq`; this does not normalize or suppress raw value updates.
    pub fn is_item_equal_to_value(mut self, compare: impl Fn(&T, &T) -> bool + 'static) -> Self {
        self.is_item_equal_to_value = Rc::new(compare);
        self
    }
    pub fn trigger(mut self, trigger: SelectTrigger) -> Self {
        self.trigger = Some(trigger);
        self
    }
    pub fn positioner(mut self, positioner: SelectPositioner) -> Self {
        self.positioner = positioner;
        self
    }
    pub fn popup(mut self, popup: SelectPopup) -> Self {
        self.popup = popup;
        self
    }
    pub fn list(mut self, list: SelectList) -> Self {
        self.list = list;
        self
    }
    pub fn item(mut self, item: SelectItem<T>) -> Self {
        self.entries.push(SelectEntry::Item(item));
        self.validate_entries();
        self
    }
    pub fn group(mut self, group: SelectGroup<T>) -> Self {
        self.entries.push(SelectEntry::Group(group));
        self.validate_entries();
        self
    }
    pub fn separator(mut self, separator: SelectSeparator) -> Self {
        self.entries.push(SelectEntry::Separator(separator));
        self.validate_entries();
        self
    }
    pub fn scroll_up_arrow(mut self, arrow: SelectScrollUpArrow) -> Self {
        self.scroll_up_arrow = Some(arrow);
        self
    }
    pub fn scroll_down_arrow(mut self, arrow: SelectScrollDownArrow) -> Self {
        self.scroll_down_arrow = Some(arrow);
        self
    }
    fn validate_entries(&self) {
        let mut ids = HashSet::new();
        let mut values = Vec::new();
        for entry in &self.entries {
            assert!(
                ids.insert(entry.id()),
                "Select {}: duplicate entry id {}",
                self.id,
                entry.id()
            );
            for item in entry.items() {
                if matches!(entry, SelectEntry::Group(_)) {
                    assert!(
                        ids.insert(&item.id),
                        "Select {}: duplicate item id {}",
                        self.id,
                        item.id
                    );
                }
                assert!(
                    !values.contains(&&item.value),
                    "Select {}: duplicate item value",
                    self.id
                );
                values.push(&item.value);
            }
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
    /// Whether pointer movement over an option moves its highlight.
    pub fn highlight_item_on_hover(mut self, enabled: bool) -> Self {
        self.highlight_item_on_hover = enabled;
        self
    }
    pub fn modality(mut self, modality: PopupModality) -> Self {
        self.modality = modality;
        self
    }
    pub fn exit(mut self, exit: PopupExit) -> Self {
        self.exit = exit;
        self
    }
    pub fn actions(mut self, actions: &PopupActions) -> Self {
        self.actions = Some(actions.clone());
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, SelectOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(change));
        self
    }
    pub fn on_value_change(
        mut self,
        change: impl Fn(&Selection<T>, SelectValueChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_value_change = Some(Rc::new(change));
        self
    }
}
impl<T: Clone + PartialEq + 'static> Styled for Select<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl<T: Clone + PartialEq + 'static> FieldControl for Select<T> {
    type Value = Selection<T>;
    fn field_value(&self) -> Selection<T> {
        self.selected.clone()
    }
    fn field_is_dirty(&self, current: &Selection<T>, initial: &Selection<T>) -> bool {
        match (current, initial) {
            (Selection::Single(current), Selection::Single(initial)) => current != initial,
            (Selection::Multiple(current), Selection::Multiple(initial)) => {
                current.len() != initial.len()
                    || current
                        .iter()
                        .zip(initial)
                        .any(|(current, initial)| !(self.is_item_equal_to_value)(current, initial))
            }
            _ => true,
        }
    }

    fn field_filled(&self) -> bool {
        match &self.selected {
            Selection::Single(value) => value.is_some(),
            Selection::Multiple(values) => !values.is_empty(),
        }
    }
    fn field_disabled(&self) -> bool {
        self.disabled
    }
    fn field_label_behavior(&self) -> FieldLabelBehavior {
        FieldLabelBehavior::Focus
    }
    fn with_field(mut self, binding: FieldControlBinding) -> Self {
        self.disabled |= binding.disabled();
        self.field = Some(match self.field.take() {
            Some(parent) => binding.compose_with(parent),
            None => binding,
        });
        self
    }
}

impl<T: Clone + PartialEq + 'static> RenderOnce for Select<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        ensure_keyboard_bindings(cx);
        assert!(
            self.exit != PopupExit::Manual || self.actions.is_some(),
            "Select {}: manual exit requires PopupActions",
            self.id
        );
        self.disabled |= crate::fieldset::controls_disabled(window);
        self.positioner.options.min_anchor_width = self.popup.min_anchor_width;
        let multiple = matches!(self.selected, Selection::Multiple(_));
        let text_input_enabled = !self.disabled && (self.open || (!self.read_only && !multiple));
        let mut trigger = self
            .trigger
            .take()
            .expect("Select requires a SelectTrigger")
            .control;
        let trigger_disabled = self.disabled || trigger.disabled;
        let state =
            window.use_keyed_state((self.id.clone(), "select-runtime"), cx, |_, cx| Runtime {
                trigger_focus: cx.focus_handle(),
                handles: HashMap::new(),
                text_bounds: HashMap::new(),
                row_bounds: HashMap::new(),
                scroll: ScrollHandle::new(),
                pending_reveal: None,
                value_bounds: Rc::new(TextMeasurement::new()),
                highlighted: None,
                typing: Typeahead::new(),
                ime: None,
                ime_blur: None,
                clock_origin: Instant::now(),
                accepted_open: false,
                multiple,
                requested_navigation: CollectionNavigation::First,
                pointer_origin: None,
                opened_at: None,
                pressed_item: None,
            });
        let items: Rc<Vec<_>> = Rc::new(
            self.entries
                .iter()
                .flat_map(SelectEntry::items)
                .map(|item| OptionInfo {
                    id: item.id.clone(),
                    value: item.value.clone(),
                    label: item.label.clone(),
                    enabled: !self.disabled && !item.control.disabled,
                })
                .collect(),
        );
        let selected_index = items.iter().position(|item| {
            selection_contains_item(&self.selected, &item.value, &self.is_item_equal_to_value)
        });
        let selected_values: Vec<_> = match &self.selected {
            Selection::Single(value) => value.iter().collect(),
            Selection::Multiple(values) => {
                assert!(
                    values
                        .iter()
                        .enumerate()
                        .all(|(index, value)| !values[..index].contains(value)),
                    "Select {}: duplicate selected value",
                    self.id
                );
                values.iter().collect()
            }
        };
        let selected_labels: Rc<[SharedString]> = selected_values
            .into_iter()
            .map(|value| {
                items
                    .iter()
                    .find(|item| (self.is_item_equal_to_value)(&item.value, value))
                    .unwrap_or_else(|| {
                        panic!(
                            "Select {}: selected value must have a registered item",
                            self.id
                        )
                    })
                    .label
                    .clone()
            })
            .collect::<Vec<_>>()
            .into();
        let selected_text: Option<SharedString> = (!selected_labels.is_empty()).then(|| {
            selected_labels
                .iter()
                .map(SharedString::as_ref)
                .collect::<Vec<_>>()
                .join(", ")
                .into()
        });
        let (initial_focus, just_opened) = state.update(cx, |runtime, cx| {
            if runtime.ime.as_ref().is_some_and(|ime| {
                !text_input_enabled
                    || !ime.focus.is_focused(window)
                    || (ime.focus == runtime.trigger_focus && trigger_disabled)
                    || runtime.handles.iter().any(|(id, focus)| {
                        *focus == ime.focus
                            && !items.iter().any(|item| item.id == *id && item.enabled)
                    })
            }) {
                runtime.ime = None;
            }
            runtime
                .handles
                .retain(|id, _| items.iter().any(|item| &item.id == id));
            runtime
                .text_bounds
                .retain(|id, _| items.iter().any(|item| &item.id == id));
            runtime
                .row_bounds
                .retain(|id, _| items.iter().any(|item| &item.id == id));
            for item in items.iter() {
                runtime
                    .handles
                    .entry(item.id.clone())
                    .or_insert_with(|| cx.focus_handle());
                runtime
                    .text_bounds
                    .entry(item.id.clone())
                    .or_insert_with(|| Rc::new(TextMeasurement::new()));
                runtime
                    .row_bounds
                    .entry(item.id.clone())
                    .or_insert_with(|| Rc::new(TextMeasurement::new()));
            }
            let opened = self.open && !runtime.accepted_open;
            if opened {
                let entries = items
                    .iter()
                    .map(|item| CollectionItem {
                        text: &item.label,
                        enabled: item.enabled,
                    })
                    .collect::<Vec<_>>();
                let index = selected_index
                    .filter(|index| items[*index].enabled)
                    .or_else(|| navigation_target(&entries, None, runtime.requested_navigation));
                runtime.highlighted = index.map(|index| items[index].id.clone());
                runtime.pending_reveal = runtime.highlighted.clone();
                runtime.opened_at = Some(Instant::now());
            }
            if runtime.accepted_open != self.open || runtime.multiple != multiple {
                runtime.typing = runtime.typing.reset();
                runtime.ime = None;
            }
            runtime.accepted_open = self.open;
            runtime.multiple = multiple;
            if !self.open {
                runtime.pressed_item = None;
                runtime.pending_reveal = None;
            }
            let focus = opened
                .then(|| {
                    runtime
                        .highlighted
                        .as_ref()
                        .and_then(|id| runtime.handles.get(id))
                        .cloned()
                })
                .flatten();
            (focus, opened)
        });
        let popup = PopupHandle::for_element((self.id.clone(), "popup").into(), window, cx);
        if let Some(actions) = &self.actions {
            actions.attach(&popup);
        }
        let behavior = Rc::new(Behavior {
            state: state.clone(),
            popup: popup.clone(),
            items,
            selected: self.selected.clone(),
            is_item_equal_to_value: self.is_item_equal_to_value.clone(),
            open: self.open,
            disabled: self.disabled,
            read_only: self.read_only,
            text_input_enabled,
            highlight_item_on_hover: self.highlight_item_on_hover,
            on_open_change: self.on_open_change,
            on_value_change: self.on_value_change,
            field: self.field.clone(),
        });
        let trigger_focus = state.read(cx).trigger_focus.clone();
        let mut focus_options = PopupFocusOptions::new(PopupFocusPolicy::Composite);
        focus_options.final_target = if trigger_disabled {
            PopupFocusTarget::None
        } else {
            PopupFocusTarget::Default
        };
        let dismiss_change = behavior.on_open_change.clone();
        let dismiss_enabled = self.open;
        popup.synchronize_with_focus(
            if self.open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            self.exit,
            self.modality,
            focus_options,
            trigger_focus.clone(),
            Rc::new(move |reason, window, cx| {
                if dismiss_enabled && let Some(change) = &dismiss_change {
                    change(false, SelectOpenChangeReason::Dismiss(reason), window, cx);
                }
            }),
            None,
            window,
            cx,
        );
        if let Some(focus) = initial_focus {
            let mounted = state.downgrade();
            let opening = popup.clone();
            window.on_next_frame(move |window, cx| {
                if mounted.upgrade().is_some() && opening.presence().is_interactive() {
                    focus.focus(window, cx);
                }
            });
        }
        trigger = trigger
            .disabled(trigger_disabled)
            .track_focus(&trigger_focus);
        if let Some(field) = &self.field {
            trigger = trigger.with_field(field.clone());
        }
        if let Some(label) = self.label {
            trigger = trigger.accessibility_label(label);
        }
        let list_id: SharedString = format!("select-{:?}-list", state.entity_id()).into();
        trigger.element = trigger
            .element
            .role(Role::ComboBox)
            .aria_expanded(self.open)
            .aria_read_only(self.read_only)
            .aria_has_popup(Some(gpui::accesskit::HasPopup::Listbox))
            .aria_controls(list_id.clone());
        if let Some(text) = &selected_text {
            trigger.element = trigger.element.aria_value(text.clone());
        }
        if !trigger_disabled {
            trigger.element = behavior.with_keyboard(trigger.element, &trigger_focus, window);
        }
        let pointer_behavior = behavior.clone();
        let a11y_behavior = behavior.clone();
        let measured_popup = popup.clone();
        trigger.element = trigger
            .element
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                if trigger_disabled {
                    return;
                }
                window.prevent_default();
                cx.stop_propagation();
                pointer_behavior.state.update(cx, |runtime, _| {
                    runtime.pointer_origin = Some(event.position);
                    runtime.requested_navigation = CollectionNavigation::First;
                });
                if pointer_behavior.open {
                    pointer_behavior
                        .popup
                        .dismiss(PopupDismissReason::TriggerPress, window, cx);
                } else {
                    pointer_behavior.request_open(
                        true,
                        SelectOpenChangeReason::Pointer,
                        window,
                        cx,
                    );
                }
            })
            .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                if trigger_disabled {
                    return;
                }
                if a11y_behavior.open {
                    a11y_behavior
                        .popup
                        .dismiss(PopupDismissReason::TriggerPress, window, cx);
                } else {
                    a11y_behavior.request_open(
                        true,
                        SelectOpenChangeReason::Accessibility,
                        window,
                        cx,
                    );
                }
            })
            .on_prepainted(move |bounds, window, _| measured_popup.measure_trigger(bounds, window));
        let trigger = trigger.render(DisabledFocus::RetainCurrent, window, cx);
        let trigger = if trigger_disabled {
            trigger.into_any_element()
        } else {
            behavior.native_input(trigger, trigger_focus.clone())
        };
        let value_owner = ValueOwner::new::<T>(state.entity_id(), self.id.clone());
        let typed_value = ValueContext {
            owner: state.entity_id(),
            value: Rc::new(self.selected.clone()),
        };
        let value_context = TextContext {
            text: selected_text,
            selected: !selected_labels.is_empty(),
            labels: selected_labels,
            measurement: state.read(cx).value_bounds.clone(),
        };
        let mut root = self.element.id(self.id).child(ElementContextScope::new(
            typed_value,
            text_scope(value_context, trigger),
        ));
        if !popup.presence().is_present() {
            return ElementContextScope::new(value_owner, root).into_any_element();
        }
        let highlighted = state.read(cx).highlighted.clone();
        let list_padding = self.list.scroll_padding;
        let mut list = self
            .list
            .element
            .min_h_0()
            .role(Role::ListBox)
            .accessibility_id(list_id)
            .aria_read_only(self.read_only)
            .aria_multiselectable(matches!(self.selected, Selection::Multiple(_)))
            .scroll_padding(list_padding)
            .flex()
            .flex_col();
        let render_option = |index: usize,
                             item: SelectItem<T>,
                             window: &mut Window,
                             cx: &mut App|
         -> AnyElement {
            let selected =
                selection_contains_item(&self.selected, &item.value, &self.is_item_equal_to_value);
            let active = highlighted.as_ref() == Some(&item.id);
            let item_focus = state.read(cx).handles[&item.id].clone();
            let row_measurement = state.read(cx).row_bounds[&item.id].clone();
            let item_state = SelectItemState {
                selected,
                highlighted: active,
                disabled: !behavior.items[index].enabled,
            };
            if let Some(field) = &self.field
                && !self.disabled
                && !item.control.disabled
            {
                field.register_focus(&item_focus);
            }
            let text_context = TextContext {
                text: Some(item.label.clone()),
                labels: vec![item.label.clone()].into(),
                selected,
                measurement: state.read(cx).text_bounds[&item.id].clone(),
            };
            let mut control = item
                .control
                .flex_none()
                .disabled(self.disabled || !behavior.items[index].enabled)
                .track_focus(&item_focus)
                .tab_stop(active);
            if selected && let Some(style) = item.selected_style {
                control.style().refine(&style);
            }
            if active && let Some(style) = item.highlighted_style {
                control.style().refine(&style);
            }
            control.element = behavior.with_keyboard(control.element, &item_focus, window);
            let pointer_down = behavior.clone();
            let pointer_up = behavior.clone();
            let pointer_move = behavior.clone();
            let accessible = behavior.clone();
            let item_id = item.id;
            control.element = control
                .element
                .role(Role::ListBoxOption)
                .aria_selected(selected)
                .aria_label(item.label)
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    if !pointer_down.items[index].enabled {
                        return;
                    }
                    pointer_down.state.update(cx, |runtime, _| {
                        runtime.pressed_item = Some(item_id.clone())
                    });
                    pointer_down.highlight(index, window, cx);
                })
                .on_mouse_up(MouseButton::Left, move |event, window, cx| {
                    if !pointer_up.items[index].enabled {
                        return;
                    }
                    let allow = {
                        let runtime = pointer_up.state.read(cx);
                        runtime.pressed_item.as_ref() == Some(&pointer_up.items[index].id)
                            || runtime
                                .opened_at
                                .is_some_and(|opened| opened.elapsed() >= POINTER_SELECTION_DELAY)
                            || runtime.pointer_origin.is_some_and(|origin| {
                                let y = f32::from(event.position.y - origin.y);
                                y * y >= 64.
                            })
                    };
                    if allow {
                        cx.stop_propagation();
                        pointer_up.commit(index, SelectValueChangeReason::Pointer, window, cx);
                    }
                })
                .on_mouse_move(move |_, window, cx| {
                    if pointer_move.highlight_item_on_hover && pointer_move.items[index].enabled {
                        pointer_move.highlight(index, window, cx);
                    }
                })
                .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                    accessible.commit(index, SelectValueChangeReason::Accessibility, window, cx)
                });
            MeasuredElement {
                child: ElementContextScope::new(
                    item_state,
                    item_text_scope(
                        text_context,
                        if behavior.items[index].enabled {
                            behavior.native_input(
                                control.render(DisabledFocus::RetainCurrent, window, cx),
                                item_focus.clone(),
                            )
                        } else {
                            control
                                .render(DisabledFocus::RetainCurrent, window, cx)
                                .into_any_element()
                        },
                    ),
                )
                .into_any_element(),
                measurement: row_measurement,
            }
            .into_any_element()
        };
        let mut option_index = 0;
        for entry in self.entries {
            match entry {
                SelectEntry::Item(item) => {
                    list = list.child(render_option(option_index, item, window, cx));
                    option_index += 1;
                }
                SelectEntry::Group(group) => {
                    let mut element = group
                        .element
                        .role(Role::Group)
                        .flex()
                        .flex_col()
                        .flex_none();
                    if let Some(label) = group.label {
                        let (caption, text) = label.into_parts();
                        element = element.aria_label(text).child(caption);
                    }
                    for item in group.items {
                        element = element.child(render_option(option_index, item, window, cx));
                        option_index += 1;
                    }
                    list = list.child(element);
                }
                SelectEntry::Separator(separator) => {
                    list = list.child(separator.element.flex_none())
                }
            }
        }
        let (scroll, reveal, row_layouts) = state.update(cx, |runtime, _| {
            let reveal = runtime
                .pending_reveal
                .take()
                .map(|id| runtime.row_bounds[&id].layout_id.clone());
            let rows = behavior
                .items
                .iter()
                .map(|item| runtime.row_bounds[&item.id].layout_id.clone())
                .collect::<Vec<_>>();
            (runtime.scroll.clone(), reveal, rows)
        });
        let mut controller = ScrollViewport::new(
            ("select-viewport", state.entity_id()).into(),
            scroll,
            window,
            cx,
        )
        .scroll_padding(list_padding);
        if let Some(reveal) = reveal
            && !(just_opened && self.positioner.align_item_with_trigger)
        {
            controller = controller.reveal(reveal, gpui::ScrollStrategy::Nearest);
        }
        let viewport = controller.clone().element(list, cx);
        let mut surface = popup.decorate_popup(
            self.popup
                .element
                .occlude()
                .relative()
                .flex()
                .flex_col()
                .min_h_0()
                .child(viewport),
        );
        surface = behavior.with_keyboard(surface, &popup.focus_handle(), window);
        if let Some(arrow) = self.scroll_up_arrow {
            let (element, keep_mounted) = arrow.into_parts();
            let interaction = behavior.clone();
            surface = surface.child(
                controller
                    .arrow(
                        element
                            .absolute()
                            .top(px(0.))
                            .left(px(0.))
                            .right(px(0.))
                            .flex_none(),
                        ScrollDirection::Up,
                        keep_mounted,
                        row_layouts.clone(),
                        cx,
                    )
                    .on_interaction(move |_, cx| interaction.clear_highlight(cx)),
            );
        }
        if let Some(arrow) = self.scroll_down_arrow {
            let (element, keep_mounted) = arrow.into_parts();
            let interaction = behavior.clone();
            surface = surface.child(
                controller
                    .arrow(
                        element
                            .absolute()
                            .bottom(px(0.))
                            .left(px(0.))
                            .right(px(0.))
                            .flex_none(),
                        ScrollDirection::Down,
                        keep_mounted,
                        row_layouts,
                        cx,
                    )
                    .on_interaction(move |_, cx| interaction.clear_highlight(cx)),
            );
        }
        let surface = behavior.native_input(surface, popup.focus_handle());
        let text_index = selected_index.or_else(|| (!behavior.items.is_empty()).then_some(0));
        if self.positioner.align_item_with_trigger
            && let Some(index) = text_index
        {
            let runtime = state.read(cx);
            let target = runtime.text_bounds[&behavior.items[index].id]
                .layout_id
                .clone();
            let alignment = if just_opened {
                PopupScrollAlignment::Initialize(controller.clone())
            } else {
                PopupScrollAlignment::Preserve(controller.clone())
            };
            root = root.child(popup.positioned_aligned_scrolled(
                self.positioner.options,
                runtime.value_bounds.window_bounds.clone(),
                target,
                alignment,
                surface,
            ));
        } else {
            root = root.child(popup.positioned(self.positioner.options, surface));
        }
        ElementContextScope::new(value_owner, root).into_any_element()
    }
}

/// Registers native text input without adding a layout box or an accessibility node.
struct TypeaheadElement<T> {
    child: AnyElement,
    behavior: Rc<Behavior<T>>,
    focus: FocusHandle,
}
impl<T: Clone + PartialEq + 'static> IntoElement for TypeaheadElement<T> {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl<T: Clone + PartialEq + 'static> Element for TypeaheadElement<T> {
    type RequestLayoutState = ();
    type PrepaintState = Bounds<Pixels>;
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
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Bounds<Pixels> {
        self.child.prepaint(window, cx);
        window.element_to_window(bounds)
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        bounds: &mut Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
        if self.behavior.native_enabled() && self.focus.is_focused(window) {
            self.behavior.prepare_ime(&self.focus, window, cx);
            window.handle_input(
                &self.focus,
                TypeaheadInput {
                    behavior: self.behavior.clone(),
                    focus: self.focus.clone(),
                    bounds: *bounds,
                },
                cx,
            );
        }
    }
}

struct TypeaheadInput<T> {
    behavior: Rc<Behavior<T>>,
    focus: FocusHandle,
    bounds: Bounds<Pixels>,
}
impl<T: Clone + PartialEq + 'static> TypeaheadInput<T> {
    fn buffer(&self, window: &Window, cx: &App) -> Option<Buffer> {
        if !self.behavior.native_enabled()
            || !self.focus.is_focused(window)
            || !window.is_action_available_in(
                &SelectTypeahead {
                    text: String::new(),
                },
                &self.focus,
            )
        {
            return None;
        }
        self.behavior
            .state
            .read(cx)
            .ime
            .as_ref()
            .filter(|ime| ime.focus == self.focus)
            .map(|ime| ime.buffer.clone())
    }
    fn set_buffer(&self, buffer: Buffer, window: &mut Window, cx: &mut App) {
        self.behavior.state.update(cx, |state, cx| {
            let ime = state
                .ime
                .as_mut()
                .expect("focused Select input must own its IME session");
            assert_eq!(
                ime.focus, self.focus,
                "Select IME session belongs to a different focus owner"
            );
            ime.buffer = buffer;
            cx.notify();
        });
        window.notify_text_input_changed(&self.focus);
        window.notify_text_selection_changed(&self.focus);
    }
    fn commit(&self, text: SharedString, window: &mut Window, cx: &mut App) {
        self.set_buffer(Buffer::new("".into()), window, cx);
        if !text.is_empty() {
            self.focus.dispatch_action(
                &SelectTypeahead {
                    text: text.to_string(),
                },
                window,
                cx,
            );
        }
    }
}
impl<T: Clone + PartialEq + 'static> InputHandler for TypeaheadInput<T> {
    fn selected_text_range(
        &mut self,
        _: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<UTF16Selection> {
        let selection = self.buffer(window, cx)?.selection();
        Some(UTF16Selection {
            range: selection.range,
            reversed: selection.reversed,
        })
    }
    fn marked_text_range(&mut self, window: &mut Window, cx: &mut App) -> Option<Range<usize>> {
        let buffer = self.buffer(window, cx)?;
        buffer
            .marked
            .clone()
            .map(|range| to_utf16(&buffer.text, range))
    }
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<String> {
        let buffer = self.buffer(window, cx)?;
        let range = from_utf16(&buffer.text, range);
        *actual = Some(to_utf16(&buffer.text, range.clone()));
        Some(buffer.text[range].to_owned())
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(buffer) = self.buffer(window, cx) else {
            return;
        };
        let range = buffer.replacement_range(range);
        self.commit(buffer.replace(range, text).text, window, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(buffer) = self.buffer(window, cx) else {
            return;
        };
        let range = buffer.replacement_range(range);
        self.set_buffer(buffer.compose(range, text, selection), window, cx);
    }
    fn unmark_text(&mut self, window: &mut Window, cx: &mut App) {
        let Some(buffer) = self.buffer(window, cx) else {
            return;
        };
        if buffer.marked.is_some() {
            self.commit(buffer.text, window, cx);
        }
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Bounds<Pixels>> {
        self.buffer(window, cx)?;
        Some(self.bounds)
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<usize> {
        None
    }
    fn set_selected_text_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut App) {
        let Some(buffer) = self.buffer(window, cx) else {
            return;
        };
        let range = from_utf16(&buffer.text, range);
        self.set_buffer(buffer.move_to(range.start).select_to(range.end), window, cx);
    }
    fn text_length_utf16(&mut self, window: &mut Window, cx: &mut App) -> Option<usize> {
        Some(self.buffer(window, cx)?.text.encode_utf16().count())
    }
    fn accepts_text_input(&mut self, window: &mut Window, _: &mut App) -> bool {
        self.behavior.native_enabled() && self.focus.is_focused(window)
    }
    fn prefers_ime_for_printable_keys(&mut self, window: &mut Window, cx: &mut App) -> bool {
        self.accepts_text_input(window, cx)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
