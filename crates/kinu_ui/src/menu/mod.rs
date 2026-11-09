use crate::{
    Button, DisabledFocus, Pressable,
    collection::{CollectionItem, CollectionNavigation, Typeahead, navigation_target},
    popup::{
        CorridorDecision, PointerCorridor, PopupAlign, PopupAxisCollision, PopupDismissReason,
        PopupExit, PopupFocusOptions, PopupFocusPolicy, PopupFocusTarget, PopupHandle,
        PopupModality, PopupPositionOptions, PopupSide, PopupVisibility,
    },
    scroll_area::{MeasuredLayout, ScrollViewport},
};
use gpui::{
    App, Bounds, Context, Div, ElementId, FocusHandle, Global, InteractiveElement, IntoElement,
    KeyBinding, ParentElement, Pixels, Point, Refineable, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, WeakFocusHandle, Window, div, point, px,
    size,
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
    time::{Duration, Instant},
};

/// Presentation facts for one command row. These do not own invocation or focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuItemState {
    pub highlighted: bool,
    pub disabled: bool,
}

/// A command's payload, accessible/search label, and optional visual row content.
pub struct MenuItem<T> {
    id: ElementId,
    value: T,
    label: SharedString,
    content: Option<Div>,
    disabled: bool,
    state_style: Option<Rc<dyn Fn(MenuItemState) -> StyleRefinement>>,
}
impl<T> MenuItem<T> {
    pub fn new(id: impl Into<ElementId>, value: T, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value,
            label: label.into(),
            content: None,
            disabled: false,
            state_style: None,
        }
    }
    /// Replaces the visible row while retaining its explicit accessible/search label.
    pub fn content(mut self, content: Div) -> Self {
        self.content = Some(content);
        self
    }
    /// Disabled commands remain discoverable by keyboard but cannot be invoked.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(MenuItemState) -> StyleRefinement + 'static,
    ) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
}

/// Presentation facts for one submenu entry. Accepted path data owns expansion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuSubmenuState {
    pub highlighted: bool,
    pub disabled: bool,
    pub open: bool,
}

/// A nested command branch with caller-owned row and surface appearance.
pub struct MenuSubmenu<T> {
    id: ElementId,
    label: SharedString,
    row: Option<Div>,
    content: Div,
    entries: Vec<Entry<T>>,
    disabled: bool,
    state_style: Option<Rc<dyn Fn(MenuSubmenuState) -> StyleRefinement>>,
    position: PopupPositionOptions,
}
impl<T> MenuSubmenu<T> {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, content: Div) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            row: None,
            content,
            entries: Vec::new(),
            disabled: false,
            state_style: None,
            position: PopupPositionOptions {
                min_anchor_width: None,
                side: PopupSide::Right,
                align: PopupAlign::Start,
                side_offset: px(0.),
                align_offset: px(0.),
                collision_padding: gpui::Edges::all(px(0.)),
                side_collision: PopupAxisCollision::FlipThenShift,
                align_collision: PopupAxisCollision::Shift,
            },
        }
    }
    /// Replaces visible row content while preserving the explicit label.
    pub fn trigger_content(mut self, row: Div) -> Self {
        self.row = Some(row);
        self
    }
    pub fn item(mut self, item: MenuItem<T>) -> Self {
        self.entries.push(Entry::Command(item));
        self
    }
    pub fn submenu(mut self, submenu: MenuSubmenu<T>) -> Self {
        self.entries.push(Entry::Submenu(submenu));
        self
    }
    pub fn choices<V: Clone + PartialEq + 'static>(mut self, choices: MenuChoices<V>) -> Self {
        self.entries.push(Entry::Choices(choices.into_group()));
        self
    }
    pub fn separator(mut self, content: Div) -> Self {
        self.entries.push(Entry::Separator(content));
        self
    }
    /// Keeps the row discoverable while preventing input from opening it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(MenuSubmenuState) -> StyleRefinement + 'static,
    ) -> Self {
        self.state_style = Some(Rc::new(style));
        self
    }
    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.position.side_offset = offset;
        self
    }
    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.position.align_offset = offset;
        self
    }
}

/// Immutable presentation facts for a menu setting row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuChoiceState {
    pub checked: bool,
    pub highlighted: bool,
    pub disabled: bool,
}

/// One typed setting value and its caller-owned row appearance.
pub struct MenuChoice<V> {
    id: ElementId,
    value: V,
    label: SharedString,
    content: Option<Box<dyn FnOnce(MenuChoiceState) -> Div>>,
    style: Option<Rc<dyn Fn(MenuChoiceState) -> StyleRefinement>>,
    disabled: bool,
    close_on_activate: bool,
}
impl<V> MenuChoice<V> {
    pub fn new(id: impl Into<ElementId>, value: V, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value,
            label: label.into(),
            content: None,
            style: None,
            disabled: false,
            close_on_activate: false,
        }
    }
    /// Replaces only the visual row contents; semantics and input remain menu-owned.
    pub fn content_with_state(
        mut self,
        content: impl FnOnce(MenuChoiceState) -> Div + 'static,
    ) -> Self {
        self.content = Some(Box::new(content));
        self
    }
    pub fn state_style(
        mut self,
        style: impl Fn(MenuChoiceState) -> StyleRefinement + 'static,
    ) -> Self {
        self.style = Some(Rc::new(style));
        self
    }
    /// Keeps the row discoverable while preventing activation.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Requests whole-menu closure after activation, independently of value acceptance.
    /// The default keeps the menu open.
    pub fn close_on_activate(mut self, close: bool) -> Self {
        self.close_on_activate = close;
        self
    }
}

type ChoiceChange<V> = Rc<dyn Fn(&crate::Selection<V>, &mut Window, &mut App)>;

