use crate::{Button, DisabledFocus, Pressable, Separator, Toggle, choice_entries, roving_control};
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, Orientation, ParentElement,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled,
    Window, div,
};

/// A toolbar member with caller-owned appearance and activation.
/// Toolbar determines focus traversal independently of standalone Button policy.
pub enum ToolbarItem {
    Button(Button),
    Toggle(Toggle),
    Separator(Separator),
}
impl From<Button> for ToolbarItem {
    fn from(control: Button) -> Self {
        Self::Button(control)
    }
}
impl From<Toggle> for ToolbarItem {
    fn from(control: Toggle) -> Self {
        Self::Toggle(control)
    }
}
impl From<Separator> for ToolbarItem {
    fn from(separator: Separator) -> Self {
        Self::Separator(separator)
    }
}
impl ToolbarItem {
    fn control(&self) -> Option<&Pressable> {
        match self {
            Self::Button(button) => Some(&button.control),
            Self::Toggle(toggle) => Some(&toggle.control),
            Self::Separator(_) => None,
        }
    }
}

/// A presentation-independent group of buttons and toggles with one Tab stop.
///
/// Arrow keys follow the orientation, wrap and skip disabled controls. Home/End
/// reach the first/last enabled control. Navigation changes focus only; controls
/// retain their own pointer, Enter, Space and accessibility activation. Tab leaves
/// the toolbar and reentry remembers the last focused enabled item. IDs must be
/// unique and retain their focus identity across reordering. Separators never
/// participate in focus traversal. Layout and visual styles belong to the caller.
#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    element: Stateful<Div>,
    items: Vec<ToolbarItem>,
    disabled: bool,
    orientation: Orientation,
}
impl Toolbar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()),
            id,
            items: Vec::new(),
            disabled: false,
            orientation: Orientation::Horizontal,
        }
    }
    pub fn item(mut self, item: impl Into<ToolbarItem>) -> Self {
        let item = item.into();
        if let Some(control) = item.control() {
            assert!(
                self.items
                    .iter()
                    .filter_map(ToolbarItem::control)
                    .all(|other| other.id != control.id),
                "Toolbar {}: duplicate control id {}",
                self.id,
                control.id
            );
        }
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
}
impl Styled for Toolbar {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}
impl RenderOnce for Toolbar {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.disabled |= crate::fieldset::controls_disabled(window);
        let (_, entries) = choice_entries(
            self.id.clone(),
            self.items
                .iter()
                .filter_map(ToolbarItem::control)
                .map(|control| {
                    (
                        control.id.clone(),
                        control.id.clone(),
                        self.disabled || control.disabled,
                    )
                }),
            window,
            cx,
        );
        let active =
            window.use_keyed_state((self.id, "toolbar-active"), cx, |_, _| None::<ElementId>);
        let focused = entries
            .iter()
            .position(|entry| !entry.disabled && entry.focus.is_focused(window));
        if let Some(index) = focused {
            active.update(cx, |active, _| *active = Some(entries[index].value.clone()));
        }
        let tab_entry = focused
            .or_else(|| {
                entries.iter().position(|entry| {
                    !entry.disabled && active.read(cx).as_ref() == Some(&entry.value)
                })
            })
            .or_else(|| entries.iter().position(|entry| !entry.disabled));
        let mut control_index = 0;
        let children = self
            .items
            .into_iter()
            .map(|item| {
                let index = control_index;
                if item.control().is_some() {
                    control_index += 1;
                }
                match item {
                    ToolbarItem::Button(control) => {
                        let mut control = roving_control(
                            control.control,
                            entries.clone(),
                            index,
                            tab_entry,
                            self.orientation,
                            window,
                            cx,
                        );
                        control.element = control.element.role(Role::Button);
                        control
                            .render(DisabledFocus::RetainCurrent, window, cx)
                            .into_any_element()
                    }
                    ToolbarItem::Toggle(mut toggle) => {
                        toggle.control = roving_control(
                            toggle.control,
                            entries.clone(),
                            index,
                            tab_entry,
                            self.orientation,
                            window,
                            cx,
                        );
                        toggle.into_any_element()
                    }
                    ToolbarItem::Separator(separator) => separator.into_any_element(),
                }
            })
            .collect::<Vec<AnyElement>>();
        self.element
            .role(Role::Toolbar)
            .aria_orientation(self.orientation)
            .children(children)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SeparatorKind;
    use crate::test_support::draw;
    use crate::test_support::key;
    use gpui::{Context, Element as _, Modifiers, Render, TestAppContext, px};

