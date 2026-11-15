mod presentation;
pub use presentation::{
    ComboboxActionAppearance, ComboboxAppearance, ComboboxChipMotion, ComboboxControlAppearance,
    ComboboxControlPresentation, ComboboxControlState, ComboboxEmptyReason, ComboboxGlyph,
    ComboboxGlyphPresentation, ComboboxIndicatorPresentation, ComboboxListLayers,
    ComboboxListPresentation, ComboboxPartsPresentation, ComboboxRowPresentation,
};

use crate::{
    Button, Input, Selection,
    collection::{CollectionItem, CollectionNavigation, navigation_target},
    input::{TextCommand, TextCommandResult, TextComposite, TextDirection, TextDocument, TextEdit},
    popup::{
        PopupAlign, PopupAxisCollision, PopupDismissReason, PopupExit, PopupFocusOptions,
        PopupFocusPolicy, PopupFocusTarget, PopupHandle, PopupModality, PopupMotion,
        PopupMotionAxes, PopupPositionOptions, PopupSide, PopupVisibility,
    },
    scroll_area::{MeasuredLayout, ScrollViewport, ScrollViewportPresentation},
};
use gpui::{
    App, Context, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, LayoutId,
    ParentElement, Pixels, Refineable, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, px,
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChipOperation {
    Previous,
    Next,
    Remove,
    Input,
    Open,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct ChipCommand {
    operation: ChipOperation,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct ChipText {
    text: SharedString,
}
fn chip_text_action(text: &str) -> Option<ChipText> {
    (!text.is_empty() && !text.chars().any(char::is_control)).then(|| ChipText {
        text: text.to_owned().into(),
    })
}
struct ChipCommandBindings;
impl gpui::Global for ChipCommandBindings {}
fn ensure_chip_command_bindings(cx: &mut App) {
    if cx.has_global::<ChipCommandBindings>() {
        return;
    }
    cx.bind_keys(
        [
            ("left", ChipOperation::Previous),
            ("right", ChipOperation::Next),
            ("backspace", ChipOperation::Remove),
            ("delete", ChipOperation::Remove),
            ("enter", ChipOperation::Input),
            ("space", ChipOperation::Input),
            ("up", ChipOperation::Open),
            ("down", ChipOperation::Open),
        ]
        .map(|(key, operation)| {
            gpui::KeyBinding::new(key, ChipCommand { operation }, Some("ComboboxChip"))
        }),
    );
    cx.set_global(ChipCommandBindings);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComboboxItemState {
    pub selected: bool,
    pub highlighted: bool,
    pub disabled: bool,
}
enum ItemContent {
    Static(Div),
    Stateful(Rc<dyn Fn(ComboboxItemState) -> Div>),
}
/// A typed choice with an explicit accessible/filter label and a visual content slot.
pub struct ComboboxItem<T> {
    id: ElementId,
    value: T,
    label: SharedString,
    content: Option<ItemContent>,
    disabled: bool,
    style: Option<Rc<dyn Fn(ComboboxItemState) -> StyleRefinement>>,
}
impl<T> ComboboxItem<T> {
    pub fn new(id: impl Into<ElementId>, value: T, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value,
            label: label.into(),
            content: None,
            disabled: false,
            style: None,
        }
    }
    pub fn content(mut self, content: Div) -> Self {
        self.content = Some(ItemContent::Static(content));
        self
    }
    /// Builds visual content from the same accepted facts used by the row style.
    pub fn content_with_state(
        mut self,
        content: impl Fn(ComboboxItemState) -> Div + 'static,
    ) -> Self {
        self.content = Some(ItemContent::Stateful(Rc::new(content)));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(ComboboxItemState) -> StyleRefinement + 'static,
    ) -> Self {
        self.style = Some(Rc::new(style));
        self
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxQueryChangeReason {
    Input,
    Selection,
    Dismiss,
    Clear,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxOpenChangeReason {
    Input,
    Keyboard,
    TriggerPress,
    Dismiss(PopupDismissReason),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxValueChangeReason {
    ItemPress,
    QueryCommit,
    Create,
    InputClear,
    Clear,
    ChipRemove,
    Escape,
}
type QueryChange = Rc<dyn Fn(&SharedString, ComboboxQueryChangeReason, &mut Window, &mut App)>;
type ValueChange<T> = Rc<dyn Fn(&Selection<T>, ComboboxValueChangeReason, &mut Window, &mut App)>;
type OpenChange = Rc<dyn Fn(bool, ComboboxOpenChangeReason, &mut Window, &mut App)>;
type Filter<T> = Rc<dyn Fn(&T, &str, &str) -> bool>;
type Create<T> = Rc<dyn Fn(&str, &mut Window, &mut App) -> Option<ComboboxItem<T>>>;
type CreateLabel = Rc<dyn Fn(&str) -> SharedString>;
#[derive(Clone)]
enum ChoiceKind<T> {
    Item(T),
    Create(SharedString),
}
impl<T> ChoiceKind<T> {
    fn item(&self) -> Option<&T> {
        match self {
            Self::Item(value) => Some(value),
            Self::Create(_) => None,
        }
    }
}
type ControlFrame = Box<
    dyn FnOnce(
        gpui::Stateful<Div>,
        &ComboboxControlPresentation,
        &mut Window,
        &mut App,
    ) -> gpui::Stateful<Div>,
>;
struct Data<T> {
    id: ElementId,
    layout: Rc<Cell<Option<LayoutId>>>,
    value: ChoiceKind<T>,
    label: SharedString,
    disabled: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ComboboxKind {
    Selection,
    TextSuggestions,
}
/// Typed parsing and formatting rules for an editable single selection.
/// `initial_reference` only chooses an initial candidate when no value/query exists;
/// it never replaces invalid input or emits a value.
pub struct ComboboxCustomValues<T> {
    parse: Rc<dyn Fn(&str) -> Option<T>>,
    format: Rc<dyn Fn(&T) -> SharedString>,
    distance: Rc<dyn Fn(&T, &T) -> u64>,
    initial_reference: T,
}
impl<T> ComboboxCustomValues<T> {
    pub fn new(
        parse: impl Fn(&str) -> Option<T> + 'static,
        format: impl Fn(&T) -> SharedString + 'static,
        distance: impl Fn(&T, &T) -> u64 + 'static,
        initial_reference: T,
    ) -> Self {
        Self {
            parse: Rc::new(parse),
            format: Rc::new(format),
            distance: Rc::new(distance),
            initial_reference,
        }
    }
}
struct Runtime<T> {
    kind: ComboboxKind,
    open: bool,
    selection: Selection<T>,
    query: SharedString,
    focus: FocusHandle,
    chip_focus: HashMap<ElementId, FocusHandle>,
    pending_chip_focus: Option<(ElementId, Option<ElementId>)>,
    items: Vec<Data<T>>,
    visible: Vec<usize>,
    active: Option<ElementId>,
    scroll: ScrollHandle,
    pending_reveal: Option<ElementId>,
    virtual_list: Option<gpui::ListState>,
    virtual_ids: Vec<ElementId>,
    virtual_generation: u64,
    document: Option<TextDocument>,
    popup: Option<PopupHandle>,
    query_change: Option<QueryChange>,
    value_change: Option<ValueChange<T>>,
    open_change: Option<OpenChange>,
    pending: Option<CollectionNavigation>,
    generation: u64,
    close_reason: Option<PopupDismissReason>,
    control_hovered: bool,
    keyboard_origin: bool,
    open_session: u64,
    selection_revision: u64,
    initial_selection: Selection<T>,
    custom: Option<Rc<ComboboxCustomValues<T>>>,
    create: Option<Create<T>>,
    empty_reason: Option<ComboboxEmptyReason>,
    query_dirty: bool,
    last_nonempty_popup_height: Option<Pixels>,
    focus_subscription: Option<gpui::Subscription>,
    blur_subscription: Option<gpui::Subscription>,
}
impl<T: Clone + PartialEq + 'static> Runtime<T> {
    fn control_is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
            || self
                .chip_focus
                .values()
                .any(|focus| focus.is_focused(window))
    }
    fn selected_chip_ids(&self) -> Vec<ElementId> {
        match &self.selection {
            Selection::Single(_) => Vec::new(),
            Selection::Multiple(values) => values
                .iter()
                .filter_map(|value| {
                    self.items
                        .iter()
                        .find(|item| item.value.item().is_some_and(|item| item == value))
                        .map(|item| item.id.clone())
                })
                .collect(),
        }
    }
    fn focus_chip(&self, id: Option<&ElementId>, window: &mut Window, cx: &mut App) {
        match id.and_then(|id| self.chip_focus.get(id)) {
            Some(focus) => focus.focus(window, cx),
            None => self.focus.focus(window, cx),
        }
    }
    fn sync_chip_focus(&mut self, visible: bool, window: &mut Window, cx: &mut Context<Self>) {
        let ids = if visible {
            self.selected_chip_ids()
        } else {
            Vec::new()
        };
        if let Some((removed, target)) = self.pending_chip_focus.take() {
            // Controlled changes decide whether removal happened before focus moves.
            if !ids.contains(&removed) {
                self.focus_chip(target.as_ref(), window, cx);
            }
        } else if self
            .chip_focus
            .iter()
            .any(|(id, focus)| focus.is_focused(window) && !ids.contains(id))
        {
            self.focus.focus(window, cx);
        }
        self.chip_focus.retain(|id, _| ids.contains(id));
        for id in ids {
            self.chip_focus
                .entry(id)
                .or_insert_with(|| cx.focus_handle().tab_stop(false));
        }
        if let Some(document) = &self.document {
            document.set_composite_text_focus(
                self.chip_focus
                    .values()
                    .find(|focus| focus.is_focused(window))
                    .cloned(),
                cx,
            );
        }
    }
    fn request_chip_removal(&self, value: &T, window: &mut Window, cx: &mut App) -> bool {
        if !self.editable(cx) || self.composing(cx) {
            return false;
        }
        let Selection::Multiple(values) = &self.selection else {
            return false;
        };
        let Some(change) = &self.value_change else {
            return false;
        };
        change(
            &Selection::Multiple(
                values
                    .iter()
                    .filter(|selected| *selected != value)
                    .cloned()
                    .collect(),
            ),
            ComboboxValueChangeReason::ChipRemove,
            window,
            cx,
        );
        true
    }
    fn chip_command(
        &mut self,
        operation: ChipOperation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable(cx) || self.composing(cx) {
            return;
        }
        let ids = self.selected_chip_ids();
        let Some(index) = ids.iter().position(|id| {
            self.chip_focus
                .get(id)
                .is_some_and(|focus| focus.is_focused(window))
        }) else {
            cx.propagate();
            return;
        };
        match operation {
            ChipOperation::Previous => {
                self.focus_chip(index.checked_sub(1).and_then(|i| ids.get(i)), window, cx)
            }
            ChipOperation::Next => self.focus_chip(ids.get(index + 1), window, cx),
            ChipOperation::Input => self.focus.focus(window, cx),
            ChipOperation::Open => {
                self.open_request(true, ComboboxOpenChangeReason::Keyboard, window, cx);
                self.focus.focus(window, cx);
            }
            ChipOperation::Remove => {
                let target = if index + 1 < ids.len() {
                    ids.get(index + 1)
                } else {
                    index.checked_sub(1).and_then(|i| ids.get(i))
                }
                .cloned();
                let value = self
                    .items
                    .iter()
                    .find(|item| item.id == ids[index])
                    .expect("focused chip retains its registered item")
                    .value
                    .item()
                    .expect("focused chip is a registered item")
                    .clone();
                self.pending_chip_focus = Some((ids[index].clone(), target));
                if !self.request_chip_removal(&value, window, cx) {
                    self.pending_chip_focus = None;
                }
            }
        }
        cx.notify();
    }
    fn commit_query(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(policy) = &self.custom else {
            return false;
        };
        if !self.query_dirty || self.composing(cx) || !self.editable(cx) {
            return false;
        }
        let query = self
            .document
            .as_ref()
            .and_then(|doc| doc.state(cx))
            .map(|doc| doc.text)
            .expect("editable combobox retains its native input document");
        self.query_dirty = false;
        let Some(value) = (policy.parse)(&query) else {
            return false;
        };
        if let Some(change) = &self.value_change {
            change(
                &Selection::Single(Some(value)),
                ComboboxValueChangeReason::QueryCommit,
                window,
                cx,
            );
        }
        true
    }
    fn nearest_custom(&mut self) {
        let Some(policy) = &self.custom else {
            return;
        };
        let target = (policy.parse)(&self.query)
            .or_else(|| match &self.selection {
                Selection::Single(value) => value.clone(),
                Selection::Multiple(_) => None,
            })
            .unwrap_or_else(|| policy.initial_reference.clone());
        self.active = self
            .visible
            .iter()
            .copied()
            .filter(|&index| !self.items[index].disabled)
            .min_by_key(|&index| {
                (policy.distance)(
                    self.items[index]
                        .value
                        .item()
                        .expect("custom candidates are registered items"),
                    &target,
                )
            })
            .map(|index| self.items[index].id.clone());
        self.pending_reveal = self.active.clone();
    }
    fn editable(&self, cx: &App) -> bool {
        self.document
            .as_ref()
            .and_then(|d| d.state(cx))
            .is_some_and(|d| d.editable)
    }
    fn composing(&self, cx: &App) -> bool {
        self.document
            .as_ref()
            .and_then(|d| d.state(cx))
            .is_some_and(|d| d.composing)
    }
    fn has_selection(&self) -> bool {
        match &self.selection {
            Selection::Single(value) => value.is_some(),
            Selection::Multiple(values) => !values.is_empty(),
        }
    }
    fn empty_selection(&self) -> Selection<T> {
        match &self.selection {
            Selection::Single(_) => Selection::Single(None),
            Selection::Multiple(_) => Selection::Multiple(Vec::new()),
        }
    }
    fn can_clear_on_escape(&self) -> bool {
        self.has_selection()
            || matches!(self.selection, Selection::Multiple(_)) && !self.query.is_empty()
    }
    fn query_request(
        &self,
        value: &SharedString,
        reason: ComboboxQueryChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if value != &self.query
            && let Some(change) = &self.query_change
        {
            change(value, reason, window, cx)
        }
    }
    fn open_request(
        &self,
        open: bool,
        reason: ComboboxOpenChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if open != self.open
            && let Some(change) = &self.open_change
        {
            change(open, reason, window, cx)
        }
    }
    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editable(cx) || self.composing(cx) {
            return;
        }
        if self.has_selection()
            && let Some(change) = &self.value_change
        {
            change(
                &self.empty_selection(),
                ComboboxValueChangeReason::Clear,
                window,
                cx,
            );
        }
        self.query_request(&"".into(), ComboboxQueryChangeReason::Clear, window, cx);
        self.focus.focus(window, cx);
        cx.notify();
    }
    fn remove_chip(&mut self, value: &T, window: &mut Window, cx: &mut Context<Self>) {
        if self.request_chip_removal(value, window, cx) {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }
    fn committed(&mut self, value: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.active = None;
        self.pending_reveal = None;
        self.query_dirty = self.custom.is_some();
        self.query_request(value, ComboboxQueryChangeReason::Input, window, cx);
        if self.custom.is_none()
            && value.is_empty()
            && matches!(self.selection, Selection::Single(Some(_)))
            && let Some(change) = &self.value_change
        {
            change(
                &Selection::Single(None),
                ComboboxValueChangeReason::InputClear,
                window,
                cx,
            )
        }
        self.open_request(
            self.custom.is_some() || !value.trim().is_empty(),
            ComboboxOpenChangeReason::Input,
            window,
            cx,
        );
        cx.notify();
    }
    fn navigate(
        &mut self,
        direction: CollectionNavigation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.composing(cx) {
            return;
        }
        self.keyboard_origin = true;
        if !self.focus.is_focused(window) || !self.editable(cx) {
            cx.propagate();
            return;
        }
        if !self.open {
            self.pending = Some(direction);
            self.open_request(true, ComboboxOpenChangeReason::Keyboard, window, cx);
            return;
        }
        let entries: Vec<_> = self
            .visible
            .iter()
            .map(|&i| CollectionItem {
                text: &self.items[i].label,
                enabled: !self.items[i].disabled,
            })
            .collect();
        let current = self
            .active
            .as_ref()
            .and_then(|id| self.visible.iter().position(|&i| &self.items[i].id == id));
        let next = if self.custom.is_some() {
            match (current, direction) {
                (Some(index), CollectionNavigation::Previous) => (0..index)
                    .rev()
                    .find(|&candidate| entries[candidate].enabled)
                    .or(Some(index)),
                (Some(index), CollectionNavigation::Next) => ((index + 1)..entries.len())
                    .find(|&candidate| entries[candidate].enabled)
                    .or(Some(index)),
                _ => navigation_target(&entries, current, direction),
            }
        } else {
            navigation_target(&entries, current, direction)
        };
        self.active = next
            .and_then(|i| self.visible.get(i))
            .map(|&i| self.items[i].id.clone());
        self.pending_reveal = self.active.clone();
        if self.custom.is_some()
            && let Some(index) = next.and_then(|i| self.visible.get(i))
        {
            self.query_dirty = true;
            let label = (self
                .custom
                .as_ref()
                .expect("custom navigation policy")
                .format)(
                self.items[*index]
                    .value
                    .item()
                    .expect("custom candidates are registered items"),
            );
            self.query_request(&label, ComboboxQueryChangeReason::Input, window, cx);
        }
        cx.notify();
    }
    fn create_selection(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<CloseRequest> {
        let create = self
            .create
            .as_ref()
            .expect("a create row retains its callback")
            .clone();
        let item = create(query, window, cx)?;
        let requested = match &self.selection {
            Selection::Single(_) => Selection::Single(Some(item.value)),
            Selection::Multiple(values) => {
                let mut next = values.clone();
                if !next.contains(&item.value) {
                    next.push(item.value);
                }
                Selection::Multiple(next)
            }
        };
        if let Some(change) = &self.value_change {
            change(&requested, ComboboxValueChangeReason::Create, window, cx);
        }
        Some(CloseRequest {
            popup: self.popup.clone().expect("rendered combobox has a popup"),
            reason: PopupDismissReason::Selection,
        })
    }
    fn select(
        &mut self,
        id: &ElementId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<CloseRequest> {
        if self.composing(cx) || !self.editable(cx) {
            return None;
        }
        let item = self
            .visible
            .iter()
            .map(|&i| &self.items[i])
            .find(|item| &item.id == id && !item.disabled)?;
        let value = match &item.value {
            ChoiceKind::Item(value) => value.clone(),
            ChoiceKind::Create(query) => {
                let query = query.clone();
                return self.create_selection(&query, window, cx);
            }
        };
        self.query_dirty = false;
        let should_close = match self.kind {
            ComboboxKind::TextSuggestions => {
                self.query_request(
                    &item.label,
                    ComboboxQueryChangeReason::Selection,
                    window,
                    cx,
                );
                true
            }
            ComboboxKind::Selection => {
                let requested = match &self.selection {
                    Selection::Single(_) => Selection::Single(Some(value.clone())),
                    Selection::Multiple(_) => self.selection.toggled(&value),
                };
                if let Some(change) = &self.value_change {
                    change(&requested, ComboboxValueChangeReason::ItemPress, window, cx);
                }
                matches!(self.selection, Selection::Single(_)) || !self.query.trim().is_empty()
            }
        };
        should_close.then(|| CloseRequest {
            popup: self.popup.clone().expect("rendered combobox has a popup"),
            reason: PopupDismissReason::Selection,
        })
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<CloseRequest> {
        if self.composing(cx) {
            return None;
        }
        if !self.open || !self.focus.is_focused(window) || !self.editable(cx) {
            cx.propagate();
            return None;
        }
        if self.custom.is_some() && self.query_dirty {
            self.commit_query(window, cx);
            return Some(CloseRequest {
                popup: self.popup.clone().expect("rendered combobox has a popup"),
                reason: PopupDismissReason::Selection,
            });
        }
        if let Some(id) = self.active.clone() {
            self.select(&id, window, cx)
        } else {
            self.open_request(false, ComboboxOpenChangeReason::Keyboard, window, cx);
            cx.propagate();
            None
        }
    }
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<CloseRequest> {
        if self.composing(cx) {
            return None;
        }
        if !self.focus.is_focused(window) {
            cx.propagate();
            return None;
        }
        if self.custom.is_some() {
            self.query_dirty = false;
        }
        if self.open {
            return Some(CloseRequest {
                popup: self.popup.clone().expect("rendered combobox has a popup"),
                reason: PopupDismissReason::EscapeKey,
            });
        }
        if self.custom.is_some() {
            cx.propagate();
            return None;
        }
        if self.can_clear_on_escape() && self.editable(cx) {
            if self.has_selection()
                && let Some(change) = &self.value_change
            {
                change(
                    &self.empty_selection(),
                    ComboboxValueChangeReason::Escape,
                    window,
                    cx,
                );
            }
            self.query_request(&"".into(), ComboboxQueryChangeReason::Dismiss, window, cx);
        } else {
            cx.propagate();
        }
        None
    }
    fn command(
        &mut self,
        command: &TextCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (TextCommandResult, Option<CloseRequest>) {
        match *command {
            TextCommand::MoveHorizontal {
                direction: TextDirection::Previous,
                modifiers,
            } if !modifiers.modified()
                && self.focus.is_focused(window)
                && self.editable(cx)
                && !self.composing(cx)
                && self
                    .document
                    .as_ref()
                    .and_then(|document| document.state(cx))
                    .is_some_and(|document| document.selection == (0..0)) =>
            {
                let ids = self.selected_chip_ids();
                if let Some(id) = ids.last().filter(|id| self.chip_focus.contains_key(*id)) {
                    self.focus_chip(Some(id), window, cx);
                    cx.notify();
                    (TextCommandResult::Handled, None)
                } else {
                    (TextCommandResult::ContinueToInput, None)
                }
            }
            TextCommand::Delete {
                direction: TextDirection::Previous,
                modifiers,
            } if !modifiers.modified()
                && self.query.is_empty()
                && self.focus.is_focused(window)
                && self.editable(cx)
                && !self.composing(cx) =>
            {
                if let Selection::Multiple(values) = &self.selection
                    && let Some(value) = values.last().cloned()
                {
                    self.remove_chip(&value, window, cx);
                    return (TextCommandResult::Handled, None);
                }
                (TextCommandResult::ContinueToInput, None)
            }
            TextCommand::MoveVertical {
                direction,
                modifiers,
            } if !modifiers.modified() => {
                if !self.focus.is_focused(window) || !self.editable(cx) {
                    return (TextCommandResult::Propagate, None);
                }
                self.navigate(
                    if direction == TextDirection::Previous {
                        CollectionNavigation::Previous
                    } else {
                        CollectionNavigation::Next
                    },
                    window,
                    cx,
                );
                (TextCommandResult::Handled, None)
            }
            TextCommand::Submit { modifiers } if !modifiers.modified() => {
                if !self.open || !self.focus.is_focused(window) || !self.editable(cx) {
                    return (TextCommandResult::ContinueToInput, None);
                }
                let confirming = self.active.is_some();
                let close = self.enter(window, cx);
                (
                    if confirming {
                        TextCommandResult::Handled
                    } else {
                        TextCommandResult::ContinueToInput
                    },
                    close,
                )
            }
            TextCommand::Cancel { modifiers } if !modifiers.modified() => {
                if !self.focus.is_focused(window) {
                    return (TextCommandResult::Propagate, None);
                }
                if self.open || (self.can_clear_on_escape() && self.editable(cx)) {
                    (TextCommandResult::Handled, self.escape(window, cx))
                } else {
                    (TextCommandResult::ContinueToInput, None)
                }
            }
            _ => (TextCommandResult::ContinueToInput, None),
        }
    }
}
fn present_control_shell<T: Clone + PartialEq + 'static>(
    shell: gpui::Stateful<Div>,
    owner: gpui::WeakEntity<Runtime<T>>,
    popup: PopupHandle,
    frame: Option<ControlFrame>,
    facts: &ComboboxControlPresentation,
    chip_measurement: Option<presentation::ChipFieldMeasurement>,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<Div> {
    let shell = shell
        .on_hover(move |hovered, _, cx| {
            if let Some(owner) = owner.upgrade() {
                owner.update(cx, |state, cx| {
                    if state.control_hovered != *hovered {
                        state.control_hovered = *hovered;
                        cx.notify();
                    }
                });
            }
        })
        .on_prepainted(move |bounds, window, cx| {
            popup.measure_trigger(bounds, window);
            if let Some(measurement) = &chip_measurement {
                measurement.measure(bounds, window, cx);
            }
        });
    match frame {
        Some(frame) => frame(shell, facts, window, cx),
        None => shell,
    }
}
struct CloseRequest {
    popup: PopupHandle,
    reason: PopupDismissReason,
}
impl CloseRequest {
    fn apply(self, window: &mut Window, cx: &mut App) {
        self.popup.dismiss(self.reason, window, cx);
    }
}

/// An editable combobox with application-owned selection, query, and visibility.
#[derive(IntoElement)]
pub struct Combobox<T: Clone + PartialEq + 'static> {
    id: ElementId,
    kind: ComboboxKind,
    selected: Selection<T>,
    query: SharedString,
    open: bool,
    input: Option<Input>,
    content: Option<Div>,
    control_prefix: Option<gpui::AnyElement>,
    control_suffix: Option<gpui::AnyElement>,
    control_frame: Option<ControlFrame>,
    items: Vec<ComboboxItem<T>>,
    disabled: bool,
    read_only: bool,
    position: PopupPositionOptions,
    filter: Filter<T>,
    query_change: Option<QueryChange>,
    value_change: Option<ValueChange<T>>,
    open_change: Option<OpenChange>,
    appearance: Option<ComboboxAppearance>,
    parts_presentation: ComboboxPartsPresentation,
    motion: Option<PopupMotion>,
    motion_axes: PopupMotionAxes,
    list_layers: ComboboxListLayers,
    viewport_presentation: Option<
        Rc<dyn Fn(ScrollViewportPresentation, &mut Window, &mut App) -> ScrollViewportPresentation>,
    >,
    invalid: bool,
    show_trigger: bool,
    show_clear: bool,
    auto_highlight: bool,
    custom: Option<Rc<ComboboxCustomValues<T>>>,
    create: Option<Create<T>>,
    create_label: CreateLabel,
    hide_selected: bool,
    empty: Option<gpui::AnyElement>,
    style: StyleRefinement,
}
impl<T: Clone + PartialEq + 'static> Combobox<T> {
    pub fn new(
        id: impl Into<ElementId>,
        selected: Option<T>,
        query: impl Into<SharedString>,
        open: bool,
    ) -> Self {
        Self::new_selection(id, Selection::Single(selected), query, open)
    }
    /// Creates a controlled single or multiple selection with an independent query.
    pub fn new_selection(
        id: impl Into<ElementId>,
        selected: Selection<T>,
        query: impl Into<SharedString>,
        open: bool,
    ) -> Self {
        let id = id.into();
        let query = query.into();
        Self {
            id: id.clone(),
            kind: ComboboxKind::Selection,
            selected,
            query: query.clone(),
            open,
            input: Some(Input::new((id, "input"), query).preferred_columns(20)),
            content: Some(div()),
            control_prefix: None,
            control_suffix: None,
            control_frame: None,
            items: Vec::new(),
            disabled: false,
            read_only: false,
            position: PopupPositionOptions {
                min_anchor_width: Some(px(0.)),
                side: PopupSide::Bottom,
                align: PopupAlign::Start,
                side_offset: px(0.),
                align_offset: px(0.),
                collision_padding: gpui::Edges::all(px(0.)),
                side_collision: PopupAxisCollision::Flip,
                align_collision: PopupAxisCollision::Shift,
            },
            filter: Rc::new(|_, label, query| label.to_lowercase().contains(&query.to_lowercase())),
            query_change: None,
            value_change: None,
            open_change: None,
            appearance: None,
            parts_presentation: ComboboxPartsPresentation::default(),
            motion: None,
            motion_axes: PopupMotionAxes::Both,
            list_layers: ComboboxListLayers::new(),
            viewport_presentation: None,
            invalid: false,
            show_trigger: true,
            show_clear: false,
            auto_highlight: false,
            custom: None,
            create: None,
            create_label: Rc::new(|query| format!("Create “{query}”").into()),
            hide_selected: false,
            empty: None,
            style: StyleRefinement::default(),
        }
    }
    /// Accepts validated values outside the candidate list. Queries remain editable until
    /// Enter or blur, Escape restores the controlled value, and navigation keeps all candidates.
    pub fn custom_values(mut self, policy: ComboboxCustomValues<T>) -> Self {
        assert!(
            self.create.is_none(),
            "custom value parsing and candidate creation are separate policies"
        );
        assert!(
            matches!(self.selected, Selection::Single(_)),
            "custom values require single selection"
        );
        self.custom = Some(Rc::new(policy));
        self.filter = Rc::new(|_, _, _| true);
        self
    }
    /// Offers a final candidate for a nonempty trimmed query that has no exact label match.
    /// Returning `None` preserves selection, query, and visibility. Before returning `Some`,
    /// the caller must register the returned item in its controlled items for the next render.
    pub fn on_create(
        mut self,
        create: impl Fn(&str, &mut Window, &mut App) -> Option<ComboboxItem<T>> + 'static,
    ) -> Self {
        assert!(
            self.custom.is_none(),
            "candidate creation and custom value parsing are separate policies"
        );
        self.create = Some(Rc::new(create));
        self
    }
    /// Sets the visible and accessible label of the native creation candidate.
    pub fn create_label(mut self, label: impl Fn(&str) -> SharedString + 'static) -> Self {
        self.create_label = Rc::new(label);
        self
    }
    /// Hides selected candidates in multiple mode while retaining their registered values.
    pub fn hide_selected(mut self, hide: bool) -> Self {
        self.hide_selected = hide;
        self
    }
    /// Restricts popup scale motion without changing its measured layout or hit testing.
    pub fn motion_axes(mut self, axes: PopupMotionAxes) -> Self {
        self.motion_axes = axes;
        self
    }
    /// Adds presentation before the input inside the native focus and measurement frame.
    pub fn control_prefix(mut self, prefix: impl IntoElement) -> Self {
        self.control_prefix = Some(prefix.into_any_element());
        self
    }
    /// Adds presentation after the input inside the native focus and measurement frame.
    pub fn control_suffix(mut self, suffix: impl IntoElement) -> Self {
        self.control_suffix = Some(suffix.into_any_element());
        self
    }
    /// Decorates the wired control surface while retaining its native input and popup owner.
    pub fn control_frame(
        mut self,
        frame: impl FnOnce(
            gpui::Stateful<Div>,
            &ComboboxControlPresentation,
            &mut Window,
            &mut App,
        ) -> gpui::Stateful<Div>
        + 'static,
    ) -> Self {
        self.control_frame = Some(Box::new(frame));
        self
    }
    pub fn appearance(mut self, appearance: ComboboxAppearance) -> Self {
        self.appearance = Some(appearance);
        self
    }
    pub fn parts_presentation(mut self, presentation: ComboboxPartsPresentation) -> Self {
        self.parts_presentation = presentation;
        self
    }
    /// Refines existing part renderers without discarding presentation supplied by a styled control.
    pub fn map_parts_presentation(
        mut self,
        update: impl FnOnce(ComboboxPartsPresentation) -> ComboboxPartsPresentation,
    ) -> Self {
        self.parts_presentation = update(self.parts_presentation);
        self
    }
    /// Adds inert decoration around the existing native viewport.
    pub fn list_layers(mut self, layers: ComboboxListLayers) -> Self {
        self.list_layers = layers;
        self
    }
    /// Decorates the original viewport without replacing its scroll or input owner.
    pub fn viewport_presentation(
        mut self,
        present: impl Fn(
            ScrollViewportPresentation,
            &mut Window,
            &mut App,
        ) -> ScrollViewportPresentation
        + 'static,
    ) -> Self {
        self.viewport_presentation = Some(Rc::new(present));
        self
    }
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.motion = Some(motion);
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    pub fn show_trigger(mut self, show: bool) -> Self {
        self.show_trigger = show;
        self
    }
    pub fn auto_highlight(mut self, auto: bool) -> Self {
        self.auto_highlight = auto;
        self
    }
    pub fn show_clear(mut self, show: bool) -> Self {
        self.show_clear = show;
        self
    }
    /// Overrides empty results, taking precedence over a reason-aware part renderer.
    pub fn empty(mut self, empty: impl IntoElement) -> Self {
        self.empty = Some(empty.into_any_element());
        self
    }
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.input = Some(
            self.input
                .take()
                .expect("Combobox owns its input")
                .placeholder(text),
        );
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.input = Some(
            self.input
                .take()
                .expect("Combobox owns its input")
                .accessibility_label(label),
        );
        self
    }
    /// Describes the input without replacing its name, editing state or selected value.
    pub fn accessibility_description(mut self, description: impl Into<SharedString>) -> Self {
        self.input = Some(
            self.input
                .take()
                .expect("Combobox owns its input")
                .accessibility_description(description),
        );
        self
    }
    pub fn input(mut self, input: Input) -> Self {
        self.input = Some(input);
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.content = Some(content);
        self
    }
    pub fn item(mut self, item: ComboboxItem<T>) -> Self {
        self.items.push(item);
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = ComboboxItem<T>>) -> Self {
        self.items.extend(items);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
    pub fn side(mut self, side: PopupSide) -> Self {
        self.position.side = side;
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.position.align = align;
        self
    }
    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.position.side_offset = offset;
        self
    }
    /// Replaces case-insensitive substring matching without changing value equality.
    pub fn filter(mut self, filter: impl Fn(&T, &str, &str) -> bool + 'static) -> Self {
        self.filter = Rc::new(filter);
        self
    }
    pub fn on_query_change(
        mut self,
        change: impl Fn(&SharedString, ComboboxQueryChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.query_change = Some(Rc::new(change));
        self
    }
    pub fn on_value_change(
        mut self,
        change: impl Fn(&Option<T>, ComboboxValueChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        assert!(
            matches!(self.selected, Selection::Single(_)),
            "Combobox {:?}: on_value_change accepts Single mode; Multiple requires on_selection_change",
            self.id
        );
        self.value_change = Some(Rc::new(move |selection, reason, window, cx| {
            let Selection::Single(selected) = selection else {
                unreachable!("validated single combobox callback requires Single selection")
            };
            change(selected, reason, window, cx);
        }));
        self
    }
    /// Sets the selection proposal handler, replacing any earlier value handler.
    pub fn on_selection_change(
        mut self,
        change: impl Fn(&Selection<T>, ComboboxValueChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.value_change = Some(Rc::new(change));
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, ComboboxOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.open_change = Some(Rc::new(change));
        self
    }
}
impl Combobox<ElementId> {
    pub(crate) fn text_suggestions(
        id: impl Into<ElementId>,
        value: impl Into<SharedString>,
        open: bool,
    ) -> Self {
        let mut combobox = Self::new(id, None, value, open);
        combobox.kind = ComboboxKind::TextSuggestions;
        combobox
    }
}
impl<T: Clone + PartialEq + 'static> Styled for Combobox<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn reusable_combobox_item<T: Clone>(item: &ComboboxItem<T>) -> ComboboxItem<T> {
    let content = match &item.content {
        None => None,
        Some(ItemContent::Stateful(render)) => Some(ItemContent::Stateful(render.clone())),
        Some(ItemContent::Static(_)) => unreachable!("static content stays on the owned eager path"),
    };
    ComboboxItem { id: item.id.clone(), value: item.value.clone(), label: item.label.clone(),
        content, disabled: item.disabled, style: item.style.clone() }
}

fn render_combobox_option<T: Clone + PartialEq + 'static>(
    item: ComboboxItem<ChoiceKind<T>>,
    state: &gpui::Entity<Runtime<T>>,
    presentation: Option<&ComboboxAppearance>,
    parts: &ComboboxPartsPresentation,
    disabled: bool,
    read_only: bool,
    open: bool,
    layout: Rc<Cell<Option<LayoutId>>>,
    bounds: Rc<Cell<Option<gpui::Bounds<Pixels>>>>,
    position: usize,
    total: usize,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyElement {
    let (selected, highlighted) = {
        let runtime = state.read(cx);
        (item.value.item().is_some_and(|value| runtime.selection.contains(value)),
            runtime.active.as_ref() == Some(&item.id))
    };
    let facts = ComboboxItemState {
        selected,
        highlighted,
        disabled: disabled || read_only || item.disabled,
    };
    let mut row = match item.content {
        Some(ItemContent::Static(content)) => content,
        Some(ItemContent::Stateful(content)) => content(facts),
        None => {
            let label = match &parts.label {
                Some(render) => render(item.label.clone()),
                None => item.label.clone().into_any_element(),
            };
            let mut text = div().child(label);
            if let Some(p) = presentation {
                text.style().refine(&p.item_text);
            }
            div().child(text)
        }
    };
    if let Some(p) = presentation {
        let caller = row.style().clone();
        let mut style = p.item.clone();
        if selected {
            style.refine(&parts.item_selected);
        }
        if highlighted {
            style.refine(&p.item_highlighted);
        }
        if facts.disabled {
            style.refine(&p.item_disabled);
        }
        row.style().refine(&style);
        row.style().refine(&caller);
        if selected || parts.indicator_keep_mounted {
            let glyph_facts = ComboboxGlyphPresentation {
                id: (item.id.clone(), "indicator").into(),
                selected,
                highlighted,
                disabled: facts.disabled,
                focused: state.read(cx).control_is_focused(window),
                open,
            };
            let selection = {
                let runtime = state.read(cx);
                ComboboxIndicatorPresentation {
                    selected,
                    initially_selected: item.value.item().is_some_and(
                        |value| runtime.initial_selection.contains(value),
                    ),
                    selection_revision: runtime.selection_revision,
                    open_session: runtime.open_session,
                }
            };
            let glyph = if let Some(render) = &parts.indicator {
                render(&glyph_facts, &selection, window, cx)
            } else {
                match &parts.glyph {
                    Some(render) => render(
                        ComboboxGlyph::Indicator,
                        &glyph_facts,
                        window,
                        cx,
                    ),
                    None if selected => (p.glyph)(ComboboxGlyph::Indicator),
                    None => div().into_any_element(),
                }
            };
            let mut indicator = div().child(glyph);
            indicator.style().refine(&p.indicator);
            row = row.child(indicator);
        }
    }
    if let Some(style) = item.style {
        row.style().refine(&style(facts));
    }
    let choice = item.id.clone();
    let hover_id = item.id.clone();
    let hover = state.downgrade();
    let chosen = state.downgrade();
    let mut row = row
        .id(item.id.clone())
        .role(Role::ListBoxOption)
        .aria_position_in_set(position + 1)
        .aria_size_of_set(total)
        .aria_label(item.label)
        .aria_disabled(facts.disabled)
        .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
            window.prevent_default()
        })
        .on_hover(move |over, _, cx| {
            if *over && let Some(state) = hover.upgrade() {
                state.update(cx, |state, cx| {
                    if state.editable(cx) && !state.composing(cx) {
                        state.keyboard_origin = false;
                        state.active = Some(hover_id.clone());
                        cx.notify();
                    }
                });
            }
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            if let Some(state) = chosen.upgrade() {
                let close = state
                    .update(cx, |state, cx| state.select(&choice, window, cx));
                if let Some(close) = close {
                    close.apply(window, cx);
                }
            }
        });
    if let Some(transition) = &parts.item_transition {
        row = row.transition(transition.clone());
    }
    if state.read(cx).kind == ComboboxKind::Selection {
        row = row.aria_selected(selected);
    }
    if highlighted {
        row = row.aria_active_descendant();
    }

    MeasuredLayout::new(row.flex_none(), layout).bounds(bounds).into_any_element()
}

impl<T: Clone + PartialEq + 'static> RenderOnce for Combobox<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut input = self.input.take().expect("Combobox owns its input");
        if let Some(alignment) = self.parts_presentation.input_text_alignment {
            input = input.text_alignment(alignment);
        }
        if self.custom.is_some() {
            input = input.select_all_on_focus(true);
        }
        if let Some(appearance) = &self.appearance {
            let caller = input.style().clone();
            input.style().refine(&appearance.input);
            if self.disabled {
                input.style().refine(&appearance.input_disabled);
            }
            input.style().refine(&caller);
            if let Some(color) = appearance.input_placeholder_color {
                input = input.placeholder_color(color);
            }
        }

        if let Selection::Multiple(values) = &self.selected
            && self.parts_presentation.chip_list.is_some()
        {
            input = input.preferred_columns(self.query.chars().count() + 1);
            input.style().refine(&self.parts_presentation.chip_input);
            if !values.is_empty() {
                input = input.placeholder("");
            }
        }

        ensure_chip_command_bindings(cx);
        let state =
            window.use_keyed_state((self.id.clone(), "combobox-state"), cx, |_, cx| Runtime {
                kind: self.kind,
                open: false,
                selection: Selection::Single(None),
                query: "".into(),
                focus: cx.focus_handle(),
                chip_focus: HashMap::new(),
                pending_chip_focus: None,
                items: Vec::new(),
                visible: Vec::new(),
                active: None,
                scroll: ScrollHandle::new(),
                pending_reveal: None,
                virtual_list: None,
                virtual_ids: Vec::new(),
                virtual_generation: 0,
                document: None,
                popup: None,
                query_change: None,
                value_change: None,
                open_change: None,
                pending: None,
                generation: 0,
                close_reason: None,
                control_hovered: false,
                keyboard_origin: false,
                open_session: 0,
                selection_revision: 0,
                initial_selection: self.selected.clone(),
                custom: self.custom.clone(),
                create: None,
                empty_reason: None,
                query_dirty: false,
                last_nonempty_popup_height: None,
                focus_subscription: None,
                blur_subscription: None,
            });
        let focus = input
            .composite_focus()
            .unwrap_or_else(|| state.read(cx).focus.clone());
        let popup = PopupHandle::for_element((self.id.clone(), "popup").into(), window, cx);
        let create_id: ElementId = ("combobox-create", state.entity_id()).into();
        let mut ids = HashSet::new();
        let closed = state.update(cx, |runtime, cx| {
            let query_changed = runtime.query != self.query;
            let old_visible = runtime.visible.clone();
            let closed = runtime.open && !self.open;
            let opened = !runtime.open && self.open;
            let mode_changed = std::mem::discriminant(&runtime.selection)
                != std::mem::discriminant(&self.selected)
                || runtime.kind != self.kind;
            if runtime.open != self.open || mode_changed {
                runtime.generation = runtime
                    .generation
                    .checked_add(1)
                    .expect("combobox visibility generation overflow");
                runtime.active = None;
                runtime.pending_reveal = None;
            }
            if opened || mode_changed || runtime.query != self.query {
                runtime.scroll.set_offset(gpui::Point::default());
                runtime.virtual_list = None;
                runtime.virtual_ids.clear();
            }
            if mode_changed {
                runtime.pending = None;
                runtime.close_reason = None;
            }
            if runtime.query != self.query {
                runtime.pending_reveal = None;
                runtime.active = None;
            }
            if opened {
                runtime.last_nonempty_popup_height = None;
                runtime.open_session = runtime
                    .open_session
                    .checked_add(1)
                    .expect("combobox open session overflow");
                runtime.initial_selection = self.selected.clone();
            }
            if runtime.selection != self.selected {
                runtime.selection_revision = runtime
                    .selection_revision
                    .checked_add(1)
                    .expect("combobox selection revision overflow");
            }
            runtime.kind = self.kind;
            runtime.custom = self.custom.clone();
            runtime.create = self.create.clone();
            runtime.open = self.open;
            runtime.query = self.query.clone();
            runtime.selection = self.selected.clone();
            if runtime.focus != focus || self.custom.is_none() {
                runtime.focus_subscription = None;
                runtime.blur_subscription = None;
            }
            runtime.focus = focus.clone();
            runtime.popup = Some(popup.clone());
            runtime.query_change = self.query_change.clone();
            runtime.value_change = self.value_change.clone();
            runtime.open_change = self.open_change.clone();
            runtime.items = self
                .items
                .iter()
                .map(|item| {
                    assert!(
                        ids.insert(item.id.clone()),
                        "combobox choice IDs must be unique: {:?}",
                        item.id
                    );
                    Data {
                        id: item.id.clone(),
                        layout: Rc::new(Cell::new(None)),
                        value: ChoiceKind::Item(item.value.clone()),
                        label: item.label.clone(),
                        disabled: item.disabled,
                    }
                })
                .collect();
            runtime.sync_chip_focus(self.appearance.is_some(), window, cx);
            let registered = |value: &T| {
                runtime
                    .items
                    .iter()
                    .any(|item| item.value.item() == Some(value))
            };
            assert!(
                self.custom.is_some()
                    || match &self.selected {
                        Selection::Single(value) => value.as_ref().is_none_or(registered),
                        Selection::Multiple(values) => values.iter().all(registered),
                    },
                "Combobox {:?}: selected values must match registered choices",
                self.id
            );
            let selected_label = match &runtime.selection {
                Selection::Single(Some(value)) => runtime
                    .items
                    .iter()
                    .find(|item| item.value.item() == Some(value))
                    .map(|item| item.label.clone())
                    .or_else(|| self.custom.as_ref().map(|policy| (policy.format)(value))),
                Selection::Single(None) | Selection::Multiple(_) => None,
            };
            let bypass = self.kind == ComboboxKind::Selection
                && selected_label.as_ref() == Some(&self.query);
            let query = self.query.trim();
            runtime.visible = runtime
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    let value = item
                        .value
                        .item()
                        .expect("registered item filter receives a typed value");
                    !(self.hide_selected
                        && matches!(self.selected, Selection::Multiple(_))
                        && self.selected.contains(value))
                        && (bypass || (self.filter)(value, &item.label, query))
                })
                .map(|(i, _)| i)
                .collect();
            let offer_create = self.create.is_some() && !query.is_empty() && {
                let normalized_query = query.to_lowercase();
                !runtime
                    .items
                    .iter()
                    .any(|item| item.label.to_lowercase() == normalized_query)
            };
            if offer_create {
                assert!(
                    ids.insert(create_id.clone()),
                    "a registered candidate cannot reuse the native create ID"
                );
                let index = runtime.items.len();
                runtime.items.push(Data {
                    id: create_id.clone(),
                    layout: Rc::new(Cell::new(None)),
                    value: ChoiceKind::Create(query.into()),
                    label: (self.create_label)(query),
                    disabled: false,
                });
                runtime.visible.push(index);
            }
            runtime.empty_reason = if runtime.visible.is_empty() {
                Some(
                    if self.hide_selected
                        && matches!(self.selected, Selection::Multiple(_))
                        && query.is_empty()
                        && !runtime.items.is_empty()
                        && runtime.items.iter().all(|item| {
                            item.value
                                .item()
                                .is_some_and(|value| self.selected.contains(value))
                        })
                    {
                        ComboboxEmptyReason::AllSelected
                    } else {
                        ComboboxEmptyReason::NoMatches
                    },
                )
            } else {
                None
            };
            if runtime
                .active
                .as_ref()
                .is_some_and(|id| !runtime.visible.iter().any(|&i| &runtime.items[i].id == id))
            {
                runtime.active = None;
                runtime.pending_reveal = None;
            }
            let navigating = runtime.pending.is_some();
            if self.open
                && let Some(direction) = runtime.pending.take()
            {
                let entries: Vec<_> = runtime
                    .visible
                    .iter()
                    .map(|&i| CollectionItem {
                        text: &runtime.items[i].label,
                        enabled: !runtime.items[i].disabled,
                    })
                    .collect();
                if self.custom.is_some() {
                    runtime.nearest_custom();
                } else {
                    runtime.active = navigation_target(&entries, None, direction)
                        .map(|i| runtime.items[runtime.visible[i]].id.clone());
                    runtime.pending_reveal = runtime.active.clone();
                }
            }
            if self.custom.is_some()
                && self.open
                && !runtime.composing(cx)
                && (query_changed || opened || old_visible != runtime.visible)
                && !navigating
            {
                runtime.nearest_custom();
            }
            if self.auto_highlight
                && self.custom.is_none()
                && !self.disabled
                && !self.read_only
                && self.open
                && !runtime.composing(cx)
                && (query_changed || old_visible != runtime.visible || opened)
                && !navigating
            {
                runtime.active = runtime
                    .visible
                    .iter()
                    .copied()
                    .find(|&index| !runtime.items[index].disabled)
                    .map(|index| runtime.items[index].id.clone());
                runtime.pending_reveal = runtime.active.clone();
            }
            (closed && self.kind == ComboboxKind::Selection).then(|| {
                (
                    runtime.generation,
                    selected_label.unwrap_or_else(|| "".into()),
                    runtime.close_reason.take(),
                )
            })
        });
        if self.custom.is_some() && state.read(cx).focus_subscription.is_none() {
            let owner = state.downgrade();
            let focus_subscription = window.on_focus_in(&focus, cx, move |window, cx| {
                if let Some(owner) = owner.upgrade() {
                    owner.update(cx, |runtime, cx| {
                        if runtime.custom.is_some() && runtime.editable(cx) {
                            runtime.open_request(
                                true,
                                ComboboxOpenChangeReason::TriggerPress,
                                window,
                                cx,
                            );
                        }
                    });
                }
            });
            let owner = state.downgrade();
            let blur_subscription = window.on_focus_out(&focus, cx, move |_, window, cx| {
                if let Some(owner) = owner.upgrade() {
                    owner.update(cx, |runtime, cx| {
                        runtime.commit_query(window, cx);
                        runtime.open_request(
                            false,
                            ComboboxOpenChangeReason::TriggerPress,
                            window,
                            cx,
                        );
                    });
                }
            });
            state.update(cx, |runtime, _| {
                runtime.focus_subscription = Some(focus_subscription);
                runtime.blur_subscription = Some(blur_subscription);
            });
        }
        if let Some((generation, label, reason)) = closed {
            let owner = state.downgrade();
            window.defer(cx, move |window, cx| {
                if let Some(state) = owner.upgrade() {
                    state.update(cx, |state, cx| {
                        if !state.open && state.generation == generation {
                            state.query_request(
                                &label,
                                if reason == Some(PopupDismissReason::Selection) {
                                    ComboboxQueryChangeReason::Selection
                                } else {
                                    ComboboxQueryChangeReason::Dismiss
                                },
                                window,
                                cx,
                            );
                        }
                    });
                }
            });
        }
        popup.configure_presentation(self.motion.clone(), None, window, cx);
        popup.configure_motion_axes(self.motion_axes);
        let exit = match &self.motion {
            Some(motion) if !cx.reduce_motion() => PopupExit::Timed(motion.exit.duration),
            _ => PopupExit::Immediate,
        };
        let dismissal = state.downgrade();
        popup.synchronize_with_focus(
            if self.open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            exit,
            PopupModality::NonModal,
            PopupFocusOptions {
                policy: PopupFocusPolicy::Editable,
                initial: PopupFocusTarget::None,
                final_target: PopupFocusTarget::None,
            },
            focus.clone(),
            Rc::new(move |reason, window, cx| {
                if let Some(state) = dismissal.upgrade() {
                    state.update(cx, |state, cx| {
                        if state.custom.is_some()
                            && !matches!(
                                reason,
                                PopupDismissReason::EscapeKey | PopupDismissReason::Selection
                            )
                        {
                            state.commit_query(window, cx);
                        }
                        state.close_reason = Some(reason);
                        state.open_request(
                            false,
                            ComboboxOpenChangeReason::Dismiss(reason),
                            window,
                            cx,
                        );
                    });
                }
            }),
            None,
            window,
            cx,
        );
        let list_id: SharedString = format!("combobox-{:?}-list", state.entity_id()).into();
        let open = self.open;
        let multiple = matches!(self.selected, Selection::Multiple(_));
        let commit = state.downgrade();
        let decorated = state.downgrade();
        let commands = state.downgrade();
        let query = self.query.clone();
        let disabled = self.disabled;
        let read_only = self.read_only;
        let content = self.content.take();
        let control_prefix = self.control_prefix.take();
        let control_suffix = self.control_suffix.take();
        let control_frame = self.control_frame.take();
        let has_control_slots = control_prefix.is_some()
            || control_suffix.is_some()
            || control_frame.is_some()
            || self.parts_presentation.control_prefix.is_some();
        let appearance = self.appearance.clone();
        let parts = self.parts_presentation.clone();
        let viewport_presentation = self.viewport_presentation;
        let list_layers = self.list_layers;
        let mut control_style = self.style.clone();
        if control_style.size.width.is_some() {
            control_style.size.width = Some(gpui::relative(1.).into());
        }
        if control_style.size.height.is_some() {
            control_style.size.height = Some(gpui::relative(1.).into());
        }
        control_style.min_size = Default::default();
        control_style.max_size = Default::default();
        let invalid = self.invalid;
        let show_trigger = self.show_trigger;
        let show_clear = self.show_clear;
        let empty = self.empty.take();
        let chips = match &self.selected {
            Selection::Single(_) => Vec::new(),
            Selection::Multiple(values) => values
                .iter()
                .filter_map(|value| {
                    self.items
                        .iter()
                        .find(|item| &item.value == value)
                        .map(|item| (item.id.clone(), value.clone(), item.label.clone()))
                })
                .collect::<Vec<_>>(),
        };

        let mut items: Vec<ComboboxItem<ChoiceKind<T>>> = self
            .items
            .into_iter()
            .map(|item| ComboboxItem {
                id: item.id,
                value: ChoiceKind::Item(item.value),
                label: item.label,
                content: item.content,
                disabled: item.disabled,
                style: item.style,
            })
            .collect();
        if let Some((id, query, label)) = state.read(cx).items.iter().find_map(|item| {
            if let ChoiceKind::Create(query) = &item.value {
                Some((item.id.clone(), query.clone(), item.label.clone()))
            } else {
                None
            }
        }) {
            items.push(ComboboxItem::new(id, ChoiceKind::Create(query), label));
        }
        let mut position = self.position;
        if appearance.is_some() {
            position.min_anchor_width = Some(px(0.));
            popup.prefer_anchor_width();
        }

        let shell_focus = focus.clone();
        let input = input.composite(TextComposite {
            value: query,
            focus,
            disabled,
            read_only,
            on_edit: Rc::new(move |text, edit, window, cx| {
                if let Some(state) = commit.upgrade() {
                    state.update(cx, |state, cx| match edit {
                        TextEdit::Commit => state.committed(text, window, cx),
                        TextEdit::Preedit => {
                            state.active = None;
                            state.pending_reveal = None;
                            if !text.trim().is_empty() {
                                state.open_request(
                                    true,
                                    ComboboxOpenChangeReason::Input,
                                    window,
                                    cx,
                                );
                            }
                            cx.notify();
                        }
                    });
                }
            }),
            on_command: Rc::new(move |command, window, cx| {
                let Some(state) = commands.upgrade() else {
                    return TextCommandResult::Propagate;
                };
                let (result, close) =
                    state.update(cx, |state, cx| state.command(command, window, cx));
                if let Some(close) = close {
                    close.apply(window, cx);
                }
                result
            }),
            decorate: Some(Box::new(move |mut element, document, window, cx| {
                let Some(state) = decorated.upgrade() else {
                    return element;
                };
                state.update(cx, |state, _| state.document = Some(document.clone()));
                let native = document
                    .state(cx)
                    .expect("rendering Input retains its document");
                let measured = popup.clone();
                let presentation = appearance.as_ref();

                element = element
                    .role(Role::ComboBox)
                    .aria_has_popup(Some(gpui::accesskit::HasPopup::Listbox))
                    .aria_expanded(open)
                    .aria_controls(list_id.clone())
                    .aria_value(native.text)
                    .aria_invalid(invalid);
                if state.read(cx).custom.is_some() {
                    let clicked = state.downgrade();
                    element = element.on_click(move |_, window, cx| {
                        if let Some(owner) = clicked.upgrade() {
                            owner.update(cx, |runtime, cx| {
                                if runtime.editable(cx) && !runtime.composing(cx) {
                                    runtime.open_request(
                                        true,
                                        ComboboxOpenChangeReason::TriggerPress,
                                        window,
                                        cx,
                                    );
                                }
                            });
                        }
                    });
                }
                if presentation.is_none() && !has_control_slots {
                    element = element.on_prepainted(move |bounds, window, _| {
                        measured.measure_trigger(bounds, window)
                    });
                }

                if popup.presence().is_present() {
                    let mut surface = content
                        .expect("Combobox owns its content")
                        .id("combobox-content")
                        .flex()
                        .flex_col();
                    let mut list = div()
                        .id("combobox-list")
                        .relative()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .role(Role::ListBox)
                        .aria_multiselectable(multiple)
                        .accessibility_id(list_id);
                    let caller = surface.style().clone();
                    if let Some(p) = presentation {
                        surface.style().refine(&p.popup);
                        surface.style().refine(&caller);
                        list.style().refine(&p.list);
                        let mut spacing = p.popup.clone();
                        spacing.refine(&p.list);
                        spacing.refine(&caller);
                        list.style().padding = spacing.padding;
                    } else {
                        list.style().padding = caller.padding;
                    }
                    surface = surface.p(px(0.));
                    if parts.retain_empty_height && state.read(cx).visible.is_empty() {
                        if let Some(height) = state.read(cx).last_nonempty_popup_height {
                            surface = surface.min_h(height);
                        }
                        list = list.p(px(0.));
                    }

                    let visible_layouts = {
                        let runtime = state.read(cx);
                        runtime
                            .visible
                            .iter()
                            .map(|&index| {
                                let item = &runtime.items[index];
                                (item.id.clone(), item.layout.clone())
                            })
                            .collect::<HashMap<_, _>>()
                    };
                    let mut measured_rows = Vec::new();
                    let mut row_cells = HashMap::new();
                    for item in &items {
                        if let Some(layout) = visible_layouts.get(&item.id) {
                            let selected = item.value.item().is_some_and(|value| state.read(cx).selection.contains(value));
                            let bounds = Rc::new(Cell::new(None));
                            measured_rows.push((item.id.clone(), disabled || read_only || item.disabled, selected, bounds.clone()));
                            row_cells.insert(item.id.clone(), (layout.clone(), bounds, measured_rows.len() - 1));
                        }
                    }
                    let reusable = !measured_rows.is_empty() && items.iter()
                        .all(|item| !matches!(&item.content, Some(ItemContent::Static(_))));
                    let mut active_list = None;
                    if reusable {
                        let visible_items = items.into_iter().filter(|item| row_cells.contains_key(&item.id)).collect::<Vec<_>>();
                        let ids = visible_items.iter().map(|item| item.id.clone()).collect::<Vec<_>>();
                        let needs_list = { let runtime = state.read(cx); runtime.virtual_list.is_none() || runtime.virtual_ids != ids };
                        let list_state = if needs_list {
                            let first = visible_items.first().expect("nonempty reusable projection");
                            let (layout, bounds, position) = row_cells[&first.id].clone();
                            let mut probe = render_combobox_option(reusable_combobox_item(first), &state, presentation,
                                &parts, disabled, read_only, open, layout, bounds, position, ids.len(), window, cx);
                            let size = probe.layout_as_root(gpui::size(gpui::AvailableSpace::MinContent, gpui::AvailableSpace::MinContent), window, cx);
                            let list_state = gpui::ListState::new(ids.len(), gpui::ListAlignment::Top, window.viewport_size().height)
                                .with_uniform_item_height(size.height);
                            state.update(cx, |runtime, _| {
                                runtime.virtual_ids = ids;
                                runtime.virtual_generation = runtime.virtual_generation.checked_add(1)
                                    .expect("Combobox virtual viewport generation overflow");
                                runtime.virtual_list = Some(list_state.clone());
                            });
                            list_state
                        } else {
                            state.read(cx).virtual_list.as_ref().expect("accepted virtual list").clone()
                        };
                        let row_state = state.clone();
                        let row_appearance = appearance.clone();
                        let row_parts = parts.clone();
                        let padding = list.style().padding.clone();
                        let mut resolved = gpui::Style::default();
                        resolved.refine(list.style());
                        let row_gap = resolved.gap.height;
                        let count = visible_items.len();
                        let mut virtual_rows = gpui::list(list_state.clone(), move |index, window, cx| {
                            let item = &visible_items[index];
                            let (layout, bounds, position) = row_cells[&item.id].clone();
                            let row = render_combobox_option(reusable_combobox_item(item), &row_state, row_appearance.as_ref(),
                                &row_parts, disabled, read_only, open, layout, bounds, position, count, window, cx);
                            let mut container = div().w_full().child(row);
                            if index + 1 < count { container = container.pb(row_gap); }
                            container.into_any_element()
                        }).with_sizing_behavior(gpui::ListSizingBehavior::Infer).w_full().flex_1().min_h_0();
                        virtual_rows.style().padding.top = padding.top;
                        virtual_rows.style().padding.bottom = padding.bottom;
                        list = list.p(px(0.)).gap(px(0.)).child(virtual_rows);
                        list.style().padding.left = padding.left;
                        list.style().padding.right = padding.right;
                        active_list = Some(list_state);
                    } else {
                        state.update(cx, |runtime, _| { runtime.virtual_list = None; runtime.virtual_ids.clear(); });
                        for item in items {
                            let Some((layout, bounds, position)) = row_cells.get(&item.id).cloned() else { continue; };
                            list = list.child(render_combobox_option(item, &state, presentation, &parts,
                                disabled, read_only, open, layout, bounds, position, measured_rows.len(), window, cx));
                        }
                    }
                    let empty = match empty {
                        Some(explicit) => Some(explicit),
                        None => state
                            .read(cx)
                            .empty_reason
                            .and_then(|reason| parts.empty.as_ref().map(|render| render(reason))),
                    };
                    if state.read(cx).visible.is_empty()
                        && let Some(empty) = empty
                    {
                        let mut empty = div().child(empty);
                        if parts.retain_empty_height {
                            empty = empty.my_auto();
                        }
                        if let Some(p) = presentation {
                            empty.style().refine(&p.empty);
                        }
                        list = list.child(empty);
                    }
                    let (scroll, reveal_id) = state.update(cx, |runtime, _| {
                        (runtime.scroll.clone(), runtime.pending_reveal.take())
                    });
                    let (viewport, child) = if let Some(list_state) = &active_list {
                        let viewport_id: ElementId = ("combobox-viewport", state.entity_id()).into();
                        let viewport_id = (viewport_id, format!("list-{}", state.read(cx).virtual_generation)).into();
                        let mut viewport = ScrollViewport::for_list(viewport_id, list_state.clone(), window, cx);
                        if let Some(p) = presentation { viewport = viewport.scroll_padding(p.scroll_padding); }
                        let child = if let Some(id) = &reveal_id {
                            let index = state.read(cx).virtual_ids.iter().position(|candidate| candidate == id)
                                .expect("pending virtual reveal identifies a visible choice");
                            viewport.reveal_list_item(index, measured_rows[index].3.clone(), list, cx)
                        } else {
                            list.into_any_element()
                        };
                        (viewport, child)
                    } else {
                        let mut viewport = ScrollViewport::new(("combobox-viewport", state.entity_id()).into(), scroll, window, cx);
                        if let Some(p) = presentation { viewport = viewport.scroll_padding(p.scroll_padding); }
                        if let Some(id) = reveal_id {
                            let layout = state.read(cx).items.iter().find(|item| item.id == id)
                                .expect("pending combobox reveal identifies a visible choice").layout.clone();
                            viewport = viewport.reveal(layout, gpui::ScrollStrategy::Nearest);
                        }
                        let child = viewport.clone().element(list, cx).into_any_element();
                        (viewport, child)
                    };
                    let child = if list_layers.behind.is_some() || list_layers.above.is_some() {
                        let snapshot_state = state.clone();
                        let snapshot_list = active_list.clone();
                        crate::popup::PresentationLayers {
                            clip: crate::popup::PresentationLayerClip::Viewport,
                            child,
                            behind: list_layers.behind.clone(),
                            above: list_layers.above.clone(),
                            snapshot: Rc::new(move |bounds, window, cx| {
                                let runtime = snapshot_state.read(cx);
                                ComboboxListPresentation {
                                    multiple,
                                    query: runtime.query.clone(),
                                    empty_reason: runtime.empty_reason,
                                    rows: measured_rows
                                        .iter()
                                        .enumerate()
                                        .map(|(index, (id, disabled, selected, bounds))| {
                                            let materialized = snapshot_list.as_ref().is_none_or(|list| {
                                                list.bounds_for_item(index).is_some_and(|row| !row.intersect(&list.viewport_bounds()).is_empty())
                                            });
                                            ComboboxRowPresentation {
                                                id: id.clone(),
                                                bounds: if materialized { bounds.get() } else { None },
                                                enabled: !disabled,
                                                selected: *selected,
                                            }
                                        })
                                        .collect::<Vec<_>>()
                                        .into(),
                                    active_id: runtime.active.clone(),
                                    keyboard_origin: runtime.keyboard_origin,
                                    pointer_position: Some(window.mouse_position()),
                                    viewport_bounds: bounds,
                                    open: runtime.open,
                                    open_session: runtime.open_session,
                                }
                            }),
                        }
                        .into_any_element()
                    } else {
                        child
                    };
                    let child = match &viewport_presentation {
                        Some(present) => {
                            present(viewport.presentation(child), window, cx).into_any_element()
                        }
                        None if active_list.is_some() => viewport.presentation(child).into_any_element(),
                        None => child,
                    };
                    surface = popup.decorate_passive_popup(surface.child(child));
                    let measured = state.clone();
                    let surface =
                        crate::popup::ObserveBounds::new(surface, move |bounds, _, cx| {
                            measured.update(cx, |runtime, _| {
                                if !runtime.visible.is_empty() {
                                    runtime.last_nonempty_popup_height = Some(bounds.size.height);
                                }
                            });
                        });
                    element = element.child(popup.positioned(position, surface));
                }
                if presentation.is_none() && !has_control_slots {
                    return element;
                }
                let control_state = ComboboxControlState {
                    disabled,
                    invalid,
                    multiple,
                    has_chips: !chips.is_empty(),
                };
                let control_facts = ComboboxControlPresentation {
                    control: control_state,
                    hovered: state.read(cx).control_hovered,
                    focused: state.read(cx).control_is_focused(window),
                    open,
                };
                let control_prefix = match (control_prefix, &parts.control_prefix) {
                    (Some(prefix), _) => Some(prefix),
                    (None, Some(render)) => Some(render(&control_facts, window, cx)),
                    (None, None) => None,
                };
                let Some(p) = presentation else {
                    let mut shell = div().id("combobox-shell").flex().items_center();
                    if let Some(prefix) = control_prefix {
                        shell = shell.child(prefix);
                    }
                    shell = shell.child(element);
                    if let Some(suffix) = control_suffix {
                        shell = shell.child(suffix);
                    }
                    return present_control_shell(
                        shell,
                        state.downgrade(),
                        popup.clone(),
                        control_frame,
                        &control_facts,
                        None,
                        window,
                        cx,
                    );
                };
                let control = match &parts.control {
                    Some(render) => render(&control_facts),
                    None => (p.control)(control_state),
                };
                let mut shell = div().id("combobox-shell").flex().items_center();
                shell.style().refine(&control.base);
                if shell_focus.is_focused(window) && (multiple || window.last_input_was_keyboard())
                {
                    shell.style().refine(&control.focus);
                }
                shell.style().refine(&control_style);
                if let Some(transition) = control.transition {
                    shell = shell.transition(transition);
                }
                if let Some(prefix) = control_prefix {
                    shell = shell.child(prefix);
                }
                let chip_motion = if multiple {
                    parts.chip_motion.clone()
                } else {
                    None
                };
                let chip_animations = chip_motion.as_ref().map(|motion| {
                    assert!(
                        parts.chip_list.is_some(),
                        "Animated Combobox chips require a chip_list presentation"
                    );
                    let animation = window.use_keyed_state(
                        ("combobox-chip-motion", state.entity_id()),
                        cx,
                        |_, _| presentation::ChipAnimations::default(),
                    );
                    let selected = chips
                        .iter()
                        .map(|(id, _, label)| (id.clone(), label.clone()))
                        .collect::<Vec<_>>();
                    let now = cx.background_executor().now();
                    animation.update(cx, |animation, _| {
                        animation.synchronize(&selected, motion, now)
                    });
                    animation
                });
                let chip_parent = Rc::new(Cell::new(None));
                let chip_list_bounds = Rc::new(Cell::new(None));
                let mut height_measurement = None;
                if let (Some(animation), Some(motion)) = (&chip_animations, &chip_motion) {
                    let mut resolved = gpui::Style::default();
                    resolved.refine(shell.style());
                    if resolved.size.height == gpui::Length::Auto {
                        height_measurement = Some(presentation::ChipFieldMeasurement {
                            state: animation.clone(),
                            list_bounds: chip_list_bounds.clone(),
                            insets: presentation::ChipHeightInsets {
                                padding: resolved.padding,
                                border: resolved.border_widths,
                            },
                        });
                        let now = cx.background_executor().now();
                        let reduced = cx.reduce_motion();
                        let (height, moving) = animation.update(cx, |animation, _| {
                            animation.sample_height(now, motion, reduced)
                        });
                        if let Some(height) = height
                            && !reduced
                        {
                            shell = shell.h(height);
                        }
                        if moving {
                            presentation::request_chip_frame(animation, window, cx);
                        }
                    }
                }
                let mut chip_list = if multiple {
                    parts.chip_list.as_ref().map(|render| {
                        let mut list = div().id("combobox-chips").role(Role::Toolbar);
                        list.style().refine(&render(&control_facts));
                        list
                    })
                } else {
                    None
                };
                for (item_id, value, label) in chips {
                    let owner = state.downgrade();
                    let mut remove = Button::new((item_id.clone(), "chip-remove"))
                        .flex()
                        .items_center()
                        .justify_center()
                        .accessibility_label(format!("Remove {label}"))
                        .disabled(disabled || read_only)
                        .tab_stop(false)
                        .child((p.glyph)(ComboboxGlyph::ChipRemove))
                        .on_click(move |_, window, cx| {
                            if let Some(state) = owner.upgrade() {
                                state.update(cx, |state, cx| state.remove_chip(&value, window, cx));
                            }
                        });
                    remove.control.element = remove
                        .control
                        .element
                        .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                            window.prevent_default()
                        });
                    remove.style().refine(&p.action);
                    remove.style().refine(&p.chip_remove);
                    remove = remove
                        .hover(|_| {
                            let mut style = p.action_hover.clone();
                            style.refine(&p.chip_remove_hover);
                            style
                        })
                        .focus_visible(|_| p.action_focus.clone())
                        .active(|_| p.action_active.clone());
                    if let Some(transition) = &p.action_transition {
                        remove = remove.transition(transition.clone());
                    }
                    let accessible_label = label.clone();
                    let label = parts.render_chip_label(label);
                    let chip_focus = state
                        .read(cx)
                        .chip_focus
                        .get(&item_id)
                        .expect("selected chip has a focus owner")
                        .clone();
                    let owner = state.downgrade();
                    let typing = state.downgrade();
                    let mut chip = div()
                        .id((item_id.clone(), "chip"))
                        .track_focus(&chip_focus)
                        .tab_stop(false)
                        .key_context("ComboboxChip")
                        .key_text_action(chip_text_action)
                        .on_action(move |action: &ChipText, window, cx| {
                            let document = typing.upgrade().and_then(|owner| {
                                owner
                                    .read(cx)
                                    .editable(cx)
                                    .then(|| owner.read(cx).document.clone())
                                    .flatten()
                            });
                            if let Some(document) = document {
                                document.insert_text(&action.text, window, cx);
                            }
                        })
                        .role(Role::Group)
                        .aria_label(accessible_label)
                        .aria_disabled(disabled)
                        .aria_read_only(read_only)
                        .on_action(move |action: &ChipCommand, window, cx| {
                            if let Some(owner) = owner.upgrade() {
                                owner.update(cx, |runtime, cx| {
                                    runtime.chip_command(action.operation, window, cx)
                                });
                            }
                        })
                        .child(label)
                        .child(remove);
                    chip.style().refine(&p.chip);
                    if disabled {
                        chip.style().refine(&p.chip_disabled);
                    }
                    let chip = match (&chip_animations, &chip_motion) {
                        (Some(animation), Some(motion)) => presentation::ChipFrame::new(
                            chip,
                            &item_id,
                            animation.clone(),
                            chip_parent.clone(),
                            motion.clone(),
                            cx,
                        )
                        .into_any_element(),
                        _ => chip.into_any_element(),
                    };
                    match &mut chip_list {
                        Some(list) => list.extend([chip]),
                        None => shell = shell.child(chip),
                    }
                }
                if let (Some(animation), Some(motion), Some(list)) =
                    (&chip_animations, &chip_motion, &mut chip_list)
                {
                    for (id, label, bounds) in animation.read(cx).retiring() {
                        let label = parts.render_chip_label(label);
                        let mut remove = div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child((p.glyph)(ComboboxGlyph::ChipRemove));
                        remove.style().refine(&p.action);
                        remove.style().refine(&p.chip_remove);
                        let mut chip = div().child(label).child(remove);
                        chip.style().refine(&p.chip);
                        if disabled {
                            chip.style().refine(&p.chip_disabled);
                        }
                        chip = chip
                            .absolute()
                            .left(bounds.origin.x)
                            .top(bounds.origin.y)
                            .w(bounds.size.width)
                            .h(bounds.size.height);
                        list.extend([presentation::ChipFrame::new(
                            crate::popup::InertContent {
                                child: chip.into_any_element(),
                            },
                            &id,
                            animation.clone(),
                            chip_parent.clone(),
                            motion.clone(),
                            cx,
                        )
                        .into_any_element()]);
                    }
                }
                shell = match chip_list {
                    Some(list) => {
                        let list = list.child(element);
                        match chip_animations {
                            Some(_) => shell.child(presentation::ChipListFrame::new(
                                list,
                                chip_parent,
                                chip_list_bounds,
                            )),
                            None => shell.child(list),
                        }
                    }
                    None => shell.child(element),
                };
                if let Some(suffix) = control_suffix {
                    shell = shell.child(suffix);
                }
                let can_clear = show_clear
                    && (state.read(cx).has_selection() || !state.read(cx).query.is_empty());
                let action_kinds = if parts.separate_clear_slot {
                    [
                        show_clear.then_some(ComboboxGlyph::Clear),
                        show_trigger.then_some(ComboboxGlyph::Trigger),
                    ]
                } else {
                    [
                        if can_clear {
                            Some(ComboboxGlyph::Clear)
                        } else {
                            show_trigger.then_some(ComboboxGlyph::Trigger)
                        },
                        None,
                    ]
                };
                for kind in action_kinds.into_iter().flatten() {
                    if kind == ComboboxGlyph::Clear && !can_clear {
                        let mut reserved = div();
                        reserved.style().refine(&p.action);
                        shell = shell.child(reserved);
                        continue;
                    }
                    let owner = state.downgrade();
                    let label = if kind == ComboboxGlyph::Clear {
                        "Clear selection"
                    } else {
                        "Toggle suggestions"
                    };
                    let id = if kind == ComboboxGlyph::Clear {
                        "combobox-clear"
                    } else {
                        "combobox-trigger"
                    };
                    let glyph_facts = ComboboxGlyphPresentation {
                        id: (id, state.entity_id()).into(),
                        selected: false,
                        highlighted: false,
                        disabled: disabled || read_only,
                        focused: state.read(cx).control_is_focused(window),
                        open,
                    };
                    let content = match &parts.glyph {
                        Some(render) => render(kind, &glyph_facts, window, cx),
                        None => (p.glyph)(kind),
                    };
                    let mut glyph = div().flex().items_center().justify_center().child(content);
                    glyph.style().refine(&p.icon);
                    let mut action = Button::new(id)
                        .flex()
                        .items_center()
                        .justify_center()
                        .accessibility_label(label)
                        .disabled(disabled || read_only)
                        .tab_stop(false)
                        .child(glyph)
                        .on_click(move |_, window, cx| {
                            if let Some(state) = owner.upgrade() {
                                state.update(cx, |state, cx| {
                                    if kind == ComboboxGlyph::Clear {
                                        state.clear(window, cx);
                                    } else if state.editable(cx) && !state.composing(cx) {
                                        state.focus.focus(window, cx);
                                        state.open_request(
                                            !state.open,
                                            ComboboxOpenChangeReason::TriggerPress,
                                            window,
                                            cx,
                                        );
                                        cx.notify();
                                    }
                                });
                            }
                        });
                    action.control.element = action
                        .control
                        .element
                        .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                            window.prevent_default()
                        });
                    let appearance = match &parts.action {
                        Some(render) => render(kind),
                        None => ComboboxActionAppearance {
                            base: p.action.clone(),
                            hover: p.action_hover.clone(),
                            active: p.action_active.clone(),
                            focus: p.action_focus.clone(),
                        },
                    };
                    action.style().refine(&appearance.base);
                    action = action.disabled_style(|_| p.action_disabled.clone());
                    if kind == ComboboxGlyph::Clear {
                        action = action.active(|_| appearance.active.clone());
                    }
                    action = action
                        .hover(|_| appearance.hover.clone())
                        .focus_visible(|_| appearance.focus.clone());
                    if let Some(transition) = &p.action_transition {
                        action = action.transition(transition.clone());
                    }
                    shell = shell.child(action);
                }
                present_control_shell(
                    shell,
                    state.downgrade(),
                    popup.clone(),
                    control_frame,
                    &control_facts,
                    height_measurement,
                    window,
                    cx,
                )
            })),
        });
        let mut root = div().id(self.id).child(input);
        if self.appearance.is_none() {
            root.style().refine(&self.style);
        } else {
            root.style().size = self.style.size.clone();
            root.style().min_size = self.style.min_size.clone();
            root.style().max_size = self.style.max_size.clone();
        }
        root
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