/// Caller-controlled settings within the current menu's ordinary navigation level.
/// Single selection produces radio rows; multiple selection produces checkbox rows.
/// Neither mode changes values merely because keyboard focus moved.
pub struct MenuChoices<V: Clone + PartialEq + 'static> {
    id: ElementId,
    accepted: crate::Selection<V>,
    label: Option<SharedString>,
    disabled: bool,
    items: Vec<MenuChoice<V>>,
    change: Option<ChoiceChange<V>>,
}
impl<V: Clone + PartialEq + 'static> MenuChoices<V> {
    pub fn new(id: impl Into<ElementId>, accepted: crate::Selection<V>) -> Self {
        Self {
            id: id.into(),
            accepted,
            label: None,
            disabled: false,
            items: Vec::new(),
            change: None,
        }
    }
    /// Supplies the semantic group name without extracting it from visual contents.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn item(mut self, item: MenuChoice<V>) -> Self {
        self.items.push(item);
        self
    }
    /// Requests the proposed value without accepting it internally.
    /// Re-activating a selected radio requests its registered value again; it never clears it.
    pub fn on_value_change(
        mut self,
        change: impl Fn(&crate::Selection<V>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    fn into_group(self) -> ChoiceGroup {
        for (position, item) in self.items.iter().enumerate() {
            if let Some((previous, other)) = self.items[..position]
                .iter()
                .enumerate()
                .find(|(_, previous)| previous.value == item.value)
            {
                panic!(
                    "menu choices {}: row {} at position {} duplicates the value of row {} at position {}",
                    self.id, item.id, position, other.id, previous
                );
            }
        }
        let kind = match &self.accepted {
            crate::Selection::Single(_) => ChoiceKind::Radio,
            crate::Selection::Multiple(_) => ChoiceKind::Checkbox,
        };
        let accepted = Rc::new(self.accepted);
        let items = self
            .items
            .into_iter()
            .map(|item| {
                let checked = accepted.contains(&item.value);
                let request = self.change.clone().map(|change| {
                    let accepted = accepted.clone();
                    let value = item.value;
                    Rc::new(move |window: &mut Window, cx: &mut App| {
                        let proposed = match accepted.as_ref() {
                            crate::Selection::Single(_) => {
                                crate::Selection::Single(Some(value.clone()))
                            }
                            crate::Selection::Multiple(_) => accepted.toggled(&value),
                        };
                        change(&proposed, window, cx);
                    }) as ChoiceRequest
                });
                ChoiceRow {
                    id: item.id,
                    label: item.label,
                    disabled: self.disabled || item.disabled,
                    behavior: ChoiceBehavior {
                        kind,
                        checked,
                        request,
                        close_on_activate: item.close_on_activate,
                    },
                    content: item.content,
                    style: item.style,
                }
            })
            .collect();
        ChoiceGroup {
            id: self.id,
            label: self.label,
            disabled: self.disabled,
            items,
        }
    }
}

#[derive(Clone, Copy)]
enum ChoiceKind {
    Checkbox,
    Radio,
}
impl ChoiceKind {
    fn role(self) -> Role {
        match self {
            Self::Checkbox => Role::MenuItemCheckBox,
            Self::Radio => Role::MenuItemRadio,
        }
    }
}
type ChoiceRequest = Rc<dyn Fn(&mut Window, &mut App)>;
#[derive(Clone)]
struct ChoiceBehavior {
    kind: ChoiceKind,
    checked: bool,
    request: Option<ChoiceRequest>,
    close_on_activate: bool,
}
struct ChoiceRow {
    id: ElementId,
    label: SharedString,
    disabled: bool,
    behavior: ChoiceBehavior,
    content: Option<Box<dyn FnOnce(MenuChoiceState) -> Div>>,
    style: Option<Rc<dyn Fn(MenuChoiceState) -> StyleRefinement>>,
}
struct ChoiceGroup {
    id: ElementId,
    label: Option<SharedString>,
    disabled: bool,
    items: Vec<ChoiceRow>,
}

enum Entry<T> {
    Command(MenuItem<T>),
    Submenu(MenuSubmenu<T>),
    Choices(ChoiceGroup),
    Separator(Div),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuOpenChangeReason {
    TriggerPress,
    Hover,
    Keyboard,
    Dismiss(PopupDismissReason),
}
type OpenChange = Rc<dyn Fn(bool, MenuOpenChangeReason, &mut Window, &mut App)>;
type OpenPathChange = Rc<dyn Fn(&[ElementId], MenuOpenChangeReason, &mut Window, &mut App)>;
type Invoke<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;
struct Item<T> {
    id: ElementId,
    kind: ItemKind<T>,
    label: SharedString,
    disabled: bool,
    focus: FocusHandle,
    layout: Rc<Cell<Option<gpui::LayoutId>>>,
}
enum MenuTrigger {
    Button(Button),
    ContextRegion(Div),
}
#[derive(Clone, Copy)]
enum ContextAnchor {
    Region,
    Pointer(Point<Pixels>),
}
struct ContextState {
    anchor: ContextAnchor,
    restore: Option<WeakFocusHandle>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuInputPart {
    Trigger,
    Popup,
}
#[derive(Clone)]
pub(super) struct MenuBarHost {
    pub focus: FocusHandle,
    pub tab_stop: bool,
    pub initial: Option<CollectionNavigation>,
    pub region: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub input: Rc<dyn Fn(Stateful<Div>, &FocusHandle, MenuInputPart) -> Stateful<Div>>,
    pub hover: Rc<dyn Fn(&mut Window, &mut App)>,
}
struct Runtime<T> {
    bar: Option<MenuBarHost>,
    context: Option<ContextState>,
    open: bool,
    disabled: bool,
    active: Option<usize>,
    initial: Option<CollectionNavigation>,
    focus: FocusHandle,
    items: Vec<Item<T>>,
    query: Typeahead,
    origin: Instant,
    change: Option<OpenChange>,
    invoke: Option<Invoke<T>>,
    popup: Option<PopupHandle>,
    owner: LevelOwner<T>,
    accepted_path: Rc<[ElementId]>,
    root_open: bool,
    path_change: Option<OpenPathChange>,
    children: HashMap<ElementId, gpui::WeakEntity<Runtime<T>>>,
    pending_branch: Option<ElementId>,
    hover_open_request: Option<ElementId>,
    branch_activation: Option<BranchActivation>,
    hovered: Option<usize>,
    hover_task: Option<gpui::Task<()>>,
    corridor: Option<PointerCorridor>,
    corridor_task: Option<gpui::Task<()>>,
    geometry: Rc<Cell<Option<crate::popup::PopupGeometry>>>,
    scroll: gpui::ScrollHandle,
    pending_reveal: Option<ElementId>,
}
impl<T: Clone + 'static> Runtime<T> {
    fn request(&self, open: bool, reason: MenuOpenChangeReason, window: &mut Window, cx: &mut App) {
        if open != self.open
            && (!open || !self.disabled)
            && let Some(change) = &self.change
        {
            change(open, reason, window, cx);
        }
    }
    fn open_context(&mut self, anchor: ContextAnchor, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let context = self
            .context
            .as_mut()
            .expect("Context menu requires a region owner");
        context.anchor = anchor;
        if !self.open {
            context.restore = window.focused(cx).map(|focus| focus.downgrade());
            self.initial = match anchor {
                ContextAnchor::Region => Some(CollectionNavigation::First),
                ContextAnchor::Pointer(_) => None,
            };
            self.request(
                true,
                match anchor {
                    ContextAnchor::Region => MenuOpenChangeReason::Keyboard,
                    ContextAnchor::Pointer(_) => MenuOpenChangeReason::TriggerPress,
                },
                window,
                cx,
            );
        } else {
            window.refresh();
            cx.notify();
        }
    }
    fn entries(&self) -> Vec<CollectionItem<'_>> {
        self.items
            .iter()
            .map(|item| CollectionItem {
                text: &item.label,
                enabled: true,
            })
            .collect()
    }
    fn item_state(&self, index: usize, window: &Window) -> MenuItemState {
        let item = &self.items[index];
        MenuItemState {
            highlighted: self.active == Some(index) && item.focus.is_focused(window),
            disabled: self.disabled || item.disabled,
        }
    }
    fn choice_state(&self, index: usize, window: &Window) -> MenuChoiceState {
        let ItemKind::Choice(choice) = &self.items[index].kind else {
            panic!("menu row {} is not a choice", self.items[index].id);
        };
        let state = self.item_state(index, window);
        MenuChoiceState {
            checked: choice.checked,
            highlighted: state.highlighted,
            disabled: state.disabled,
        }
    }
    fn focused_index(&self, window: &Window) -> Option<usize> {
        self.items
            .iter()
            .position(|item| item.focus.is_focused(window))
    }
    fn owns_input(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
            || self.focused_index(window).is_some()
            || self
                .popup
                .as_ref()
                .is_some_and(|p| p.focus_handle().is_focused(window))
    }
    fn navigate(
        &mut self,
        direction: CollectionNavigation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled || !self.owns_input(window) {
            cx.propagate();
            return;
        }
        if !self.open {
            self.initial = Some(match direction {
                CollectionNavigation::Previous | CollectionNavigation::Last => {
                    CollectionNavigation::Last
                }
                _ => CollectionNavigation::First,
            });
            self.request(true, MenuOpenChangeReason::Keyboard, window, cx);
            return;
        }
        self.hover_task = None;
        self.corridor_task = None;
        self.corridor = None;
        self.close_descendants(MenuOpenChangeReason::Keyboard, window, cx);
        let target = navigation_target(&self.entries(), self.focused_index(window), direction);
        self.active = target;
        if let Some(index) = target {
            self.pending_reveal = Some(self.items[index].id.clone());
            self.items[index].focus.focus(window, cx);
        }
        cx.notify();
    }
    fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open || self.disabled || !self.owns_input(window) {
            cx.propagate();
            return;
        }
        self.hover_task = None;
        self.corridor_task = None;
        self.corridor = None;
        self.close_descendants(MenuOpenChangeReason::Keyboard, window, cx);
        let result = self.query.search_text(
            &self.entries(),
            None,
            self.focused_index(window),
            text,
            self.origin.elapsed(),
            Duration::from_millis(500),
        );
        self.query = result.state;
        if let Some(index) = result.matched {
            self.active = Some(index);
            self.pending_reveal = Some(self.items[index].id.clone());
            self.items[index].focus.focus(window, cx);
        }
        cx.notify();
    }
    fn activate(&mut self, space: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || !self.owns_input(window) {
            cx.propagate();
            return;
        }
        if !self.open {
            self.initial = Some(CollectionNavigation::First);
            self.request(true, MenuOpenChangeReason::Keyboard, window, cx);
            return;
        }
        if space
            && self
                .query
                .is_typing(self.origin.elapsed(), Duration::from_millis(500))
        {
            self.type_text(" ", window, cx);
            return;
        }
        let Some(index) = self.focused_index(window) else {
            return;
        };
        match self.items[index].kind {
            ItemKind::Command(_) | ItemKind::Choice(_) => self.invoke_item(index, window, cx),
            ItemKind::Submenu(_) => {
                self.request_branch(index, BranchInput::KeyboardActivation, window, cx)
            }
        }
    }
    fn invoke_item(&self, index: usize, window: &mut Window, cx: &mut App) {
        if !self.open || self.disabled || self.items[index].disabled || !self.owns_family(cx) {
            return;
        }
        let close = match &self.items[index].kind {
            ItemKind::Command(value) => {
                if let Some(invoke) = &self.invoke {
                    invoke(value, window, cx);
                }
                true
            }
            ItemKind::Choice(choice) => {
                if let Some(request) = &choice.request {
                    request(window, cx);
                }
                choice.close_on_activate
            }
            ItemKind::Submenu(_) => panic!(
                "menu item {} opens a submenu rather than invoking a value",
                self.items[index].id
            ),
        };
        if close && let Some(popup) = self.root_popup(cx) {
            popup.dismiss_family(PopupDismissReason::Selection, window, cx);
        }
    }
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Navigate {
    direction: CollectionNavigation,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Activate {
    space: bool,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct TypeText {
    text: String,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Dismiss {
    backward: Option<bool>,
}
fn request_root_close(
    accepted_path: &[ElementId],
    path_change: Option<&OpenPathChange>,
    change: Option<&OpenChange>,
    reason: PopupDismissReason,
    window: &mut Window,
    cx: &mut App,
) {
    let reason = MenuOpenChangeReason::Dismiss(reason);
    if !accepted_path.is_empty()
        && let Some(change) = path_change
    {
        change(&[], reason, window, cx);
    }
    if let Some(change) = change {
        change(false, reason, window, cx);
    }
}

fn text_action(text: &str) -> Option<TypeText> {
    let mut chars = text.chars();
    let ch = chars.next()?;
    (chars.next().is_none() && !ch.is_control() && ch != ' ').then(|| TypeText {
        text: text.to_owned(),
    })
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct OpenContext;
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Descend;
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Ascend;
struct Bindings;
impl Global for Bindings {}
fn ensure_bindings(cx: &mut App) {
    if cx.has_global::<Bindings>() {
        return;
    }
    cx.bind_keys([
        KeyBinding::new("right", Descend, Some("KinuMenuSubmenu")),
        KeyBinding::new("left", Ascend, Some("KinuMenuNested")),
        KeyBinding::new("shift-f10", OpenContext, Some("KinuContextMenuRegion")),
        KeyBinding::new("menu", OpenContext, Some("KinuContextMenuRegion")),
        KeyBinding::new(
            "down",
            Navigate {
                direction: CollectionNavigation::Next,
            },
            Some("KinuMenu"),
        ),
        KeyBinding::new(
            "up",
            Navigate {
                direction: CollectionNavigation::Previous,
            },
            Some("KinuMenu"),
        ),
        KeyBinding::new(
            "home",
            Navigate {
                direction: CollectionNavigation::First,
            },
            Some("KinuMenuOpen && !KinuMenubarTrigger"),
        ),
        KeyBinding::new(
            "end",
            Navigate {
                direction: CollectionNavigation::Last,
            },
            Some("KinuMenuOpen && !KinuMenubarTrigger"),
        ),
        KeyBinding::new("enter", Activate { space: false }, Some("KinuMenu")),
        KeyBinding::new("space", Activate { space: true }, Some("KinuMenu")),
        KeyBinding::new("escape", Dismiss { backward: None }, Some("KinuMenuOpen")),
        KeyBinding::new(
            "tab",
            Dismiss {
                backward: Some(false),
            },
            Some("KinuMenuOpen"),
        ),
        KeyBinding::new(
            "shift-tab",
            Dismiss {
                backward: Some(true),
            },
            Some("KinuMenuOpen"),
        ),
    ]);
    cx.set_global(Bindings);
}
fn with_input<T: Clone + 'static>(
    mut element: Stateful<Div>,
    state: &gpui::Entity<Runtime<T>>,
    owner: &FocusHandle,
    part: MenuInputPart,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    if !owner.is_focused(window) {
        return element;
    }
    let open = state.read(cx).open;
    let disabled = state.read(cx).disabled;
    let base_context = match (disabled, open) {
        (false, false) => "KinuMenu",
        (false, true) => "KinuMenu KinuMenuOpen",
        (true, true) => "KinuMenuOpen",
        (true, false) => return element,
    };
    let mut context = base_context.to_owned();
    if open {
        let runtime = state.read(cx);
        if !matches!(runtime.owner, LevelOwner::Root) {
            context.push_str(" KinuMenuNested");
        }
        if !disabled
            && runtime
                .focused_index(window)
                .is_some_and(|index| matches!(runtime.items[index].kind, ItemKind::Submenu(_)))
        {
            context.push_str(" KinuMenuSubmenu");
        }
    }
    let bar = state.read(cx).bar.clone();
    element = if bar.is_some() && !disabled {
        let context = format!(
            "{context} {}",
            match part {
                MenuInputPart::Trigger => "KinuMenubarTrigger",
                MenuInputPart::Popup => "KinuMenubarPopup",
            }
        );
        element.key_context(context.as_str())
    } else {
        element.key_context(context.as_str())
    };
    if !disabled && let Some(bar) = bar {
        element = (bar.input)(element, owner, part);
    }
    if !disabled {
        let nav = state.downgrade();
        let activate = state.downgrade();
        element = element
            .on_action(move |action: &Navigate, window, cx| {
                if let Some(state) = nav.upgrade() {
                    state.update(cx, |state, cx| state.navigate(action.direction, window, cx));
                }
            })
            .on_action(move |action: &Activate, window, cx| {
                if let Some(state) = activate.upgrade() {
                    state.update(cx, |state, cx| state.activate(action.space, window, cx));
                }
            });
    }
    if open {
        let left = state.downgrade();
        let right = state.downgrade();
        element = element
            .on_action(move |_: &Ascend, window, cx| {
                if let Some(state) = left.upgrade() {
                    state.update(cx, |state, cx| state.ascend(window, cx));
                }
            })
            .on_action(move |_: &Descend, window, cx| {
                if let Some(state) = right.upgrade() {
                    state.update(cx, |state, cx| state.descend(window, cx));
                }
            });
        let dismiss = state.downgrade();
        element = element.on_action(move |action: &Dismiss, window, cx| {
            let Some(state) = dismiss.upgrade() else {
                return;
            };
            let popup = {
                let state = state.read(cx);
                match action.backward {
                    None => Some(state.top_popup(cx)),
                    Some(_) => state.root_popup(cx),
                }
            };
            if let Some(popup) = popup {
                match action.backward {
                    None => popup.dismiss(PopupDismissReason::EscapeKey, window, cx),
                    Some(false) => popup.dismiss_family(PopupDismissReason::TabForward, window, cx),
                    Some(true) => popup.dismiss_family(PopupDismissReason::TabBackward, window, cx),
                }
            }
        });
        if !disabled {
            let typed = state.downgrade();
            element = element.key_text_action(text_action).on_action(
                move |action: &TypeText, window, cx| {
                    if let Some(state) = typed.upgrade() {
                        state.update(cx, |state, cx| state.type_text(&action.text, window, cx));
                    }
                },
            );
        }
    }
    element
}

/// An application-controlled command menu built from a trigger and row data.
#[derive(IntoElement)]
pub struct Menu<T: Clone + 'static> {
    bar: Option<MenuBarHost>,
    id: ElementId,
    open: bool,
    disabled: bool,
    trigger: Option<MenuTrigger>,
    content: Option<Div>,
    entries: Vec<Entry<T>>,
    position: PopupPositionOptions,
    modality: PopupModality,
    change: Option<OpenChange>,
    invoke: Option<Invoke<T>>,
    open_path: Vec<ElementId>,
    path_change: Option<OpenPathChange>,
}
impl<T: Clone + 'static> Menu<T> {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            bar: None,
            id: id.into(),
            open,
            disabled: false,
            trigger: None,
            content: None,
            entries: Vec::new(),
            position: PopupPositionOptions {
                min_anchor_width: None,
                side: PopupSide::Bottom,
                align: PopupAlign::Start,
                side_offset: px(0.),
                align_offset: px(0.),
                collision_padding: gpui::Edges::all(px(0.)),
                side_collision: PopupAxisCollision::FlipThenShift,
                align_collision: PopupAxisCollision::Shift,
            },
            modality: PopupModality::Modal,
            change: None,
            invoke: None,
            open_path: Vec::new(),
            path_change: None,
        }
    }
    /// Supplies the accepted root-to-child branch IDs. Root visibility remains independent.
    pub fn open_path(mut self, path: Vec<ElementId>) -> Self {
        self.open_path = path;
        self
    }
    /// Requests a branch path without changing the accepted path internally.
    /// A whole-tree dismissal requests an empty path before requesting root closure.
    pub fn on_open_path_change(
        mut self,
        change: impl Fn(&[ElementId], MenuOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.path_change = Some(Rc::new(change));
        self
    }
    pub fn submenu(mut self, submenu: MenuSubmenu<T>) -> Self {
        self.entries.push(Entry::Submenu(submenu));
        self
    }
    pub fn choices<V: Clone + PartialEq + 'static>(mut self, choices: MenuChoices<V>) -> Self {
        self.entries.push(Entry::Choices(choices.into_group()));
        self
    }
    pub(super) fn in_menubar(mut self, open: bool, bar: MenuBarHost) -> Self {
        self.open = open;
        self.bar = Some(bar);
        self
    }
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.trigger = Some(MenuTrigger::Button(trigger));
        self
    }
    pub(crate) fn context_region(mut self, region: Div) -> Self {
        self.trigger = Some(MenuTrigger::ContextRegion(region));
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.content = Some(content);
        self
    }
    pub fn item(mut self, item: MenuItem<T>) -> Self {
        self.entries.push(Entry::Command(item));
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem<T>>) -> Self {
        self.entries.extend(items.into_iter().map(Entry::Command));
        self
    }
    pub fn separator(mut self, content: Div) -> Self {
        self.entries.push(Entry::Separator(content));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn modality(mut self, modality: PopupModality) -> Self {
        self.modality = modality;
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
    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.position.align_offset = offset;
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, MenuOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    pub fn on_invoke(mut self, invoke: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.invoke = Some(Rc::new(invoke));
        self
    }
}
impl<T: Clone + 'static> RenderOnce for Menu<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        ensure_bindings(cx);
        let trigger = self
            .trigger
            .take()
            .expect("Menu requires a trigger or context region");
        let context_region = matches!(&trigger, MenuTrigger::ContextRegion(_));
        validate_entry_ids(&self.entries, &[]);
        entries_at_path(&self.entries, &self.open_path);
        let state = window.use_keyed_state((self.id.clone(), "menu-state"), cx, |_, cx| {
            Runtime::new(cx)
        });
        let focus = match &self.bar {
            Some(bar) => bar.focus.clone(),
            None => match &trigger {
                MenuTrigger::Button(trigger) => trigger
                    .control
                    .focus
                    .clone()
                    .unwrap_or_else(|| state.read(cx).focus.clone()),
                MenuTrigger::ContextRegion(_) => state.read(cx).focus.clone(),
            },
        };
        let disabled = self.disabled || crate::fieldset::controls_disabled(window);
        let trigger_disabled = disabled
            || match &trigger {
                MenuTrigger::Button(trigger) => trigger.control.disabled,
                MenuTrigger::ContextRegion(_) => false,
            };
        let popup = PopupHandle::for_element((self.id.clone(), "menu-popup").into(), window, cx);
        let initial = state.update(cx, |state, cx| {
            let restore = state.reconcile_items(&self.entries, window, cx);
            if self.open
                && let Some(focus) = restore
            {
                focus.focus(window, cx);
            }
            if self.open != state.open
                || self.open_path.as_slice() != state.accepted_path.as_ref()
                || disabled
            {
                state.hover_task = None;
                state.corridor_task = None;
                state.corridor = None;
                state.hovered = None;
            }
            state.root_open = self.open;
            state.accepted_path = self.open_path.clone().into();
            state.path_change = self.path_change.clone();
            if state
                .pending_branch
                .as_ref()
                .is_some_and(|branch| state.accepted_path.first() != Some(branch))
            {
                state.pending_branch = None;
            }
            if context_region {
                state.context.get_or_insert(ContextState {
                    anchor: ContextAnchor::Region,
                    restore: None,
                });
            } else {
                state.context = None;
            }
            state.bar = self.bar.clone();
            let opened = self.open && !state.open;
            if opened {
                state.scroll.set_offset(point(px(0.), px(0.)));
            }
            if !self.open || disabled {
                state.pending_reveal = None;
            }
            if opened && state.initial.is_none() {
                state.initial = self.bar.as_ref().and_then(|bar| bar.initial);
            }
            if opened {
                if let Some(context) = &mut state.context {
                    if context.restore.is_none() {
                        context.restore = window.focused(cx).map(|focus| focus.downgrade());
                    }
                }
            }
            if self.open != state.open {
                state.query = state.query.reset();
                state.active = None;
            }
            state.open = self.open;
            state.disabled = disabled;
            state.focus = focus.clone();
            state.change = self.change.clone();
            state.invoke = self.invoke.clone();
            state.popup = Some(popup.clone());
            state.reconcile_branch_activation();
            if opened {
                state
                    .initial
                    .take()
                    .and_then(|direction| navigation_target(&state.entries(), None, direction))
                    .map(|index| {
                        state.active = Some(index);
                        state.pending_reveal = Some(state.items[index].id.clone());
                        state.items[index].focus.clone()
                    })
            } else {
                None
            }
        });
        let restored = state
            .read(cx)
            .context
            .as_ref()
            .and_then(|context| context.restore.as_ref())
            .and_then(WeakFocusHandle::upgrade);
        let final_target = if trigger_disabled || (context_region && restored.is_none()) {
            PopupFocusTarget::None
        } else {
            PopupFocusTarget::Default
        };
        let popup_origin_focus = match restored {
            Some(origin) => origin,
            None => focus.clone(),
        };
        let change = self.change.clone();
        let path_change = self.path_change.clone();
        let accepted_path = self.open_path.clone();
        popup.synchronize_with_focus(
            if self.open {
                PopupVisibility::Visible
            } else {
                PopupVisibility::Hidden
            },
            PopupExit::Immediate,
            self.modality,
            PopupFocusOptions {
                policy: PopupFocusPolicy::Composite,
                initial: PopupFocusTarget::Default,
                final_target,
            },
            popup_origin_focus,
            Rc::new(move |reason, window, cx| {
                request_root_close(
                    &accepted_path,
                    path_change.as_ref(),
                    change.as_ref(),
                    reason,
                    window,
                    cx,
                );
            }),
            None,
            window,
            cx,
        );
        schedule_item_focus(&state, initial, &popup, window);
        let menu_id: SharedString = format!("menu-{:?}", state.entity_id()).into();
        let trigger_id: SharedString = format!("menu-{:?}-trigger", state.entity_id()).into();
        let trigger = match trigger {
            MenuTrigger::Button(mut trigger) => {
                if let Some(bar) = &self.bar {
                    trigger = trigger.tab_stop(bar.tab_stop);
                    let hover = bar.hover.clone();
                    trigger.control.element =
                        trigger
                            .control
                            .element
                            .on_hover(move |hovered, window, cx| {
                                if *hovered && !trigger_disabled {
                                    hover(window, cx);
                                }
                            });
                }
                let activation = trigger.control.activation.take();
                let pressed = state.downgrade();
                trigger.control = trigger
                    .control
                    .disabled(trigger_disabled)
                    .track_focus(&focus)
                    .on_click(move |event, window, cx| {
                        if let Some(activation) = &activation {
                            activation(event, window, cx);
                        }
                        if let Some(state) = pressed.upgrade() {
                            state.update(cx, |state, cx| {
                                if state.open {
                                    state.popup.as_ref().unwrap().dismiss_family(
                                        PopupDismissReason::TriggerPress,
                                        window,
                                        cx,
                                    );
                                } else {
                                    state.request(
                                        true,
                                        MenuOpenChangeReason::TriggerPress,
                                        window,
                                        cx,
                                    );
                                }
                            });
                        }
                    });
                let measured = popup.clone();
                trigger.control.element = trigger
                    .control
                    .element
                    .accessibility_id(trigger_id.clone())
                    .aria_has_popup(Some(gpui::accesskit::HasPopup::Menu))
                    .aria_expanded(self.open)
                    .aria_controls(menu_id.clone())
                    .on_prepainted(move |bounds, window, _| {
                        measured.measure_trigger(bounds, window)
                    });
                if !trigger_disabled {
                    trigger.control.element = with_input(
                        trigger.control.element,
                        &state,
                        &focus,
                        MenuInputPart::Trigger,
                        window,
                        cx,
                    );
                }
                if self.bar.is_some() {
                    trigger
                        .render_with_role(Role::MenuItem, window, cx)
                        .into_any_element()
                } else {
                    trigger.into_any_element()
                }
            }
            MenuTrigger::ContextRegion(region) => {
                let measured = popup.clone();
                let geometry = state.downgrade();
                let right = state.downgrade();
                let left = popup.clone();
                let region = region
                    .on_prepainted(move |bounds, window, cx| {
                        measured.measure_trigger(bounds, window);
                        if let Some(state) = geometry.upgrade() {
                            let anchor = match state
                                .read(cx)
                                .context
                                .as_ref()
                                .expect("Context region must have an anchor")
                                .anchor
                            {
                                ContextAnchor::Pointer(point) => point,
                                ContextAnchor::Region => {
                                    let bounds = window.element_to_window(bounds);
                                    point(bounds.left(), bounds.bottom())
                                }
                            };
                            measured.set_window_anchor(Bounds::new(anchor, size(px(0.), px(0.))));
                        }
                    })
                    .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
                        if let Some(state) = right.upgrade() {
                            if state.read(cx).disabled {
                                return;
                            }
                            window.prevent_default();
                            cx.stop_propagation();
                            state.update(cx, |state, cx| {
                                state.open_context(
                                    ContextAnchor::Pointer(event.position),
                                    window,
                                    cx,
                                )
                            });
                        }
                    })
                    .capture_any_mouse_down(move |event, window, cx| {
                        if event.button == gpui::MouseButton::Left
                            && left.presence().is_interactive()
                        {
                            left.dismiss_family(PopupDismissReason::OutsidePress, window, cx);
                        }
                    });
                let mut owner = div()
                    .id("context-region-owner")
                    .track_focus(&focus.clone().tab_stop(false))
                    .role(Role::Group)
                    .accessibility_id(trigger_id.clone())
                    .aria_has_popup(Some(gpui::accesskit::HasPopup::Menu))
                    .aria_expanded(self.open)
                    .aria_disabled(trigger_disabled)
                    .aria_controls(menu_id.clone())
                    .child(region);
                if !trigger_disabled {
                    let keyboard = state.downgrade();
                    let origin = focus.clone();
                    owner = owner.key_context("KinuContextMenuRegion").on_action(
                        move |_: &OpenContext, window, cx| {
                            if !origin.contains_focused(window, cx) {
                                cx.propagate();
                                return;
                            }
                            if let Some(state) = keyboard.upgrade() {
                                state.update(cx, |state, cx| {
                                    state.open_context(ContextAnchor::Region, window, cx)
                                });
                            }
                        },
                    );
                }
                owner.into_any_element()
            }
        };
        let mut root = div().id(self.id).child(trigger);
        if popup.presence().is_present() {
            let mut surface = self
                .content
                .take()
                .expect("Menu requires content")
                .id("menu-content")
                .flex()
                .flex_col()
                .role(Role::Menu)
                .occlude()
                .accessibility_id(menu_id);
            if !context_region {
                surface = surface.aria_labelled_by(trigger_id);
            }
            surface = render_entries(surface, self.entries, &state, window, cx);
            let surface = popup.decorate_popup(surface);
            let surface = with_input(
                surface,
                &state,
                &popup.focus_handle(),
                MenuInputPart::Popup,
                window,
                cx,
            );
            let surface = MenuSurface {
                child: scroll_surface(surface, &state, window, cx).into_any_element(),
                state: state.downgrade(),
                geometry: state.read(cx).geometry.clone(),
            };
            root = root.child(match self.bar {
                Some(bar) => popup.positioned_in_region(self.position, bar.region, surface),
                None => popup.positioned(self.position, surface),
            });
        }
        root
    }
}
#[derive(Clone)]
enum LevelOwner<T> {
    Root,
    Child {
        parent: gpui::WeakEntity<Runtime<T>>,
        root: gpui::WeakEntity<Runtime<T>>,
        path: Rc<[ElementId]>,
    },
}
impl<T> LevelOwner<T> {
    fn path(&self) -> &[ElementId] {
        match self {
            Self::Root => &[],
            Self::Child { path, .. } => path,
        }
    }
}
#[derive(Clone)]
enum ItemKind<T> {
    Command(T),
    Submenu(ElementId),
    Choice(ChoiceBehavior),
}
#[derive(Clone, Copy)]
enum BranchInput {
    KeyboardActivation,
    KeyboardNavigation,
    Accessibility,
    Touch,
    Mouse,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum BranchActivationSource {
    Hover,
    Press,
}
struct BranchActivation {
    branch: ElementId,
    source: BranchActivationSource,
}

impl<T: Clone + 'static> Runtime<T> {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            bar: None,
            context: None,
            open: false,
            disabled: false,
            active: None,
            initial: None,
            focus: cx.focus_handle(),
            items: Vec::new(),
            query: Typeahead::new(),
            origin: Instant::now(),
            change: None,
            invoke: None,
            popup: None,
            owner: LevelOwner::Root,
            accepted_path: Rc::from([]),
            root_open: false,
            path_change: None,
            children: HashMap::new(),
            pending_branch: None,
            hover_open_request: None,
            branch_activation: None,
            hovered: None,
            hover_task: None,
            corridor: None,
            corridor_task: None,
            geometry: Rc::new(Cell::new(None)),
            scroll: gpui::ScrollHandle::new(),
            pending_reveal: None,
        }
    }
    fn reconcile_items(
        &mut self,
        entries: &[Entry<T>],
        window: &Window,
        cx: &mut App,
    ) -> Option<FocusHandle> {
        let previous: HashMap<_, _> = self
            .items
            .iter()
            .map(|item| (item.id.clone(), (item.focus.clone(), item.layout.clone())))
            .collect();
        let mut items = Vec::new();
        let mut push = |id: &ElementId, label: &SharedString, disabled: bool, kind: ItemKind<T>| {
            items.push(Item {
                id: id.clone(),
                kind,
                label: label.clone(),
                disabled,
                focus: previous
                    .get(id)
                    .map(|(focus, _)| focus.clone())
                    .unwrap_or_else(|| cx.focus_handle()),
                layout: previous
                    .get(id)
                    .map(|(_, layout)| layout.clone())
                    .unwrap_or_default(),
            });
        };
        for entry in entries {
            match entry {
                Entry::Command(item) => push(
                    &item.id,
                    &item.label,
                    item.disabled,
                    ItemKind::Command(item.value.clone()),
                ),
                Entry::Submenu(branch) => push(
                    &branch.id,
                    &branch.label,
                    branch.disabled,
                    ItemKind::Submenu(branch.id.clone()),
                ),
                Entry::Choices(group) => {
                    for item in &group.items {
                        push(
                            &item.id,
                            &item.label,
                            item.disabled,
                            ItemKind::Choice(item.behavior.clone()),
                        );
                    }
                }
                Entry::Separator(_) => {}
            }
        }
        let current_ids: HashSet<_> = items.iter().map(|item| item.id.clone()).collect();
        let removed_focus = self.open
            && self.items.iter().any(|previous| {
                !current_ids.contains(&previous.id) && previous.focus.contains_focused(window, cx)
            });
        self.items = items;
        if self
            .pending_reveal
            .as_ref()
            .is_some_and(|id| !current_ids.contains(id))
        {
            self.pending_reveal = None;
        }
        self.children
            .retain(|id, child| current_ids.contains(id) && child.upgrade().is_some());
        removed_focus.then(|| {
            self.popup
                .as_ref()
                .expect("an open menu with a removed focused row must have its popup owner")
                .focus_handle()
        })
    }
    fn top_popup(&self, cx: &App) -> PopupHandle {
        if let Some(child) = self.expanded_child(cx) {
            return child.read(cx).top_popup(cx);
        }
        self.popup
            .clone()
            .expect("mounted menu level requires a popup")
    }
    fn root_popup(&self, cx: &App) -> Option<PopupHandle> {
        match &self.owner {
            LevelOwner::Root => self.popup.clone(),
            LevelOwner::Child { root, .. } => {
                root.upgrade().and_then(|root| root.read(cx).popup.clone())
            }
        }
    }
    fn owns_family(&self, cx: &App) -> bool {
        self.root_popup(cx)
            .is_some_and(|popup| popup.owns_top_family())
    }
    fn change_path(
        &self,
        path: &[ElementId],
        reason: MenuOpenChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if path != self.accepted_path.as_ref()
            && let Some(change) = &self.path_change
        {
            change(path, reason, window, cx);
        }
    }
    fn close_descendants(&self, reason: MenuOpenChangeReason, window: &mut Window, cx: &mut App) {
        self.change_path(self.owner.path(), reason, window, cx);
    }
    fn close_level(&self, reason: MenuOpenChangeReason, window: &mut Window, cx: &mut App) {
        let path = self.owner.path();
        assert!(!path.is_empty(), "the root menu has no parent level");
        self.change_path(&path[..path.len() - 1], reason, window, cx);
    }
    fn focus_child(&self, branch: &ElementId, window: &mut Window, cx: &mut App) {
        let Some(child) = self
            .children
            .get(branch)
            .and_then(gpui::WeakEntity::upgrade)
        else {
            return;
        };
        let child = child.read(cx);
        if child.open && child.root_open {
            let focus = match child.items.first() {
                Some(item) => item.focus.clone(),
                None => child
                    .popup
                    .as_ref()
                    .expect("mounted menu level requires a popup")
                    .focus_handle(),
            };
            focus.focus(window, cx);
        }
    }
    fn reconcile_branch_activation(&mut self) {
        let current = self
            .open
            .then(|| self.accepted_path.get(self.owner.path().len()))
            .flatten();
        if let Some(branch) = current.filter(|_| self.root_open) {
            if self
                .branch_activation
                .as_ref()
                .is_none_or(|activation| activation.branch != *branch)
            {
                let item = self
                    .items
                    .iter()
                    .find(|item| item.id == *branch)
                    .expect("accepted menu branch must identify a current row");
                let source = if self.hover_open_request.as_ref() == Some(branch)
                    && !self.disabled
                    && !item.disabled
                {
                    BranchActivationSource::Hover
                } else {
                    BranchActivationSource::Press
                };
                self.branch_activation = Some(BranchActivation {
                    branch: branch.clone(),
                    source,
                });
            }
        } else {
            self.branch_activation = None;
        }
        self.hover_open_request = None;
    }
    fn request_branch(
        &mut self,
        index: usize,
        input: BranchInput,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.disabled || self.items[index].disabled || !self.open || !self.owns_family(cx) {
            return;
        }
        let ItemKind::Submenu(branch) = &self.items[index].kind else {
            panic!("menu item {} is not a submenu", self.items[index].id);
        };
        if matches!(input, BranchInput::Mouse) {
            return;
        }
        self.hover_task = None;
        self.corridor_task = None;
        self.corridor = None;
        let expanded = self.accepted_path.get(self.owner.path().len()) == Some(branch);
        let reason = match input {
            BranchInput::KeyboardActivation | BranchInput::KeyboardNavigation => {
                MenuOpenChangeReason::Keyboard
            }
            BranchInput::Accessibility | BranchInput::Touch => MenuOpenChangeReason::TriggerPress,
            BranchInput::Mouse => unreachable!("physical pointer activation is owned by hover"),
        };
        if expanded && !matches!(input, BranchInput::KeyboardNavigation) {
            let activation = self
                .branch_activation
                .as_mut()
                .expect("an accepted expanded branch must have activation provenance");
            assert!(
                activation.branch == *branch,
                "activation provenance must identify the accepted branch"
            );
            if activation.source == BranchActivationSource::Hover {
                activation.source = BranchActivationSource::Press;
                self.pending_branch = None;
                return;
            }
            self.close_descendants(reason, window, cx);
            return;
        }
        self.pending_branch = Some(branch.clone());
        if expanded {
            self.focus_child(branch, window, cx);
            return;
        }
        let mut path = self.owner.path().to_vec();
        path.push(branch.clone());
        self.change_path(&path, reason, window, cx);
    }
    fn ancestor_contains_point(&self, point: Point<Pixels>, cx: &App) -> bool {
        let LevelOwner::Child { parent, .. } = &self.owner else {
            return false;
        };
        let Some(parent) = parent.upgrade() else {
            return false;
        };
        let parent = parent.read(cx);
        parent
            .popup
            .as_ref()
            .is_some_and(|popup| popup.contains_input(point))
            || parent.ancestor_contains_point(point, cx)
    }
    fn ancestor_contains_focus(&self, window: &Window, cx: &App) -> bool {
        let LevelOwner::Child { parent, .. } = &self.owner else {
            return false;
        };
        let Some(parent) = parent.upgrade() else {
            return false;
        };
        let parent = parent.read(cx);
        parent
            .popup
            .as_ref()
            .is_some_and(|popup| popup.focus_handle().contains_focused(window, cx))
            || parent.ancestor_contains_focus(window, cx)
    }
    fn request_dismiss(&self, reason: PopupDismissReason, window: &mut Window, cx: &mut App) {
        if matches!(self.owner, LevelOwner::Root) {
            request_root_close(
                &self.accepted_path,
                self.path_change.as_ref(),
                self.change.as_ref(),
                reason,
                window,
                cx,
            );
            return;
        }
        let local = reason == PopupDismissReason::EscapeKey
            || (reason == PopupDismissReason::OutsidePress
                && self.ancestor_contains_point(window.mouse_position(), cx))
            || (reason == PopupDismissReason::FocusOut && self.ancestor_contains_focus(window, cx));
        if local {
            self.close_level(MenuOpenChangeReason::Dismiss(reason), window, cx);
        } else if let Some(root) = self.root_popup(cx) {
            root.dismiss_family(reason, window, cx);
        }
    }
    fn descend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.owns_input(window) || self.disabled || !self.open {
            cx.propagate();
            return;
        }
        let Some(index) = self.focused_index(window) else {
            cx.propagate();
            return;
        };
        if !matches!(self.items[index].kind, ItemKind::Submenu(_)) {
            cx.propagate();
            return;
        }
        self.request_branch(index, BranchInput::KeyboardNavigation, window, cx);
    }
    fn ascend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.owns_input(window) || !self.open || matches!(self.owner, LevelOwner::Root) {
            cx.propagate();
            return;
        }
        self.close_level(MenuOpenChangeReason::Keyboard, window, cx);
    }
    fn family_contains_point(&self, point: Point<Pixels>, cx: &App) -> bool {
        self.open
            && (self
                .geometry
                .get()
                .is_some_and(|geometry| geometry.position.bounds.contains(&point))
                || self
                    .children
                    .values()
                    .filter_map(gpui::WeakEntity::upgrade)
                    .any(|child| child.read(cx).family_contains_point(point, cx)))
    }
    fn expanded_child(&self, cx: &App) -> Option<gpui::Entity<Runtime<T>>> {
        self.accepted_path
            .get(self.owner.path().len())
            .and_then(|branch| self.children.get(branch))
            .and_then(gpui::WeakEntity::upgrade)
            .filter(|child| child.read(cx).open)
    }
    fn row_hover(
        &mut self,
        index: usize,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open || self.disabled || !self.owns_family(cx) {
            return;
        }
        if hovered {
            let returning_to_trigger = matches!(&self.items[index].kind, ItemKind::Submenu(branch)
                if self.accepted_path.get(self.owner.path().len()) == Some(branch));
            if returning_to_trigger {
                self.corridor = None;
                self.corridor_task = None;
            } else {
                self.pointer_move(window.mouse_position(), window, cx);
                if self.corridor.is_some() {
                    return;
                }
            }
            self.hovered = Some(index);
            self.hover_task = None;
            self.active = Some(index);
            self.items[index].focus.focus(window, cx);
            if let ItemKind::Submenu(branch) = &self.items[index].kind {
                if !self.items[index].disabled
                    && self.accepted_path.get(self.owner.path().len()) != Some(branch)
                {
                    let branch = branch.clone();
                    self.hover_task = Some(cx.spawn_in(window, async move |state, cx| {
                        cx.background_executor().timer(Duration::from_millis(100)).await;
                        let _ = state.update_in(cx, |state, window, cx| {
                            state.hover_task = None;
                            if state.open && !state.disabled && state.hovered == Some(index)
                                && !state.items[index].disabled && state.owns_family(cx)
                                && matches!(&state.items[index].kind, ItemKind::Submenu(id) if id == &branch) {
                                state.pending_branch = None;
                                state.hover_open_request = Some(branch.clone());
                                let mut path = state.owner.path().to_vec();
                                path.push(branch);
                                state.change_path(&path, MenuOpenChangeReason::Hover, window, cx);
                            }
                        });
                    }));
                }
            } else {
                self.close_descendants(MenuOpenChangeReason::Hover, window, cx);
            }
            cx.notify();
            return;
        }
        if self.hovered == Some(index) {
            self.hovered = None;
            self.hover_task = None;
        }
        if window.last_input_was_keyboard() {
            return;
        }
        let child = self.expanded_child(cx);
        let geometry = child
            .as_ref()
            .and_then(|child| child.read(cx).geometry.get());
        if let Some(geometry) = geometry
            && matches!(&self.items[index].kind, ItemKind::Submenu(id)
                if self.accepted_path.get(self.owner.path().len()) == Some(id))
        {
            self.corridor = Some(PointerCorridor::new(
                geometry.anchor,
                geometry.position.bounds,
                geometry.position.side,
                window.mouse_position(),
            ));
            self.pointer_move(window.mouse_position(), window, cx);
        } else if self.active == Some(index) {
            self.active = None;
            if self.items[index].focus.is_focused(window) {
                self.popup
                    .as_ref()
                    .expect("mounted menu level requires a popup")
                    .focus_handle()
                    .focus(window, cx);
            }
            cx.notify();
        }
    }
    fn pointer_move(&mut self, point: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(corridor) = self.corridor else {
            return;
        };
        if !self.open || self.disabled || !self.owns_family(cx) {
            self.corridor = None;
            self.corridor_task = None;
            return;
        }
        self.corridor_task = None;
        let Some(child) = self.expanded_child(cx) else {
            self.corridor = None;
            return;
        };
        let child = child.read(cx);
        if child.family_contains_point(point, cx) {
            self.corridor = Some(corridor.landed());
            return;
        }
        let Some(geometry) = child.geometry.get() else {
            self.corridor = None;
            return;
        };
        let corridor = corridor.with_geometry(
            geometry.anchor,
            geometry.position.bounds,
            geometry.position.side,
        );
        let now = self.origin.elapsed();
        let (next, decision) = corridor.sample(point, now);
        match decision {
            CorridorDecision::Keep => self.corridor = Some(next),
            CorridorDecision::KeepUntil(deadline) => {
                self.corridor = Some(next);
                self.corridor_task = Some(cx.spawn_in(window, async move |state, cx| {
                    cx.background_executor().timer(deadline - now).await;
                    let _ = state.update_in(cx, |state, window, cx| {
                        state.corridor_task = None;
                        if state.corridor.is_some() && state.open && state.owns_family(cx) {
                            state.corridor = None;
                            state.close_descendants(MenuOpenChangeReason::Hover, window, cx);
                        }
                    });
                }));
            }
            CorridorDecision::Close => {
                self.corridor = None;
                self.close_descendants(MenuOpenChangeReason::Hover, window, cx);
            }
        }
    }
}

