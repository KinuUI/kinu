use gpui::{App, Bounds, ElementId, Pixels, Point, Window};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

/// Why an open popup requests to close. The application still owns its open value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupDismissReason {
    EscapeKey,
    OutsidePress,
    FocusOut,
    TabForward,
    TabBackward,
    Selection,
    TriggerPress,
    ClosePress,
    Programmatic,
}

impl PopupDismissReason {
    pub(crate) fn restores_focus(self) -> bool {
        matches!(
            self,
            Self::EscapeKey | Self::Selection | Self::TriggerPress | Self::ClosePress
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupModality {
    Modal,
    NonModal,
}

type Dismiss = Rc<dyn Fn(PopupDismissReason, &mut Window, &mut App)>;

struct LayerState {
    owner_id: ElementId,
    parent: Option<Weak<LayerState>>,
    active: Cell<bool>,
    modality: Cell<PopupModality>,
    trigger_bounds: Cell<Option<Bounds<Pixels>>>,
    popup_bounds: Cell<Option<Bounds<Pixels>>>,
    on_dismiss: RefCell<Dismiss>,
}

/// A registration owned by mounted popup state, never by the window's registry.
#[derive(Clone)]
pub(crate) struct PopupLayer(Rc<LayerState>);

impl PartialEq for PopupLayer {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl PopupLayer {
    pub(crate) fn owner_id(&self) -> ElementId {
        self.0.owner_id.clone()
    }

    pub(super) fn has_parent(&self, parent: &Self) -> bool {
        self.0
            .parent
            .as_ref()
            .is_some_and(|owner| owner.ptr_eq(&Rc::downgrade(&parent.0)))
    }

    pub(crate) fn set_active(&self, active: bool) {
        self.0.active.set(active);
    }

    pub(crate) fn set_modality(&self, modality: PopupModality) {
        self.0.modality.set(modality);
    }

    pub(crate) fn modality(&self) -> PopupModality {
        self.0.modality.get()
    }

    pub(crate) fn set_trigger_bounds(&self, bounds: Bounds<Pixels>) {
        self.0.trigger_bounds.set(Some(bounds));
    }

    pub(crate) fn trigger_bounds(&self) -> Option<Bounds<Pixels>> {
        self.0.trigger_bounds.get()
    }

    pub(crate) fn set_popup_bounds(&self, bounds: Bounds<Pixels>) {
        self.0.popup_bounds.set(Some(bounds));
    }

    pub(crate) fn contains(&self, point: Point<Pixels>) -> bool {
        [self.0.trigger_bounds.get(), self.0.popup_bounds.get()]
            .into_iter()
            .flatten()
            .any(|bounds| bounds.contains(&point))
    }

    fn is_active(&self) -> bool {
        if !self.0.active.get() {
            return false;
        }
        match &self.0.parent {
            None => true,
            Some(parent) => parent
                .upgrade()
                .is_some_and(|parent| Self(parent).is_active()),
        }
    }

    pub(super) fn is_descendant_of(&self, ancestor: &Self) -> bool {
        let mut parent = self.0.parent.as_ref().and_then(Weak::upgrade);
        while let Some(current) = parent {
            if Rc::ptr_eq(&current, &ancestor.0) {
                return true;
            }
            parent = current.parent.as_ref().and_then(Weak::upgrade);
        }
        false
    }

    /// Copies the callback before dispatch, so application code can update the same registry.
    pub(crate) fn dismiss(&self, reason: PopupDismissReason, window: &mut Window, cx: &mut App) {
        let callback = self.0.on_dismiss.borrow().clone();
        callback(reason, window, cx);
    }
}

/// Weak registrations disappear when their mounted owner is dropped.
#[derive(Default)]
pub(crate) struct PopupLayers {
    layers: Vec<Weak<LayerState>>,
}

impl PopupLayers {
    pub(crate) fn has_active_descendant(&self, ancestor: &PopupLayer) -> bool {
        self.layers
            .iter()
            .filter_map(Weak::upgrade)
            .map(PopupLayer)
            .any(|layer| layer.is_active() && layer.is_descendant_of(ancestor))
    }

    pub(crate) fn register(
        &mut self,
        parent: Option<&PopupLayer>,
        owner_id: ElementId,
        modality: PopupModality,
        on_dismiss: Dismiss,
    ) -> PopupLayer {
        if let Some(parent) = parent {
            assert!(
                self.layers
                    .iter()
                    .any(|layer| layer.ptr_eq(&Rc::downgrade(&parent.0))),
                "popup parent must belong to the same window registry"
            );
        }
        self.layers.retain(|layer| layer.strong_count() != 0);
        let layer = PopupLayer(Rc::new(LayerState {
            owner_id,
            parent: parent.map(|parent| Rc::downgrade(&parent.0)),
            active: Cell::new(false),
            modality: Cell::new(modality),
            trigger_bounds: Cell::new(None),
            popup_bounds: Cell::new(None),
            on_dismiss: RefCell::new(on_dismiss),
        }));
        self.layers.push(Rc::downgrade(&layer.0));
        layer
    }

    /// Reopening moves this mounted registration above other open siblings.
    pub(crate) fn promote(&mut self, layer: &PopupLayer) {
        assert!(
            self.layers
                .iter()
                .any(|entry| entry.ptr_eq(&Rc::downgrade(&layer.0))),
            "popup registration must belong to the same window registry"
        );
        let descendants: Vec<_> = self
            .layers
            .iter()
            .filter_map(Weak::upgrade)
            .map(PopupLayer)
            .filter(|entry| entry.is_descendant_of(layer))
            .map(|entry| Rc::downgrade(&entry.0))
            .collect();
        self.layers.retain(|entry| {
            entry.upgrade().is_some_and(|entry| {
                !Rc::ptr_eq(&entry, &layer.0) && !PopupLayer(entry).is_descendant_of(layer)
            })
        });
        self.layers.push(Rc::downgrade(&layer.0));
        self.layers.extend(descendants);
    }

    pub(crate) fn top(&self) -> Option<PopupLayer> {
        self.layers
            .iter()
            .rev()
            .filter_map(Weak::upgrade)
            .map(PopupLayer)
            .find(PopupLayer::is_active)
    }

    pub(crate) fn is_top(&self, layer: &PopupLayer) -> bool {
        self.top().is_some_and(|top| Rc::ptr_eq(&top.0, &layer.0))
    }

    pub(crate) fn priority(&self, layer: &PopupLayer) -> usize {
        self.layers
            .iter()
            .position(|entry| entry.ptr_eq(&Rc::downgrade(&layer.0)))
            .expect("popup registration must belong to the same window registry")
            + 1
    }

    /// Locks background scrolling while allowing the modal popup and nested popup surfaces to scroll.
    pub(crate) fn scroll_lock_target(&self, point: Point<Pixels>) -> Option<PopupLayer> {
        let modal = self
            .layers
            .iter()
            .rev()
            .filter_map(Weak::upgrade)
            .map(PopupLayer)
            .find(|layer| layer.is_active() && layer.modality() == PopupModality::Modal)?;
        let inside = self
            .layers
            .iter()
            .filter_map(Weak::upgrade)
            .map(PopupLayer)
            .filter(|layer| {
                layer.is_active() && (layer == &modal || layer.is_descendant_of(&modal))
            })
            .any(|layer| {
                layer
                    .0
                    .popup_bounds
                    .get()
                    .is_some_and(|bounds| bounds.contains(&point))
            });
        if inside { None } else { Some(modal) }
    }

    /// Identifies one request; it does not change controlled state or close an ancestor.
    pub(crate) fn outside_target(&self, point: Point<Pixels>) -> Option<PopupLayer> {
        self.top().filter(|layer| !layer.contains(point))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn register(stack: &mut PopupLayers, parent: Option<&PopupLayer>) -> PopupLayer {
        let owner_id = ElementId::named_usize("test-owner", stack.layers.len());
        let layer = stack.register(
            parent,
            owner_id,
            PopupModality::NonModal,
            Rc::new(|_, _, _| {}),
        );
        layer.set_active(true);
        layer
    }

    #[test]
    fn only_the_top_popup_is_dismissed_and_parent_content_is_outside_the_child() {
        let mut stack = PopupLayers::default();
        let parent = register(&mut stack, None);
        parent.set_popup_bounds(Bounds::new(point(px(0.), px(0.)), size(px(300.), px(300.))));
        let child = register(&mut stack, Some(&parent));
        child.set_popup_bounds(Bounds::new(
            point(px(200.), px(50.)),
            size(px(150.), px(150.)),
        ));
        assert!(stack.outside_target(point(px(250.), px(100.))).is_none());
        let target = stack.outside_target(point(px(20.), px(20.))).unwrap();
        assert!(Rc::ptr_eq(&target.0, &child.0));
        // Requesting a close leaves both controlled registrations active.
        assert!(stack.is_top(&child));
        child.set_active(false);
        assert!(stack.is_top(&parent));
    }

    #[test]
    fn dropped_and_hidden_parents_cannot_leave_interactive_orphan_children() {
        let mut stack = PopupLayers::default();
        let parent = register(&mut stack, None);
        let child = register(&mut stack, Some(&parent));
        assert!(stack.is_top(&child));
        parent.set_active(false);
        assert!(stack.top().is_none());
        parent.set_active(true);
        assert!(stack.is_top(&child));
        drop(parent);
        assert!(stack.top().is_none());
    }

    #[test]
    fn dropping_the_top_registration_reveals_its_live_parent() {
        let mut stack = PopupLayers::default();
        let parent = register(&mut stack, None);
        let child = register(&mut stack, Some(&parent));
        assert!(stack.is_top(&child));
        drop(child);
        assert!(stack.is_top(&parent));
        drop(parent);
        assert!(stack.top().is_none());
        let replacement = register(&mut stack, None);
        assert_eq!(stack.layers.len(), 1);
        assert!(stack.is_top(&replacement));
    }

    #[test]
    fn reopening_a_sibling_promotes_it_and_inactive_exits_do_not_block_input() {
        let mut stack = PopupLayers::default();
        let first = register(&mut stack, None);
        let second = register(&mut stack, None);
        assert!(stack.is_top(&second));
        stack.promote(&first);
        assert!(stack.is_top(&first));
        first.set_active(false);
        assert!(stack.is_top(&second));
    }

    #[test]
    fn promoting_an_ancestor_preserves_its_descendants_above_it() {
        let mut stack = PopupLayers::default();
        let parent = register(&mut stack, None);
        let child = register(&mut stack, Some(&parent));
        let sibling = register(&mut stack, None);
        assert!(stack.is_top(&sibling));
        stack.promote(&parent);
        assert!(stack.is_top(&child));
        child.set_active(false);
        assert!(stack.is_top(&parent));
    }

    #[test]
    fn trigger_and_popup_bounds_are_both_inside_the_top_registration() {
        let mut stack = PopupLayers::default();
        let layer = register(&mut stack, None);
        layer.set_trigger_bounds(Bounds::new(point(px(10.), px(10.)), size(px(80.), px(30.))));
        layer.set_popup_bounds(Bounds::new(
            point(px(10.), px(45.)),
            size(px(160.), px(100.)),
        ));
        for point in [point(px(20.), px(20.)), point(px(150.), px(100.))] {
            assert!(stack.outside_target(point).is_none());
        }
        assert!(stack.outside_target(point(px(20.), px(42.))).is_some());
    }

    #[test]
    #[should_panic(expected = "popup parent must belong to the same window registry")]
    fn a_parent_from_another_window_is_rejected() {
        let mut first = PopupLayers::default();
        let parent = register(&mut first, None);
        let mut second = PopupLayers::default();
        register(&mut second, Some(&parent));
    }

    #[test]
    fn modal_scroll_lock_includes_its_trigger_but_allows_nested_popup_content() {
        let mut stack = PopupLayers::default();
        let parent = register(&mut stack, None);
        parent.set_modality(PopupModality::Modal);
        parent.set_trigger_bounds(Bounds::new(point(px(10.), px(10.)), size(px(80.), px(30.))));
        parent.set_popup_bounds(Bounds::new(
            point(px(10.), px(45.)),
            size(px(160.), px(100.)),
        ));
        let child = register(&mut stack, Some(&parent));
        child.set_popup_bounds(Bounds::new(
            point(px(170.), px(45.)),
            size(px(100.), px(100.)),
        ));
        assert!(stack.scroll_lock_target(point(px(20.), px(20.))).is_some());
        assert!(stack.scroll_lock_target(point(px(20.), px(50.))).is_none());
        assert!(stack.scroll_lock_target(point(px(200.), px(50.))).is_none());
        assert!(
            stack
                .scroll_lock_target(point(px(400.), px(400.)))
                .is_some()
        );
        parent.set_active(false);
        assert!(stack.scroll_lock_target(point(px(20.), px(20.))).is_none());
    }

    #[test]
    fn outside_and_tab_dismissal_do_not_take_focus_from_the_next_target() {
        for reason in [
            PopupDismissReason::OutsidePress,
            PopupDismissReason::FocusOut,
            PopupDismissReason::TabForward,
            PopupDismissReason::TabBackward,
            PopupDismissReason::Programmatic,
        ] {
            assert!(!reason.restores_focus());
        }
        for reason in [
            PopupDismissReason::EscapeKey,
            PopupDismissReason::Selection,
            PopupDismissReason::TriggerPress,
        ] {
            assert!(reason.restores_focus());
        }
    }
}
