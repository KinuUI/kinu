//! Native editor commands composed with Kinu's existing context-menu primitive.
use std::rc::Rc;
use gpui::{Action, App, Context, IntoElement, ParentElement as _, Styled as _, Window, div, px};
use super::{EditorState, InputCommand, TextCommand};

/// An ordinary native context menu carrying typed GPUI actions. Custom builders
/// may style it or add application actions without replacing the editor engine.
pub type EditorContextMenu = crate::ContextMenu<Rc<dyn Action>>;
pub(super) type ContextMenuBuilder = Rc<dyn Fn(EditorContextMenu, &mut Window, &mut App) -> EditorContextMenu>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorContextMenuCapabilities {
    pub undo: bool, pub redo: bool, pub cut: bool, pub copy: bool, pub paste: bool, pub select_all: bool,
}
impl EditorState {
    pub fn context_menu_enabled(&self) -> bool { self.context_menu_enabled }
    pub fn set_context_menu_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.context_menu_enabled == enabled { return; }
        self.context_menu_enabled = enabled;
        if !enabled { self.context_menu_open = false; self.pending_context_action = None; }
        cx.notify();
    }
    pub fn context_menu_capabilities(&self) -> EditorContextMenuCapabilities {
        let selected = !self.selected_bytes().is_empty();
        let editable = self.editable();
        EditorContextMenuCapabilities {
            undo: editable && self.document.can_undo(), redo: editable && self.document.can_redo(),
            cut: editable && selected, copy: !self.disabled && selected, paste: editable,
            select_all: !self.disabled && self.document.text().len() > 0,
        }
    }
    pub(super) fn pointer_context_request(&mut self, event: &gpui::MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.synchronize_binding(cx);
        if self.disabled || !self.context_menu_enabled { return; }
        self.document.activate();
        self.document.commit_composition();
        self.document.break_coalescing();
        self.flush_binding(cx);
        self.clear_diagnostic_hover(cx);
        let offset = self.layout.borrow().as_ref().and_then(|layout| layout.byte_offset_for_position(event.position));
        if let Some(offset) = offset {
            // Right-click inside the current selection must preserve it for Copy.
            if !self.selected_bytes().contains(&offset) { self.navigate(offset, false, window, cx); }
        }
        window.focus(&self.focus, cx);
    }
    pub(super) fn render_context_menu(&mut self, child: gpui::Stateful<gpui::Div>, builder: Option<ContextMenuBuilder>, window: &mut Window, cx: &mut Context<Self>) -> (gpui::Stateful<gpui::Div>, Option<crate::menu::NativeContextObserver>) {
        if !self.context_menu_enabled { return (child, None); }
        let capabilities = self.context_menu_capabilities();
        let state = cx.entity().downgrade();
        let invocation = state.clone();
        let mut menu = EditorContextMenu::new(format!("editor-context-menu-{:?}", cx.entity_id()), self.context_menu_open)
            .disabled(self.disabled)
            .native_owner_region(child, &self.focus, gpui::KeyContext::parse("KinuTextInput KinuEditor").expect("Editor key context"))
            .content(div().min_w(px(180.)))
            .on_open_change(move |open, _, _, cx| {
                if let Some(state) = state.upgrade() {
                    state.update(cx, |state, cx| {
                        if state.context_menu_open != open { state.context_menu_open = open; cx.notify(); }
                    });
                }
            })
            .on_invoke(move |action, _, cx| {
                if let Some(state) = invocation.upgrade() {
                    state.update(cx, |state, cx| {
                        state.pending_context_action = Some(action.boxed_clone());
                        cx.notify();
                    });
                }
            });
        for (id, label, command, enabled) in [
            ("undo", "Undo", TextCommand::Undo, capabilities.undo),
            ("redo", "Redo", TextCommand::Redo, capabilities.redo),
            ("cut", "Cut", TextCommand::Cut, capabilities.cut),
            ("copy", "Copy", TextCommand::Copy, capabilities.copy),
            ("paste", "Paste", TextCommand::Paste, capabilities.paste),
            ("select-all", "Select All", TextCommand::SelectAll, capabilities.select_all),
        ] {
            let action: Rc<dyn Action> = Rc::new(InputCommand { command });
            menu = menu.item(crate::MenuItem::new(id, action, label).disabled(!enabled));
        }
        if let Some(builder) = builder { menu = builder(menu, window, cx); }
        let (root, observer) = menu.render_native_root(window, cx);
        (root, Some(observer))
    }
    /// The shared menu first closes and restores its focus owner. Dispatch on
    /// the following frame, after releasing this entity's render-time borrow.
    pub(super) fn dispatch_context_action_after_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.context_menu_open { return; }
        let Some(action) = self.pending_context_action.take() else { return; };
        let owner = cx.entity().downgrade();
        window.on_next_frame(move |window, cx| {
            let Some(owner) = owner.upgrade() else { return; };
            let focus = {
                let state = owner.read(cx);
                if state.disabled || !state.context_menu_enabled { return; }
                state.focus.clone()
            };
            window.focus(&focus, cx);
            window.dispatch_action(action, cx);
        });
    }
}