enum RowStyle {
    Command(Rc<dyn Fn(MenuItemState) -> StyleRefinement>),
    Submenu {
        open: bool,
        style: Rc<dyn Fn(MenuSubmenuState) -> StyleRefinement>,
    },
}
struct RowPresentation {
    id: ElementId,
    label: SharedString,
    content: Option<Div>,
    style: Option<RowStyle>,
}

fn render_row<T: Clone + 'static>(
    row: RowPresentation,
    index: usize,
    state: &gpui::Entity<Runtime<T>>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let (focus, presentation, submenu, choice) = {
        let state = state.read(cx);
        let item = &state.items[index];
        let choice = match &item.kind {
            ItemKind::Choice(choice) => Some((choice.kind, choice.checked)),
            _ => None,
        };
        (
            item.focus.clone(),
            state.item_state(index, window),
            matches!(item.kind, ItemKind::Submenu(_)),
            choice,
        )
    };
    let MenuItemState {
        highlighted,
        disabled,
    } = presentation;
    let mut element = row
        .content
        .unwrap_or_else(|| div().child(row.label.clone()));
    if let Some(style) = row.style {
        let style = match style {
            RowStyle::Command(style) => style(MenuItemState {
                highlighted,
                disabled,
            }),
            RowStyle::Submenu { open, style } => style(MenuSubmenuState {
                highlighted,
                disabled,
                open,
            }),
        };
        element.style().refine(&style);
    }
    let invoked = state.downgrade();
    let hovered = state.downgrade();
    let mut control = Pressable::new(row.id.clone())
        .track_focus(&focus)
        .tab_stop(false)
        .disabled(disabled)
        .on_click(move |event, window, cx| {
            let Some(state) = invoked.upgrade() else {
                return;
            };
            state.update(cx, |state, cx| match &state.items[index].kind {
                ItemKind::Command(_) | ItemKind::Choice(_) => state.invoke_item(index, window, cx),
                ItemKind::Submenu(_) => {
                    let input = match event {
                        gpui::ClickEvent::Keyboard(_) => BranchInput::KeyboardActivation,
                        gpui::ClickEvent::Mouse(_) => BranchInput::Mouse,
                        gpui::ClickEvent::Touch(_) => BranchInput::Touch,
                    };
                    state.request_branch(index, input, window, cx);
                }
            });
        });
    control.element = element
        .id(row.id)
        .role(match choice {
            Some((kind, _)) => kind.role(),
            None => Role::MenuItem,
        })
        .aria_label(row.label)
        .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
        .on_hover(move |hovered_now, window, cx| {
            if let Some(state) = hovered.upgrade() {
                state.update(cx, |state, cx| {
                    state.row_hover(index, *hovered_now, window, cx)
                });
            }
        });
    if let Some((_, checked)) = choice {
        control.element = control.element.aria_toggled(if checked {
            gpui::accesskit::Toggled::True
        } else {
            gpui::accesskit::Toggled::False
        });
    }
    if submenu {
        let accessible = state.downgrade();
        control.element = control
            .element
            .aria_has_popup(Some(gpui::accesskit::HasPopup::Menu))
            .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, cx| {
                if let Some(state) = accessible.upgrade() {
                    state.update(cx, |state, cx| {
                        state.request_branch(index, BranchInput::Accessibility, window, cx)
                    });
                }
            });
    }
    let element = control.render(DisabledFocus::Focusable, window, cx);
    with_input(element, state, &focus, MenuInputPart::Popup, window, cx)
}

