use crate::{
    Menu, MenuItem, MenuOpenChangeReason, MenuSubmenu, PopupAlign, PopupDismissReason,
    PopupModality, PopupSide,
};
use gpui::{App, Div, ElementId, IntoElement, Pixels, RenderOnce, Window};

/// The interaction requesting a change to application-owned context menu visibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextMenuOpenChangeReason {
    Pointer,
    Keyboard,
    Dismiss(PopupDismissReason),
}
impl From<MenuOpenChangeReason> for ContextMenuOpenChangeReason {
    fn from(reason: MenuOpenChangeReason) -> Self {
        match reason {
            MenuOpenChangeReason::TriggerPress | MenuOpenChangeReason::Hover => Self::Pointer,
            MenuOpenChangeReason::Keyboard => Self::Keyboard,
            MenuOpenChangeReason::Dismiss(reason) => Self::Dismiss(reason),
        }
    }
}

/// A controlled command menu opened from a region without replacing its input.
#[derive(IntoElement)]
pub struct ContextMenu<T: Clone + 'static> {
    inner: Menu<T>,
}
impl<T: Clone + 'static> ContextMenu<T> {
    pub fn new(id: impl Into<ElementId>, open: bool) -> Self {
        Self {
            inner: Menu::new(id, open),
        }
    }
    pub(crate) fn native_owner_region(mut self, element: gpui::Stateful<Div>, focus: &gpui::FocusHandle, context: gpui::KeyContext) -> Self {
        self.inner = self.inner.native_context_region(element, focus, context);
        self
    }
    pub(crate) fn render_native_root(self, window: &mut Window, cx: &mut App) -> (gpui::Stateful<Div>, crate::menu::NativeContextObserver) {
        self.inner.render_native_root(window, cx)
    }
    pub fn appearance(mut self, appearance: crate::menu::MenuAppearance) -> Self {
        self.inner = self.inner.appearance(appearance);
        self
    }
    /// Forwards the shared native menu's visual slots without changing entry behavior.
    pub fn parts_presentation(mut self, parts: crate::menu::MenuPartsPresentation) -> Self {
        self.inner = self.inner.parts_presentation(parts);
        self
    }
    pub fn list_layers(mut self, layers: crate::menu::MenuListLayers) -> Self {
        self.inner = self.inner.list_layers(layers);
        self
    }
    pub fn viewport_presentation(
        mut self,
        render: impl Fn(crate::scroll_area::ScrollViewportPresentation, &Window, &App)
            -> crate::scroll_area::ScrollViewportPresentation + 'static,
    ) -> Self {
        self.inner = self.inner.viewport_presentation(render);
        self
    }
    pub fn group(mut self, group: crate::menu::MenuGroup<T>) -> Self {
        self.inner = self.inner.group(group);
        self
    }
    pub fn motion(mut self, motion: crate::popup::PopupMotion) -> Self {
        self.inner = self.inner.motion(motion);
        self
    }
    /// Uses the same scale axes as the shared menu and its submenu layers.
    pub fn motion_axes(mut self, axes: crate::popup::PopupMotionAxes) -> Self {
        self.inner = self.inner.motion_axes(axes);
        self
    }
    pub fn match_anchor_width(mut self) -> Self {
        self.inner = self.inner.match_anchor_width();
        self
    }
    pub fn region(mut self, region: Div) -> Self {
        self.inner = self.inner.context_region(region);
        self
    }
    pub fn content(mut self, content: Div) -> Self {
        self.inner = self.inner.content(content);
        self
    }
    pub fn item(mut self, item: MenuItem<T>) -> Self {
        self.inner = self.inner.item(item);
        self
    }
    pub fn submenu(mut self, submenu: MenuSubmenu<T>) -> Self {
        self.inner = self.inner.submenu(submenu);
        self
    }
    pub fn open_path(mut self, path: Vec<ElementId>) -> Self {
        self.inner = self.inner.open_path(path);
        self
    }
    pub fn on_open_path_change(
        mut self,
        change: impl Fn(&[ElementId], ContextMenuOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.inner = self
            .inner
            .on_open_path_change(move |path, reason, window, cx| {
                change(path, reason.into(), window, cx)
            });
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem<T>>) -> Self {
        self.inner = self.inner.items(items);
        self
    }
    pub fn choices<V: Clone + PartialEq + 'static>(
        mut self,
        choices: crate::menu::MenuChoices<V>,
    ) -> Self {
        self.inner = self.inner.choices(choices);
        self
    }
    pub fn separator(mut self, content: Div) -> Self {
        self.inner = self.inner.separator(content);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.inner = self.inner.disabled(disabled);
        self
    }
    pub fn modality(mut self, modality: PopupModality) -> Self {
        self.inner = self.inner.modality(modality);
        self
    }
    pub fn side(mut self, side: PopupSide) -> Self {
        self.inner = self.inner.side(side);
        self
    }
    pub fn align(mut self, align: PopupAlign) -> Self {
        self.inner = self.inner.align(align);
        self
    }
    pub fn side_offset(mut self, offset: Pixels) -> Self {
        self.inner = self.inner.side_offset(offset);
        self
    }
    pub fn align_offset(mut self, offset: Pixels) -> Self {
        self.inner = self.inner.align_offset(offset);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, ContextMenuOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.inner = self.inner.on_open_change(move |open, reason, window, cx| {
            change(open, reason.into(), window, cx)
        });
        self
    }
    pub fn on_invoke(mut self, invoke: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.inner = self.inner.on_invoke(invoke);
        self
    }
}
impl<T: Clone + 'static> RenderOnce for ContextMenu<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.inner.render(window, cx)
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
