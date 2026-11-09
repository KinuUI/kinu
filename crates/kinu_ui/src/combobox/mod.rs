use crate::{
    Input, Selection,
    collection::{CollectionItem, CollectionNavigation, navigation_target},
    input::{TextCommand, TextCommandResult, TextComposite, TextDirection, TextDocument, TextEdit},
    popup::{
        PopupAlign, PopupAxisCollision, PopupDismissReason, PopupExit, PopupFocusOptions,
        PopupFocusPolicy, PopupFocusTarget, PopupHandle, PopupModality, PopupPositionOptions,
        PopupSide, PopupVisibility,
    },
    scroll_area::{MeasuredLayout, ScrollViewport},
};
use gpui::{
    App, Context, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, LayoutId,
    ParentElement, Pixels, Refineable, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, px,
};
use std::{cell::Cell, collections::HashSet, rc::Rc};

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
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxOpenChangeReason {
    Input,
    Keyboard,
    Dismiss(PopupDismissReason),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxValueChangeReason {
    ItemPress,
    InputClear,
    Escape,
}
type QueryChange = Rc<dyn Fn(&SharedString, ComboboxQueryChangeReason, &mut Window, &mut App)>;
type ValueChange<T> = Rc<dyn Fn(&Selection<T>, ComboboxValueChangeReason, &mut Window, &mut App)>;
type OpenChange = Rc<dyn Fn(bool, ComboboxOpenChangeReason, &mut Window, &mut App)>;
type Filter<T> = Rc<dyn Fn(&T, &str, &str) -> bool>;
struct Data<T> {
    id: ElementId,
    layout: Rc<Cell<Option<LayoutId>>>,
    value: T,
    label: SharedString,
    disabled: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ComboboxKind {
    Selection,
    TextSuggestions,
}
struct Runtime<T> {
    kind: ComboboxKind,
    open: bool,
    selection: Selection<T>,
    query: SharedString,
    focus: FocusHandle,
    items: Vec<Data<T>>,
    visible: Vec<usize>,
    active: Option<ElementId>,
    scroll: ScrollHandle,
    pending_reveal: Option<ElementId>,
    document: Option<TextDocument>,
    popup: Option<PopupHandle>,
    query_change: Option<QueryChange>,
    value_change: Option<ValueChange<T>>,
    open_change: Option<OpenChange>,
    pending: Option<CollectionNavigation>,
    generation: u64,
    close_reason: Option<PopupDismissReason>,
}
impl<T: Clone + PartialEq + 'static> Runtime<T> {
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
    fn committed(&mut self, value: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.active = None;
        self.pending_reveal = None;
        self.query_request(value, ComboboxQueryChangeReason::Input, window, cx);
        if value.is_empty()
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
            !value.trim().is_empty(),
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
        self.active = navigation_target(&entries, current, direction)
            .map(|i| self.items[self.visible[i]].id.clone());
        self.pending_reveal = self.active.clone();
        cx.notify();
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
                    Selection::Single(_) => Selection::Single(Some(item.value.clone())),
                    Selection::Multiple(_) => self.selection.toggled(&item.value),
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
        if self.open {
            return Some(CloseRequest {
                popup: self.popup.clone().expect("rendered combobox has a popup"),
                reason: PopupDismissReason::EscapeKey,
            });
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
    items: Vec<ComboboxItem<T>>,
    disabled: bool,
    read_only: bool,
    position: PopupPositionOptions,
    filter: Filter<T>,
    query_change: Option<QueryChange>,
    value_change: Option<ValueChange<T>>,
    open_change: Option<OpenChange>,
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
        Self {
            id: id.into(),
            kind: ComboboxKind::Selection,
            selected,
            query: query.into(),
            open,
            input: None,
            content: None,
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
                side_collision: PopupAxisCollision::FlipThenShift,
                align_collision: PopupAxisCollision::Shift,
            },
            filter: Rc::new(|_, label, query| label.to_lowercase().contains(&query.to_lowercase())),
            query_change: None,
            value_change: None,
            open_change: None,
        }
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
impl<T: Clone + PartialEq + 'static> RenderOnce for Combobox<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = self.input.take().expect("Combobox requires an Input slot");
        let state =
            window.use_keyed_state((self.id.clone(), "combobox-state"), cx, |_, cx| Runtime {
                kind: self.kind,
                open: false,
                selection: Selection::Single(None),
                query: "".into(),
                focus: cx.focus_handle(),
                items: Vec::new(),
                visible: Vec::new(),
                active: None,
                scroll: ScrollHandle::new(),
                pending_reveal: None,
                document: None,
                popup: None,
                query_change: None,
                value_change: None,
                open_change: None,
                pending: None,
                generation: 0,
                close_reason: None,
            });
        let focus = input
            .composite_focus()
            .unwrap_or_else(|| state.read(cx).focus.clone());
        let popup = PopupHandle::for_element((self.id.clone(), "popup").into(), window, cx);
        let mut ids = HashSet::new();
        let closed = state.update(cx, |runtime, _| {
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
            }
            if mode_changed {
                runtime.pending = None;
                runtime.close_reason = None;
            }
            if runtime.query != self.query {
                runtime.pending_reveal = None;
                runtime.active = None;
            }
            runtime.kind = self.kind;
            runtime.open = self.open;
            runtime.query = self.query.clone();
            runtime.selection = self.selected.clone();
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
                        value: item.value.clone(),
                        label: item.label.clone(),
                        disabled: item.disabled,
                    }
                })
                .collect();
            let registered = |value: &T| runtime.items.iter().any(|item| &item.value == value);
            assert!(
                match &self.selected {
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
                    .find(|item| &item.value == value)
                    .map(|item| item.label.clone()),
                Selection::Single(None) | Selection::Multiple(_) => None,
            };
            let bypass = self.kind == ComboboxKind::Selection
                && selected_label.as_ref() == Some(&self.query);
            runtime.visible = runtime
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    bypass || (self.filter)(&item.value, &item.label, self.query.trim())
                })
                .map(|(i, _)| i)
                .collect();
            if runtime
                .active
                .as_ref()
                .is_some_and(|id| !runtime.visible.iter().any(|&i| &runtime.items[i].id == id))
            {
                runtime.active = None;
                runtime.pending_reveal = None;
            }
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
                runtime.active = navigation_target(&entries, None, direction)
                    .map(|i| runtime.items[runtime.visible[i]].id.clone());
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
        let dismissal = state.downgrade();
        popup.synchronize_with_focus(
            if self.open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            PopupExit::Immediate,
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
        let items = self.items;
        let position = self.position;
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
                element = element
                    .role(Role::ComboBox)
                    .aria_has_popup(Some(gpui::accesskit::HasPopup::Listbox))
                    .aria_expanded(open)
                    .aria_controls(list_id.clone())
                    .aria_value(native.text)
                    .on_prepainted(move |bounds, window, _| {
                        measured.measure_trigger(bounds, window)
                    });
                if popup.presence().is_present() {
                    let mut surface = content
                        .expect("Combobox requires a content slot")
                        .id("combobox-content")
                        .flex()
                        .flex_col()
                        .role(Role::ListBox)
                        .aria_multiselectable(multiple)
                        .accessibility_id(list_id);
                    for item in items {
                        let (layout, selected, highlighted) = {
                            let state = state.read(cx);
                            (
                                state
                                    .visible
                                    .iter()
                                    .map(|&i| &state.items[i])
                                    .find(|data| data.id == item.id)
                                    .map(|data| data.layout.clone()),
                                state.selection.contains(&item.value),
                                state.active.as_ref() == Some(&item.id),
                            )
                        };
                        let Some(layout) = layout else {
                            continue;
                        };
                        let facts = ComboboxItemState {
                            selected,
                            highlighted,
                            disabled: disabled || read_only || item.disabled,
                        };
                        let mut row = match item.content {
                            Some(ItemContent::Static(content)) => content,
                            Some(ItemContent::Stateful(content)) => content(facts),
                            None => div().child(item.label.clone()),
                        };
                        if let Some(style) = item.style {
                            row.style().refine(&style(facts));
                        }
                        let choice = item.id.clone();
                        let hover_id = item.id.clone();
                        let hover = state.downgrade();
                        let chosen = state.downgrade();
                        let mut row = row
                            .id(item.id)
                            .role(Role::ListBoxOption)
                            .aria_label(item.label)
                            .aria_disabled(facts.disabled)
                            .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                                window.prevent_default()
                            })
                            .on_hover(move |over, _, cx| {
                                if *over && let Some(state) = hover.upgrade() {
                                    state.update(cx, |state, cx| {
                                        if state.editable(cx) && !state.composing(cx) {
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
                        if state.read(cx).kind == ComboboxKind::Selection {
                            row = row.aria_selected(selected);
                        }
                        if highlighted {
                            row = row.aria_active_descendant();
                        }
                        surface = surface.child(MeasuredLayout::new(row.flex_none(), layout));
                    }
                    let (scroll, reveal) =
                        state.update(cx, |runtime, _| {
                            let reveal =
                                runtime.pending_reveal.take().map(|id| {
                                    runtime.visible.iter().map(|&i| &runtime.items[i])
                                .find(|item| item.id == id)
                                .expect("pending combobox reveal must identify a visible choice")
                                .layout.clone()
                                });
                            (runtime.scroll.clone(), reveal)
                        });
                    let mut viewport = ScrollViewport::new(
                        ("combobox-viewport", state.entity_id()).into(),
                        scroll,
                        window,
                        cx,
                    );
                    if let Some(layout) = reveal {
                        viewport = viewport.reveal(layout, gpui::ScrollStrategy::Nearest);
                    }
                    element = element.child(popup.positioned(
                        position,
                        viewport.element(popup.decorate_passive_popup(surface), cx),
                    ));
                }
                element
            })),
        });
        div().id(self.id).child(input)
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