fn schedule_item_focus<T: Clone + 'static>(
    state: &gpui::Entity<Runtime<T>>,
    focus: Option<FocusHandle>,
    popup: &PopupHandle,
    window: &Window,
) {
    let Some(focus) = focus else {
        return;
    };
    let mounted = state.downgrade();
    let popup = popup.clone();
    window.on_next_frame(move |window, cx| {
        if mounted.upgrade().is_some_and(|state| state.read(cx).open)
            && popup.is_topmost_interactive()
            && window
                .first_in_focus_order(std::slice::from_ref(&focus))
                .is_some()
        {
            focus.focus(window, cx);
        }
    });
}
fn measure_row<T: Clone + 'static>(
    child: impl IntoElement,
    index: usize,
    state: &gpui::Entity<Runtime<T>>,
    cx: &App,
) -> MeasuredLayout {
    MeasuredLayout::new(child, state.read(cx).items[index].layout.clone())
}

fn scroll_surface<T: Clone + 'static>(
    surface: Stateful<Div>,
    state: &gpui::Entity<Runtime<T>>,
    window: &mut Window,
    cx: &mut App,
) -> crate::scroll_area::ScrollViewportElement {
    let (scroll, reveal) = state.update(cx, |state, _| {
        let reveal = state.pending_reveal.take().map(|id| {
            state
                .items
                .iter()
                .find(|item| item.id == id)
                .expect("pending menu reveal must identify a current row")
                .layout
                .clone()
        });
        (state.scroll.clone(), reveal)
    });
    let mut viewport = ScrollViewport::new(
        ("menu-viewport", state.entity_id()).into(),
        scroll,
        window,
        cx,
    );
    if let Some(target) = reveal {
        viewport = viewport.reveal(target, gpui::ScrollStrategy::Nearest);
    }
    viewport.element(surface, cx)
}

