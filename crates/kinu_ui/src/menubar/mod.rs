use crate::{
    Button, ChoiceFocus, Menu, MenuItem, MenuOpenChangeReason, MenuSubmenu, choice_entries,
    choice_neighbor,
    collection::CollectionNavigation,
    menu::{MenuBarHost, MenuInputPart},
    popup::{PopupDismissReason, PopupModality},
};
use gpui::{
    App, Bounds, Context, Div, ElementId, Entity, FocusHandle, Global, InteractiveElement,
    IntoElement, KeyBinding, ParentElement, Pixels, Refineable, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
};
use std::{cell::Cell, collections::HashSet, rc::Rc};

/// A command menu's data and caller-owned trigger and surface appearance.
pub struct MenubarMenu<T: Clone + 'static> {
    id: ElementId,
    trigger: Button,
    trigger_style: Option<Rc<dyn Fn(crate::menu::MenuRowState) -> StyleRefinement>>,
    menu: Menu<T>,
}
impl<T: Clone + 'static> MenubarMenu<T> {
    pub fn new(id: impl Into<ElementId>, trigger: Button, content: Div) -> Self {
        let id = id.into();
        Self {
            menu: Menu::new(id.clone(), false).content(content),
            id,
            trigger,
            trigger_style: None,
        }
    }
    /// Supplies presentation from existing open, focus, and disabled facts.
    pub fn trigger_style(
        mut self,
        style: impl Fn(crate::menu::MenuRowState) -> StyleRefinement + 'static,
    ) -> Self {
        self.trigger_style = Some(Rc::new(style));
        self
    }
    /// Supplies caller-owned surface contents and final style overrides.
    pub fn content(mut self, content: Div) -> Self {
        self.menu = self.menu.content(content);
        self
    }
    pub fn appearance(mut self, appearance: crate::menu::MenuAppearance) -> Self {
        self.menu = self.menu.appearance(appearance);
        self
    }
    pub fn group(mut self, group: crate::menu::MenuGroup<T>) -> Self {
        self.menu = self.menu.group(group);
        self
    }
    pub fn motion(mut self, motion: crate::popup::PopupMotion) -> Self {
        self.menu = self.menu.motion(motion);
        self
    }
    pub fn match_anchor_width(mut self) -> Self {
        self.menu = self.menu.match_anchor_width();
        self
    }
    pub fn item(mut self, item: MenuItem<T>) -> Self {
        self.menu = self.menu.item(item);
        self
    }
    pub fn submenu(mut self, submenu: MenuSubmenu<T>) -> Self {
        self.menu = self.menu.submenu(submenu);
        self
    }
    pub fn open_path(mut self, path: Vec<ElementId>) -> Self {
        self.menu = self.menu.open_path(path);
        self
    }
    pub fn on_open_path_change(
        mut self,
        change: impl Fn(&[ElementId], MenubarOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.menu = self
            .menu
            .on_open_path_change(move |path, reason, window, cx| {
                change(path, reason.into(), window, cx)
            });
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem<T>>) -> Self {
        self.menu = self.menu.items(items);
        self
    }
    pub fn choices<V: Clone + PartialEq + 'static>(
        mut self,
        choices: crate::menu::MenuChoices<V>,
    ) -> Self {
        self.menu = self.menu.choices(choices);
        self
    }
    pub fn separator(mut self, content: Div) -> Self {
        self.menu = self.menu.separator(content);
        self
    }
    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.menu = self.menu.align_offset(offset);
        self
    }
    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.menu = self.menu.side_offset(offset);
        self
    }
}

