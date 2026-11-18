mod score;
use crate::{
    Input, InputGroup, InputGroupAddonKind, InputGroupAppearance,
    collection::{CollectionItem, CollectionNavigation, navigation_target},
    input::{
        TextBoundary, TextCommand, TextCommandResult, TextComposite, TextDirection, TextDocument,
        TextEdit,
    },
    scroll_area::{MeasuredLayout, ScrollViewport, ScrollViewportPresentation},
};
use gpui::{
    AnyElement, App, Context, Div, ElementId, FocusHandle, InteractiveElement, IntoElement,
    LayoutId, ParentElement, Refineable, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
/// Navigation requests from an external editing surface. Text input stays with its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandInputAction {
    Previous,
    Next,
    First,
    Last,
    Activate,
}
type ExternalCommandDispatch = Rc<dyn Fn(CommandInputAction, &mut Window, &mut App) -> bool>;
/// Connects an application-owned input to a Command result list without mounting another input.
#[derive(Clone)]
pub struct CommandInputHost {
    focus: FocusHandle,
    owner: SharedString,
    dispatch: Rc<RefCell<Option<ExternalCommandDispatch>>>,
}
impl PartialEq for CommandInputHost {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.dispatch, &other.dispatch)
    }
}
impl CommandInputHost {
    pub fn new(focus: FocusHandle, owner: impl Into<SharedString>) -> Self {
        Self {
            focus,
            owner: owner.into(),
            dispatch: Rc::default(),
        }
    }
    pub fn owner_id(&self) -> SharedString {
        self.owner.clone()
    }
    /// Queues a request after the current input owner's update lease is released.
    /// Returns false when no mounted command accepts the request.
    pub fn request(&self, action: CommandInputAction, window: &mut Window, cx: &mut App) -> bool {
        let dispatch = self.dispatch.borrow().clone();
        dispatch.is_some_and(|dispatch| dispatch(action, window, cx))
    }
    pub fn disconnect(&self) {
        self.dispatch.borrow_mut().take();
    }
}
gpui::actions!(command, [NextCommand, PreviousCommand]);
struct Bindings;
impl gpui::Global for Bindings {}
fn install_bindings(cx: &mut App) {
    if cx.has_global::<Bindings>() {
        return;
    }
    cx.bind_keys([
        gpui::KeyBinding::new("ctrl-n", NextCommand, Some("KinuCommand")),
        gpui::KeyBinding::new("ctrl-j", NextCommand, Some("KinuCommand")),
        gpui::KeyBinding::new("ctrl-p", PreviousCommand, Some("KinuCommand")),
        gpui::KeyBinding::new("ctrl-k", PreviousCommand, Some("KinuCommand")),
    ]);
    cx.set_global(Bindings);
}
/// Invalid command-dialog binding: one non-text modifier and one key are required.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandDialogShortcutError {
    keystroke: gpui::Keystroke,
}
impl std::fmt::Display for CommandDialogShortcutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Command dialog shortcut requires one Ctrl/Alt/Command/Fn-modified keystroke; received {:?}",
            self.keystroke
        )
    }
}
impl std::error::Error for CommandDialogShortcutError {}

