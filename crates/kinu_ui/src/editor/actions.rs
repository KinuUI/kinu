use gpui::{App, Global, KeyBinding};
#[cfg(target_os = "macos")]
use gpui::Modifiers;
#[cfg(target_os = "macos")]
use crate::input::{InputCommand, TextBoundary, TextCommand, TextDirection};

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
pub(super) struct EditorIndentAction {
    pub outdent: bool,
}

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
pub(super) struct EditorBlockIndentAction {
    pub outdent: bool,
}

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
pub(super) struct EditorPageAction {
    pub previous: bool,
    pub extend: bool,
}

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
pub(super) struct EditorKillLineAction {
    pub previous: bool,
}

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
pub(super) enum EditorSearchAction {
    Open,
    OpenReplace,
    Next,
    Previous,
    Close,
    Replace,
    ReplaceAll,
}

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(no_json, no_register)]
pub(super) enum EditorProviderAction { Completion, Definition, Hover, Dismiss, CodeActions, CodeActionAccept }

struct EditorBindings;
impl Global for EditorBindings {}

pub(super) fn ensure_bindings(cx: &mut App) {
    crate::input::ensure_input_command_bindings(cx);
    if cx.has_global::<EditorBindings>() {
        return;
    }
    let context = Some("KinuEditor");
    let mut bindings = vec![
        KeyBinding::new("tab", EditorIndentAction { outdent: false }, context),
        KeyBinding::new("shift-tab", EditorIndentAction { outdent: true }, context),
        KeyBinding::new("pageup", EditorPageAction { previous: true, extend: false }, context),
        KeyBinding::new("pagedown", EditorPageAction { previous: false, extend: false }, context),
        KeyBinding::new("shift-pageup", EditorPageAction { previous: true, extend: true }, context),
        KeyBinding::new("shift-pagedown", EditorPageAction { previous: false, extend: true }, context),
    ];
    let primary = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    bindings.push(KeyBinding::new(&format!("{primary}-]"), EditorBlockIndentAction { outdent: false }, context));
    bindings.push(KeyBinding::new(&format!("{primary}-["), EditorBlockIndentAction { outdent: true }, context));
    #[cfg(target_os = "macos")]
    {
        for (key, boundary) in [("a", TextBoundary::Start), ("e", TextBoundary::End)] {
            for shift in [false, true] {
                let modifiers = Modifiers { shift, ..Modifiers::default() };
                let key = if shift { format!("ctrl-shift-{key}") } else { format!("ctrl-{key}") };
                bindings.push(KeyBinding::new(&key, InputCommand {
                    command: TextCommand::MoveToBoundary { boundary, modifiers },
                }, context));
            }
        }
        for (key, direction) in [("b", TextDirection::Previous), ("f", TextDirection::Next)] {
            for shift in [false, true] {
                let modifiers = Modifiers { shift, ..Modifiers::default() };
                let key = if shift { format!("ctrl-shift-{key}") } else { format!("ctrl-{key}") };
                bindings.push(KeyBinding::new(&key, InputCommand {
                    command: TextCommand::MoveHorizontal { direction, modifiers },
                }, context));
            }
        }
        for (key, direction) in [("p", TextDirection::Previous), ("n", TextDirection::Next)] {
            for shift in [false, true] {
                let modifiers = Modifiers { shift, ..Modifiers::default() };
                let key = if shift { format!("ctrl-shift-{key}") } else { format!("ctrl-{key}") };
                bindings.push(KeyBinding::new(&key, InputCommand {
                    command: TextCommand::MoveVertical { direction, modifiers },
                }, context));
            }
        }
        for (key, direction) in [("h", TextDirection::Previous), ("d", TextDirection::Next)] {
            bindings.push(KeyBinding::new(&format!("ctrl-{key}"), InputCommand {
                command: TextCommand::Delete { direction, modifiers: Modifiers::default() },
            }, context));
        }
        bindings.push(KeyBinding::new("ctrl-k", EditorKillLineAction { previous: false }, context));
        bindings.push(KeyBinding::new("ctrl-u", EditorKillLineAction { previous: true }, context));
        bindings.push(KeyBinding::new("ctrl-v", EditorPageAction { previous: false, extend: false }, context));
    }
    for context in [Some("KinuEditor"), Some("KinuEditorSearch")] {
        bindings.push(KeyBinding::new(&format!("{primary}-f"), EditorSearchAction::Open, context));
        bindings.push(KeyBinding::new(&format!("{primary}-g"), EditorSearchAction::Next, context));
        bindings.push(KeyBinding::new(&format!("{primary}-shift-g"), EditorSearchAction::Previous, context));
        bindings.push(KeyBinding::new("f3", EditorSearchAction::Next, context));
        bindings.push(KeyBinding::new("shift-f3", EditorSearchAction::Previous, context));
        bindings.push(KeyBinding::new("escape", EditorSearchAction::Close, context));
        let replace = if cfg!(target_os = "macos") { "cmd-shift-f" } else { "ctrl-h" };
        bindings.push(KeyBinding::new(replace, EditorSearchAction::OpenReplace, context));
    }
    bindings.push(KeyBinding::new("alt-enter", EditorProviderAction::CodeActions, context));
    bindings.push(KeyBinding::new("ctrl-space", EditorProviderAction::Completion, context));
    bindings.push(KeyBinding::new("f12", EditorProviderAction::Definition, context));
    bindings.push(KeyBinding::new("ctrl-shift-space", EditorProviderAction::Hover, context));
    cx.bind_keys(bindings);
    cx.set_global(EditorBindings);
}
