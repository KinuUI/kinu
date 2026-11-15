use crate::ui::components::dropdown::{self as dropdown, DropdownStyle};
use crate::ui::menu::motion;
use crate::ui::utils::presentation::ComponentTheme;
use gpui::{App, Div, ElementId, SharedString, Window, div, px};
use kinu_ui::{ContextMenu, MenuSubmenu, PopupAlign, PopupSide};

/// Styles the native context menu while preserving its region and command input behavior.
pub fn context_menu<T: Clone + 'static>(
    id: impl Into<ElementId>,
    open: bool,
    region: Div,
    window: &mut Window,
    cx: &mut App,
) -> ContextMenu<T> {
    let id = id.into();
    present_context_menu(
        ContextMenu::new(id, open).content(div()).region(region),
        window,
        cx,
    )
}

/// Styles an already composed native context menu without replacing its owner,
/// region, commands, callbacks, disabled rules, or focus behavior.
pub fn present_context_menu<T: Clone + 'static>(
    menu: ContextMenu<T>,
    window: &Window,
    cx: &App,
) -> ContextMenu<T> {
    let tokens = ComponentTheme::current(cx);
    let scheme = dropdown::scheme(window, cx);
    // Layer state is already namespaced by the native menu's facts.owner_id.
    // This stable recipe key does not replace the native menu's unique identity.
    let layer_id = ElementId::from("context-menu-presentation");
    menu.appearance(dropdown::appearance(DropdownStyle::current(cx), scheme))
        .parts_presentation(dropdown::parts(tokens.clone(), scheme))
        .list_layers(dropdown::layers(layer_id, tokens.clone(), scheme))
        .viewport_presentation(dropdown::viewport(tokens, scheme))
        .motion(motion(cx))
        .motion_axes(kinu_ui::PopupMotionAxes::Vertical)
        .side(PopupSide::Bottom)
        .align(PopupAlign::Start)
        .side_offset(px(2.))
        .align_offset(px(0.))
}

/// Uses the context submenu's inherited alignment offset and native entry builders.
pub fn context_submenu<T>(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> MenuSubmenu<T> {
    dropdown::dropdown_submenu(id, label)
}