    struct Harness {
        pressed: bool,
        actions: usize,
        after: usize,
        disabled: bool,
        vertical: bool,
        reverse: bool,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let action = Button::new("save")
                .size(px(40.))
                .child("Save")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.actions += 1;
                    cx.notify();
                }));
            let toggle = Toggle::new("bold", self.pressed)
                .size(px(40.))
                .child("Bold")
                .on_change(cx.listener(|this, value: &bool, _, cx| {
                    this.pressed = *value;
                    cx.notify();
                }));
            let items: [ToolbarItem; 2] = if self.reverse {
                [toggle.into(), action.into()]
            } else {
                [action.into(), toggle.into()]
            };
            let mut toolbar = Toolbar::new("tools")
                .disabled(self.disabled)
                .orientation(if self.vertical {
                    Orientation::Vertical
                } else {
                    Orientation::Horizontal
                })
                .accessibility_label("Formatting")
                .flex();
            for (index, item) in items.into_iter().enumerate() {
                toolbar = toolbar.item(item);
                if index == 0 {
                    toolbar = toolbar
                        .item(Button::new("disabled").disabled(true).size(px(40.)))
                        .item(
                            Separator::new(
                                "separator",
                                Orientation::Vertical,
                                SeparatorKind::Semantic,
                            )
                            .w(px(1.))
                            .h(px(20.)),
                        );
                }
            }
            div().id("root").tab_group().child(toolbar).child(
                Button::new("after")
                    .size(px(40.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.after += 1;
                        cx.notify();
                    })),
            )
        }
    }
    fn harness() -> Harness {
        Harness {
            pressed: false,
            actions: 0,
            after: 0,
            disabled: false,
            vertical: false,
            reverse: false,
        }
    }

    #[gpui::test]
    fn mixed_controls_skip_disabled_and_leave_a_single_tab_stop(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| harness());
        draw(cx);
        cx.simulate_click(gpui::point(px(10.), px(10.)), Modifiers::default());
        draw(cx);
        key(cx, "right");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).actions, 1);
            assert!(!view.read(cx).pressed);
        });
        key(cx, "space");
        cx.update(|_, cx| assert!(view.read(cx).pressed));
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "space");
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).after, 1);
            window.focus_prev(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "enter");
        cx.update(|_, cx| assert!(!view.read(cx).pressed));
        key(cx, "right");
        key(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).actions, 2));
    }
    #[gpui::test]
    fn vertical_navigation_home_end_and_stable_ids_survive_reordering(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| Harness {
            vertical: true,
            ..harness()
        });
        draw(cx);
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "right");
        key(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).actions, 1));
        key(cx, "down");
        view.update(cx, |view, cx| {
            view.reverse = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "space");
        cx.update(|_, cx| assert!(view.read(cx).pressed));
        key(cx, "end");
        key(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).actions, 2));
        key(cx, "home");
        key(cx, "space");
        cx.update(|_, cx| assert!(!view.read(cx).pressed));
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        draw(cx);
        key(cx, "space");
        cx.update(|_, cx| assert!(!view.read(cx).pressed));
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        key(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).after, 1));
    }
    #[gpui::test]
    fn role_and_orientation_are_exposed_without_a_focusable_container(cx: &mut TestAppContext) {
        struct Probe;
        impl Render for Probe {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let element = Toolbar::new("tools")
                    .orientation(Orientation::Vertical)
                    .accessibility_label("Formatting")
                    .render(window, cx)
                    .into_element();
                assert_eq!(element.a11y_role(), Some(Role::Toolbar));
                let mut node = gpui::accesskit::Node::new(Role::Toolbar);
                element.write_a11y_info(&mut node);
                assert_eq!(node.orientation(), Some(Orientation::Vertical));
                assert!(!node.supports_action(gpui::accesskit::Action::Focus));
                element
            }
        }
        let (_, cx) = cx.add_window_view(|_, _| Probe);
        draw(cx);
    }

    #[test]
    fn duplicate_control_ids_are_rejected_across_control_types() {
        assert!(
            std::panic::catch_unwind(|| Toolbar::new("tools")
                .item(Button::new("duplicate"))
                .item(Toggle::new("duplicate", false)))
            .is_err()
        );
    }
}