fn render_entries<T: Clone + 'static>(
    mut surface: Stateful<Div>,
    entries: Vec<Entry<T>>,
    state: &gpui::Entity<Runtime<T>>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let mut index = 0;
    for (entry_index, entry) in entries.into_iter().enumerate() {
        match entry {
            Entry::Separator(content) => {
                surface = surface.child(
                    content
                        .id(("menu-separator", entry_index))
                        .role(Role::Splitter)
                        .aria_orientation(gpui::Orientation::Horizontal)
                        .flex_none(),
                );
            }
            Entry::Choices(group) => {
                let mut content = div()
                    .id(group.id)
                    .flex()
                    .flex_col()
                    .role(Role::Group)
                    .flex_none()
                    .aria_disabled(group.disabled || state.read(cx).disabled);
                if let Some(label) = group.label {
                    content = content.aria_label(label);
                }
                for item in group.items {
                    let facts = state.read(cx).choice_state(index, window);
                    let row = RowPresentation {
                        id: item.id,
                        label: item.label,
                        content: item.content.map(|content| content(facts)),
                        style: item
                            .style
                            .map(|style| RowStyle::Command(Rc::new(move |_| style(facts)))),
                    };
                    let row = render_row(row, index, state, window, cx);
                    content = content.child(measure_row(
                        gpui::ElementContextScope::new(facts, row.flex_none()),
                        index,
                        state,
                        cx,
                    ));
                    index += 1;
                }
                surface = surface.child(content);
            }
            Entry::Command(item) => {
                let row = RowPresentation {
                    id: item.id,
                    label: item.label,
                    content: item.content,
                    style: item.state_style.map(RowStyle::Command),
                };
                let row = render_row(row, index, state, window, cx).flex_none();
                surface = surface.child(measure_row(row, index, state, cx));
                index += 1;
            }
            Entry::Submenu(branch) => {
                let row = render_branch(branch, index, state, window, cx).flex_none();
                surface = surface.child(measure_row(row, index, state, cx));
                index += 1;
            }
        }
    }
    surface
}
fn render_branch<T: Clone + 'static>(
    branch: MenuSubmenu<T>,
    index: usize,
    parent: &gpui::Entity<Runtime<T>>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let parent_popup = parent
        .read(cx)
        .popup
        .clone()
        .expect("mounted parent menu requires a popup");
    let namespace: ElementId = (
        ElementId::from(&parent_popup.focus_handle()),
        "menu-child-owner",
    )
        .into();
    window.with_element_namespace(namespace, |window| {
        let state = window.use_keyed_state((branch.id.clone(), "menu-level-state"), cx, |_, cx| Runtime::new(cx));
        let popup = PopupHandle::child_for_element((branch.id.clone(), "submenu-popup").into(), &parent_popup, window, cx);
        let (root, path, root_open, accepted_path, disabled, path_change, invoke, focus, pending) = {
            let owner = parent.read(cx);
            let root = match &owner.owner {
                LevelOwner::Root => parent.downgrade(),
                LevelOwner::Child { root, .. } => root.clone(),
            };
            let mut path = owner.owner.path().to_vec();
            path.push(branch.id.clone());
            (root, path, owner.root_open, owner.accepted_path.clone(), owner.disabled,
                owner.path_change.clone(), owner.invoke.clone(), owner.items[index].focus.clone(),
                owner.pending_branch.as_ref() == Some(&branch.id))
        };
        let open = root_open && accepted_path.starts_with(&path);
        let initial = state.update(cx, |state, cx| {
            let opened = open && !state.open;
            if opened {
                state.scroll.set_offset(point(px(0.), px(0.)));
            }
            if !open || disabled {
                state.pending_reveal = None;
            }
            let restore = state.reconcile_items(&branch.entries, window, cx);
            if open && let Some(focus) = restore {
                focus.focus(window, cx);
            }
            if open != state.open || accepted_path != state.accepted_path || disabled {
                state.query = state.query.reset();
                state.hover_task = None;
                state.corridor_task = None;
                state.corridor = None;
                state.hovered = None;
            }
            state.bar = parent.read(cx).bar.clone();
            state.owner = LevelOwner::Child { parent: parent.downgrade(), root, path: path.into() };
            state.open = open;
            state.root_open = root_open;
            state.accepted_path = accepted_path;
            if state.pending_branch.as_ref().is_some_and(|branch|
                state.accepted_path.get(state.owner.path().len()) != Some(branch)) {
                state.pending_branch = None;
            }
            state.disabled = disabled;
            state.focus = focus.clone();
            state.path_change = path_change;
            state.invoke = invoke;
            state.popup = Some(popup.clone());
            state.reconcile_branch_activation();
            if opened && pending {
                state.active = (!state.items.is_empty()).then_some(0);
                state.pending_reveal = state.items.first().map(|item| item.id.clone());
                state.items.first().map(|item| item.focus.clone())
            } else { None }
        });
        parent.update(cx, |parent, _| {
            parent.children.insert(branch.id.clone(), state.downgrade());
            if open && pending { parent.pending_branch = None; }
        });
        let dismissed = state.downgrade();
        popup.synchronize_with_focus(
            if open { PopupVisibility::Visible } else { PopupVisibility::Hidden },
            PopupExit::Immediate, PopupModality::NonModal,
            PopupFocusOptions {
                policy: PopupFocusPolicy::Composite,
                initial: if pending { PopupFocusTarget::Default } else { PopupFocusTarget::None },
                final_target: if disabled || branch.disabled { PopupFocusTarget::None } else { PopupFocusTarget::Default },
            }, focus, Rc::new(move |reason, window, cx| {
                if let Some(state) = dismissed.upgrade() {
                    state.update(cx, |state, cx| state.request_dismiss(reason, window, cx));
                }
            }), None, window, cx,
        );
        schedule_item_focus(&state, initial, &popup, window);
        let menu_id: SharedString = format!("menu-{:?}", state.entity_id()).into();
        let trigger_id: SharedString = format!("menu-{:?}-trigger", state.entity_id()).into();
        let row = RowPresentation {
            id: branch.id, label: branch.label, content: branch.row,
            style: branch.state_style.map(|style| RowStyle::Submenu { open, style }),
        };
        let measured = popup.clone();
        let mut row = render_row(row, index, parent, window, cx)
            .accessibility_id(trigger_id.clone()).aria_expanded(open).aria_controls(menu_id.clone())
            .on_prepainted(move |bounds, window, _| measured.measure_trigger(bounds, window));
        if popup.presence().is_present() {
            let content = branch.content.id("menu-content").flex().flex_col().role(Role::Menu)
                .occlude().accessibility_id(menu_id).aria_labelled_by(trigger_id);
            let surface = render_entries(content, branch.entries, &state, window, cx);
            let surface = popup.decorate_popup(surface);
            let surface = with_input(surface, &state, &popup.focus_handle(), MenuInputPart::Popup, window, cx);
            let surface = MenuSurface { child: scroll_surface(surface, &state, window, cx).into_any_element(), state: state.downgrade(), geometry: state.read(cx).geometry.clone() };
            row = row.child(popup.positioned(branch.position, surface));
        }
        row
    })
}