fn dialog_shortcut_key(
    key: gpui::Keystroke,
) -> Result<gpui::Keystroke, CommandDialogShortcutError> {
    let modifiers = key.modifiers;
    if key.key.is_empty()
        || key.key.chars().any(char::is_whitespace)
        || !(modifiers.control || modifiers.alt || modifiers.platform || modifiers.function)
    {
        return Err(CommandDialogShortcutError { keystroke: key });
    }
    gpui::Keystroke::parse(&key.unparse())
        .map_err(|_| CommandDialogShortcutError { keystroke: key })
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct ToggleCommandDialog(gpui::Keystroke);

#[derive(Default)]
struct CommandDialogBindings {
    keys: std::collections::HashSet<gpui::Keystroke>,
}
impl gpui::Global for CommandDialogBindings {}
fn install_dialog_bindings(key: &gpui::Keystroke, cx: &mut App) {
    if !cx.has_global::<CommandDialogBindings>() {
        cx.set_global(CommandDialogBindings::default());
    }
    if cx
        .global_mut::<CommandDialogBindings>()
        .keys
        .insert(key.clone())
    {
        cx.bind_keys([gpui::KeyBinding::new(
            &key.unparse(),
            ToggleCommandDialog(key.clone()),
            Some("KinuCommandDialogShortcut"),
        )]);
    }
}

type DialogShortcutChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;
struct DialogShortcutEntry {
    key: gpui::Keystroke,
    order: u64,
    open: bool,
    scope: Option<FocusHandle>,
    change: DialogShortcutChange,
}
#[derive(Default)]
struct DialogShortcutRegistry {
    next_order: u64,
    entries: Vec<std::rc::Weak<DialogShortcutEntry>>,
}
impl DialogShortcutRegistry {
    fn mount(&mut self) -> u64 {
        let order = self.next_order;
        self.next_order = self
            .next_order
            .checked_add(1)
            .expect("Command dialog shortcut mount sequence exhausted");
        order
    }
    fn register(&mut self, entry: &Rc<DialogShortcutEntry>) {
        self.entries.retain(|entry| entry.strong_count() > 0);
        self.entries.push(Rc::downgrade(entry));
    }
    fn winner(
        &mut self,
        key: &gpui::Keystroke,
        window: &Window,
        cx: &App,
    ) -> Option<Rc<DialogShortcutEntry>> {
        self.entries.retain(|entry| entry.strong_count() > 0);
        let peers = self
            .entries
            .iter()
            .filter_map(std::rc::Weak::upgrade)
            .filter(|entry| &entry.key == key)
            .collect::<Vec<_>>();
        peers
            .iter()
            .filter(|entry| entry.open)
            .min_by_key(|entry| entry.order)
            .cloned()
            .or_else(|| {
                peers
                    .into_iter()
                    .filter(|entry| {
                        entry
                            .scope
                            .as_ref()
                            .is_none_or(|scope| scope.contains_focused(window, cx))
                    })
                    .max_by_key(|entry| entry.order)
            })
    }
}
struct DialogShortcutMount {
    key: gpui::Keystroke,
    order: u64,
}

/// Declares a shortcut for application-owned dialog visibility without moving focus.
///
/// Keep this zero-sized element mounted beside the dialog, including while closed.
/// An open peer answers first regardless of scope. Otherwise the latest mounted peer
/// whose explicit focus scope contains focus answers. `None` scope is window-wide.
/// Repainting or rejecting a requested value does not change mount priority.
/// Focused and ancestor actions may consume the key before this declaration runs.
pub struct CommandDialogShortcut {
    id: ElementId,
    key: gpui::Keystroke,
    open: bool,
    scope: Option<FocusHandle>,
    change: DialogShortcutChange,
}
impl CommandDialogShortcut {
    pub fn new(
        id: impl Into<ElementId>,
        key: gpui::Keystroke,
        open: bool,
        scope: Option<FocusHandle>,
        change: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Result<Self, CommandDialogShortcutError> {
        Ok(Self {
            id: id.into(),
            key: dialog_shortcut_key(key)?,
            open,
            scope,
            change: Rc::new(change),
        })
    }
}
impl IntoElement for CommandDialogShortcut {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl gpui::Element for CommandDialogShortcut {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = gpui::Style::default();
        style.size = gpui::size(gpui::px(0.).into(), gpui::px(0.).into());
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
    fn paint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if window.is_content_inert() {
            return;
        }
        install_dialog_bindings(&self.key, cx);
        let registry = window.get_or_insert_window_state(|| {
            std::cell::RefCell::new(DialogShortcutRegistry::default())
        });
        let order = window.with_element_state(
            id.expect("Command dialog shortcut requires a stable owner id"),
            |previous: Option<DialogShortcutMount>, _| {
                let mount = previous
                    .filter(|mount| mount.key == self.key)
                    .unwrap_or_else(|| DialogShortcutMount {
                        key: self.key.clone(),
                        order: registry.borrow_mut().mount(),
                    });
                (mount.order, mount)
            },
        );
        let entry = Rc::new(DialogShortcutEntry {
            key: self.key.clone(),
            order,
            open: self.open,
            scope: self.scope.clone(),
            change: self.change.clone(),
        });
        registry.borrow_mut().register(&entry);
        // Only the live paint-owned listener retains the entry. Cached/deferred
        // dispatch reuse retains it; unmount and inert frames release it.
        window.on_window_action(
            "KinuCommandDialogShortcut",
            move |action: &ToggleCommandDialog, window, cx| {
                let _live_owner = &entry;
                let winner = registry.borrow_mut().winner(&action.0, window, cx);
                if let Some(winner) = winner {
                    match window
                        .action_invocation()
                        .expect("Command dialog shortcut must run inside typed action dispatch")
                    {
                        gpui::ActionInvocation::KeyRepeat => {}
                        gpui::ActionInvocation::KeyPress | gpui::ActionInvocation::Programmatic => {
                            (winner.change)(!winner.open, window, cx);
                        }
                    }
                } else {
                    cx.propagate();
                }
            },
        );
    }
}

type QueryChange = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type Activate<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandNavigation {
    StopAtEnds,
    Wrap,
}
/// Search and ordering are accepted together by the native collection owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandSearch {
    FuzzyRanked,
    AllWordsInSourceOrder,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CommandRevealPolicy {
    Nearest,
    CenteredSpring(gpui::SpringConfig),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandPointerPolicy {
    Rows,
    NearestEnabled,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandBoundaryPolicy {
    Always,
    EmptyQuery,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandEscapePolicy {
    Propagate,
    ClearQuery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandEnvironment {
    Inline,
    Dialog,
}

#[derive(Clone)]
pub struct CommandTab {
    id: ElementId,
    label: SharedString,
    disabled: bool,
}
impl CommandTab {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            disabled: false,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
type TabChange = Rc<dyn Fn(&ElementId, &mut Window, &mut App)>;
#[derive(Clone)]
pub struct CommandTabs {
    selected: ElementId,
    items: Vec<CommandTab>,
    change: Option<TabChange>,
}
impl CommandTabs {
    pub fn new(selected: impl Into<ElementId>) -> Self {
        Self {
            selected: selected.into(),
            items: Vec::new(),
            change: None,
        }
    }
    pub fn item(mut self, item: CommandTab) -> Self {
        assert!(
            !self.items.iter().any(|other| other.id == item.id),
            "Command tabs: duplicate tab {}",
            item.id
        );
        self.items.push(item);
        self
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&ElementId, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}
pub struct CommandTabFacts {
    pub id: ElementId,
    pub focus: FocusHandle,
    pub label: SharedString,
    pub selected: bool,
    pub disabled: bool,
}
pub struct CommandHeaderFacts {
    pub tabs_present: bool,
    pub filters_present: bool,
}
/// Explicit choice IDs shown first while the controlled query is empty.
#[derive(Clone)]
pub struct CommandSuggestions {
    item_ids: Vec<ElementId>,
    heading: SharedString,
}
impl CommandSuggestions {
    pub fn new(item_ids: Vec<ElementId>, heading: impl Into<SharedString>) -> Self {
        let mut seen = std::collections::HashSet::new();
        for id in &item_ids {
            assert!(
                seen.insert(id.clone()),
                "Command suggestions contain duplicate item ID: {id}"
            );
        }
        Self {
            item_ids,
            heading: heading.into(),
        }
    }
}
#[derive(Clone, Default)]
pub struct CommandAppearance {
    pub input_group: Option<InputGroupAppearance>,
    pub icon_size: Option<f32>,
    pub root: StyleRefinement,
    pub input_wrapper: StyleRefinement,
    pub input: StyleRefinement,
    pub list: StyleRefinement,
    pub scroll_padding: gpui::Edges<gpui::Pixels>,
    pub separator: StyleRefinement,
    pub row: StyleRefinement,
    pub highlighted: StyleRefinement,
    pub disabled: StyleRefinement,
    pub group: StyleRefinement,
    pub heading: StyleRefinement,
    pub empty: StyleRefinement,
    pub shortcut: StyleRefinement,
    pub search: Option<Rc<dyn Fn() -> AnyElement>>,
}
#[derive(Clone)]
pub struct CommandInputFacts {
    pub id: ElementId,
    pub focused: bool,
    pub disabled: bool,
}
/// Accepted native row facts. Presentation callbacks cannot change selection or dispatch input.
#[derive(Clone)]
pub struct CommandRowFacts {
    pub owner: ElementId,
    pub id: ElementId,
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub group: Option<SharedString>,
    pub shortcut: Option<SharedString>,
    pub highlighted: bool,
    pub disabled: bool,
}
#[derive(Clone)]
pub struct CommandListRow {
    pub id: ElementId,
    pub bounds: Option<gpui::Bounds<gpui::Pixels>>,
    pub disabled: bool,
    pub highlighted: bool,
}
pub struct CommandListFacts {
    pub rows: Vec<CommandListRow>,
    pub active_id: Option<ElementId>,
    pub keyboard_origin: bool,
    pub viewport_bounds: gpui::Bounds<gpui::Pixels>,
    pub query_revision: u64,
}
pub struct CommandFooterFacts {
    pub tabs_present: bool,
    pub dialog: bool,
    pub active_id: Option<ElementId>,
    pub active_label: Option<SharedString>,
    pub active_action: Option<SharedString>,
}
#[derive(Clone, Copy)]
pub struct CommandListState {
    pub empty: bool,
    pub tabs_present: bool,
    pub filters_present: bool,
}
/// Separate styles for a constrained scroll viewport and its natural-height list.
#[derive(Default)]
pub struct CommandListLayout {
    pub viewport: StyleRefinement,
    pub content: StyleRefinement,
    pub empty_content: StyleRefinement,
}
pub struct CommandFrameFacts {
    pub environment: CommandEnvironment,
    pub collection_revision: u64,
    pub query_revision: u64,
    pub empty: bool,
}
type RowPresentation = Rc<dyn Fn(&CommandRowFacts, &mut Window, &mut App) -> AnyElement>;
type ListPresentation = Rc<dyn Fn(&CommandListFacts, &mut Window, &mut App) -> AnyElement>;
type FooterPresentation = Rc<dyn Fn(&CommandFooterFacts, &mut Window, &mut App) -> AnyElement>;
type FramePresentation =
    Box<dyn FnOnce(AnyElement, &CommandFrameFacts, &mut Window, &mut App) -> AnyElement>;
type ViewportPresentation =
    Rc<dyn Fn(ScrollViewportPresentation, &mut Window, &mut App) -> ScrollViewportPresentation>;
/// Display slots around the single native input and accepted collection.
#[derive(Default)]
pub struct CommandPartsPresentation {
    tab: Option<Rc<dyn Fn(&CommandTabFacts, &mut Window, &mut App) -> AnyElement>>,
    tabs: Option<Box<dyn FnOnce(crate::Tabs<ElementId>, &mut Window, &mut App) -> AnyElement>>,
    tabs_with_filters: Option<
        Box<
            dyn FnOnce(
                crate::Tabs<ElementId>,
                Option<AnyElement>,
                &mut Window,
                &mut App,
            ) -> AnyElement,
        >,
    >,
    header: Option<
        Box<dyn FnOnce(AnyElement, &CommandHeaderFacts, &mut Window, &mut App) -> AnyElement>,
    >,
    input_text_alignment: Option<crate::InputTextAlignment>,
    search: Option<Rc<dyn Fn(&CommandInputFacts, &mut Window, &mut App) -> AnyElement>>,
    shortcut: Option<Rc<dyn Fn(&SharedString, &mut Window, &mut App) -> AnyElement>>,
    list_layout: Option<Rc<dyn Fn(CommandListState) -> CommandListLayout>>,
    row: Option<RowPresentation>,
    behind: Option<ListPresentation>,
    above: Option<ListPresentation>,
    footer: Option<FooterPresentation>,
    frame: Option<FramePresentation>,
    viewport: Option<ViewportPresentation>,
}
impl CommandPartsPresentation {
    pub fn tab(
        mut self,
        render: impl Fn(&CommandTabFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.tab = Some(Rc::new(render));
        self
    }
    pub fn tabs(
        mut self,
        render: impl FnOnce(crate::Tabs<ElementId>, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.tabs = Some(Box::new(render));
        self
    }
    /// Arranges native tabs and prepared filters in one presentation-owned row.
    /// When set, this slot takes precedence over `tabs`; input ownership stays native.
    pub fn tabs_with_filters(
        mut self,
        render: impl FnOnce(
            crate::Tabs<ElementId>,
            Option<AnyElement>,
            &mut Window,
            &mut App,
        ) -> AnyElement
        + 'static,
    ) -> Self {
        self.tabs_with_filters = Some(Box::new(render));
        self
    }
    pub fn header(
        mut self,
        render: impl FnOnce(AnyElement, &CommandHeaderFacts, &mut Window, &mut App) -> AnyElement
        + 'static,
    ) -> Self {
        self.header = Some(Box::new(render));
        self
    }
    /// Aligns the existing native input without replacing its document or focus owner.
    pub fn input_text_alignment(mut self, alignment: crate::InputTextAlignment) -> Self {
        self.input_text_alignment = Some(alignment);
        self
    }
    /// Decorates the native viewport without creating another scroll owner.
    pub fn viewport(
        mut self,
        render: impl Fn(ScrollViewportPresentation, &mut Window, &mut App) -> ScrollViewportPresentation
        + 'static,
    ) -> Self {
        self.viewport = Some(Rc::new(render));
        self
    }
    pub fn new() -> Self {
        Self::default()
    }
    pub fn search(
        mut self,
        render: impl Fn(&CommandInputFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.search = Some(Rc::new(render));
        self
    }
    pub fn shortcut(
        mut self,
        render: impl Fn(&SharedString, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.shortcut = Some(Rc::new(render));
        self
    }
    /// Keeps the viewport's cap separate from the list's retained empty height.
    pub fn list_layout(
        mut self,
        render: impl Fn(CommandListState) -> CommandListLayout + 'static,
    ) -> Self {
        self.list_layout = Some(Rc::new(render));
        self
    }
    pub fn row(
        mut self,
        render: impl Fn(&CommandRowFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.row = Some(Rc::new(render));
        self
    }
    pub fn behind(
        mut self,
        render: impl Fn(&CommandListFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.behind = Some(Rc::new(render));
        self
    }
    pub fn above(
        mut self,
        render: impl Fn(&CommandListFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.above = Some(Rc::new(render));
        self
    }
    pub fn footer(
        mut self,
        render: impl Fn(&CommandFooterFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.footer = Some(Rc::new(render));
        self
    }
    pub fn frame(
        mut self,
        render: impl FnOnce(AnyElement, &CommandFrameFacts, &mut Window, &mut App) -> AnyElement
        + 'static,
    ) -> Self {
        self.frame = Some(Box::new(render));
        self
    }
}
enum CommandContent {
    Static(Div),
    Presented(RowPresentation),
}
/// One command's semantic value and caller-owned content.
pub struct CommandItem<T> {
    id: ElementId,
    value: T,
    label: SharedString,
    description: Option<SharedString>,
    keywords: Vec<SharedString>,
    group: Option<SharedString>,
    disabled: bool,
    content: Option<CommandContent>,
    action_label: Option<SharedString>,
    shortcut: Option<SharedString>,
}
impl<T> CommandItem<T> {
    pub fn new(id: impl Into<ElementId>, value: T, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value,
            label: label.into(),
            description: None,
            keywords: Vec::new(),
            group: None,
            disabled: false,
            content: None,
            action_label: None,
            shortcut: None,
        }
    }
    /// Searchable description; visual content remains caller-owned.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
    pub fn keywords(mut self, keywords: Vec<SharedString>) -> Self {
        self.keywords = keywords;
        self
    }
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.content = Some(CommandContent::Static(content));
        self
    }
    pub fn content_with_state(
        mut self,
        render: impl Fn(&CommandRowFacts, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.content = Some(CommandContent::Presented(Rc::new(render)));
        self
    }
    /// The action wording displayed by a command footer; not a keybinding or callback.
    pub fn action_label(mut self, label: impl Into<SharedString>) -> Self {
        self.action_label = Some(label.into());
        self
    }
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }
}
#[derive(Clone)]
struct Entry<T> {
    id: ElementId,
    value: T,
    label: SharedString,
    section: CommandSection,
    action_label: Option<SharedString>,
    disabled: bool,
    layout: Rc<Cell<Option<LayoutId>>>,
    bounds: Option<Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>>>,
}
fn nearest_enabled<T>(items: &[Entry<T>], pointer: gpui::Point<gpui::Pixels>) -> Option<ElementId> {
    items
        .iter()
        .filter(|item| !item.disabled)
        .filter_map(|item| {
            let bounds = item.bounds.as_ref()?.get()?;
            let distance = if bounds.contains(&pointer) {
                0.
            } else {
                let delta = pointer.y - bounds.center().y;
                f32::from(delta).abs()
            };
            Some((item.id.clone(), distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

#[derive(Clone)]
struct CommandRowRenderer<T: Clone + 'static> {
    owner: ElementId,
    state: gpui::Entity<Runtime<T>>,
    appearance: CommandAppearance,
    row: Option<RowPresentation>,
    shortcut: Option<Rc<dyn Fn(&SharedString, &mut Window, &mut App) -> AnyElement>>,
    input_id: SharedString,
    disabled: bool,
}
impl<T: Clone + 'static> CommandRowRenderer<T> {
    fn render(
        &self,
        item: CommandItem<T>,
        entry: &Entry<T>,
        index: usize,
        count: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let state = &self.state;
        let active = state.read(cx).active.as_ref() == Some(&item.id);

        let item_id = item.id.clone();
        let hover = state.downgrade();
        let activate = state.downgrade();
        let value = item.value;
        let disabled = item.disabled || self.disabled;
        let facts = (matches!(&item.content, Some(CommandContent::Presented(_)))
            || item.content.is_none() && self.row.is_some())
        .then(|| CommandRowFacts {
            owner: self.owner.clone(),
            id: item.id.clone(),
            label: item.label.clone(),
            description: item.description.clone(),
            group: item.group.clone(),
            shortcut: item.shortcut.clone(),
            highlighted: active,
            disabled,
        });
        let content = match item.content {
            Some(CommandContent::Static(content)) => content,
            Some(CommandContent::Presented(render)) => {
                div().min_w(gpui::px(0.)).flex_1().child(render(
                    facts.as_ref().expect("presented row has accepted facts"),
                    window,
                    cx,
                ))
            }
            None => match &self.row {
                Some(render) => div().min_w(gpui::px(0.)).flex_1().child(render(
                    facts.as_ref().expect("presented row has accepted facts"),
                    window,
                    cx,
                )),
                None => div().child(item.label.clone()),
            },
        };
        let mut row = content
            .id(item.id.clone())
            .role(Role::ListBoxOption)
            .accessibility_id(format!("kinu-command-{:?}-{}", state.entity_id(), item.id))
            .aria_label(item.label)
            .aria_disabled(disabled)
            .aria_position_in_set(index + 1)
            .aria_size_of_set(count)
            .aria_selected(active)
            .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                window.prevent_default()
            })
            .on_hover(move |over, _, cx| {
                if *over && !disabled {
                    if let Some(state) = hover.upgrade() {
                        state.update(cx, |state, cx| {
                            if !state.composing(cx) {
                                state.keyboard_origin = false;
                                state.reveal = None;
                                state.cancel_reveal = true;
                                state.active = Some(item_id.clone());
                                cx.notify();
                            }
                        });
                    }
                }
            })
            .on_click(move |_, window, cx| {
                if !disabled {
                    if let Some(state) = activate.upgrade() {
                        let callback = state.read(cx).activate.clone();
                        if let Some(callback) = callback {
                            callback(&value, window, cx);
                        }
                    }
                }
                cx.stop_propagation();
            });
        row.style().refine(&self.appearance.row);
        if active {
            row.style().refine(&self.appearance.highlighted);
            row = row.aria_active_descendant_for(self.input_id.clone());
        }
        if disabled {
            row.style().refine(&self.appearance.disabled);
        }
        if let Some(shortcut) = item.shortcut {
            let mut text = match &self.shortcut {
                Some(render) => div().child(render(&shortcut, window, cx)),
                None => div().child(shortcut),
            };
            text.style().refine(&self.appearance.shortcut);
            row = row.child(text);
        }
        let row = match self.appearance.icon_size {
            Some(size) => {
                gpui::ElementContextScope::new(crate::IconSize(size), row).into_any_element()
            }
            None => row.into_any_element(),
        };
        let bounds = entry
            .bounds
            .clone()
            .expect("Command row retains measured bounds");
        MeasuredLayout::new(row, entry.layout.clone())
            .bounds(bounds)
            .into_any_element()
    }
}

#[derive(Clone)]
struct CommandVirtualRow {
    prefix: Option<(gpui::DefiniteLength, bool)>,
    heading: Option<SharedString>,
    group: Option<StyleRefinement>,
}

// Padding and inherited text can be distributed across independently measured rows.
// A caller's group-wide surface or layout remains on its existing owned section path.
fn command_group_is_distributable(group: &StyleRefinement) -> bool {
    let mut remaining = group.clone();
    remaining.padding = Default::default();
    remaining.text = Default::default();
    remaining.gap = Default::default();
    gpui::IsEmpty::is_empty(&remaining)
}

fn command_virtual_rows<T>(
    projected: &[ProjectedCommand<T>],
    appearance: &CommandAppearance,
    list: &StyleRefinement,
    empty_query: bool,
) -> Vec<CommandVirtualRow> {
    let mut list_style = gpui::Style::default();
    list_style.refine(list);
    let list_gap = list_style.gap.height;
    let mut group_style = gpui::Style::default();
    group_style.refine(&appearance.group);
    let group_gap = group_style.gap.height;
    projected
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let first = index == 0 || projected[index - 1].section != row.section;
            let last = index + 1 == projected.len() || projected[index + 1].section != row.section;
            let prefix = (first && index != 0).then_some((list_gap, empty_query));
            let group = row.heading.as_ref().map(|_| {
                let mut style = appearance.group.clone();
                if !first {
                    style.padding.top = Some(gpui::px(0.).into());
                }
                if !last {
                    style.padding.bottom = Some(group_gap.into());
                }
                style
            });
            CommandVirtualRow {
                prefix,
                heading: first.then(|| row.heading.clone()).flatten(),
                group,
            }
        })
        .collect()
}

fn repeatable_command_item<T: Clone>(item: &CommandItem<T>) -> CommandItem<T> {
    let content = match &item.content {
        None => None,
        Some(CommandContent::Presented(render)) => Some(CommandContent::Presented(render.clone())),
        Some(CommandContent::Static(_)) => {
            unreachable!("Owned command content uses the eager path")
        }
    };
    CommandItem {
        id: item.id.clone(),
        value: item.value.clone(),
        label: item.label.clone(),
        description: item.description.clone(),
        keywords: Vec::new(),
        group: item.group.clone(),
        disabled: item.disabled,
        content,
        action_label: item.action_label.clone(),
        shortcut: item.shortcut.clone(),
    }
}

struct Runtime<T> {
    tabs: Option<CommandTabs>,
    items: Vec<Entry<T>>,
    active: Option<ElementId>,
    query: SharedString,
    focus: FocusHandle,
    internal_focus: Option<FocusHandle>,
    document: Option<TextDocument>,
    scroll: ScrollHandle,
    virtual_list: Option<gpui::ListState>,
    virtual_keys: Vec<ElementId>,
    virtual_generation: u64,
    reveal: Option<ElementId>,
    reveal_start: bool,
    cancel_reveal: bool,
    reveal_policy: CommandRevealPolicy,
    change: Option<QueryChange>,
    activate: Option<Activate<T>>,
    navigation: CommandNavigation,
    boundary: CommandBoundaryPolicy,
    escape: CommandEscapePolicy,
    disabled: bool,
    keyboard_origin: bool,
    collection_revision: u64,
    query_revision: u64,
    shown_list_height: gpui::Pixels,
}
impl<T: Clone + 'static> Runtime<T> {
    fn navigate(&mut self, kind: CollectionNavigation, cx: &mut Context<Self>) {
        self.keyboard_origin = true;
        let current = self
            .active
            .as_ref()
            .and_then(|id| self.items.iter().position(|i| &i.id == id));
        let facts: Vec<_> = self
            .items
            .iter()
            .map(|item| CollectionItem {
                text: &item.label,
                enabled: !item.disabled,
            })
            .collect();
        let next = navigation_target(&facts, current, kind);
        if self.navigation == CommandNavigation::StopAtEnds {
            if let (Some(old), Some(new)) = (current, next) {
                if (kind == CollectionNavigation::Next && new < old)
                    || (kind == CollectionNavigation::Previous && new > old)
                {
                    return;
                }
            }
        }
        self.active = next.map(|i| self.items[i].id.clone());
        self.reveal = self.active.clone();
        self.reveal_start = matches!(self.reveal_policy, CommandRevealPolicy::CenteredSpring(_))
            && self
                .items
                .first()
                .is_some_and(|item| Some(&item.id) == self.active.as_ref());
        cx.notify();
    }
    fn composing(&self, cx: &App) -> bool {
        self.document
            .as_ref()
            .and_then(|d| d.state(cx))
            .is_some_and(|d| d.composing)
    }
    fn command(
        &mut self,
        command: &TextCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> TextCommandResult {
        if self.disabled || self.composing(cx) {
            return TextCommandResult::ContinueToInput;
        }
        if let TextCommand::MoveHorizontal {
            direction,
            modifiers,
        } = command
            && !modifiers.modified()
            && let Some(tabs) = &self.tabs
        {
            let current = tabs.items.iter().position(|item| item.id == tabs.selected);
            let items = tabs
                .items
                .iter()
                .map(|item| CollectionItem {
                    text: item.label.as_ref(),
                    enabled: !item.disabled,
                })
                .collect::<Vec<_>>();
            let direction = match direction {
                TextDirection::Previous => CollectionNavigation::Previous,
                TextDirection::Next => CollectionNavigation::Next,
            };
            if let Some(next) = navigation_target(&items, current, direction)
                && tabs.items[next].id != tabs.selected
                && let Some(change) = &tabs.change
            {
                change(&tabs.items[next].id, window, cx);
            }
            return TextCommandResult::Handled;
        }
        if let TextCommand::MoveVertical {
            direction,
            modifiers,
        } = command
        {
            if modifiers.alt && !modifiers.control && !modifiers.platform && !modifiers.shift {
                let current = self
                    .active
                    .as_ref()
                    .and_then(|id| self.items.iter().position(|i| &i.id == id));
                if let Some(current) = current {
                    let group = self.items[current].section.clone();
                    let next = match direction {
                        TextDirection::Next => (current + 1..self.items.len())
                            .find(|&i| !self.items[i].disabled && self.items[i].section != group),
                        TextDirection::Previous => (0..current)
                            .rev()
                            .find(|&i| !self.items[i].disabled && self.items[i].section != group)
                            .and_then(|i| {
                                self.items.iter().position(|entry| {
                                    !entry.disabled && entry.section == self.items[i].section
                                })
                            }),
                    };
                    if let Some(next) = next {
                        self.active = Some(self.items[next].id.clone());
                        self.reveal = self.active.clone();
                        cx.notify();
                    }
                }
                return TextCommandResult::Handled;
            }
        }
        let direction = match command {
            TextCommand::MoveVertical {
                direction: TextDirection::Next,
                modifiers,
            } if !modifiers.modified() => Some(CollectionNavigation::Next),
            TextCommand::MoveVertical {
                direction: TextDirection::Previous,
                modifiers,
            } if !modifiers.modified() => Some(CollectionNavigation::Previous),
            TextCommand::MoveToBoundary {
                boundary: TextBoundary::Start,
                modifiers,
            } if !modifiers.modified()
                && (self.boundary == CommandBoundaryPolicy::Always || self.query.is_empty()) =>
            {
                Some(CollectionNavigation::First)
            }
            TextCommand::MoveToBoundary {
                boundary: TextBoundary::End,
                modifiers,
            } if !modifiers.modified()
                && (self.boundary == CommandBoundaryPolicy::Always || self.query.is_empty()) =>
            {
                Some(CollectionNavigation::Last)
            }
            _ => None,
        };
        if let Some(direction) = direction {
            self.navigate(direction, cx);
            return TextCommandResult::Handled;
        }
        if matches!(command, TextCommand::Cancel { modifiers } if !modifiers.modified())
            && self.escape == CommandEscapePolicy::ClearQuery
            && !self.query.is_empty()
        {
            if let Some(change) = &self.change {
                change(&"".into(), window, cx);
            }
            cx.notify();
            return TextCommandResult::Handled;
        }
        if matches!(command,TextCommand::Submit{modifiers} if !modifiers.modified()) {
            if let (Some(item), Some(activate)) = (
                self.items
                    .iter()
                    .find(|i| Some(&i.id) == self.active.as_ref() && !i.disabled),
                &self.activate,
            ) {
                activate(&item.value, window, cx);
            }
            return TextCommandResult::Handled;
        }
        TextCommandResult::ContinueToInput
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum CommandSection {
    Suggestions,
    Regular(Option<SharedString>),
}
struct ProjectedCommand<T> {
    order: usize,
    relevance: f64,
    section: CommandSection,
    heading: Option<SharedString>,
    item: CommandItem<T>,
}
fn project_items<T>(
    items: Vec<CommandItem<T>>,
    query: &str,
    search: CommandSearch,
    suggestions: Option<&CommandSuggestions>,
) -> Vec<ProjectedCommand<T>> {
    let mut seen = std::collections::HashSet::new();
    for item in &items {
        assert!(
            seen.insert(item.id.clone()),
            "Command item ids must be unique: {}",
            item.id
        );
    }
    if let Some(suggestions) = suggestions {
        for id in &suggestions.item_ids {
            assert!(
                seen.contains(id),
                "Command suggestion must identify a registered choice: {id}"
            );
        }
    }
    let words: Vec<String> = match search {
        CommandSearch::FuzzyRanked => Vec::new(),
        CommandSearch::AllWordsInSourceOrder => query
            .to_lowercase()
            .split(|c: char| {
                matches!(c as u32,
                0x0009..=0x000d | 0x0020 | 0x00a0 | 0x1680 | 0x2000..=0x200a
                | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
            })
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect(),
    };
    let mut ranked: Vec<_> = items
        .into_iter()
        .enumerate()
        .map(|(order, item)| {
            let relevance = match search {
                CommandSearch::FuzzyRanked => {
                    if let Some(description) = &item.description {
                        let mut keywords = item.keywords.clone();
                        keywords.push(description.clone());
                        score::score(&item.label, query.trim(), &keywords)
                    } else {
                        score::score(&item.label, query.trim(), &item.keywords)
                    }
                }
                CommandSearch::AllWordsInSourceOrder if words.is_empty() => 1.,
                CommandSearch::AllWordsInSourceOrder => {
                    let haystack = std::iter::once(item.label.as_ref())
                        .chain(item.description.iter().map(|text| text.as_ref()))
                        .chain(item.keywords.iter().map(|text| text.as_ref()))
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase();
                    if words.iter().all(|word| haystack.contains(word)) {
                        1.
                    } else {
                        0.
                    }
                }
            };
            ProjectedCommand {
                order,
                relevance,
                section: CommandSection::Regular(item.group.clone()),
                heading: item.group.clone(),
                item,
            }
        })
        .filter(|row| row.relevance > 0.)
        .collect();
    if !query.trim().is_empty() && search == CommandSearch::FuzzyRanked {
        let mut groups: std::collections::HashMap<CommandSection, (f64, usize)> =
            std::collections::HashMap::new();
        for row in &ranked {
            groups
                .entry(row.section.clone())
                .and_modify(|entry| {
                    entry.0 = entry.0.max(row.relevance);
                    entry.1 = entry.1.min(row.order);
                })
                .or_insert((row.relevance, row.order));
        }
        ranked.sort_by(|a, b| {
            let ga = groups.get(&a.section).expect("ranked group");
            let gb = groups.get(&b.section).expect("ranked group");
            gb.0.total_cmp(&ga.0)
                .then(ga.1.cmp(&gb.1))
                .then(b.relevance.total_cmp(&a.relevance))
                .then(a.order.cmp(&b.order))
        });
    }
    if query.is_empty()
        && let Some(suggestions) = suggestions
    {
        let mut suggested = Vec::new();
        for id in &suggestions.item_ids {
            let index = ranked
                .iter()
                .position(|row| &row.item.id == id)
                .expect("empty query retains registered suggestions");
            let mut row = ranked.remove(index);
            row.section = CommandSection::Suggestions;
            row.heading = Some(suggestions.heading.clone());
            suggested.push(row);
        }
        suggested.extend(ranked);
        ranked = suggested;
    }
    if search == CommandSearch::AllWordsInSourceOrder || query.is_empty() && suggestions.is_some() {
        let mut group_order = std::collections::HashMap::new();
        for row in &ranked {
            let next = group_order.len();
            group_order.entry(row.section.clone()).or_insert(next);
        }
        ranked.sort_by_key(|row| group_order[&row.section]);
    }
    ranked
}

/// An inline command collection with native editing, fuzzy ranking, and focus ownership.
#[derive(IntoElement)]
pub struct Command<T: Clone + 'static> {
    external_input: Option<CommandInputHost>,
    tabs: Option<CommandTabs>,
    filters: Option<AnyElement>,
    environment: CommandEnvironment,
    id: ElementId,
    query: SharedString,
    items: Vec<CommandItem<T>>,
    placeholder: SharedString,
    label: SharedString,
    empty: SharedString,
    disabled: bool,
    navigation: CommandNavigation,
    boundary: CommandBoundaryPolicy,
    escape: CommandEscapePolicy,
    search: CommandSearch,
    suggestions: Option<CommandSuggestions>,
    pointer: CommandPointerPolicy,
    reveal_policy: CommandRevealPolicy,
    appearance: CommandAppearance,
    parts: CommandPartsPresentation,
    style: StyleRefinement,
    change: Option<QueryChange>,
    activate: Option<Activate<T>>,
}
impl<T: Clone + 'static> Command<T> {
    pub fn new(id: impl Into<ElementId>, query: impl Into<SharedString>) -> Self {
        Self {
            tabs: None,
            filters: None,
            environment: CommandEnvironment::Inline,
            external_input: None,
            id: id.into(),
            query: query.into(),
            items: Vec::new(),
            placeholder: "Type a command or search...".into(),
            label: "Command menu".into(),
            empty: "No results found.".into(),
            disabled: false,
            navigation: CommandNavigation::StopAtEnds,
            boundary: CommandBoundaryPolicy::Always,
            escape: CommandEscapePolicy::Propagate,
            search: CommandSearch::FuzzyRanked,
            suggestions: None,
            pointer: CommandPointerPolicy::Rows,
            reveal_policy: CommandRevealPolicy::Nearest,
            appearance: CommandAppearance::default(),
            parts: CommandPartsPresentation::new(),
            style: StyleRefinement::default(),
            change: None,
            activate: None,
        }
    }
    pub fn external_input(mut self, host: CommandInputHost) -> Self {
        self.external_input = Some(host);
        self
    }
    pub fn item(mut self, item: CommandItem<T>) -> Self {
        self.items.push(item);
        self
    }
    /// Keeps tab selection controlled; both the input and tab strip share these requests.
    pub fn tabs(mut self, tabs: CommandTabs) -> Self {
        assert!(
            tabs.items.iter().any(|item| item.id == tabs.selected),
            "Command {}: selected tab {} is not registered",
            self.id,
            tabs.selected
        );
        self.tabs = Some(tabs);
        self
    }
    /// Supplies prepared filter controls; command matching remains native.
    pub fn filters(mut self, filters: impl IntoElement) -> Self {
        self.filters = Some(filters.into_any_element());
        self
    }
    pub fn environment(mut self, environment: CommandEnvironment) -> Self {
        self.environment = environment;
        if environment == CommandEnvironment::Dialog {
            self.escape = CommandEscapePolicy::Propagate;
        }
        self
    }
    pub fn parts_presentation(mut self, parts: CommandPartsPresentation) -> Self {
        self.parts = parts;
        self
    }
    pub fn appearance(mut self, appearance: CommandAppearance) -> Self {
        self.appearance = appearance;
        self
    }
    pub fn navigation(mut self, navigation: CommandNavigation) -> Self {
        self.navigation = navigation;
        self
    }
    pub fn search(mut self, search: CommandSearch) -> Self {
        self.search = search;
        self
    }
    pub fn suggestions(mut self, suggestions: CommandSuggestions) -> Self {
        self.suggestions = Some(suggestions);
        self
    }
    /// Lets headings and list gaps target their nearest enabled option.
    pub fn scroll_reveal(mut self, policy: CommandRevealPolicy) -> Self {
        self.reveal_policy = policy;
        self
    }
    pub fn pointer_navigation(mut self, policy: CommandPointerPolicy) -> Self {
        self.pointer = policy;
        self
    }
    pub fn boundary_navigation(mut self, policy: CommandBoundaryPolicy) -> Self {
        self.boundary = policy;
        self
    }
    pub fn escape_behavior(mut self, policy: CommandEscapePolicy) -> Self {
        self.escape = policy;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
    pub fn empty(mut self, empty: impl Into<SharedString>) -> Self {
        self.empty = empty.into();
        self
    }
    pub fn on_query_change(
        mut self,
        change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    pub fn on_activate(mut self, activate: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.activate = Some(Rc::new(activate));
        self
    }
}
impl<T: Clone + 'static> Styled for Command<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl<T: Clone + 'static> RenderOnce for Command<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        install_bindings(cx);
        let state =
            window.use_keyed_state(
                (self.id.clone(), "command-state"),
                cx,
                |_, cx| Runtime::<T> {
                    tabs: self.tabs.clone(),
                    items: Vec::new(),
                    active: None,
                    query: self.query.clone(),
                    focus: cx.focus_handle(),
                    internal_focus: None,
                    document: None,
                    scroll: ScrollHandle::new(),
                    virtual_list: None,
                    virtual_keys: Vec::new(),
                    virtual_generation: 0,
                    reveal: None,
                    reveal_start: false,
                    cancel_reveal: false,
                    reveal_policy: self.reveal_policy,
                    change: None,
                    activate: None,
                    navigation: self.navigation,
                    boundary: self.boundary,
                    escape: self.escape,
                    disabled: self.disabled,
                    keyboard_origin: true,
                    collection_revision: 0,
                    query_revision: 0,
                    shown_list_height: gpui::px(0.),
                },
            );
        let ranked = project_items(
            self.items,
            &self.query,
            self.search,
            self.suggestions.as_ref(),
        );
        state.update(cx, |runtime, cx| {
            let old = &runtime.items;
            let retained: std::collections::HashMap<_, _> =
                old.iter().map(|entry| (&entry.id, entry)).collect();
            let items: Vec<_> = ranked
                .iter()
                .map(|row| {
                    let previous = retained.get(&row.item.id).copied();
                    Entry {
                        id: row.item.id.clone(),
                        value: row.item.value.clone(),
                        label: row.item.label.clone(),
                        section: row.section.clone(),
                        action_label: row.item.action_label.clone(),
                        disabled: row.item.disabled,
                        bounds: Some(
                            previous
                                .and_then(|entry| entry.bounds.clone())
                                .unwrap_or_else(|| Rc::new(Cell::new(None))),
                        ),
                        layout: previous
                            .map_or_else(|| Rc::new(Cell::new(None)), |entry| entry.layout.clone()),
                    }
                })
                .collect();
            if runtime.query != self.query {
                runtime.virtual_list = None;
                runtime.virtual_keys.clear();
                if matches!(self.reveal_policy, CommandRevealPolicy::CenteredSpring(_)) {
                    runtime.reveal_start = true;
                }
                runtime.query_revision = runtime
                    .query_revision
                    .checked_add(1)
                    .expect("Command query revision overflow");
            }
            if old
                .iter()
                .map(|item| &item.id)
                .ne(items.iter().map(|item| &item.id))
            {
                runtime.collection_revision = runtime
                    .collection_revision
                    .checked_add(1)
                    .expect("Command collection revision overflow");
            }
            if runtime.query != self.query
                || runtime
                    .active
                    .as_ref()
                    .is_none_or(|id| !items.iter().any(|i| &i.id == id && !i.disabled))
            {
                runtime.active = if runtime.composing(cx) {
                    None
                } else {
                    items.iter().find(|i| !i.disabled).map(|i| i.id.clone())
                };
                runtime.reveal = runtime.active.clone();
            }
            runtime.query = self.query.clone();
            runtime.items = items;
            runtime.tabs = self.tabs.clone();
            runtime.change = self.change;
            runtime.activate = self.activate;
            runtime.navigation = self.navigation;
            runtime.reveal_policy = self.reveal_policy;
            runtime.boundary = self.boundary;
            runtime.escape = self.escape;
            runtime.disabled = self.disabled;
            if let Some(host) = &self.external_input {
                if runtime.internal_focus.is_none() {
                    runtime.internal_focus = Some(runtime.focus.clone());
                }
                runtime.focus = host.focus.clone();
                runtime.document = None;
            } else if let Some(focus) = runtime.internal_focus.take() {
                runtime.focus = focus;
            }
        });
        if let Some(host) = &self.external_input {
            let target = state.downgrade();
            *host.dispatch.borrow_mut() = Some(Rc::new(move |action, window, cx| {
                if target.upgrade().is_none() {
                    return false;
                }
                let target = target.clone();
                window.defer(cx, move |window, cx| {
                    if let Some(state) = target.upgrade() {
                        state.update(cx, |state, cx| {
                            if state.disabled || state.composing(cx) {
                                return;
                            }
                            match action {
                                CommandInputAction::Next => {
                                    state.navigate(CollectionNavigation::Next, cx)
                                }
                                CommandInputAction::Previous => {
                                    state.navigate(CollectionNavigation::Previous, cx)
                                }
                                CommandInputAction::First => {
                                    state.navigate(CollectionNavigation::First, cx)
                                }
                                CommandInputAction::Last => {
                                    state.navigate(CollectionNavigation::Last, cx)
                                }
                                CommandInputAction::Activate => {
                                    state.command(
                                        &TextCommand::Submit {
                                            modifiers: gpui::Modifiers::default(),
                                        },
                                        window,
                                        cx,
                                    );
                                }
                            }
                        });
                    }
                });
                true
            }));
        }
        let focus = state.read(cx).focus.clone();
        let list_id: SharedString = format!("kinu-command-{:?}-list", state.entity_id()).into();
        let input_id: SharedString = self.external_input.as_ref().map_or_else(
            || format!("kinu-command-{:?}-input", state.entity_id()).into(),
            CommandInputHost::owner_id,
        );
        let edit = state.downgrade();
        let commands = state.downgrade();
        let decorate = state.downgrade();
        let input_list = list_id.clone();
        let input_owner = input_id.clone();
        let mut input = Input::new((self.id.clone(), "input"), self.query.clone())
            .disabled(self.disabled)
            .placeholder(self.placeholder)
            .accessibility_label(self.label)
            .composite(TextComposite {
                value: self.query,
                focus: focus.clone(),
                disabled: self.disabled,
                read_only: false,
                on_edit: Rc::new(move |text, edit_kind, window, cx| {
                    if let Some(state) = edit.upgrade() {
                        state.update(cx, |state, cx| match edit_kind {
                            TextEdit::Preedit => {
                                state.active = None;
                                cx.notify();
                            }
                            TextEdit::Commit => {
                                if let Some(change) = &state.change {
                                    change(text, window, cx);
                                }
                            }
                        });
                    }
                }),
                on_command: Rc::new(move |command, window, cx| {
                    commands
                        .upgrade()
                        .map_or(TextCommandResult::Propagate, |state| {
                            state.update(cx, |state, cx| state.command(command, window, cx))
                        })
                }),
                decorate: Some(Box::new(move |mut input, document, _, cx| {
                    if let Some(state) = decorate.upgrade() {
                        state.update(cx, |state, _| state.document = Some(document));
                        input = input
                            .role(Role::ComboBox)
                            .accessibility_id(input_owner)
                            .aria_controls(input_list)
                            .aria_has_popup(Some(gpui::accesskit::HasPopup::Listbox))
                            .aria_expanded(true);
                    }
                    input
                })),
            });
        if let Some(alignment) = self.parts.input_text_alignment {
            input = input.text_alignment(alignment);
        }
        input.style().refine(&self.appearance.input);
        let mut input_group = InputGroup::new(
            (self.id.clone(), "input-group"),
            state.read(cx).query.clone(),
        )
        .with_input(input);
        if let Some(appearance) = self.appearance.input_group.clone() {
            input_group = input_group.appearance(appearance);
        }
        if let Some(search) = &self.parts.search {
            let facts = CommandInputFacts {
                id: (self.id.clone(), "search").into(),
                focused: focus.is_focused(window),
                disabled: self.disabled,
            };
            input_group =
                input_group.start(search(&facts, window, cx), InputGroupAddonKind::Content);
        } else if let Some(search) = &self.appearance.search {
            input_group = input_group.start(search(), InputGroupAddonKind::Content);
        }
        let mut input_wrapper = div().child(input_group);
        input_wrapper.style().refine(&self.appearance.input_wrapper);
        let header_facts = CommandHeaderFacts {
            tabs_present: self.tabs.is_some(),
            filters_present: self.filters.is_some(),
        };
        let mut header = div().flex().flex_col().child(input_wrapper);
        let mut filters = self.filters;
        if let Some(tabs) = &self.tabs {
            let handles =
                window.use_keyed_state((self.id.clone(), "command-tab-focus"), cx, |_, _| {
                    std::collections::HashMap::<ElementId, FocusHandle>::new()
                });
            let tab_focus = handles.update(cx, |handles, cx| {
                handles.retain(|id, _| tabs.items.iter().any(|tab| &tab.id == id));
                tabs.items
                    .iter()
                    .map(|tab| {
                        handles
                            .entry(tab.id.clone())
                            .or_insert_with(|| cx.focus_handle())
                            .clone()
                    })
                    .collect::<Vec<_>>()
            });
            let change = tabs.change.clone();
            let mut strip =
                crate::Tabs::new((self.id.clone(), "tabs"), Some(tabs.selected.clone()))
                    .disabled(self.disabled)
                    .activation(crate::TabActivation::Manual)
                    .accessibility_label("Filter results")
                    .list(
                        div()
                            .flex()
                            .items_center()
                            .capture_any_mouse_down(|event, window, _| {
                                if event.button == gpui::MouseButton::Left {
                                    window.prevent_default();
                                }
                            }),
                    )
                    .on_change(move |selected, window, cx| {
                        if let Some(change) = &change {
                            change(selected, window, cx);
                        }
                    });
            for (tab, focus) in tabs.items.iter().zip(tab_focus) {
                let facts = CommandTabFacts {
                    focus: focus.clone(),
                    id: tab.id.clone(),
                    label: tab.label.clone(),
                    selected: tab.id == tabs.selected,
                    disabled: tab.disabled || self.disabled,
                };
                let content = match &self.parts.tab {
                    Some(render) => render(&facts, window, cx),
                    None => div().child(tab.label.clone()).into_any_element(),
                };
                let mut trigger = crate::Button::new((tab.id.clone(), "command-tab"))
                    .accessibility_label(tab.label.clone())
                    .track_focus(&focus)
                    .child(content);
                trigger.control.element =
                    trigger
                        .control
                        .element
                        .capture_any_mouse_down(|event, window, _| {
                            if event.button == gpui::MouseButton::Left {
                                window.prevent_default();
                            }
                        });
                strip = strip.item(
                    crate::TabItem::linked(
                        tab.id.clone(),
                        tab.id.clone(),
                        trigger,
                        list_id.clone(),
                    )
                    .disabled(tab.disabled),
                );
            }
            let prepared = match self.parts.tabs_with_filters {
                Some(render) => render(strip, filters.take(), window, cx),
                None => {
                    let prepared = match self.parts.tabs {
                        Some(render) => render(strip, window, cx),
                        None => strip.into_any_element(),
                    };
                    div()
                        .capture_any_mouse_down(|event, window, _| {
                            if event.button == gpui::MouseButton::Left {
                                window.prevent_default();
                            }
                        })
                        .child(prepared)
                        .into_any_element()
                }
            };
            header = header.child(prepared);
        }
        header = header.children(filters);
        let header = match self.parts.header {
            Some(render) => render(header.into_any_element(), &header_facts, window, cx),
            None => header.into_any_element(),
        };
        let mut list = div()
            .id("list")
            .role(Role::ListBox)
            .accessibility_id(list_id)
            .flex()
            .flex_col();
        let separated_layout = self.parts.list_layout.as_ref().map(|render| {
            render(CommandListState {
                empty: state.read(cx).items.is_empty(),
                tabs_present: header_facts.tabs_present,
                filters_present: header_facts.filters_present,
            })
        });
        if let Some(layout) = &separated_layout {
            list.style().refine(&layout.content);
        } else {
            list.style().refine(&self.appearance.list);
        }
        let measured_content = Rc::new(Cell::new(None));
        if separated_layout.is_some() {
            let measured = measured_content.clone();
            list = list.on_prepainted(move |bounds, window, _| {
                measured.set(Some(window.element_to_window(bounds)))
            });
        }
        let row_renderer = CommandRowRenderer {
            owner: self.id.clone(),
            state: state.clone(),
            appearance: self.appearance.clone(),
            row: self.parts.row.clone(),
            shortcut: self.parts.shortcut.clone(),
            input_id: input_id.clone(),
            disabled: self.disabled,
        };
        let measured_rows = state
            .read(cx)
            .items
            .iter()
            .map(|entry| {
                (
                    entry.id.clone(),
                    self.disabled || entry.disabled,
                    entry
                        .bounds
                        .clone()
                        .expect("Command row retains measured bounds"),
                )
            })
            .collect::<Vec<_>>();
        // A stale rectangle from a previous viewport must not participate in nearest hover.
        for (_, _, bounds) in &measured_rows {
            bounds.set(None);
        }
        let repeatable = !ranked.is_empty()
            && command_group_is_distributable(&self.appearance.group)
            && ranked
                .iter()
                .all(|row| !matches!(&row.item.content, Some(CommandContent::Static(_))));
        let mut active_list = None;
        let mut active_viewport = None;
        let mut group: Option<CommandSection> = None;
        let mut section = div().flex().flex_col();
        let mut section_started = false;
        let entries = state.read(cx).items.clone();
        assert_eq!(
            ranked.len(),
            entries.len(),
            "Command projection and runtime must stay aligned"
        );
        if repeatable {
            let row_count = entries.len();
            let ids = entries
                .iter()
                .map(|entry| entry.id.clone())
                .collect::<Vec<_>>();
            let needs_list = {
                let runtime = state.read(cx);
                runtime.virtual_list.is_none() || runtime.virtual_keys != ids
            };
            let list_state = if needs_list {
                let mut probe = row_renderer.render(
                    repeatable_command_item(&ranked[0].item),
                    &entries[0],
                    0,
                    row_count,
                    window,
                    cx,
                );
                let size = probe.layout_as_root(
                    gpui::size(
                        gpui::AvailableSpace::MinContent,
                        gpui::AvailableSpace::MinContent,
                    ),
                    window,
                    cx,
                );
                let list = gpui::ListState::new(
                    row_count,
                    gpui::ListAlignment::Top,
                    window.viewport_size().height,
                )
                .with_uniform_item_height(size.height);
                state.update(cx, |runtime, _| {
                    runtime.virtual_generation = runtime
                        .virtual_generation
                        .checked_add(1)
                        .expect("Command virtual owner generation overflow");
                    runtime.virtual_keys = ids;
                    runtime.virtual_list = Some(list.clone());
                });
                list
            } else {
                state
                    .read(cx)
                    .virtual_list
                    .as_ref()
                    .expect("Accepted command List owner")
                    .clone()
            };
            let viewport_id: ElementId = (
                (self.id.clone(), "viewport").into(),
                format!("list-{}", state.read(cx).virtual_generation),
            )
                .into();
            let mut controller =
                ScrollViewport::for_list(viewport_id, list_state.clone(), window, cx)
                    .scroll_padding(self.appearance.scroll_padding);
            if let Some(index) = state
                .read(cx)
                .active
                .as_ref()
                .and_then(|id| entries.iter().position(|entry| &entry.id == id))
            {
                controller = controller.list_target(index, entries[index].layout.clone());
            }
            let decorations = command_virtual_rows(
                &ranked,
                &self.appearance,
                list.style(),
                state.read(cx).query.trim().is_empty(),
            );
            let mut vertical_padding = list.style().padding.clone();
            vertical_padding.left = Some(gpui::px(0.).into());
            vertical_padding.right = Some(gpui::px(0.).into());
            list.style().padding.top = Some(gpui::px(0.).into());
            list.style().padding.bottom = Some(gpui::px(0.).into());
            list = list.gap(gpui::px(0.)).min_h(gpui::px(0.));
            let renderer = row_renderer.clone();
            let heading_style = self.appearance.heading.clone();
            let separator_style = self.appearance.separator.clone();
            let list_rows = gpui::list(list_state.clone(), move |index, window, cx| {
                let projected = &ranked[index];
                let entry = &entries[index];
                let decoration = &decorations[index];
                let mut wrapper = div().w_full().flex().flex_col();
                if let Some((gap, separator)) = decoration.prefix {
                    wrapper = wrapper.child(div().h(gap));
                    if separator {
                        let mut element = div();
                        element.style().refine(&separator_style);
                        wrapper = wrapper.child(element).child(div().h(gap));
                    }
                }
                let mut group = div().w_full().flex().flex_col();
                if let Some(style) = &decoration.group {
                    group.style().refine(style);
                }
                if let Some(label) = &decoration.heading {
                    let mut heading = div().child(label.clone());
                    heading.style().refine(&heading_style);
                    group = group.child(heading);
                }
                group = group.child(renderer.render(
                    repeatable_command_item(&projected.item),
                    entry,
                    index,
                    row_count,
                    window,
                    cx,
                ));
                wrapper.child(group).into_any_element()
            })
            .with_sizing_behavior(gpui::ListSizingBehavior::Infer)
            .w_full()
            .flex_1()
            .min_h(gpui::px(0.));
            let mut list_rows = list_rows;
            list_rows.style().padding = vertical_padding;
            list = list.child(controller.bind_list(list_rows));
            active_viewport = Some(controller);
            active_list = Some(list_state);
        } else {
            state.update(cx, |runtime, _| {
                runtime.virtual_list = None;
                runtime.virtual_keys.clear();
            });
            let row_count = entries.len();
            for (row_index, (projected, entry)) in ranked.into_iter().zip(entries).enumerate() {
                let item = projected.item;
                if !section_started || group.as_ref() != Some(&projected.section) {
                    if section_started {
                        list = list.child(section);
                        if state.read(cx).query.trim().is_empty() {
                            let mut separator = div();
                            separator.style().refine(&self.appearance.separator);
                            list = list.child(separator);
                        }
                    }
                    section = div().flex().flex_col();
                    section_started = true;
                    group = Some(projected.section);
                    if let Some(label) = &projected.heading {
                        section.style().refine(&self.appearance.group);
                        let mut heading = div().child(label.clone());
                        heading.style().refine(&self.appearance.heading);
                        section = section.child(heading);
                    }
                }
                section = section
                    .child(row_renderer.render(item, &entry, row_index, row_count, window, cx));
            }
            if section_started {
                list = list.child(section);
            }
        }
        if state.read(cx).items.is_empty() {
            if let Some(layout) = &separated_layout {
                list.style().refine(&layout.empty_content);
                list = list
                    .min_h(state.read(cx).shown_list_height)
                    .justify_center();
            }
            let mut empty = div().child(self.empty);
            empty.style().refine(&self.appearance.empty);
            list = list.child(empty);
        }
        if self.pointer == CommandPointerPolicy::NearestEnabled {
            let owner = state.downgrade();
            list = list.on_mouse_move(move |event, _, cx| {
                if let Some(owner) = owner.upgrade() {
                    owner.update(cx, |runtime, cx| {
                        if runtime.disabled || runtime.composing(cx) {
                            return;
                        }
                        let target = nearest_enabled(&runtime.items, event.position);
                        if runtime.active != target || runtime.keyboard_origin {
                            runtime.active = target;
                            runtime.keyboard_origin = false;
                            runtime.reveal = None;
                            runtime.cancel_reveal = true;
                            cx.notify();
                        }
                    });
                }
            });
        }
        let (scroll, reveal, start, cancel) = state.update(cx, |state, _| {
            (
                state.scroll.clone(),
                state.reveal.take(),
                std::mem::take(&mut state.reveal_start),
                std::mem::take(&mut state.cancel_reveal),
            )
        });
        let mut viewport = active_viewport.unwrap_or_else(|| {
            ScrollViewport::new((self.id.clone(), "viewport").into(), scroll, window, cx)
        });
        viewport = viewport.scroll_padding(self.appearance.scroll_padding);
        if let CommandRevealPolicy::CenteredSpring(config) = self.reveal_policy {
            viewport = viewport.reveal_motion(config, window, cx);
        }
        if start {
            viewport.set_layout_offset(gpui::point(gpui::px(0.), gpui::px(0.)), cx);
            viewport = viewport.cancel_reveal(cx);
        } else if cancel {
            viewport = viewport.cancel_reveal(cx);
        } else if let Some(id) = &reveal {
            let layout = state
                .read(cx)
                .items
                .iter()
                .find(|entry| &entry.id == id)
                .expect("Command reveal identifies an accepted row")
                .layout
                .clone();
            viewport = match self.reveal_policy {
                CommandRevealPolicy::Nearest => {
                    viewport.reveal(layout, gpui::ScrollStrategy::Nearest)
                }
                CommandRevealPolicy::CenteredSpring(_) => {
                    viewport.reveal_animated(layout, gpui::ScrollStrategy::Center)
                }
            };
        }
        let separate = separated_layout.is_some();
        let viewport_content = if let Some(layout) = separated_layout {
            let mut outer = div()
                .id((self.id.clone(), "scroll-frame"))
                .flex()
                .flex_col()
                .min_h(gpui::px(0.))
                .child(if active_list.is_some() {
                    list.flex_1().min_h(gpui::px(0.))
                } else {
                    list.flex_none()
                });
            outer.style().refine(&layout.viewport);
            outer
        } else {
            list
        };
        let measured_viewport = viewport.clone();
        let child = if active_list.is_some() {
            viewport_content.into_any_element()
        } else {
            viewport
                .clone()
                .element(viewport_content, cx)
                .into_any_element()
        };
        let child = if self.parts.behind.is_some() || self.parts.above.is_some() || separate {
            let snapshot = state.clone();
            crate::popup::PresentationLayers {
                clip: crate::popup::PresentationLayerClip::Viewport,
                child,
                behind: self.parts.behind,
                above: self.parts.above,
                snapshot: Rc::new(move |viewport_bounds, window, cx| {
                    if separate
                        && !snapshot.read(cx).items.is_empty()
                        && let Some(content) = measured_content.get()
                    {
                        let shown = content
                            .size
                            .height
                            .min(measured_viewport.visible_height(window, cx));
                        snapshot.update(cx, |runtime, _| runtime.shown_list_height = shown);
                    }
                    let runtime = snapshot.read(cx);
                    CommandListFacts {
                        rows: measured_rows
                            .iter()
                            .map(|(id, disabled, bounds)| CommandListRow {
                                id: id.clone(),
                                bounds: bounds.get(),
                                disabled: *disabled,
                                highlighted: runtime.active.as_ref() == Some(id),
                            })
                            .collect(),
                        active_id: runtime.active.clone(),
                        keyboard_origin: runtime.keyboard_origin,
                        viewport_bounds,
                        query_revision: runtime.query_revision,
                    }
                }),
            }
            .into_any_element()
        } else {
            child
        };
        let child = match self.parts.viewport {
            Some(render) => render(viewport.presentation(child), window, cx).into_any_element(),
            None if active_list.is_some() => viewport.presentation(child).into_any_element(),
            None => child,
        };
        let footer = self.parts.footer.map(|render| {
            let runtime = state.read(cx);
            let active = runtime
                .active
                .as_ref()
                .and_then(|id| runtime.items.iter().find(|item| &item.id == id));
            let facts = CommandFooterFacts {
                tabs_present: header_facts.tabs_present,
                dialog: self.environment == CommandEnvironment::Dialog,
                active_id: active.map(|item| item.id.clone()),
                active_label: active.map(|item| item.label.clone()),
                active_action: active.and_then(|item| item.action_label.clone()),
            };
            render(&facts, window, cx)
        });
        let next = state.clone();
        let previous = state.clone();
        let mut root = div()
            .id(self.id)
            .role(Role::Group)
            .key_context("KinuCommand")
            .on_action(move |_: &NextCommand, _, cx| {
                next.update(cx, |state, cx| {
                    if !state.disabled && !state.composing(cx) {
                        state.navigate(CollectionNavigation::Next, cx)
                    }
                })
            })
            .on_action(move |_: &PreviousCommand, _, cx| {
                previous.update(cx, |state, cx| {
                    if !state.disabled && !state.composing(cx) {
                        state.navigate(CollectionNavigation::Previous, cx)
                    }
                })
            })
            .flex()
            .flex_col()
            .min_w(gpui::px(0.))
            .children(self.external_input.is_none().then_some(header))
            .child(child)
            .children(footer);
        root.style().refine(&self.appearance.root);
        root.style().refine(&self.style);
        let runtime = state.read(cx);
        let facts = CommandFrameFacts {
            environment: self.environment,
            collection_revision: runtime.collection_revision,
            query_revision: runtime.query_revision,
            empty: runtime.items.is_empty(),
        };
        match self.parts.frame {
            Some(render) => render(root.into_any_element(), &facts, window, cx),
            None => root.into_any_element(),
        }
    }
}
#[cfg(test)]
mod tests;
