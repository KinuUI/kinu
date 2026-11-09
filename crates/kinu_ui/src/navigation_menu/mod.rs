use crate::{
    Button, DisabledFocus, Pressable, choice_entries,
    collection::{CollectionItem, CollectionNavigation, navigation_target},
    popup::{
        PopupAlign, PopupAxisCollision, PopupDismissReason, PopupExit, PopupFocusOptions,
        PopupFocusPolicy, PopupFocusTarget, PopupHandle, PopupModality, PopupPositionOptions,
        PopupSide, PopupTabDirection, PopupVisibility,
    },
};
use gpui::{
    App, Context, Div, ElementId, FocusHandle, Global, InteractiveElement, IntoElement, KeyBinding,
    ParentElement, Pixels, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Task, Window, div, px,
};
use std::{collections::HashSet, rc::Rc, time::Duration};

/// Destination data and caller-owned visible link content.
pub struct NavigationLink<T> {
    id: ElementId,
    target: T,
    label: SharedString,
    content: Option<Div>,
    disabled: bool,
    close_on_activate: bool,
    focus_visible_style: Option<StyleRefinement>,
}
impl<T> NavigationLink<T> {
    pub fn new(id: impl Into<ElementId>, target: T, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            target,
            label: label.into(),
            content: None,
            disabled: false,
            close_on_activate: false,
            focus_visible_style: None,
        }
    }
    pub fn content(mut self, content: Div) -> Self {
        self.content = Some(content);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn focus_visible(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.focus_visible_style = Some(style(StyleRefinement::default()));
        self
    }
    /// Requests close after navigation. Ordinary links leave disclosure state unchanged.
    pub fn close_on_activate(mut self, close: bool) -> Self {
        self.close_on_activate = close;
        self
    }
}
/// A disclosure trigger, its arbitrary content, and destination data within it.
pub struct NavigationPanel<T> {
    id: ElementId,
    trigger: Button,
    content: Div,
    links: Vec<NavigationLink<T>>,
}
impl<T> NavigationPanel<T> {
    pub fn new(id: impl Into<ElementId>, trigger: Button, content: Div) -> Self {
        Self {
            id: id.into(),
            trigger,
            content,
            links: Vec::new(),
        }
    }
    pub fn link(mut self, link: NavigationLink<T>) -> Self {
        self.links.push(link);
        self
    }
}
enum Entry<T> {
    Panel(NavigationPanel<T>),
    Link(NavigationLink<T>),
}
impl<T> Entry<T> {
    fn id(&self) -> &ElementId {
        match self {
            Self::Panel(panel) => &panel.id,
            Self::Link(link) => &link.id,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationOpenChangeReason {
    TriggerPress,
    Keyboard,
    Hover,
    LinkPress,
    Dismiss(PopupDismissReason),
}
type OpenChange = Rc<dyn Fn(&Option<ElementId>, NavigationOpenChangeReason, &mut Window, &mut App)>;
type NavigateHandler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;
#[derive(Clone)]
struct Header {
    id: ElementId,
    focus: FocusHandle,
    kind: HeaderKind,
    disabled: bool,
}
struct Target<T> {
    id: ElementId,
    panel: Option<ElementId>,
    value: T,
    label: SharedString,
    focus: FocusHandle,
    disabled: bool,
    close: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum HeaderKind {
    Panel,
    Link,
}
#[derive(Clone)]
enum HoverIntent {
    Open(ElementId),
    Close(ElementId),
}
struct Runtime<T> {
    open: Option<ElementId>,
    headers: Vec<Header>,
    targets: Vec<Target<T>>,
    origin: Option<FocusHandle>,
    hovered: Option<ElementId>,
    content_hovered: bool,
    pending: Option<Task<()>>,
    requested_reason: Option<NavigationOpenChangeReason>,
    change: Option<OpenChange>,
    navigate: Option<NavigateHandler<T>>,
    popup: Option<PopupHandle>,
}
impl<T: Clone + 'static> Runtime<T> {
    fn request(
        &mut self,
        value: Option<ElementId>,
        reason: NavigationOpenChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if value != self.open
            && let Some(change) = self.change.clone()
        {
            self.requested_reason = Some(reason);
            change(&value, reason, window, cx);
        }
    }
    fn open_header(
        &mut self,
        id: &ElementId,
        reason: NavigationOpenChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(header) = self.headers.iter().find(|header| {
            &header.id == id && header.kind == HeaderKind::Panel && !header.disabled
        }) else {
            return;
        };
        let value = if reason == NavigationOpenChangeReason::TriggerPress
            && self.open.as_ref() == Some(&header.id)
        {
            None
        } else {
            Some(header.id.clone())
        };
        self.pending = None;
        self.request(value, reason, window, cx);
    }
    fn dismiss(&mut self, reason: PopupDismissReason, window: &mut Window, cx: &mut App) {
        if reason == PopupDismissReason::FocusOut
            && self
                .headers
                .iter()
                .any(|header| header.focus.is_focused(window))
        {
            return;
        }
        self.pending = None;
        self.request(
            None,
            NavigationOpenChangeReason::Dismiss(reason),
            window,
            cx,
        );
    }
    fn hover_request(&mut self, intent: HoverIntent, window: &mut Window, cx: &mut App) {
        match intent {
            HoverIntent::Open(id) if self.hovered.as_ref() == Some(&id) => {
                self.open_header(&id, NavigationOpenChangeReason::Hover, window, cx);
            }
            HoverIntent::Close(id)
                if self.open.as_ref() == Some(&id)
                    && self.hovered.is_none()
                    && !self.content_hovered =>
            {
                self.request(None, NavigationOpenChangeReason::Hover, window, cx);
            }
            _ => {}
        }
    }
    fn schedule(
        &mut self,
        intent: HoverIntent,
        delay: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pending = None;
        if delay.is_zero() {
            self.hover_request(intent, window, cx);
            return;
        }
        self.pending = Some(cx.spawn_in(window, async move |state, cx| {
            cx.background_executor().timer(delay).await;
            if state.upgrade().is_none() {
                return;
            }
            let _ = state.update_in(cx, |state, window, cx| {
                state.pending = None;
                state.hover_request(intent, window, cx);
            });
        }));
    }
    fn header_hover(
        &mut self,
        id: &ElementId,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if hovered {
            if self
                .headers
                .iter()
                .any(|header| &header.id == id && header.disabled)
            {
                return;
            }
            self.hovered = Some(id.clone());
            let delay = if self.open.is_some() {
                Duration::ZERO
            } else {
                Duration::from_millis(50)
            };
            self.schedule(HoverIntent::Open(id.clone()), delay, window, cx);
        } else if self.hovered.as_ref() == Some(id) {
            self.hovered = None;
            if let Some(open) = self.open.clone() {
                self.schedule(
                    HoverIntent::Close(open),
                    Duration::from_millis(50),
                    window,
                    cx,
                );
            }
        }
    }
    fn content_hover(&mut self, hovered: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.content_hovered = hovered;
        self.pending = None;
        if !hovered && let Some(open) = self.open.clone() {
            self.schedule(
                HoverIntent::Close(open),
                Duration::from_millis(50),
                window,
                cx,
            );
        }
    }
    fn activate(&mut self, id: &ElementId, window: &mut Window, cx: &mut App) {
        let Some(target) = self
            .targets
            .iter()
            .find(|target| &target.id == id && !target.disabled)
        else {
            return;
        };
        let (value, close) = (target.value.clone(), target.close);
        if let Some(navigate) = &self.navigate {
            navigate(&value, window, cx);
        }
        if close {
            self.request(None, NavigationOpenChangeReason::LinkPress, window, cx);
        }
    }
    fn move_focus(
        &self,
        id: &ElementId,
        direction: CollectionNavigation,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(index) = self.headers.iter().position(|header| &header.id == id) {
            let target = match direction {
                CollectionNavigation::Previous => index.checked_sub(1),
                CollectionNavigation::Next => (index + 1 < self.headers.len()).then_some(index + 1),
                _ => None,
            };
            if let Some(index) = target {
                self.headers[index].focus.focus(window, cx);
            }
        } else if let Some(index) = self.targets.iter().position(|target| &target.id == id) {
            let targets = self
                .targets
                .iter()
                .filter(|target| target.panel == self.open)
                .collect::<Vec<_>>();
            let from = targets
                .iter()
                .position(|target| target.id == self.targets[index].id);
            let entries = targets
                .iter()
                .map(|target| CollectionItem {
                    text: &target.label,
                    enabled: !target.disabled,
                })
                .collect::<Vec<_>>();
            if let Some(index) = navigation_target(&entries, from, direction) {
                targets[index].focus.focus(window, cx);
            }
        }
        window.refresh();
    }
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Move {
    direction: CollectionNavigation,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Open;
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Tab {
    backward: bool,
}
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Escape;
struct Bindings;
impl Global for Bindings {}
fn ensure_bindings(cx: &mut App) {
    if cx.has_global::<Bindings>() {
        return;
    }
    cx.bind_keys([
        KeyBinding::new(
            "left",
            Move {
                direction: CollectionNavigation::Previous,
            },
            Some("KinuNavigationHeader || KinuNavigationLink"),
        ),
        KeyBinding::new(
            "right",
            Move {
                direction: CollectionNavigation::Next,
            },
            Some("KinuNavigationHeader || KinuNavigationLink"),
        ),
        KeyBinding::new(
            "up",
            Move {
                direction: CollectionNavigation::Previous,
            },
            Some("KinuNavigationLink"),
        ),
        KeyBinding::new(
            "down",
            Move {
                direction: CollectionNavigation::Next,
            },
            Some("KinuNavigationLink"),
        ),
        KeyBinding::new("down", Open, Some("KinuNavigationPanelTrigger")),
        KeyBinding::new(
            "tab",
            Tab { backward: false },
            Some("KinuNavigationTriggerOpen"),
        ),
        KeyBinding::new(
            "shift-tab",
            Tab { backward: true },
            Some("KinuNavigationTriggerOpen"),
        ),
        KeyBinding::new("escape", Escape, Some("KinuNavigationTriggerOpen")),
    ]);
    cx.set_global(Bindings);
}
fn header_input<T: Clone + 'static>(
    mut element: Stateful<Div>,
    id: ElementId,
    focus: &FocusHandle,
    kind: HeaderKind,
    state: &gpui::Entity<Runtime<T>>,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    if !focus.is_focused(window) {
        return element;
    }
    let mut context = String::from("KinuNavigationHeader");
    if kind == HeaderKind::Panel {
        context.push_str(" KinuNavigationPanelTrigger");
        if state.read(cx).open.as_ref() == Some(&id) {
            context.push_str(" KinuNavigationTriggerOpen");
        }
    }
    element = element.key_context(context.as_str());
    let moved = state.downgrade();
    let source = id.clone();
    let owner = focus.clone();
    element = element.on_action(move |action: &Move, window, cx| {
        if !owner.is_focused(window) {
            cx.propagate();
            return;
        }
        if let Some(state) = moved.upgrade() {
            state.update(cx, |state, cx| {
                state.move_focus(&source, action.direction, window, cx)
            });
        }
    });
    if kind == HeaderKind::Panel {
        let opened = state.downgrade();
        let owner = focus.clone();
        element = element.on_action(move |_: &Open, window, cx| {
            if !owner.is_focused(window) {
                cx.propagate();
                return;
            }
            if let Some(state) = opened.upgrade() {
                state.update(cx, |state, cx| {
                    state.open_header(&id, NavigationOpenChangeReason::Keyboard, window, cx)
                });
            }
        });
        let tab = state
            .read(cx)
            .popup
            .clone()
            .expect("rendered navigation has a popup");
        let escape = tab.clone();
        element = element
            .on_action(move |action: &Tab, window, cx| {
                tab.handle_trigger_tab(
                    if action.backward {
                        PopupTabDirection::Backward
                    } else {
                        PopupTabDirection::Forward
                    },
                    window,
                    cx,
                );
            })
            .on_action(move |_: &Escape, window, cx| {
                escape.dismiss(PopupDismissReason::EscapeKey, window, cx)
            });
    }
    element
}
fn link_element<T: Clone + 'static>(
    link: NavigationLink<T>,
    focus: &FocusHandle,
    state: &gpui::Entity<Runtime<T>>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let id = link.id;
    let source = id.clone();
    let invoked = state.downgrade();
    let mut pressable = Pressable::new(id.clone())
        .track_focus(focus)
        .disabled(link.disabled)
        .on_click(move |_, window, cx| {
            if let Some(state) = invoked.upgrade() {
                state.update(cx, |state, cx| state.activate(&source, window, cx));
            }
        });
    pressable.element = link
        .content
        .unwrap_or_else(|| div().child(link.label.clone()))
        .id(id.clone())
        .role(Role::Link)
        .aria_label(link.label);
    if let Some(style) = link.focus_visible_style {
        pressable = pressable.focus_visible(|_| style);
    }
    let mut element = pressable.render(DisabledFocus::RetainCurrent, window, cx);
    if focus.is_focused(window)
        && !link.disabled
        && !state.read(cx).headers.iter().any(|header| header.id == id)
    {
        let moved = state.downgrade();
        let owner = focus.clone();
        element = element.key_context("KinuNavigationLink").on_action(
            move |action: &Move, window, cx| {
                if !owner.is_focused(window) {
                    cx.propagate();
                    return;
                }
                if let Some(state) = moved.upgrade() {
                    state.update(cx, |state, cx| {
                        state.move_focus(&id, action.direction, window, cx)
                    });
                }
            },
        );
    }
    element
}

/// A controlled horizontal navigation disclosure with ordinary links and Tab order.
#[derive(IntoElement)]
pub struct NavigationMenu<T: Clone + 'static> {
    id: ElementId,
    element: Stateful<Div>,
    entries: Vec<Entry<T>>,
    open: Option<ElementId>,
    position: PopupPositionOptions,
    change: Option<OpenChange>,
    navigate: Option<NavigateHandler<T>>,
}
impl<T: Clone + 'static> NavigationMenu<T> {
    pub fn new(id: impl Into<ElementId>, open: Option<ElementId>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            entries: Vec::new(),
            open,
            change: None,
            navigate: None,
            position: PopupPositionOptions {
                min_anchor_width: None,
                side: PopupSide::Bottom,
                align: PopupAlign::Center,
                side_offset: px(0.),
                align_offset: px(0.),
                collision_padding: gpui::Edges::all(px(0.)),
                side_collision: PopupAxisCollision::FlipThenShift,
                align_collision: PopupAxisCollision::Shift,
            },
        }
    }
    pub fn panel(mut self, panel: NavigationPanel<T>) -> Self {
        self.entries.push(Entry::Panel(panel));
        self
    }
    pub fn link(mut self, link: NavigationLink<T>) -> Self {
        self.entries.push(Entry::Link(link));
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label);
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
    pub fn on_open_change(
        mut self,
        change: impl Fn(&Option<ElementId>, NavigationOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    pub fn on_navigate(mut self, navigate: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.navigate = Some(Rc::new(navigate));
        self
    }
}
impl<T: Clone + 'static> Styled for NavigationMenu<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl<T: Clone + 'static> RenderOnce for NavigationMenu<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        ensure_bindings(cx);
        let inherited_disabled = crate::fieldset::controls_disabled(window);
        let mut ids = HashSet::new();
        let mut specs = Vec::new();
        for entry in &self.entries {
            assert!(
                ids.insert(entry.id().clone()),
                "Navigation {}: duplicate item {}",
                self.id,
                entry.id()
            );
            let disabled = inherited_disabled
                || match entry {
                    Entry::Panel(panel) => panel.trigger.control.disabled,
                    Entry::Link(link) => link.disabled,
                };
            specs.push((entry.id().clone(), entry.id().clone(), disabled));
            if let Entry::Panel(panel) = entry {
                for link in &panel.links {
                    assert!(
                        ids.insert(link.id.clone()),
                        "Navigation {}: duplicate item {}",
                        self.id,
                        link.id
                    );
                    specs.push((
                        link.id.clone(),
                        link.id.clone(),
                        inherited_disabled || link.disabled,
                    ));
                }
            }
        }
        assert!(
            self.open.as_ref().is_none_or(|id| self
                .entries
                .iter()
                .any(|entry| matches!(entry, Entry::Panel(panel) if &panel.id == id))),
            "Navigation {}: open panel {:?} is not registered",
            self.id,
            self.open
        );
        let (_, generated) = choice_entries(self.id.clone(), specs.into_iter(), window, cx);
        let generated = |id: &ElementId| {
            generated
                .iter()
                .find(|entry| &entry.value == id)
                .expect("validated navigation item must have a focus identity")
                .focus
                .clone()
        };
        let mut headers = Vec::new();
        let mut targets = Vec::new();
        for entry in &self.entries {
            match entry {
                Entry::Panel(panel) => {
                    headers.push(Header {
                        id: panel.id.clone(),
                        focus: panel
                            .trigger
                            .control
                            .focus
                            .clone()
                            .unwrap_or_else(|| generated(&panel.id)),
                        kind: HeaderKind::Panel,
                        disabled: inherited_disabled || panel.trigger.control.disabled,
                    });
                    for link in &panel.links {
                        targets.push(Target {
                            id: link.id.clone(),
                            panel: Some(panel.id.clone()),
                            value: link.target.clone(),
                            label: link.label.clone(),
                            focus: generated(&link.id),
                            disabled: inherited_disabled || link.disabled,
                            close: link.close_on_activate,
                        });
                    }
                }
                Entry::Link(link) => {
                    let focus = generated(&link.id);
                    headers.push(Header {
                        id: link.id.clone(),
                        focus: focus.clone(),
                        kind: HeaderKind::Link,
                        disabled: inherited_disabled || link.disabled,
                    });
                    targets.push(Target {
                        id: link.id.clone(),
                        panel: None,
                        value: link.target.clone(),
                        label: link.label.clone(),
                        focus,
                        disabled: inherited_disabled || link.disabled,
                        close: link.close_on_activate,
                    });
                }
            }
        }
        let state =
            window.use_keyed_state((self.id.clone(), "navigation-state"), cx, |_, _| Runtime {
                open: None,
                headers: Vec::new(),
                targets: Vec::new(),
                origin: None,
                hovered: None,
                content_hovered: false,
                pending: None,
                requested_reason: None,
                change: None,
                navigate: None,
                popup: None,
            });
        let popup =
            PopupHandle::for_element((self.id.clone(), "navigation-popup").into(), window, cx);
        let (origin, hover_closed) = state.update(cx, |state, _| {
            let changed = state.open != self.open;
            let hover_closed = changed
                && self.open.is_none()
                && state.requested_reason == Some(NavigationOpenChangeReason::Hover);
            state.requested_reason = None;
            if changed {
                state.pending = None;
            }
            state.open = self.open.clone();
            state.headers = headers;
            state.targets = targets;
            if let Some(open) = &self.open {
                state.origin = state
                    .headers
                    .iter()
                    .find(|header| &header.id == open)
                    .map(|header| header.focus.clone());
            }
            state.change = self.change;
            state.navigate = self.navigate;
            state.popup = Some(popup.clone());
            (state.origin.clone(), hover_closed)
        });
        if let Some(origin) = origin {
            let dismissed = state.downgrade();
            popup.synchronize_with_focus(
                if self.open.is_some() {
                    PopupVisibility::Visible
                } else {
                    PopupVisibility::Hidden
                },
                PopupExit::Immediate,
                PopupModality::NonModal,
                PopupFocusOptions {
                    policy: PopupFocusPolicy::TabbableContent,
                    initial: PopupFocusTarget::None,
                    final_target: if hover_closed {
                        PopupFocusTarget::None
                    } else {
                        PopupFocusTarget::Default
                    },
                },
                origin,
                Rc::new(move |reason, window, cx| {
                    if let Some(state) = dismissed.upgrade() {
                        state.update(cx, |state, cx| state.dismiss(reason, window, cx));
                    }
                }),
                None,
                window,
                cx,
            );
        }
        let surface_id: SharedString = format!("navigation-{:?}-content", state.entity_id()).into();
        let mut root = self.element.role(Role::Navigation);
        for entry in self.entries {
            match entry {
                Entry::Link(mut link) => {
                    link.disabled |= inherited_disabled;
                    let focus = state
                        .read(cx)
                        .headers
                        .iter()
                        .find(|header| header.id == link.id)
                        .unwrap()
                        .focus
                        .clone();
                    let id = link.id.clone();
                    let element = link_element(link, &focus, &state, window, cx);
                    root = root.child(header_input(
                        element,
                        id,
                        &focus,
                        HeaderKind::Link,
                        &state,
                        window,
                        cx,
                    ));
                }
                Entry::Panel(mut panel) => {
                    let active = self.open.as_ref() == Some(&panel.id);
                    let focus = state
                        .read(cx)
                        .headers
                        .iter()
                        .find(|header| header.id == panel.id)
                        .unwrap()
                        .focus
                        .clone();
                    let trigger_id: SharedString =
                        format!("navigation-{:?}-{:?}-trigger", state.entity_id(), panel.id).into();
                    let activated = state.downgrade();
                    let activated_id = panel.id.clone();
                    let previous = panel.trigger.control.activation.take();
                    panel.trigger = panel
                        .trigger
                        .track_focus(&focus)
                        .focusable_when_disabled(true)
                        .on_click(move |event, window, cx| {
                            if let Some(previous) = &previous {
                                previous(event, window, cx);
                            }
                            if !window.default_prevented()
                                && let Some(state) = activated.upgrade()
                            {
                                state.update(cx, |state, cx| {
                                    state.open_header(
                                        &activated_id,
                                        NavigationOpenChangeReason::TriggerPress,
                                        window,
                                        cx,
                                    )
                                });
                            }
                        });
                    let hovered = state.downgrade();
                    let hover_id = panel.id.clone();
                    let measured = popup.clone();
                    let mut element = panel
                        .trigger
                        .render_with_role(Role::Button, window, cx)
                        .accessibility_id(trigger_id.clone())
                        .aria_expanded(active)
                        .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
                        .on_hover(move |hover, window, cx| {
                            if let Some(state) = hovered.upgrade() {
                                state.update(cx, |state, cx| {
                                    state.header_hover(&hover_id, *hover, window, cx)
                                });
                            }
                        });
                    if active {
                        element = element.aria_controls(surface_id.clone()).on_prepainted(
                            move |bounds, window, _| measured.measure_trigger(bounds, window),
                        );
                    }
                    root = root.child(header_input(
                        element,
                        panel.id,
                        &focus,
                        HeaderKind::Panel,
                        &state,
                        window,
                        cx,
                    ));
                    if active {
                        let content_hover = state.downgrade();
                        let mut content = panel
                            .content
                            .id("navigation-content")
                            .role(Role::Navigation)
                            .accessibility_id(surface_id.clone())
                            .aria_labelled_by(trigger_id)
                            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
                            .on_hover(move |hover, window, cx| {
                                if let Some(state) = content_hover.upgrade() {
                                    state.update(cx, |state, cx| {
                                        state.content_hover(*hover, window, cx)
                                    });
                                }
                            });
                        for mut link in panel.links {
                            link.disabled |= inherited_disabled;
                            let focus = state
                                .read(cx)
                                .targets
                                .iter()
                                .find(|target| target.id == link.id)
                                .unwrap()
                                .focus
                                .clone();
                            content = content.child(link_element(link, &focus, &state, window, cx));
                        }
                        root = root
                            .child(popup.positioned(self.position, popup.decorate_popup(content)));
                    }
                }
            }
        }
        root
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