struct MenuSurface<T> {
    child: gpui::AnyElement,
    state: gpui::WeakEntity<Runtime<T>>,
    geometry: Rc<Cell<Option<crate::popup::PopupGeometry>>>,
}
impl<T: Clone + 'static> IntoElement for MenuSurface<T> {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl<T: Clone + 'static> gpui::Element for MenuSurface<T> {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.geometry.set(Some(
            *window
                .element_context::<crate::popup::PopupGeometry>()
                .expect("menu surface must be prepainted by its positioner"),
        ));
        self.child.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let state = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
            if phase == gpui::DispatchPhase::Capture
                && let Some(state) = state.upgrade()
            {
                state.update(cx, |state, cx| {
                    state.pointer_move(event.position, window, cx)
                });
            }
        });
        self.child.paint(window, cx);
    }
}

/// Checks only the declared tree, without changing accepted expansion data.
fn entries_at_path<'a, T>(entries: &'a [Entry<T>], path: &[ElementId]) -> &'a [Entry<T>] {
    let mut current = entries;
    for (depth, id) in path.iter().enumerate() {
        let branch = current.iter().find_map(|entry| match entry {
            Entry::Submenu(branch) if &branch.id == id => Some(branch),
            _ => None,
        });
        current = &branch
            .unwrap_or_else(|| {
                panic!(
                    "menu open path {:?}: no submenu {} at depth {}",
                    path, id, depth
                )
            })
            .entries;
    }
    current
}

/// Sibling IDs identify focus and expansion within one level only.
fn validate_entry_ids<T>(entries: &[Entry<T>], path: &[ElementId]) {
    let mut ids = HashSet::new();
    for id in entries.iter().flat_map(|entry| {
        let (id, choices) = match entry {
            Entry::Command(item) => (Some(&item.id), None),
            Entry::Submenu(branch) => (Some(&branch.id), None),
            Entry::Choices(group) => (Some(&group.id), Some(group.items.as_slice())),
            Entry::Separator(_) => (None, None),
        };
        id.into_iter()
            .chain(choices.into_iter().flatten().map(|item| &item.id))
    }) {
        assert!(
            ids.insert(id),
            "menu level {:?}: duplicate item ID {}",
            path,
            id
        );
    }
    for entry in entries {
        if let Entry::Submenu(branch) = entry {
            let mut child_path = path.to_vec();
            child_path.push(branch.id.clone());
            validate_entry_ids(&branch.entries, &child_path);
        }
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