/// The input that requested a change to the caller-owned open menu ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenubarOpenChangeReason {
    TriggerPress,
    Keyboard,
    Hover,
    Dismiss(PopupDismissReason),
}
impl From<MenuOpenChangeReason> for MenubarOpenChangeReason {
    fn from(reason: MenuOpenChangeReason) -> Self {
        match reason {
            MenuOpenChangeReason::TriggerPress => Self::TriggerPress,
            MenuOpenChangeReason::Hover => Self::Hover,
            MenuOpenChangeReason::Keyboard => Self::Keyboard,
            MenuOpenChangeReason::Dismiss(reason) => Self::Dismiss(reason),
        }
    }
}
type OpenChange = Rc<dyn Fn(&Option<ElementId>, MenubarOpenChangeReason, &mut Window, &mut App)>;
struct Runtime {
    open: Option<ElementId>,
    active: Option<ElementId>,
    pending: Option<(ElementId, CollectionNavigation)>,
    entries: Rc<[ChoiceFocus<ElementId>]>,
    change: Option<OpenChange>,
}
impl Runtime {
    fn request(
        &self,
        requested: Option<ElementId>,
        reason: MenubarOpenChangeReason,
        window: &mut Window,
        cx: &mut App,
    ) {
        if requested != self.open
            && let Some(change) = &self.change
        {
            change(&requested, reason, window, cx);
        }
    }
    fn menu_request(
        &mut self,
        menu_id: &ElementId,
        open: bool,
        reason: MenuOpenChangeReason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if open {
            self.active = Some(menu_id.clone());
            self.request(Some(menu_id.clone()), reason.into(), window, cx);
        } else if self.open.as_ref() == Some(menu_id) {
            if reason == MenuOpenChangeReason::Dismiss(PopupDismissReason::FocusOut)
                && self
                    .entries
                    .iter()
                    .any(|entry| entry.focus.is_focused(window))
            {
                return;
            }
            self.request(None, reason.into(), window, cx);
        }
    }
    fn move_focus(
        &mut self,
        source: &ElementId,
        direction: CollectionNavigation,
        part: MenuInputPart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if part == MenuInputPart::Popup && self.open.as_ref() != Some(source) {
            cx.propagate();
            return;
        }
        let Some(from) = self.entries.iter().position(|entry| &entry.value == source) else {
            return;
        };
        let Some(target) = choice_neighbor(&self.entries, from, direction) else {
            return;
        };
        let target = &self.entries[target];
        let id = target.value.clone();
        target.focus.focus(window, cx);
        self.active = Some(id.clone());
        if self.open.is_some() {
            self.pending = Some((id.clone(), CollectionNavigation::First));
            self.request(Some(id), MenubarOpenChangeReason::Keyboard, window, cx);
        }
        cx.notify();
        window.refresh();
    }
    fn hover(&mut self, id: &ElementId, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_none() || self.open.as_ref() == Some(id) {
            return;
        }
        let Some(target) = self
            .entries
            .iter()
            .find(|entry| &entry.value == id && !entry.disabled)
        else {
            return;
        };
        // Leave the previous menu's focus scope before its accepted close.
        target.focus.focus(window, cx);
        self.active = Some(id.clone());
        self.pending = None;
        self.request(Some(id.clone()), MenubarOpenChangeReason::Hover, window, cx);
        cx.notify();
    }
}

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
struct Navigate {
    direction: CollectionNavigation,
}
struct Bindings;
impl Global for Bindings {}
fn ensure_bindings(cx: &mut App) {
    if cx.has_global::<Bindings>() {
        return;
    }
    cx.bind_keys([
        KeyBinding::new(
            "left",
            Navigate {
                direction: CollectionNavigation::Previous,
            },
            Some("KinuMenubarTrigger || (KinuMenubarPopup && !KinuMenuNested)"),
        ),
        KeyBinding::new(
            "right",
            Navigate {
                direction: CollectionNavigation::Next,
            },
            Some("KinuMenubarTrigger || (KinuMenubarPopup && !KinuMenuSubmenu)"),
        ),
        KeyBinding::new(
            "home",
            Navigate {
                direction: CollectionNavigation::First,
            },
            Some("KinuMenubarTrigger"),
        ),
        KeyBinding::new(
            "end",
            Navigate {
                direction: CollectionNavigation::Last,
            },
            Some("KinuMenubarTrigger"),
        ),
    ]);
    cx.set_global(Bindings);
}
fn decorate_input(
    element: Stateful<Div>,
    state: &Entity<Runtime>,
    menu: ElementId,
    owner: &FocusHandle,
    part: MenuInputPart,
) -> Stateful<Div> {
    let state = state.downgrade();
    let owner = owner.clone();
    element.on_action(move |action: &Navigate, window, cx| {
        if !owner.is_focused(window) {
            cx.propagate();
            return;
        }
        if let Some(state) = state.upgrade() {
            state.update(cx, |state, cx| {
                state.move_focus(&menu, action.direction, part, window, cx)
            });
        }
    })
}

/// A horizontal command bar with caller-owned open state and appearance.
///
/// The bar has one Tab entry. Left/Right wrap across enabled headers; Home/End
/// reach the endpoints. Menus reuse the ordinary command-menu behavior. Hover
/// switches headers only while a menu is already open. The caller persists
/// `on_open_change` requests and provides the accepted menu ID on each render.
#[derive(IntoElement)]
pub struct Menubar<T: Clone + 'static> {
    id: ElementId,
    element: Stateful<Div>,
    menus: Vec<MenubarMenu<T>>,
    open: Option<ElementId>,
    disabled: bool,
    change: Option<OpenChange>,
    invoke: Option<Rc<dyn Fn(&T, &mut Window, &mut App)>>,
}
impl<T: Clone + 'static> Menubar<T> {
    pub fn new(id: impl Into<ElementId>, open_menu: Option<ElementId>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            menus: Vec::new(),
            open: open_menu,
            disabled: false,
            change: None,
            invoke: None,
        }
    }
    pub fn menu(mut self, menu: MenubarMenu<T>) -> Self {
        self.menus.push(menu);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(&Option<ElementId>, MenubarOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    pub fn on_invoke(mut self, invoke: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.invoke = Some(Rc::new(invoke));
        self
    }
}
impl<T: Clone + 'static> Styled for Menubar<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl<T: Clone + 'static> RenderOnce for Menubar<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        ensure_bindings(cx);
        self.disabled |= crate::fieldset::controls_disabled(window);
        let mut ids = HashSet::new();
        for menu in &self.menus {
            assert!(
                ids.insert(menu.id.clone()),
                "Menubar {}: duplicate menu ID {}",
                self.id,
                menu.id
            );
        }
        assert!(
            self.open.as_ref().is_none_or(|open| ids.contains(open)),
            "Menubar {}: open menu ID {:?} is not registered",
            self.id,
            self.open,
        );
        let (_, generated) = choice_entries(
            self.id.clone(),
            self.menus.iter().map(|menu| {
                (
                    menu.id.clone(),
                    menu.id.clone(),
                    self.disabled || menu.trigger.control.disabled,
                )
            }),
            window,
            cx,
        );
        let entries: Rc<[_]> = generated
            .iter()
            .zip(&self.menus)
            .map(|(entry, menu)| ChoiceFocus {
                value: entry.value.clone(),
                focus: menu
                    .trigger
                    .control
                    .focus
                    .clone()
                    .unwrap_or_else(|| entry.focus.clone()),
                disabled: entry.disabled,
            })
            .collect::<Vec<_>>()
            .into();
        let state =
            window.use_keyed_state((self.id.clone(), "menubar-state"), cx, |_, _| Runtime {
                open: None,
                active: None,
                pending: None,
                entries: Rc::from([]),
                change: None,
            });
        let (tab_entry, initial) = state.update(cx, |state, _| {
            state.open = self.open.clone();
            state.entries = entries.clone();
            state.change = self.change.clone();
            let focused = entries
                .iter()
                .position(|entry| !entry.disabled && entry.focus.is_focused(window));
            if let Some(index) = focused {
                state.active = Some(entries[index].value.clone());
            }
            let tab_entry = focused
                .or_else(|| {
                    entries.iter().position(|entry| {
                        !entry.disabled && state.active.as_ref() == Some(&entry.value)
                    })
                })
                .or_else(|| entries.iter().position(|entry| !entry.disabled));
            let initial = if state
                .pending
                .as_ref()
                .is_some_and(|(id, _)| state.open.as_ref() == Some(id))
            {
                state.pending.take()
            } else {
                None
            };
            (tab_entry, initial)
        });
        let region = window
            .use_keyed_state((self.id, "menubar-region"), cx, |_, _| {
                Rc::<Cell<Option<Bounds<Pixels>>>>::new(Cell::new(None))
            })
            .read(cx)
            .clone();
        // Deferred content reads the bar measurement from this frame only.
        region.set(None);
        let measured = region.clone();
        let mut root = self
            .element
            .role(Role::MenuBar)
            .aria_orientation(gpui::Orientation::Horizontal)
            .occlude()
            .on_prepainted(move |bounds, window, _| {
                measured.set(Some(window.element_to_window(bounds)))
            });
        for (index, descriptor) in self.menus.into_iter().enumerate() {
            let id = descriptor.id;
            let changed = state.downgrade();
            let source = id.clone();
            let hovered = state.downgrade();
            let hover_id = id.clone();
            let input_state = state.clone();
            let input_id = id.clone();
            let invoke = self.invoke.clone();
            let host = MenuBarHost {
                focus: entries[index].focus.clone(),
                tab_stop: tab_entry == Some(index),
                initial: initial
                    .as_ref()
                    .filter(|(menu, _)| menu == &id)
                    .map(|(_, direction)| *direction),
                region: region.clone(),
                input: Rc::new(move |element, owner, part| {
                    decorate_input(element, &input_state, input_id.clone(), owner, part)
                }),
                hover: Rc::new(move |window, cx| {
                    if let Some(state) = hovered.upgrade() {
                        state.update(cx, |state, cx| state.hover(&hover_id, window, cx));
                    }
                }),
            };
            let mut trigger = descriptor.trigger;
            if let Some(style) = descriptor.trigger_style {
                let presentation = style(crate::menu::MenuRowState {
                    kind: crate::menu::MenuRowKind::Submenu {
                        open: self.open.as_ref() == Some(&id),
                    },
                    highlighted: entries[index].focus.is_focused(window),
                    disabled: self.disabled || trigger.control.disabled,
                    inset: false,
                });
                trigger.style().refine(&presentation);
            }
            let menu = descriptor
                .menu
                .trigger(trigger)
                .disabled(self.disabled)
                .modality(PopupModality::Modal)
                .in_menubar(self.open.as_ref() == Some(&id), host)
                .on_open_change(move |open, reason, window, cx| {
                    if let Some(state) = changed.upgrade() {
                        state.update(cx, |state, cx| {
                            state.menu_request(&source, open, reason, window, cx)
                        });
                    }
                })
                .on_invoke(move |value, window, cx| {
                    if let Some(invoke) = &invoke {
                        invoke(value, window, cx);
                    }
                });
            root = root.child(menu);
        }
        root
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
