//! Accessibility support, provided by [AccessKit][accesskit].
//!
//! There are user-facing guide-level docs [here](crate::_accessibility).
//!
//! ## Architecture
//!
//! ```text
//!                              ┌────────────────────────────────┐   ┌─────────────────────┐
//!                           ┌─▶│ AccessKit Adapter (MacOS)      │◀─▶│ MacOS System APIs   │
//!                           │  └────────────────────────────────┘   └─────────────────────┘
//!                           │
//! ┌──────┐   ┌───────────┐  │  ┌────────────────────────────────┐   ┌─────────────────────┐
//! │ GPUI │◀─▶│ AccessKit │◀─┼─▶│ AccessKit Adapter (Windows)    │◀─▶│ Windows System APIs │
//! └──────┘   └───────────┘  │  └────────────────────────────────┘   └─────────────────────┘
//!                           │
//!                           │  ┌────────────────────────────────┐   ┌─────────────────────┐
//!                           └─▶│ AccessKit Adapter (Linux)      │◀─▶│ dbus                │
//!                              └────────────────────────────────┘   └─────────────────────┘
//! ```
//!
//! In order for GPUI apps to be usable for people using assistive technology,
//! we must do a few things:
//! - Inform the system when the UI changes meaningfully. This includes:
//!   - Reporting new/removed/changed UI elements
//!   - *Not* reporting irrelevant UI changes, e.g. an invisible `div()` being
//!     added.
//!   - Reporting the appearance and capabilities of each UI element. For example:
//!     - What does this piece of text say?
//!     - How far along is this progress bar?
//!     - Can this node be focused?
//!     - Can this node have a value directly assigned? (e.g. a slider)
//! - Allowing the system to interact with the UI by dispatching actions to
//!   nodes. Note that AccessKit has its own [`Action`] type, which is not the
//!   [`crate::Action`] trait.
//! - Activate and deactivate accessibility features when requested by the
//!   system.
//!
//! Activating and deactivating at the right time is trivial, so I won't go into
//! detail here. The other two are almost orthogonal in implementation.
//!
//! The state for both lives in the [`A11y`] struct in this module.
//!
//! ### Reporting UI changes
//!
//! Every frame, we build a [`TreeUpdate`] and send it to the platform-specific
//! adapter. A [`TreeUpdate`] is a representation of a subset of the UI tree.
//! When the adapter receives the update, it diffs it against the previous
//! update, and calls platform-specific APIs to inform screen readers about the
//! changes. Nodes may have been created, destroyed, or updated.
//!
//! Each node has an ID, and this ID *should* be stable across frames. If a
//! node's ID changes, then, from AccessKit's point of view, it is a different
//! node.
//!
//! We derive the node ID from the [`GlobalElementId`] in
//! [`GlobalElementId::accesskit_node_id`]. Nodes without [`GlobalElementId`]s
//! cannot produce an AccessKit [`NodeId`], and so are not included in the
//! accessibility tree. We try to warn when using accessibility APIs on
//! [`div()`] without setting an ID.
//!
//! This all happens in [`Drawable::prepaint`]. The [`A11y`] struct maintains a
//! stack of nodes during prepainting, which we can use to calculate the
//! [`NodeId`]s, and record parent-child relationships. Once all [`Element`]s in
//! a frame have been prepainted, we send the resulting [`TreeUpdate`] object to
//! the adapter and the screen reader can announce the changes.
//!
//! #### Synthetic children
//!
//! Additionally, some nodes can register "synthetic children" using
//! [`Element::a11y_synthetic_children`]. Normally, one accesskit node is pushed
//! for every [`Element`] with a role and id. However, sometimes a single
//! element may want to produce many accesskit nodes. These extra nodes are
//! referred to as "synthetic children" of the element providing a non-default
//! [`Element::a11y_synthetic_children`] implementation.
//!
//! The user is provided a builder-style API using [`A11ySubtreeBuilder`], which
//! allows them to create push nodes that are children of the current node, as
//! well as modify the current node itself.
//!
//! GPUI calls this callback *after* prepainting (and just before popping the
//! corresponding element), since this step may need prepaint information to be
//! available. In the future, we may want to add prepaint information more
//! generally to [`Element::write_a11y_info`], but for now that's not necessary.
//!
//! ### Responding to actions
//!
//! On adapter creation, we provide a callback to the adapter, which can be used
//! to dispatch actions. This callback forwards to [`A11y::action_listeners`], a
//! mapping from [`NodeId`]s to action handlers (basically just `Box<dyn
//! Fn()>`).
//!
//! This is populated in:
//! - [`Window::on_a11y_action`], which is called by:
//! - [`Interactivity::paint`], which is called by:
//! - [`StatefulInteractiveElement::on_a11y_action`], which is a public-facing API
//!
//! These are cleared at the start of a frame, and re-populated during painting.
//!
//! [`NodeId`]: accesskit::NodeId

use crate::*;

pub(crate) mod debug;

use crate::{App, Bounds, FocusId, Pixels, SharedString, Window};
use accesskit::{Action, NodeId, TreeUpdate};
use collections::{FxHashMap, FxHashSet};
use smallvec::SmallVec;
use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// The fixed AccessKit node ID used for the root of every window's a11y tree.
pub(crate) const ROOT_NODE_ID: NodeId = NodeId(0);

/// A listener for an accessibility action on a specific node.
pub(crate) type A11yActionListener =
    Box<dyn FnMut(Option<&accesskit::ActionData>, &mut Window, &mut App) + 'static>;

type A11yActionHandlers = Rc<RefCell<Vec<(Action, A11yActionListener)>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum OwnedRelationKind {
    Name,
    Description,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct OwnedRelationKey {
    owner: SharedString,
    target: SharedString,
    kind: OwnedRelationKind,
}

#[derive(Clone, Debug)]
struct OwnedRelation {
    key: OwnedRelationKey,
    eligible: bool,
}

#[derive(Default)]
struct CachedA11yFrame {
    nodes: Vec<(NodeId, accesskit::Node)>,
    focus_ids: FxHashMap<NodeId, FocusId>,
    controls: FxHashMap<NodeId, Vec<SharedString>>,
    explicit_active_descendants: FxHashMap<NodeId, SharedString>,
    labelled_by: FxHashMap<NodeId, Vec<SharedString>>,
    described_by: FxHashMap<NodeId, Vec<SharedString>>,
    owned_relations: Vec<OwnedRelation>,
    node_bounds: FxHashMap<NodeId, Bounds<Pixels>>,
    action_listeners: FxHashMap<NodeId, A11yActionHandlers>,
    focus: Option<NodeId>,
    active_descendant: Option<NodeId>,
    #[cfg(debug_assertions)]
    node_info: FxHashMap<NodeId, debug::NodeDebugInfo>,
}

enum FrameUndo {
    Focus(NodeId, Option<FocusId>),
    Controls(NodeId, Option<Vec<SharedString>>),
    ActiveDescendant(NodeId, Option<SharedString>),
    LabelledBy(NodeId, Option<Vec<SharedString>>),
    DescribedBy(NodeId, Option<Vec<SharedString>>),
    Bounds(NodeId, Option<Bounds<Pixels>>),
    Actions(NodeId, Option<A11yActionHandlers>),
}
fn frame_insert<V>(
    map: &mut FxHashMap<NodeId, V>,
    id: NodeId,
    value: V,
    undo: &mut Vec<FrameUndo>,
    recording: bool,
    entry: impl FnOnce(NodeId, Option<V>) -> FrameUndo,
) {
    let previous = map.insert(id, value);
    if recording {
        undo.push(entry(id, previous));
    }
}
pub(crate) struct A11yCheckpoint {
    nodes: NodeCheckpoint,
    undo_index: usize,
    owned_relation_index: usize,
    last_focus_without_node: Option<FocusId>,
}
/// Per-window accessibility state.
///
/// Manages the AccessKit tree that is built each frame and the mappings
/// needed to dispatch incoming action requests back to the right elements.
pub(crate) struct A11y {
    /// Whether accessibility has been [forcibly disabled] for this window.
    ///
    /// [forcibly disabled]: crate::Application::new_inaccessible
    force_disabled: bool,
    /// Whether a11y features have been requested by the system.
    ///
    /// Updated by AccessKit using callbacks provided to the adapter. Can change
    /// halfway through a frame.
    active_flag: Arc<AtomicBool>,
    /// Whether a11y features are active for *this specific frame*.
    ///
    /// At the start of each frame, we load [`Self::active_flag`] (using
    /// [`Self::sync_active_flag`]) and use this to determine whether we
    /// should construct a [`TreeUpdate`] for this frame. It's important that
    /// this value is stable within a frame, because the builder API exposed by
    /// this type maintains a stack of nodes and each must be pushed and popped
    /// exactly once.
    ///
    /// At the end of the frame, we re-call [`Self::sync_active_flag`] to
    /// determine whether we should actually send the finished [`TreeUpdate`].
    active_this_frame: bool,
    pub(crate) nodes: A11yNodeBuilder,
    pub(crate) focus_ids: FxHashMap<NodeId, FocusId>,
    controls: FxHashMap<NodeId, Vec<SharedString>>,
    explicit_active_descendants: FxHashMap<NodeId, SharedString>,
    labelled_by: FxHashMap<NodeId, Vec<SharedString>>,
    described_by: FxHashMap<NodeId, Vec<SharedString>>,
    owned_relations: Vec<OwnedRelation>,
    pub(crate) node_bounds: FxHashMap<NodeId, Bounds<Pixels>>,
    pub(crate) action_listeners: FxHashMap<NodeId, A11yActionHandlers>,
    cached: CachedA11yFrame,
    transaction_depth: usize,
    frame_undo: Vec<FrameUndo>,
    modal_action_nodes: Option<FxHashSet<NodeId>>,
    registration_order: FxHashMap<OwnedRelationKey, u64>,
    retained_owners: FxHashMap<SharedString, AnyWeakEntity>,
    next_registration_order: u64,
    /// The window's title, used to label the root node so assistive
    /// technology can tell windows apart.
    window_title: Option<SharedString>,
    /// The focus id we most recently reported as having no accessibility node,
    /// used to log at most once per focus change rather than every frame.
    last_focus_without_node: Option<FocusId>,
    /// Retains the last tree update (and, in debug builds, per-node provenance)
    /// so it can be dumped via [`crate::Window::debug_a11y_tree_json`].
    debug: debug::A11yDebug,
    /// Maps a view's [`EntityId`] to its `Render` type name
    #[cfg(debug_assertions)]
    pub(crate) view_type_names: FxHashMap<EntityId, &'static str>,
}

impl A11y {
    pub(crate) fn new(
        active_flag: Arc<AtomicBool>,
        force_disabled: bool,
        window_title: Option<SharedString>,
    ) -> Self {
        Self {
            force_disabled,
            active_flag,
            active_this_frame: false,
            nodes: A11yNodeBuilder::new(),
            focus_ids: FxHashMap::default(),
            controls: FxHashMap::default(),
            explicit_active_descendants: FxHashMap::default(),
            labelled_by: FxHashMap::default(),
            described_by: FxHashMap::default(),
            owned_relations: Vec::new(),
            node_bounds: FxHashMap::default(),
            action_listeners: FxHashMap::default(),
            cached: CachedA11yFrame::default(),
            transaction_depth: 0,
            frame_undo: Vec::new(),
            modal_action_nodes: None,
            registration_order: FxHashMap::default(),
            retained_owners: FxHashMap::default(),
            next_registration_order: 0,
            window_title,
            last_focus_without_node: None,
            debug: debug::A11yDebug::default(),
            #[cfg(debug_assertions)]
            view_type_names: FxHashMap::default(),
        }
    }

    pub(crate) fn checkpoint(&mut self) -> Option<A11yCheckpoint> {
        if !self.is_active() {
            return None;
        }
        self.transaction_depth += 1;
        Some(A11yCheckpoint {
            nodes: self.nodes.checkpoint(),
            undo_index: self.frame_undo.len(),
            owned_relation_index: self.owned_relations.len(),
            last_focus_without_node: self.last_focus_without_node,
        })
    }
    pub(crate) fn commit(&mut self, checkpoint: Option<A11yCheckpoint>) {
        let Some(checkpoint) = checkpoint else {
            return;
        };
        self.nodes.commit(checkpoint.nodes);
        self.transaction_depth -= 1;
        if self.transaction_depth == 0 {
            self.frame_undo.clear();
        }
    }
    pub(crate) fn rollback(&mut self, checkpoint: Option<A11yCheckpoint>) {
        let Some(checkpoint) = checkpoint else {
            return;
        };
        macro_rules! restore {
            ($map:expr, $id:expr, $value:expr) => {
                match $value {
                    Some(value) => {
                        $map.insert($id, value);
                    }
                    None => {
                        $map.remove(&$id);
                    }
                }
            };
        }
        while self.frame_undo.len() > checkpoint.undo_index {
            match self.frame_undo.pop().expect("AX frame undo entry") {
                FrameUndo::Focus(id, old) => restore!(self.focus_ids, id, old),
                FrameUndo::Controls(id, old) => restore!(self.controls, id, old),
                FrameUndo::ActiveDescendant(id, old) => {
                    restore!(self.explicit_active_descendants, id, old)
                }
                FrameUndo::LabelledBy(id, old) => restore!(self.labelled_by, id, old),
                FrameUndo::DescribedBy(id, old) => restore!(self.described_by, id, old),
                FrameUndo::Bounds(id, old) => restore!(self.node_bounds, id, old),
                FrameUndo::Actions(id, old) => restore!(self.action_listeners, id, old),
            }
        }
        self.owned_relations
            .truncate(checkpoint.owned_relation_index);
        self.last_focus_without_node = checkpoint.last_focus_without_node;
        self.nodes.rollback(checkpoint.nodes);
        self.transaction_depth -= 1;
        if self.transaction_depth == 0 {
            self.frame_undo.clear();
        }
    }
    pub(crate) fn set_node_bounds(&mut self, id: NodeId, bounds: Bounds<Pixels>) {
        frame_insert(
            &mut self.node_bounds,
            id,
            bounds,
            &mut self.frame_undo,
            self.transaction_depth > 0,
            FrameUndo::Bounds,
        );
    }
    /// Logs (once per focus change) that the focused element is not exposed to
    /// assistive technology because it has no accessibility node. When this
    /// happens, screen readers fall back to announcing the whole window instead
    /// of the focused element. The fix is to give the element both an
    /// `.id(...)` and a `.role(...)`.
    pub(crate) fn note_focus_without_node(&mut self, focus_id: FocusId, reason: &str) {
        if self.last_focus_without_node != Some(focus_id) {
            self.last_focus_without_node = Some(focus_id);
            log::info!(
                "a11y: focused element ({focus_id:?}) has no accessibility node \
                 ({reason}); assistive technology will announce the whole window \
                 instead. Give it both an `.id(...)` and a `.role(...)` to expose it."
            );
        }
    }

    pub(crate) fn set_window_title(&mut self, title: impl Into<SharedString>) {
        self.window_title = Some(title.into());
    }

    /// Ensures that [`Self::is_active`] returns up to date information.
    ///
    /// See the docs for [`Self::active_flag`] and [`Self::active_this_frame`]
    /// for more commentary.
    pub(crate) fn sync_active_flag(&mut self) {
        self.active_this_frame = self.is_enabled() && self.active_flag.load(Ordering::SeqCst);
    }

    pub(crate) fn is_enabled(&self) -> bool {
        !self.force_disabled
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active_this_frame
    }

    pub(crate) fn set_focusable(&mut self, node_id: NodeId, focus_id: FocusId) {
        frame_insert(
            &mut self.focus_ids,
            node_id,
            focus_id,
            &mut self.frame_undo,
            self.transaction_depth > 0,
            FrameUndo::Focus,
        );
    }

    /// Report `node_id` as the currently-focused node, if it is present in the
    /// tree.
    ///
    /// Must only be called once per frame.
    pub(crate) fn set_focus(&mut self, node_id: NodeId) {
        // A focused node must have been registered as focusable this frame.
        if !self.focus_ids.contains_key(&node_id) {
            if cfg!(debug_assertions) {
                panic!("set_focus called for a node that was not registered with set_focusable");
            } else {
                log::warn!(
                    "a11y: set_focus called for a node that was not registered with \
                     set_focusable ({node_id:?})"
                );
            }
        }
        if self.nodes.has_node(node_id) {
            // The focused element is properly exposed; reset the dedup so a
            // later focus on a node-less element logs again.
            self.last_focus_without_node = None;
            self.nodes.set_focus(node_id);
        } else {
            // The element registered a focus handle and an id, but never got a
            // node because it has no role.
            if let Some(focus_id) = self.focus_ids.get(&node_id).copied() {
                self.note_focus_without_node(focus_id, "it has an id but no role");
            }
        }
    }

    pub(crate) fn set_active_descendant(&mut self, node_id: NodeId) {
        // The active descendant must be a descendant of the focused container,
        // not the focused node itself.
        if self.nodes.node_is_focused(node_id) {
            if cfg!(debug_assertions) {
                panic!("set_active_descendant called on the focused node");
            } else {
                log::warn!("a11y: set_active_descendant called on the focused node ({node_id:?})");
            }
            return;
        }
        if self.nodes.has_node(node_id) && self.nodes.focus_is_ancestor_of_current() {
            self.nodes.set_active_descendant(node_id);
        }
    }
    pub(crate) fn set_active_descendant_for(&mut self, node_id: NodeId, owner: SharedString) {
        assert!(
            self.explicit_active_descendants
                .get(&node_id)
                .is_none_or(|previous| previous == &owner),
            "active item {node_id:?} registered with different accessibility owners"
        );
        frame_insert(
            &mut self.explicit_active_descendants,
            node_id,
            owner,
            &mut self.frame_undo,
            self.transaction_depth > 0,
            FrameUndo::ActiveDescendant,
        );
    }

    /// Clear per-frame state and push the root node to start a new frame.
    pub(crate) fn begin_frame(&mut self) {
        self.cached.focus_ids = std::mem::take(&mut self.focus_ids);
        self.cached.controls = std::mem::take(&mut self.controls);
        self.cached.explicit_active_descendants =
            std::mem::take(&mut self.explicit_active_descendants);
        self.cached.labelled_by = std::mem::take(&mut self.labelled_by);
        self.cached.described_by = std::mem::take(&mut self.described_by);
        self.cached.owned_relations = std::mem::take(&mut self.owned_relations);
        self.cached.node_bounds = std::mem::take(&mut self.node_bounds);
        self.cached.action_listeners = std::mem::take(&mut self.action_listeners);
        #[cfg(debug_assertions)]
        {
            self.cached.node_info = self.nodes.node_info.clone();
        }
        self.nodes.begin_frame(self.window_title.as_ref());
    }

    pub(crate) fn parent_path(&self) -> A11yParentPath {
        if self.is_active() {
            self.nodes.parent_path()
        } else {
            A11yParentPath::default()
        }
    }

    pub(crate) fn replace_parent_path(&mut self, path: A11yParentPath) -> A11yParentPath {
        std::mem::replace(&mut self.nodes.deferred_parent, path)
    }

    pub(crate) fn cached_node_ids(&self, range: std::ops::Range<usize>) -> FxHashSet<NodeId> {
        self.cached.nodes[range].iter().map(|(id, _)| *id).collect()
    }

    pub(crate) fn prepaint_index(&self) -> usize {
        self.nodes.all_nodes.len()
    }

    /// Replays the semantic output of a cached prepaint range into this frame.
    /// Cached roots attach to the current parent, while their internal edges
    /// and original author references are preserved for end-frame resolution.
    pub(crate) fn reuse_prepaint(
        &mut self,
        range: std::ops::Range<usize>,
        focused: Option<FocusId>,
    ) {
        if !self.is_active() || range.is_empty() {
            return;
        }
        let nodes = &self.cached.nodes[range];
        let children = nodes
            .iter()
            .flat_map(|(_, node)| node.children().iter().copied())
            .collect::<FxHashSet<_>>();
        for (id, node) in nodes {
            assert!(
                self.nodes.can_push(*id),
                "cached accessibility node occurs twice: {id:?}"
            );
            if !children.contains(id) {
                self.nodes.attach_child(*id);
            }
            self.nodes.all_nodes.push((*id, node.clone()));
            if let Some(focus_id) = self.cached.focus_ids.get(id) {
                frame_insert(
                    &mut self.focus_ids,
                    *id,
                    *focus_id,
                    &mut self.frame_undo,
                    self.transaction_depth > 0,
                    FrameUndo::Focus,
                );
                if Some(*focus_id) == focused {
                    self.nodes.set_focus(*id);
                }
            }
            if let Some(value) = self.cached.controls.get(id) {
                frame_insert(
                    &mut self.controls,
                    *id,
                    value.clone(),
                    &mut self.frame_undo,
                    self.transaction_depth > 0,
                    FrameUndo::Controls,
                );
            }
            if let Some(owner) = self.cached.explicit_active_descendants.get(id) {
                frame_insert(
                    &mut self.explicit_active_descendants,
                    *id,
                    owner.clone(),
                    &mut self.frame_undo,
                    self.transaction_depth > 0,
                    FrameUndo::ActiveDescendant,
                );
            }
            if let Some(value) = self.cached.labelled_by.get(id) {
                frame_insert(
                    &mut self.labelled_by,
                    *id,
                    value.clone(),
                    &mut self.frame_undo,
                    self.transaction_depth > 0,
                    FrameUndo::LabelledBy,
                );
            }
            if let Some(value) = self.cached.described_by.get(id) {
                frame_insert(
                    &mut self.described_by,
                    *id,
                    value.clone(),
                    &mut self.frame_undo,
                    self.transaction_depth > 0,
                    FrameUndo::DescribedBy,
                );
            }
            if let Some(value) = self.cached.node_bounds.get(id) {
                frame_insert(
                    &mut self.node_bounds,
                    *id,
                    *value,
                    &mut self.frame_undo,
                    self.transaction_depth > 0,
                    FrameUndo::Bounds,
                );
            }
            if let Some(value) = self.cached.action_listeners.get(id) {
                frame_insert(
                    &mut self.action_listeners,
                    *id,
                    value.clone(),
                    &mut self.frame_undo,
                    self.transaction_depth > 0,
                    FrameUndo::Actions,
                );
            }
            #[cfg(debug_assertions)]
            if let Some(value) = self.cached.node_info.get(id) {
                self.nodes.record_node_info(*id, value.clone());
            }
        }
        if let Some(active) = self.cached.active_descendant
            && !self
                .cached
                .explicit_active_descendants
                .contains_key(&active)
            && nodes.iter().any(|(id, _)| *id == active)
            && self.nodes.focus == self.cached.focus
            && self.nodes.focus.is_some_and(|focus| {
                nodes.iter().any(|(id, _)| *id == focus)
                    || self.nodes.parent_path().0.contains(&focus)
            })
        {
            self.nodes.set_active_descendant(active);
        }
    }

    pub(crate) fn owned_relation_index(&self) -> usize {
        self.owned_relations.len()
    }

    pub(crate) fn reuse_owned_relations(&mut self, range: std::ops::Range<usize>) {
        if self.is_active() {
            self.owned_relations
                .extend_from_slice(&self.cached.owned_relations[range]);
        }
    }

    pub(crate) fn register_name(
        &mut self,
        owner: SharedString,
        target: SharedString,
        eligible: bool,
    ) {
        self.owned_relations.push(OwnedRelation {
            key: OwnedRelationKey {
                owner,
                target,
                kind: OwnedRelationKind::Name,
            },
            eligible,
        });
    }

    pub(crate) fn register_description(
        &mut self,
        owner: SharedString,
        target: SharedString,
        eligible: bool,
    ) {
        self.owned_relations.push(OwnedRelation {
            key: OwnedRelationKey {
                owner,
                target,
                kind: OwnedRelationKind::Description,
            },
            eligible,
        });
    }

    pub(crate) fn set_controls(&mut self, id: NodeId, targets: Vec<SharedString>) {
        frame_insert(
            &mut self.controls,
            id,
            targets,
            &mut self.frame_undo,
            self.transaction_depth > 0,
            FrameUndo::Controls,
        );
    }
    pub(crate) fn set_labelled_by(&mut self, id: NodeId, targets: Vec<SharedString>) {
        frame_insert(
            &mut self.labelled_by,
            id,
            targets,
            &mut self.frame_undo,
            self.transaction_depth > 0,
            FrameUndo::LabelledBy,
        );
    }

    pub(crate) fn set_described_by(&mut self, id: NodeId, targets: Vec<SharedString>) {
        frame_insert(
            &mut self.described_by,
            id,
            targets,
            &mut self.frame_undo,
            self.transaction_depth > 0,
            FrameUndo::DescribedBy,
        );
    }

    pub(crate) fn retain_owner(&mut self, owner: SharedString, lifetime: AnyWeakEntity) {
        if let Some(existing) = self.retained_owners.get(&owner) {
            if existing == &lifetime {
                return;
            }
            assert!(
                !existing.is_upgradable(),
                "accessibility owner {owner} is already bound to another living entity"
            );
            self.registration_order.retain(|key, _| key.owner != owner);
        }
        self.retained_owners.insert(owner, lifetime);
    }

    pub(crate) fn prune_released_owners(&mut self) {
        let mut released = FxHashSet::default();
        self.retained_owners.retain(|owner, lifetime| {
            let retained = lifetime.is_upgradable();
            if !retained {
                released.insert(owner.clone());
            }
            retained
        });
        self.registration_order
            .retain(|key, _| !released.contains(&key.owner));
    }

    /// Finalize the tree and produce a [`TreeUpdate`] for the platform adapter.
    pub(crate) fn end_frame(&mut self, frame: debug::FrameDebugInfo) -> TreeUpdate {
        self.prune_released_owners();
        let mut update = self.nodes.finalize();
        self.cached.nodes = update.nodes.clone();
        self.cached.focus = self.nodes.focus;
        self.cached.active_descendant = self.nodes.active_descendant;
        let mut referenced = self
            .controls
            .values()
            .chain(self.labelled_by.values())
            .chain(self.described_by.values())
            .flatten()
            .cloned()
            .collect::<FxHashSet<_>>();
        referenced.extend(self.explicit_active_descendants.values().cloned());
        for relation in &self.owned_relations {
            referenced.insert(relation.key.owner.clone());
            referenced.insert(relation.key.target.clone());
        }
        referenced.extend(self.retained_owners.keys().cloned());
        let mut authors = FxHashMap::default();
        for (id, node) in &update.nodes {
            if let Some(author) = node.author_id()
                && referenced.contains(author)
            {
                assert!(
                    authors.insert(author.to_owned(), *id).is_none(),
                    "Duplicate accessibility id: {author}"
                );
            }
        }
        let mut live_registrations = FxHashSet::default();
        let mut selected = FxHashMap::default();
        for relation in &self.owned_relations {
            if !authors.contains_key(relation.key.owner.as_ref()) {
                continue;
            }
            live_registrations.insert(relation.key.clone());
            let order = *self
                .registration_order
                .entry(relation.key.clone())
                .or_insert_with(|| {
                    let order = self.next_registration_order;
                    self.next_registration_order = order
                        .checked_add(1)
                        .expect("accessibility relation registration order exhausted");
                    order
                });
            let key = (relation.key.owner.clone(), relation.key.kind);
            let entry = selected.entry(key).or_insert((order, relation));
            if order >= entry.0 {
                *entry = (order, relation);
            }
        }
        self.registration_order.retain(|key, _| {
            live_registrations.contains(key)
                || (!authors.contains_key(key.owner.as_ref())
                    && self.retained_owners.contains_key(&key.owner))
        });
        let owned_target = |owner: &str, kind| {
            selected
                .get(&(SharedString::from(owner.to_owned()), kind))
                .and_then(|(_, relation)| relation.eligible.then_some(&relation.key.target))
                .and_then(|target| authors.get(target.as_ref()).copied())
                .into_iter()
                .collect::<Vec<_>>()
        };
        let resolve_targets = |targets: &[SharedString]| {
            targets
                .iter()
                .filter_map(|target| authors.get(target.as_ref()).copied())
                .collect::<Vec<_>>()
        };
        for (id, node) in &mut update.nodes {
            if let Some(targets) = self.controls.get(id) {
                node.set_controls(resolve_targets(targets));
            }
            if let Some(targets) = self
                .described_by
                .get(id)
                .filter(|targets| !targets.is_empty())
            {
                node.set_described_by(resolve_targets(targets));
            } else if let Some(owner) = node.author_id().filter(|owner| {
                selected.contains_key(&(
                    SharedString::from((*owner).to_owned()),
                    OwnedRelationKind::Description,
                ))
            }) {
                node.set_described_by(owned_target(owner, OwnedRelationKind::Description));
            } else if self.described_by.contains_key(id) {
                node.set_described_by(Vec::new());
            }
            if let Some(targets) = self
                .labelled_by
                .get(id)
                .filter(|targets| !targets.is_empty())
            {
                node.set_labelled_by(resolve_targets(targets));
            } else if let Some(owner) = node.author_id().filter(|owner| {
                selected.contains_key(&(
                    SharedString::from((*owner).to_owned()),
                    OwnedRelationKind::Name,
                ))
            }) {
                node.set_labelled_by(owned_target(owner, OwnedRelationKind::Name));
            } else if self.labelled_by.contains_key(id) {
                node.set_labelled_by(Vec::new());
            }
        }
        if let Some(active) = resolve_active_descendant_owner(
            &update.nodes,
            &self.explicit_active_descendants,
            self.nodes.focus,
        ) {
            self.nodes.set_active_descendant(active);
            update.focus = active;
        }
        self.cached.active_descendant = self.nodes.active_descendant;
        let (update, modal_action_nodes) = isolate_modal_tree(update);
        self.modal_action_nodes = modal_action_nodes;
        self.debug.capture(
            &update,
            self.nodes.focus,
            self.nodes.active_descendant,
            self.window_title.as_ref(),
            frame,
        );
        #[cfg(debug_assertions)]
        self.debug.capture_node_info(&self.nodes.node_info);
        update
    }

    pub(crate) fn is_action_exposed(&self, node: NodeId) -> bool {
        self.modal_action_nodes
            .as_ref()
            .is_none_or(|nodes| nodes.contains(&node))
    }

    pub(crate) fn debug_tree_json(&self) -> Option<String> {
        self.debug.to_json()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn debug_node(&self, id: NodeId) -> Option<accesskit::Node> {
        self.debug.node(id)
    }
}

/// Projects a completed accessibility tree without changing the raw replay journal.
fn resolve_active_descendant_owner(
    frame_nodes: &[(NodeId, accesskit::Node)],
    claims: &FxHashMap<NodeId, SharedString>,
    focus: Option<NodeId>,
) -> Option<NodeId> {
    if claims.is_empty() {
        return None;
    }
    let focused = focus?;
    let nodes: FxHashMap<_, _> = frame_nodes.iter().map(|(id, node)| (*id, node)).collect();
    let owner = nodes.get(&focused)?;
    let owner_id = owner.author_id()?;
    let mut active = None;
    for (candidate, registered_owner) in claims {
        if registered_owner.as_ref() != owner_id
            || *candidate == focused
            || !nodes.contains_key(candidate)
        {
            continue;
        }
        let reachable = std::iter::once(focused)
            .chain(owner.controls().iter().copied())
            .any(|root| accessibility_subtree_contains(&nodes, root, *candidate));
        if reachable {
            assert!(
                active.is_none_or(|existing| existing == *candidate),
                "multiple active items registered for focused accessibility owner {owner_id}"
            );
            active = Some(*candidate);
        }
    }
    active
}
fn accessibility_subtree_contains(
    nodes: &FxHashMap<NodeId, &accesskit::Node>,
    root: NodeId,
    target: NodeId,
) -> bool {
    let mut pending = vec![root];
    let mut visited = FxHashSet::default();
    while let Some(id) = pending.pop() {
        if !visited.insert(id) {
            continue;
        }
        if id == target {
            return true;
        }
        if let Some(node) = nodes.get(&id) {
            pending.extend(node.children());
        }
    }
    false
}

fn isolate_modal_tree(mut update: TreeUpdate) -> (TreeUpdate, Option<FxHashSet<NodeId>>) {
    if !update.nodes.iter().any(|(_, node)| node.is_modal()) {
        return (update, None);
    }
    let nodes: FxHashMap<_, _> = update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let mut parents = FxHashMap::default();
    for (id, node) in &update.nodes {
        for child in node.children() {
            parents.insert(*child, *id);
        }
    }
    // Completed nodes are in the prepaint journal's sibling order. Ancestors are
    // completed after inline children, so exclude modal ancestors before choosing
    // the last remaining modal surface.
    let mut modal_ancestors = FxHashSet::default();
    for (id, node) in &update.nodes {
        if node.is_modal() {
            let mut parent = parents.get(id);
            while let Some(id) = parent {
                modal_ancestors.insert(*id);
                parent = parents.get(id);
            }
        }
    }
    let Some(modal) = update
        .nodes
        .iter()
        .rev()
        .find(|(id, node)| node.is_modal() && !modal_ancestors.contains(id))
        .map(|(id, _)| *id)
    else {
        return (update, None);
    };
    let mut content = FxHashSet::default();
    let mut pending = vec![modal];
    while let Some(id) = pending.pop() {
        if content.insert(id)
            && let Some(node) = nodes.get(&id)
        {
            pending.extend(node.children().iter().copied());
        }
    }
    let mut retained = content.clone();
    let mut name_sources = FxHashSet::default();
    // Resolve names after forward/owner references have been finalized. Retain
    // text descendants of external name sources, never their control branches.
    let mut names = content.iter().copied().collect::<Vec<_>>();
    let mut visited = FxHashSet::default();
    while let Some(id) = names.pop() {
        if !visited.insert(id) {
            continue;
        }
        let Some(node) = nodes.get(&id) else {
            continue;
        };
        for target in node.labelled_by().iter().chain(node.described_by()) {
            if nodes.contains_key(target) {
                retained.insert(*target);
                name_sources.insert(*target);
                names.push(*target);
            }
        }
        if !content.contains(&id) {
            for child in node.children() {
                if nodes.get(child).is_some_and(|node| {
                    matches!(
                        node.role(),
                        accesskit::Role::Label
                            | accesskit::Role::TextRun
                            | accesskit::Role::Paragraph
                            | accesskit::Role::GenericContainer
                    )
                }) {
                    retained.insert(*child);
                    name_sources.insert(*child);
                    names.push(*child);
                }
            }
        }
    }
    for id in retained.clone() {
        let mut parent = parents.get(&id);
        while let Some(id) = parent {
            retained.insert(*id);
            parent = parents.get(id);
        }
    }
    retained.insert(ROOT_NODE_ID);
    drop(nodes);
    update.nodes.retain(|(id, _)| retained.contains(id));
    let retained_refs = |ids: &[NodeId]| {
        ids.iter()
            .copied()
            .filter(|id| retained.contains(id))
            .collect::<Vec<_>>()
    };
    for (id, node) in &mut update.nodes {
        if !content.contains(id) && *id != ROOT_NODE_ID {
            // External name sources carry text, never background control
            // semantics. Other ancestors are structural paths only.
            let mut support = accesskit::Node::new(accesskit::Role::GenericContainer);
            support.set_children(retained_refs(node.children()));
            if name_sources.contains(id) {
                // AccessKit consumes a referenced Label's value, but other
                // roles' labels. Preserve that text on the static container.
                let label = if node.role() == accesskit::Role::Label {
                    node.value()
                } else {
                    node.label()
                };
                if let Some(label) = label {
                    support.set_label(label);
                }
                if matches!(
                    node.role(),
                    accesskit::Role::Label | accesskit::Role::TextRun
                ) && let Some(value) = node.value()
                {
                    support.set_value(value);
                }
                if let Some(description) = node.description() {
                    support.set_description(description);
                }
                support.set_labelled_by(retained_refs(node.labelled_by()));
                support.set_described_by(retained_refs(node.described_by()));
            }
            *node = support;
        }
        node.set_children(retained_refs(node.children()));
        node.set_labelled_by(retained_refs(node.labelled_by()));
        node.set_described_by(retained_refs(node.described_by()));
        node.set_controls(retained_refs(node.controls()));
        node.set_details(retained_refs(node.details()));
        node.set_flow_to(retained_refs(node.flow_to()));
        node.set_owns(retained_refs(node.owns()));
        node.set_radio_group(retained_refs(node.radio_group()));
        macro_rules! trim_reference {
            ($get:ident, $clear:ident) => {
                if node.$get().is_some_and(|id| !retained.contains(&id)) {
                    node.$clear();
                }
            };
        }
        trim_reference!(active_descendant, clear_active_descendant);
        trim_reference!(error_message, clear_error_message);
        trim_reference!(in_page_link_target, clear_in_page_link_target);
        trim_reference!(member_of, clear_member_of);
        trim_reference!(next_on_line, clear_next_on_line);
        trim_reference!(previous_on_line, clear_previous_on_line);
        trim_reference!(popup_for, clear_popup_for);
        if !content.contains(id) {
            node.clear_modal();
            node.clear_actions();
            node.clear_child_actions();
        }
    }
    if !content.contains(&update.focus) {
        update.focus = modal;
    }
    (update, Some(content))
}

/// Builder API for synthetic children. See the docs for
/// [`Element::a11y_synthetic_children`].
pub struct A11ySubtreeBuilder<'a> {
    parent_id: NodeId,
    nodes: &'a mut A11yNodeBuilder,
    /// Provenance of the real element whose `a11y_synthetic_children` is
    /// running.
    #[cfg(debug_assertions)]
    creator: debug::NodeCreator,
}

impl<'a> A11ySubtreeBuilder<'a> {
    pub(crate) fn new(parent_id: NodeId, nodes: &'a mut A11yNodeBuilder) -> Self {
        Self {
            parent_id,
            nodes,
            #[cfg(debug_assertions)]
            creator: debug::NodeCreator::default(),
        }
    }

    #[cfg(debug_assertions)]
    pub(crate) fn with_creator(mut self, creator: debug::NodeCreator) -> Self {
        self.creator = creator;
        self
    }

    /// Derive a [`NodeId`] for a synthetic child.
    ///
    /// The generated ID is based on the hash of `key`, as well as the parent's
    /// ID. This means that `key`s must be unique within the same
    /// [`Element::a11y_synthetic_children`] call, but may be duplicated across
    /// different calls.
    pub fn synthetic_node_id(&self, key: impl Hash) -> NodeId {
        let mut hasher = std::hash::DefaultHasher::default();
        self.parent_id.0.hash(&mut hasher);
        key.hash(&mut hasher);
        NodeId(hasher.finish())
    }

    /// Append a synthetic leaf node as a child of this element's node.
    ///
    /// Returns `false` if a node with this id is already present in the tree,
    /// in which case the node is discarded.
    pub fn push_child(&mut self, id: NodeId, node: accesskit::Node) -> bool {
        let pushed = self.nodes.push_leaf(id, node);
        #[cfg(debug_assertions)]
        if pushed {
            self.nodes.record_node_info(
                id,
                debug::NodeDebugInfo {
                    synthetic: true,
                    view: self.creator.view,
                    element_id: self.creator.element_id.clone(),
                    source_location: self.creator.source_location,
                },
            );
        }
        pushed
    }

    /// A mutable reference to the parent node.
    pub fn parent_node(&mut self) -> &mut accesskit::Node {
        self.nodes
            .current_node_mut()
            .expect("A11ySubtreeBuilder exists only while its element's node is on the stack")
    }
}

#[derive(Clone, Default)]
pub(crate) struct A11yParentPath(SmallVec<[NodeId; 16]>);
impl A11yParentPath {
    pub(crate) fn rebased(&self, parent: &Self, cached_nodes: &FxHashSet<NodeId>) -> Self {
        let mut path = parent.0.clone();
        if let Some(start) = self.0.iter().position(|id| cached_nodes.contains(id)) {
            path.extend_from_slice(&self.0[start..]);
        }
        Self(path)
    }
}

enum NodeUndo {
    Registered(NodeId),
    Children(NodeId, usize),
    Changed(NodeId, accesskit::Node),
    #[cfg(debug_assertions)]
    DebugInfo(NodeId, Option<debug::NodeDebugInfo>),
}
struct NodeCheckpoint {
    all_nodes_len: usize,
    ids_stack: SmallVec<[NodeId; 16]>,
    deferred_parent: A11yParentPath,
    undo_index: usize,
    focus: Option<NodeId>,
    active_descendant: Option<NodeId>,
}
pub(crate) struct A11yNodeBuilder {
    transaction_depth: usize,
    checkpoint_depths: SmallVec<[usize; 4]>,
    undo: Vec<NodeUndo>,
    ids_stack: SmallVec<[NodeId; 16]>,
    deferred_parent: A11yParentPath,
    nodes_stack: SmallVec<[accesskit::Node; 16]>,
    /// This is the exact type required by accesskit, so we can't just make it a
    /// `HashMap<NodeId, Node>` to remove the need for `seen_ids`
    all_nodes: Vec<(NodeId, accesskit::Node)>,
    seen_ids: FxHashSet<NodeId>,
    /// The node that GPUI considers focused. Note that this may be different to
    /// what is reported to accesskit - see [`Self::active_descendant`]
    focus: Option<NodeId>,
    /// If a node calls `.aria_active_descendant()`, AND an ancestor is focused,
    /// override it as the focused node. This supports the "active descendant"
    /// pattern, which allows a focused container to act as if a descendant is
    /// focused.
    active_descendant: Option<NodeId>,
    #[cfg(debug_assertions)]
    node_info: FxHashMap<NodeId, debug::NodeDebugInfo>,
}

impl A11yNodeBuilder {
    fn new() -> Self {
        Self {
            ids_stack: SmallVec::new(),
            transaction_depth: 0,
            checkpoint_depths: SmallVec::new(),
            undo: Vec::new(),
            deferred_parent: A11yParentPath::default(),
            nodes_stack: SmallVec::new(),
            all_nodes: Vec::new(),
            seen_ids: FxHashSet::default(),
            focus: None,
            active_descendant: None,
            #[cfg(debug_assertions)]
            node_info: FxHashMap::default(),
        }
    }

    fn checkpoint(&mut self) -> NodeCheckpoint {
        self.transaction_depth += 1;
        self.checkpoint_depths.push(self.nodes_stack.len());
        NodeCheckpoint {
            all_nodes_len: self.all_nodes.len(),
            ids_stack: self.ids_stack.clone(),
            deferred_parent: self.deferred_parent.clone(),
            undo_index: self.undo.len(),
            focus: self.focus,
            active_descendant: self.active_descendant,
        }
    }
    fn commit(&mut self, checkpoint: NodeCheckpoint) {
        assert_eq!(
            self.checkpoint_depths.pop(),
            Some(checkpoint.ids_stack.len()),
            "AX transactions must commit in nested order"
        );
        self.transaction_depth -= 1;
        if self.transaction_depth == 0 {
            self.undo.clear();
        }
    }
    fn node_mut(&mut self, id: NodeId) -> &mut accesskit::Node {
        if let Some(index) = self.ids_stack.iter().position(|current| *current == id) {
            return &mut self.nodes_stack[index];
        }
        &mut self
            .all_nodes
            .iter_mut()
            .find(|(current, _)| *current == id)
            .expect("AX undo target remains in the current frame")
            .1
    }
    fn rollback(&mut self, checkpoint: NodeCheckpoint) {
        while self.undo.len() > checkpoint.undo_index {
            match self.undo.pop().expect("AX node undo entry") {
                NodeUndo::Registered(id) => {
                    self.seen_ids.remove(&id);
                }
                NodeUndo::Children(id, count) => {
                    let node = self.node_mut(id);
                    let children = node.children()[..count].to_vec();
                    node.set_children(children);
                }
                NodeUndo::Changed(id, previous) => {
                    *self.node_mut(id) = previous;
                }
                #[cfg(debug_assertions)]
                NodeUndo::DebugInfo(id, previous) => match previous {
                    Some(info) => {
                        self.node_info.insert(id, info);
                    }
                    None => {
                        self.node_info.remove(&id);
                    }
                },
            }
        }
        self.all_nodes.truncate(checkpoint.all_nodes_len);
        assert!(
            self.nodes_stack.len() >= checkpoint.ids_stack.len(),
            "prepaint transaction must not pop an enclosing AX node"
        );
        self.nodes_stack.truncate(checkpoint.ids_stack.len());
        assert_eq!(
            self.checkpoint_depths.pop(),
            Some(checkpoint.ids_stack.len()),
            "AX transactions must roll back in nested order"
        );
        self.ids_stack = checkpoint.ids_stack;
        self.deferred_parent = checkpoint.deferred_parent;
        self.focus = checkpoint.focus;
        self.active_descendant = checkpoint.active_descendant;
        self.transaction_depth -= 1;
        if self.transaction_depth == 0 {
            self.undo.clear();
        }
    }
    /// Records provenance for a node already pushed this frame. Debug builds only.
    #[cfg(debug_assertions)]
    pub(crate) fn record_node_info(&mut self, id: NodeId, info: debug::NodeDebugInfo) {
        let previous = self.node_info.insert(id, info);
        if self.transaction_depth > 0 {
            self.undo.push(NodeUndo::DebugInfo(id, previous));
        }
    }

    #[must_use]
    fn can_push(&mut self, id: NodeId) -> bool {
        debug_assert!(!self.ids_stack.is_empty(), "node pushed before push_root");

        if !self.seen_ids.insert(id) {
            debug_assert!(
                false,
                "Duplicate a11y node id: {id:?}. In a release build, this node would be silently discarded from the a11y tree."
            );
            return false;
        }

        if self.transaction_depth > 0 {
            self.undo.push(NodeUndo::Registered(id));
        }
        true
    }

    fn parent_path(&self) -> A11yParentPath {
        if self.deferred_parent.0.is_empty() {
            return A11yParentPath(self.ids_stack.clone());
        }
        let mut path = self.deferred_parent.0.clone();
        path.extend_from_slice(&self.ids_stack[1..]);
        A11yParentPath(path)
    }

    fn attach_child(&mut self, child: NodeId) {
        let parent = if self.ids_stack.len() == 1 && !self.deferred_parent.0.is_empty() {
            *self
                .deferred_parent
                .0
                .last()
                .expect("deferred AX parent path is nonempty")
        } else {
            *self
                .ids_stack
                .last()
                .expect("AX child requires a current parent")
        };
        assert_ne!(parent, child, "AX node cannot be its own child: {child:?}");
        let node = if let Some(index) = self.ids_stack.iter().position(|id| *id == parent) {
            &mut self.nodes_stack[index]
        } else {
            &mut self.all_nodes.iter_mut().find(|(id, _)| *id == parent)
                .unwrap_or_else(|| panic!("deferred AX parent {parent:?} is absent in the current frame while attaching {child:?}")).1
        };
        // Cached parents already retain their deferred edge. The node itself must
        // still pass can_push, so replay never permits duplicate live nodes.
        if !node.children().contains(&child) {
            if self.transaction_depth > 0 {
                self.undo
                    .push(NodeUndo::Children(parent, node.children().len()));
            }
            node.push_child(child);
        }
    }

    /// Push a new node onto the stack. It becomes a child of the current
    /// top-of-stack node.
    ///
    /// Returns `true` if the node was successfully pushed.
    pub(crate) fn push(&mut self, id: NodeId, node: accesskit::Node) -> bool {
        if !self.can_push(id) {
            return false;
        }

        self.attach_child(id);
        self.ids_stack.push(id);
        self.nodes_stack.push(node);
        true
    }

    /// Add a leaf node as a child of the current top-of-stack node, without
    /// pushing it onto the stack. Semantically equivalent to a [`Self::push`]
    /// followed by a [`Self::pop`].
    ///
    /// Returns `true` if the node was successfully pushed.
    pub(crate) fn push_leaf(&mut self, id: NodeId, node: accesskit::Node) -> bool {
        if !self.can_push(id) {
            return false;
        }

        self.attach_child(id);
        self.all_nodes.push((id, node));
        true
    }

    pub(crate) fn current_node_mut(&mut self) -> Option<&mut accesskit::Node> {
        if self
            .checkpoint_depths
            .last()
            .is_some_and(|depth| self.nodes_stack.len() <= *depth)
        {
            if let (Some(id), Some(node)) = (self.ids_stack.last(), self.nodes_stack.last()) {
                self.undo.push(NodeUndo::Changed(*id, node.clone()));
            }
        }
        self.nodes_stack.last_mut()
    }

    /// Pop the current node off the stack and finalize it into the all_nodes
    /// list.
    pub(crate) fn pop(&mut self) {
        debug_assert!(self.ids_stack.len() > 1, "pop would remove the root node");

        if let (Some(id), Some(node)) = (self.ids_stack.pop(), self.nodes_stack.pop()) {
            self.all_nodes.push((id, node));
        }
    }

    /// Push the root node to start a new frame.
    fn begin_frame(&mut self, window_title: Option<&SharedString>) {
        self.all_nodes.clear();
        self.ids_stack.clear();
        self.deferred_parent.0.clear();
        self.nodes_stack.clear();
        self.seen_ids.clear();
        #[cfg(debug_assertions)]
        self.node_info.clear();
        let mut root_node = accesskit::Node::new(accesskit::Role::Window);
        if let Some(title) = window_title {
            root_node.set_label(title.to_string());
        }

        self.ids_stack.push(ROOT_NODE_ID);
        self.nodes_stack.push(root_node);
        self.focus = None;
        self.active_descendant = None;
    }

    /// Returns whether a node with the given ID has been pushed in this frame.
    pub(crate) fn has_node(&self, id: NodeId) -> bool {
        id == ROOT_NODE_ID || self.seen_ids.contains(&id)
    }

    /// Returns whether `id` is the node currently reported as focused.
    pub(crate) fn node_is_focused(&self, id: NodeId) -> bool {
        self.focus == Some(id)
    }

    pub(crate) fn focus_is_ancestor_of_current(&self) -> bool {
        let Some(focus) = self.focus else {
            return false;
        };

        // The current node is on top of the stack; everything below it is an
        // ancestor.
        let ancestor_count = self.ids_stack.len().saturating_sub(1);
        self.ids_stack[..ancestor_count].contains(&focus) || self.deferred_parent.0.contains(&focus)
    }

    pub(crate) fn set_active_descendant(&mut self, id: NodeId) {
        if self
            .active_descendant
            .is_some_and(|existing| existing != id)
        {
            if cfg!(debug_assertions) {
                panic!("active descendant claimed by multiple nodes in one frame");
            } else {
                log::warn!(
                    "a11y: multiple nodes claimed the active descendant this frame; \
                     using last-wins ({id:?})"
                );
            }
        }
        self.active_descendant = Some(id);
    }

    pub(crate) fn set_focus(&mut self, id: NodeId) {
        if self.focus.is_some() {
            if cfg!(debug_assertions) {
                panic!("set_focus called more than once in a single frame");
            } else {
                log::warn!(
                    "a11y: set_focus called more than once in a single frame; \
                     using last-wins ({id:?})"
                );
            }
        }
        self.focus = Some(id);
    }

    fn finalize(&mut self) -> TreeUpdate {
        // Stack should contain only the root node
        debug_assert_eq!(self.ids_stack.len(), 1);
        debug_assert_eq!(self.ids_stack[0], ROOT_NODE_ID);

        if self.ids_stack.len() != 1 {
            log::error!(
                "a11y: Stack imbalance at end of frame: expected 1 (root), got {}. \
                 Some elements may have pushed without popping.",
                self.ids_stack.len()
            );
        }

        // Pop remaining nodes (should just be the root).
        while !self.ids_stack.is_empty() {
            if let (Some(id), Some(node)) = (self.ids_stack.pop(), self.nodes_stack.pop()) {
                self.all_nodes.push((id, node));
            }
        }

        let focus = match self.active_descendant {
            Some(id) if self.has_node(id) => id,
            Some(id) => {
                if cfg!(debug_assertions) {
                    panic!("active_descendant set to {id:?}, which is not in the tree");
                } else {
                    log::warn!("active_descendant set to {id:?}, which is not in the tree");
                    self.focus.unwrap_or(ROOT_NODE_ID)
                }
            }

            _ => self.focus.unwrap_or(ROOT_NODE_ID),
        };

        let nodes = std::mem::take(&mut self.all_nodes);
        let update = TreeUpdate {
            nodes,
            tree: Some(accesskit::Tree::new(ROOT_NODE_ID)),
            tree_id: accesskit::TreeId::ROOT,
            focus,
        };

        Self::repair_tree_update(update)
    }

    /// Accesskit panics on invalid [`TreeUpdate`]s. This function defensively
    /// checks invariants that accesskit panics on, and tries to fix them.
    fn repair_tree_update(mut update: TreeUpdate) -> TreeUpdate {
        let node_ids: FxHashSet<NodeId> = update.nodes.iter().map(|(id, _)| *id).collect();

        // Focus must point to a node in the tree.
        if !node_ids.contains(&update.focus) {
            log::error!(
                "a11y: Focused node {:?} is not in the tree ({} nodes). \
                 Falling back to root. This is a bug in the a11y tree builder.",
                update.focus,
                update.nodes.len()
            );
            update.focus = ROOT_NODE_ID;
        }

        // Every child reference must point to a node in the update.
        for (id, node) in &mut update.nodes {
            let has_invalid_child = node
                .children()
                .iter()
                .any(|child_id| !node_ids.contains(child_id));
            if has_invalid_child {
                let children = node.children();
                let invalid_count = children
                    .iter()
                    .filter(|child_id| !node_ids.contains(child_id))
                    .count();
                log::error!(
                    "a11y: Node {:?} references {} children not present in the tree. \
                     Stripping invalid child references.",
                    id,
                    invalid_count
                );
                let valid: Vec<NodeId> = children
                    .iter()
                    .copied()
                    .filter(|child_id| node_ids.contains(child_id))
                    .collect();
                node.set_children(valid);
            }
        }

        update
    }
}

#[cfg(test)]
mod tests {
    // Import specific items rather than glob-importing `super`, which would pull
    // in gpui's own `test` attribute macro and shadow the standard one.
    use super::{A11y, A11yNodeBuilder, A11yParentPath, ROOT_NODE_ID};
    use crate::{AppContext as _, FocusId, TestAppContext};
    use accesskit::{NodeId, Role};
    use std::sync::{Arc, atomic::AtomicBool};

    fn test_node() -> accesskit::Node {
        accesskit::Node::new(Role::GenericContainer)
    }

    fn new_builder() -> A11yNodeBuilder {
        let mut builder = A11yNodeBuilder::new();
        builder.begin_frame(None);
        builder
    }

    fn new_a11y() -> A11y {
        let mut a11y = A11y::new(Arc::new(AtomicBool::new(true)), false, None);
        a11y.sync_active_flag();
        a11y.begin_frame();
        a11y
    }

    fn push_query_owner(a11y: &mut A11y) {
        let mut input = accesskit::Node::new(Role::ComboBox);
        input.set_author_id("query");
        a11y.nodes.push(NodeId(1), input);
        a11y.nodes.pop();
        a11y.set_focusable(NodeId(1), FocusId::default());
        a11y.set_controls(NodeId(1), vec!["choices".into()]);
    }
    fn push_query_choices(a11y: &mut A11y) {
        let mut list = accesskit::Node::new(Role::ListBox);
        list.set_author_id("choices");
        a11y.nodes.push(NodeId(2), list);
        a11y.nodes
            .push(NodeId(3), accesskit::Node::new(Role::ListBoxOption));
        a11y.nodes.pop();
        a11y.nodes
            .push(NodeId(4), accesskit::Node::new(Role::ListBoxOption));
        a11y.nodes.pop();
        a11y.nodes.pop();
    }
    #[test]
    fn explicit_active_owner_resolves_controlled_sibling_after_late_input_registration() {
        let mut a11y = new_a11y();
        push_query_choices(&mut a11y);
        a11y.set_active_descendant_for(NodeId(3), "query".into());
        push_query_owner(&mut a11y);
        a11y.set_focus(NodeId(1));
        let update = a11y.end_frame(Default::default());
        assert_eq!(update.focus, NodeId(3));
        assert_eq!(a11y.nodes.focus, Some(NodeId(1)));
    }
    #[test]
    fn explicit_active_owner_ignores_missing_unfocused_and_uncontrolled_owners() {
        let mut missing = new_a11y();
        push_query_choices(&mut missing);
        missing.set_active_descendant_for(NodeId(3), "query".into());
        assert_ne!(missing.end_frame(Default::default()).focus, NodeId(3));

        let mut other_window = new_a11y();
        push_query_owner(&mut other_window);
        push_query_choices(&mut other_window);
        other_window.set_focus(NodeId(1));
        assert_eq!(other_window.end_frame(Default::default()).focus, NodeId(1));

        let mut unfocused = new_a11y();
        push_query_owner(&mut unfocused);
        push_query_choices(&mut unfocused);
        unfocused
            .nodes
            .push(NodeId(9), accesskit::Node::new(Role::Button));
        unfocused.nodes.pop();
        unfocused.set_focusable(NodeId(9), FocusId::default());
        unfocused.set_focus(NodeId(9));
        unfocused.set_active_descendant_for(NodeId(3), "query".into());
        assert_eq!(unfocused.end_frame(Default::default()).focus, NodeId(9));

        let mut uncontrolled = new_a11y();
        push_query_owner(&mut uncontrolled);
        push_query_choices(&mut uncontrolled);
        uncontrolled.set_controls(NodeId(1), vec!["another-list".into()]);
        uncontrolled.set_focus(NodeId(1));
        uncontrolled.set_active_descendant_for(NodeId(3), "query".into());
        assert_eq!(uncontrolled.end_frame(Default::default()).focus, NodeId(1));
    }
    #[test]
    #[should_panic(expected = "multiple active items registered for focused accessibility owner")]
    fn explicit_active_owner_rejects_two_candidates_in_one_frame() {
        let mut a11y = new_a11y();
        push_query_owner(&mut a11y);
        push_query_choices(&mut a11y);
        a11y.set_focus(NodeId(1));
        a11y.set_active_descendant_for(NodeId(3), "query".into());
        a11y.set_active_descendant_for(NodeId(4), "query".into());
        a11y.end_frame(Default::default());
    }
    #[test]
    fn explicit_active_owner_revalidates_cached_choices_after_owner_release() {
        let mut a11y = new_a11y();
        push_query_owner(&mut a11y);
        a11y.set_focus(NodeId(1));
        let start = a11y.prepaint_index();
        push_query_choices(&mut a11y);
        let end = a11y.prepaint_index();
        a11y.set_active_descendant_for(NodeId(3), "query".into());
        assert_eq!(a11y.end_frame(Default::default()).focus, NodeId(3));

        a11y.begin_frame();
        push_query_owner(&mut a11y);
        a11y.set_focus(NodeId(1));
        a11y.reuse_prepaint(start..end, Some(FocusId::default()));
        assert_eq!(a11y.end_frame(Default::default()).focus, NodeId(3));

        a11y.begin_frame();
        a11y.nodes
            .push(NodeId(9), accesskit::Node::new(Role::Button));
        a11y.nodes.pop();
        a11y.set_focusable(NodeId(9), FocusId::default());
        a11y.set_focus(NodeId(9));
        a11y.reuse_prepaint(start..end, Some(FocusId::default()));
        let update = a11y.end_frame(Default::default());
        assert_eq!(update.focus, NodeId(9));
        assert!(a11y.nodes.active_descendant.is_none());
    }
    #[test]
    fn explicit_active_owner_resolves_deferred_item_in_controlled_list() {
        let mut a11y = new_a11y();
        push_query_owner(&mut a11y);
        a11y.set_focus(NodeId(1));
        let mut list = accesskit::Node::new(Role::ListBox);
        list.set_author_id("choices");
        a11y.nodes.push(NodeId(2), list);
        let path = a11y.parent_path();
        a11y.nodes.pop();
        let previous = a11y.replace_parent_path(path);
        a11y.nodes
            .push(NodeId(3), accesskit::Node::new(Role::ListBoxOption));
        a11y.nodes.pop();
        a11y.replace_parent_path(previous);
        a11y.set_active_descendant_for(NodeId(3), "query".into());
        let update = a11y.end_frame(Default::default());
        assert_eq!(update.focus, NodeId(3));
        assert!(
            update
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(2))
                .unwrap()
                .1
                .children()
                .contains(&NodeId(3))
        );
    }

    #[test]
    fn modal_projection_keeps_inner_content_and_name_sources_without_background_branches() {
        let mut a11y = new_a11y();
        a11y.nodes
            .push(NodeId(1), accesskit::Node::new(Role::Button));
        a11y.nodes.pop();
        let mut title = accesskit::Node::new(Role::Label);
        title.set_value("External title");
        title.set_controls(vec![NodeId(1)]);
        a11y.nodes.push(NodeId(90), title);
        a11y.nodes
            .push(NodeId(91), accesskit::Node::new(Role::Button));
        a11y.nodes.pop();
        a11y.nodes.pop();
        let mut external_button = accesskit::Node::new(Role::Button);
        external_button.set_label("External button description");
        external_button.set_toggled(accesskit::Toggled::True);
        external_button.add_action(accesskit::Action::Click);
        external_button.set_controls(vec![NodeId(1)]);
        a11y.nodes.push(NodeId(95), external_button);
        a11y.nodes.pop();
        let mut outer = accesskit::Node::new(Role::Dialog);
        outer.set_modal();
        a11y.nodes.push(NodeId(10), outer);
        a11y.nodes
            .push(NodeId(11), accesskit::Node::new(Role::Button));
        a11y.nodes.pop();
        let mut inner = accesskit::Node::new(Role::AlertDialog);
        inner.set_modal();
        inner.set_labelled_by(vec![NodeId(90), NodeId(95)]);
        inner.set_described_by(vec![NodeId(95)]);
        inner.set_controls(vec![NodeId(1)]);
        a11y.nodes.push(NodeId(20), inner);
        a11y.nodes
            .push(NodeId(21), accesskit::Node::new(Role::TextInput));
        a11y.nodes.pop();
        a11y.nodes
            .push(NodeId(22), accesskit::Node::new(Role::Button));
        a11y.nodes.pop();
        a11y.nodes.pop();
        a11y.nodes.pop();
        let update = a11y.end_frame(Default::default());
        let ids: std::collections::BTreeSet<_> = update.nodes.iter().map(|(id, _)| id.0).collect();
        assert_eq!(ids, [0, 10, 20, 21, 22, 90, 95].into_iter().collect());
        let node = |id| {
            &update
                .nodes
                .iter()
                .find(|(actual, _)| *actual == NodeId(id))
                .unwrap()
                .1
        };
        assert_eq!(node(20).labelled_by(), &[NodeId(90), NodeId(95)]);
        assert_eq!(node(90).label(), Some("External title"));
        assert_eq!(node(90).value(), Some("External title"));
        assert_eq!(node(20).described_by(), &[NodeId(95)]);
        assert_eq!(node(95).role(), Role::GenericContainer);
        assert_eq!(node(95).label(), Some("External button description"));
        assert_eq!(node(95).toggled(), None);
        assert!(!node(95).supports_action(accesskit::Action::Click));
        assert!(node(95).controls().is_empty());
        assert_eq!(node(10).role(), Role::GenericContainer);
        assert!(node(20).controls().is_empty());
        assert!(node(90).controls().is_empty());
        assert!(
            node(90).children().is_empty(),
            "a name source must not expose an unrelated interactive child"
        );
        assert_eq!(node(10).children(), &[NodeId(20)]);
        assert_eq!(update.focus, NodeId(20));
    }

    #[test]
    fn modal_projection_preserves_raw_cached_ranges_close_restore_and_window_isolation() {
        let mut a11y = new_a11y();
        let start = a11y.prepaint_index();
        a11y.nodes
            .push(NodeId(1), accesskit::Node::new(Role::Button));
        a11y.nodes.pop();
        let background_end = a11y.prepaint_index();
        let mut modal = accesskit::Node::new(Role::Dialog);
        modal.set_modal();
        a11y.nodes.push(NodeId(10), modal);
        let mut list = accesskit::Node::new(Role::ListBox);
        list.set_label("Nested nonmodal choice");
        a11y.nodes.push(NodeId(11), list);
        a11y.nodes.pop();
        a11y.nodes.pop();
        let end = a11y.prepaint_index();
        let first = a11y.end_frame(Default::default());
        assert!(!first.nodes.iter().any(|(id, _)| *id == NodeId(1)));
        assert!(first.nodes.iter().any(|(id, _)| *id == NodeId(11)));
        assert!(
            a11y.cached.nodes[start..end]
                .iter()
                .any(|(id, _)| *id == NodeId(1)),
            "projection must leave raw cache journal unchanged"
        );
        a11y.begin_frame();
        a11y.reuse_prepaint(start..end, None);
        let cached = a11y.end_frame(Default::default());
        assert!(!cached.nodes.iter().any(|(id, _)| *id == NodeId(1)));
        assert!(cached.nodes.iter().any(|(id, _)| *id == NodeId(11)));
        a11y.begin_frame();
        a11y.reuse_prepaint(start..background_end, None);
        let closed = a11y.end_frame(Default::default());
        assert!(closed.nodes.iter().any(|(id, _)| *id == NodeId(1)));
        assert!(!closed.nodes.iter().any(|(id, _)| *id == NodeId(10)));
        let mut other = new_a11y();
        other
            .nodes
            .push(NodeId(1), accesskit::Node::new(Role::Button));
        other.nodes.pop();
        assert!(
            other
                .end_frame(Default::default())
                .nodes
                .iter()
                .any(|(id, _)| *id == NodeId(1))
        );
    }

    #[test]
    fn deferred_parent_path_rebases_cached_ancestors_without_changing_journal_slots() {
        let mut builder = new_builder();
        let original = NodeId(1);
        let group = NodeId(2);
        let choice = NodeId(3);
        let replacement = NodeId(4);
        assert!(builder.push(original, test_node()));
        builder.set_focus(original);
        assert!(builder.push(group, test_node()));
        let path = builder.parent_path();
        builder.pop();
        builder.pop();
        let group_index = builder
            .all_nodes
            .iter()
            .position(|(id, _)| *id == group)
            .unwrap();
        let journal_start = builder.all_nodes.len();
        builder.deferred_parent = path.clone();
        assert!(builder.push(choice, test_node()));
        assert!(builder.focus_is_ancestor_of_current());
        builder.set_active_descendant(choice);
        builder.pop();
        assert_eq!(builder.all_nodes[group_index].0, group);
        assert_eq!(builder.all_nodes[journal_start].0, choice);
        let cached_group = builder.all_nodes[group_index].1.clone();

        builder.begin_frame(None);
        assert!(
            builder.deferred_parent.0.is_empty(),
            "parent scope cannot leak into another frame"
        );
        assert!(builder.push(replacement, test_node()));
        builder.set_focus(replacement);
        let current = builder.parent_path();
        assert!(builder.push(group, cached_group));
        builder.pop();
        builder.pop();
        let cached_ids = [group].into_iter().collect();
        builder.deferred_parent = path.rebased(&current, &cached_ids);
        assert_eq!(
            builder.deferred_parent.0.as_slice(),
            &[ROOT_NODE_ID, replacement, group]
        );
        assert!(builder.push(choice, test_node()));
        assert!(builder.focus_is_ancestor_of_current());
        builder.set_active_descendant(choice);
        builder.pop();
        assert_eq!(
            builder
                .all_nodes
                .iter()
                .find(|(id, _)| *id == group)
                .unwrap()
                .1
                .children(),
            &[choice],
            "cached parent edge is attached exactly once"
        );
        assert!(!builder.has_node(original));
        builder.deferred_parent = A11yParentPath::default();
        let update = builder.finalize();
        assert_eq!(update.focus, choice);
        assert_eq!(
            update.nodes.len(),
            4,
            "rebase adds no synthetic or duplicated nodes"
        );
    }

    #[test]
    fn accessibility_enabled_is_independent_of_activation() {
        for force_disabled in [false, true] {
            for active in [false, true] {
                let mut a11y = A11y::new(Arc::new(AtomicBool::new(active)), force_disabled, None);
                a11y.sync_active_flag();

                assert_eq!(a11y.is_enabled(), !force_disabled);
                assert_eq!(a11y.is_active(), !force_disabled && active);
            }
        }
    }

    #[test]
    fn active_descendant_honored_when_container_focused() {
        let mut builder = new_builder();
        let container = NodeId(1);
        let item = NodeId(2);

        assert!(builder.push(container, test_node()));
        builder.set_focus(container);
        assert!(builder.push(item, test_node()));

        // The item is on top of the stack; the focused container is its
        // ancestor, so the claim is honored.
        assert!(builder.focus_is_ancestor_of_current());
        builder.set_active_descendant(item);

        builder.pop(); // item
        builder.pop(); // container
        let update = builder.finalize();
        assert_eq!(update.focus, item);
    }

    #[test]
    fn active_descendant_honored_for_deep_descendant() {
        let mut builder = new_builder();
        let container = NodeId(1);
        let group = NodeId(2);
        let item = NodeId(3);

        assert!(builder.push(container, test_node()));
        builder.set_focus(container);
        assert!(builder.push(group, test_node()));
        assert!(builder.push(item, test_node()));

        // The item is a grandchild of the focused container; depth doesn't
        // matter, the focused ancestor is still on the stack.
        assert!(builder.focus_is_ancestor_of_current());
        builder.set_active_descendant(item);

        builder.pop(); // item
        builder.pop(); // group
        builder.pop(); // container
        let update = builder.finalize();
        assert_eq!(update.focus, item);
    }

    #[test]
    fn active_descendant_ignored_when_focus_in_other_subtree() {
        let mut builder = new_builder();
        let focused_container = NodeId(1);
        let focused_leaf = NodeId(2);
        let other_container = NodeId(3);
        let other_item = NodeId(4);

        // First subtree holds real focus.
        assert!(builder.push(focused_container, test_node()));
        assert!(builder.push(focused_leaf, test_node()));
        builder.set_focus(focused_leaf);
        builder.pop(); // focused_leaf
        builder.pop(); // focused_container

        // Second subtree: its item would claim the active descendant, but the
        // focus is not on any of its ancestors, so the gate rejects it.
        assert!(builder.push(other_container, test_node()));
        assert!(builder.push(other_item, test_node()));
        assert!(!builder.focus_is_ancestor_of_current());
        builder.pop(); // other_item
        builder.pop(); // other_container

        let update = builder.finalize();
        assert_eq!(update.focus, focused_leaf);
    }

    #[test]
    fn active_descendant_ignored_when_nothing_focused() {
        let mut builder = new_builder();
        let container = NodeId(1);
        let item = NodeId(2);

        assert!(builder.push(container, test_node()));
        assert!(builder.push(item, test_node()));

        // Nothing is focused (focus defaults to the root window node), so the
        // gate rejects the claim.
        assert!(!builder.focus_is_ancestor_of_current());
        builder.pop();
        builder.pop();

        let update = builder.finalize();
        assert_eq!(update.focus, ROOT_NODE_ID);
    }

    #[test]
    fn regular_focus_used_when_no_active_descendant() {
        let mut builder = new_builder();
        let focused = NodeId(1);

        assert!(builder.push(focused, test_node()));
        builder.set_focus(focused);
        builder.pop();

        let update = builder.finalize();
        assert_eq!(update.focus, focused);
    }

    #[test]
    fn focus_is_ancestor_excludes_self_and_non_ancestors() {
        let mut builder = new_builder();
        let container = NodeId(1);
        let item = NodeId(2);

        assert!(builder.push(container, test_node()));
        builder.set_focus(container);

        // With the focused container itself on top, it is not its own (strict)
        // ancestor, so the gate is false.
        assert!(!builder.focus_is_ancestor_of_current());

        assert!(builder.push(item, test_node()));
        // Now the focused container is a strict ancestor of the item on top.
        assert!(builder.focus_is_ancestor_of_current());

        builder.pop();
        builder.pop();
    }

    // The double-claim guard panics only in debug builds; in release it falls
    // back to last-wins with a warning.
    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "active descendant claimed by multiple nodes")
    )]
    fn multiple_active_descendant_claims_panic_in_debug() {
        let mut builder = new_builder();
        builder.set_active_descendant(NodeId(1));
        builder.set_active_descendant(NodeId(2));
    }

    // Setting focus twice in one frame means two elements both claimed window
    // focus; that panics in debug and falls back to last-wins in release.
    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "set_focus called more than once")
    )]
    fn setting_focus_twice_panics_in_debug() {
        let mut builder = new_builder();
        builder.set_focus(NodeId(1));
        builder.set_focus(NodeId(2));
    }

    // Focusing a node that was never registered as focusable is a bug: panic in
    // debug, warn in release.
    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "was not registered with set_focusable")
    )]
    fn set_focus_without_set_focusable() {
        let mut a11y = new_a11y();
        let node = NodeId(1);
        assert!(a11y.nodes.push(node, test_node()));
        // set_focusable was never called for `node`.
        a11y.set_focus(node);
    }

    // The focused node cannot also be its own active descendant: panic in
    // debug, warn in release.
    #[test]
    #[cfg_attr(debug_assertions, should_panic(expected = "on the focused node"))]
    fn set_active_descendant_on_focused_node() {
        let mut a11y = new_a11y();
        let node = NodeId(1);
        assert!(a11y.nodes.push(node, test_node()));
        a11y.set_focusable(node, FocusId::default());
        a11y.set_focus(node);
        a11y.set_active_descendant(node);
    }

    // Two sibling children of a focused container both claim the active
    // descendant (both pass the focus gate). The second claim is a bug: panic
    // in debug, last-wins + warn in release.
    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "active descendant claimed by multiple nodes")
    )]
    fn two_siblings_claiming_active_descendant() {
        let mut a11y = new_a11y();
        let container = NodeId(1);
        let first = NodeId(2);
        let second = NodeId(3);

        assert!(a11y.nodes.push(container, test_node()));
        a11y.set_focusable(container, FocusId::default());
        a11y.set_focus(container);

        assert!(a11y.nodes.push(first, test_node()));
        a11y.set_active_descendant(first);
        a11y.nodes.pop(); // first

        assert!(a11y.nodes.push(second, test_node()));
        a11y.set_active_descendant(second);
        a11y.nodes.pop(); // second

        a11y.nodes.pop(); // container
    }

    // Node A is focused; node C (a child of the unfocused node B) claims the
    // active descendant. The final tree must still report A as focused.
    #[test]
    fn active_descendant_in_unfocused_subtree_keeps_real_focus() {
        let mut a11y = new_a11y();
        let a = NodeId(1);
        let b = NodeId(2);
        let c = NodeId(3);

        assert!(a11y.nodes.push(a, test_node()));
        a11y.set_focusable(a, FocusId::default());
        a11y.set_focus(a);
        a11y.nodes.pop(); // a

        assert!(a11y.nodes.push(b, test_node()));
        assert!(a11y.nodes.push(c, test_node()));
        a11y.set_active_descendant(c);
        a11y.nodes.pop(); // c
        a11y.nodes.pop(); // b

        let update = a11y.end_frame(Default::default());
        assert_eq!(update.focus, a);
    }
    #[test]
    fn cached_author_relations_resolve_against_the_current_tree() {
        let mut a11y = new_a11y();
        let start = a11y.prepaint_index();
        a11y.nodes
            .push(NodeId(1), accesskit::Node::new(accesskit::Role::Button));
        a11y.nodes.pop();
        let end = a11y.prepaint_index();
        let mut target = accesskit::Node::new(accesskit::Role::Label);
        target.set_author_id("target");
        a11y.nodes.push(NodeId(2), target);
        a11y.nodes.pop();
        a11y.set_controls(NodeId(1), vec!["target".into()]);
        a11y.set_labelled_by(NodeId(1), vec!["target".into()]);
        a11y.set_described_by(NodeId(1), vec!["target".into()]);
        let update = a11y.end_frame(Default::default());
        let node = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1;
        assert_eq!(node.controls(), &[NodeId(2)]);
        assert_eq!(node.labelled_by(), &[NodeId(2)]);
        assert_eq!(node.described_by(), &[NodeId(2)]);

        // The referer remains cached while its external target is removed.
        a11y.begin_frame();
        a11y.reuse_prepaint(start..end, None);
        let update = a11y.end_frame(Default::default());
        let node = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1;
        assert!(node.controls().is_empty());
        assert!(node.labelled_by().is_empty());
        assert!(node.described_by().is_empty());

        // Reintroducing the same author id binds the retained source to a new node.
        a11y.begin_frame();
        a11y.reuse_prepaint(start..end, None);
        let mut target = accesskit::Node::new(accesskit::Role::Label);
        target.set_author_id("target");
        a11y.nodes.push(NodeId(3), target);
        a11y.nodes.pop();
        let update = a11y.end_frame(Default::default());
        let node = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1;
        assert_eq!(node.controls(), &[NodeId(3)]);
        assert_eq!(node.labelled_by(), &[NodeId(3)]);
        assert_eq!(node.described_by(), &[NodeId(3)]);
    }

    #[test]
    fn cached_current_page_metadata_survives_replay_without_cross_window_state() {
        let mut a11y = new_a11y();
        let mut current = accesskit::Node::new(accesskit::Role::Link);
        current.set_label("Current page");
        current.set_aria_current(accesskit::AriaCurrent::Page);
        current.set_disabled();
        let start = a11y.prepaint_index();
        a11y.nodes.push(NodeId(1), current);
        a11y.nodes.pop();
        let end = a11y.prepaint_index();
        a11y.end_frame(Default::default());
        a11y.begin_frame();
        a11y.reuse_prepaint(start..end, None);
        let update = a11y.end_frame(Default::default());
        let node = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1;
        assert_eq!(node.aria_current(), Some(accesskit::AriaCurrent::Page));
        assert_eq!(node.label(), Some("Current page"));
        assert!(node.is_disabled());
        assert!(!node.supports_action(accesskit::Action::Focus));
        assert!(node.url().is_none());
        a11y.begin_frame();
        a11y.nodes
            .push(NodeId(1), accesskit::Node::new(accesskit::Role::Link));
        a11y.nodes.pop();
        let rebuilt = a11y.end_frame(Default::default());
        assert!(
            rebuilt
                .nodes
                .iter()
                .all(|(_, node)| node.aria_current().is_none())
        );
        let mut other = new_a11y();
        other
            .nodes
            .push(NodeId(1), accesskit::Node::new(accesskit::Role::Link));
        other.nodes.pop();
        let update = other.end_frame(Default::default());
        assert!(
            update
                .nodes
                .iter()
                .all(|(_, node)| node.aria_current().is_none())
        );
    }

    #[test]
    fn cached_subtrees_preserve_parent_edges_focus_and_active_descendant() {
        let mut a11y = new_a11y();
        let focus = FocusId::default();
        let start = a11y.prepaint_index();
        a11y.nodes
            .push(NodeId(1), accesskit::Node::new(accesskit::Role::ListBox));
        a11y.set_focusable(NodeId(1), focus);
        a11y.set_focus(NodeId(1));
        a11y.nodes.push(
            NodeId(2),
            accesskit::Node::new(accesskit::Role::ListBoxOption),
        );
        a11y.set_active_descendant(NodeId(2));
        a11y.nodes.pop();
        a11y.nodes.pop();
        let end = a11y.prepaint_index();
        a11y.end_frame(Default::default());

        a11y.begin_frame();
        a11y.nodes
            .push(NodeId(3), accesskit::Node::new(accesskit::Role::Group));
        a11y.reuse_prepaint(start..end, Some(focus));
        a11y.nodes.pop();
        let update = a11y.end_frame(Default::default());
        let node = |id| {
            &update
                .nodes
                .iter()
                .find(|(actual, _)| *actual == NodeId(id))
                .unwrap()
                .1
        };
        assert_eq!(node(0).children(), &[NodeId(3)]);
        assert_eq!(node(3).children(), &[NodeId(1)]);
        assert_eq!(node(1).children(), &[NodeId(2)]);
        assert!(node(2).children().is_empty());
        assert_eq!(update.focus, NodeId(2));
        assert_eq!(a11y.focus_ids.get(&NodeId(1)), Some(&focus));

        a11y.begin_frame();
        let update = a11y.end_frame(Default::default());
        assert_eq!(update.nodes.len(), 1);
        assert!(a11y.focus_ids.is_empty());
        assert!(a11y.action_listeners.is_empty());
        assert_eq!(update.focus, ROOT_NODE_ID);
    }

    #[test]
    fn descriptions_resolve_forward_and_clear_when_target_is_removed() {
        let mut a11y = new_a11y();
        a11y.nodes
            .push(NodeId(1), accesskit::Node::new(accesskit::Role::Dialog));
        a11y.nodes.pop();
        let mut description = accesskit::Node::new(accesskit::Role::Label);
        description.set_author_id("description");
        description.set_value("Notifications are up to date");
        a11y.nodes.push(NodeId(2), description);
        a11y.nodes.pop();
        a11y.set_described_by(NodeId(1), vec!["description".into(), "hidden".into()]);
        let update = a11y.end_frame(Default::default());
        let dialog = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1;
        assert_eq!(dialog.described_by(), &[NodeId(2)]);
        let debug: serde_json::Value =
            serde_json::from_str(&a11y.debug_tree_json().unwrap()).unwrap();
        let nodes = debug["nodes"].as_object().unwrap();
        let dialog = nodes
            .values()
            .find(|node| node["accesskit_id"] == "1")
            .unwrap();
        assert_eq!(dialog["aria"]["described_by"], serde_json::json!(["2"]));

        a11y.begin_frame();
        a11y.nodes
            .push(NodeId(1), accesskit::Node::new(accesskit::Role::Dialog));
        a11y.nodes.pop();
        a11y.set_described_by(NodeId(1), vec!["description".into()]);
        let update = a11y.end_frame(Default::default());
        let dialog = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1;
        assert!(dialog.described_by().is_empty());
    }

    #[test]
    fn author_relations_resolve_forward_and_drop_hidden_targets() {
        let mut a11y = new_a11y();
        let mut trigger = accesskit::Node::new(accesskit::Role::Button);
        trigger.set_author_id("trigger");
        a11y.nodes.push(NodeId(1), trigger);
        a11y.nodes.pop();
        let mut panel = accesskit::Node::new(accesskit::Role::Group);
        panel.set_author_id("panel");
        a11y.nodes.push(NodeId(2), panel);
        a11y.nodes.pop();
        a11y.set_controls(NodeId(1), vec!["panel".into(), "hidden".into()]);
        a11y.set_labelled_by(NodeId(2), vec!["trigger".into()]);
        let update = a11y.end_frame(Default::default());
        let trigger = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1;
        let panel = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(2))
            .unwrap()
            .1;
        assert_eq!(trigger.controls(), &[NodeId(2)]);
        assert_eq!(panel.labelled_by(), &[NodeId(1)]);
        let debug: serde_json::Value =
            serde_json::from_str(&a11y.debug_tree_json().unwrap()).unwrap();
        let nodes = debug["nodes"].as_object().unwrap();
        let trigger = nodes
            .values()
            .find(|node| node["accesskit_id"] == "1")
            .unwrap();
        let panel = nodes
            .values()
            .find(|node| node["accesskit_id"] == "2")
            .unwrap();
        assert_eq!(trigger["aria"]["controls"], serde_json::json!(["2"]));
        assert_eq!(panel["aria"]["labelled_by"], serde_json::json!(["1"]));
    }
    fn push_authored_node(a11y: &mut A11y, id: u64, role: Role, author: &str) {
        let mut node = accesskit::Node::new(role);
        node.set_author_id(author);
        a11y.nodes.push(NodeId(id), node);
        a11y.nodes.pop();
    }

    #[gpui::test]
    fn retained_owner_preserves_order_without_live_nodes_and_reconciles_reopening(
        cx: &mut TestAppContext,
    ) {
        let lifetime = cx.update(|cx| cx.new(|_| ()));
        let mut a11y = new_a11y();
        a11y.retain_owner("owner".into(), lifetime.downgrade().into());
        push_authored_node(&mut a11y, 1, Role::Dialog, "owner");
        push_authored_node(&mut a11y, 2, Role::Heading, "old-title");
        a11y.register_name("owner".into(), "old-title".into(), true);
        a11y.end_frame(Default::default());
        let original = a11y.registration_order.clone();

        for _ in 0..2 {
            a11y.begin_frame();
            let closed = a11y.end_frame(Default::default());
            assert_eq!(a11y.registration_order, original);
            assert!(closed.nodes.iter().all(|(_, node)| {
                node.author_id() != Some("owner") && node.author_id() != Some("old-title")
            }));
            assert!(a11y.focus_ids.is_empty());
            assert!(a11y.action_listeners.is_empty());
        }

        a11y.begin_frame();
        push_authored_node(&mut a11y, 1, Role::Dialog, "owner");
        let nodes_start = a11y.prepaint_index();
        let relations_start = a11y.owned_relation_index();
        push_authored_node(&mut a11y, 3, Role::Heading, "new-title");
        a11y.register_name("owner".into(), "new-title".into(), true);
        // An older deferred declaration can arrive after a newly mounted title.
        push_authored_node(&mut a11y, 4, Role::Heading, "old-title");
        a11y.register_name("owner".into(), "old-title".into(), true);
        let nodes = nodes_start..a11y.prepaint_index();
        let relations = relations_start..a11y.owned_relation_index();
        let reopened = a11y.end_frame(Default::default());
        assert_eq!(
            reopened
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by(),
            &[NodeId(3)]
        );

        a11y.begin_frame();
        push_authored_node(&mut a11y, 1, Role::Dialog, "owner");
        a11y.reuse_prepaint(nodes, None);
        a11y.reuse_owned_relations(relations);
        let cached = a11y.end_frame(Default::default());
        assert_eq!(
            cached
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by(),
            &[NodeId(3)]
        );

        a11y.begin_frame();
        push_authored_node(&mut a11y, 1, Role::Dialog, "owner");
        push_authored_node(&mut a11y, 5, Role::Heading, "old-title");
        a11y.register_name("owner".into(), "old-title".into(), true);
        let removed = a11y.end_frame(Default::default());
        assert_eq!(
            removed
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by(),
            &[NodeId(5)]
        );
        assert_eq!(a11y.registration_order, original);
        a11y.begin_frame();
        push_authored_node(&mut a11y, 1, Role::Dialog, "owner");
        assert!(
            a11y.end_frame(Default::default())
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by()
                .is_empty()
        );
        assert!(a11y.registration_order.is_empty());
    }

    #[gpui::test]
    fn retained_owner_releases_weak_lifetimes_and_rejects_live_collisions(cx: &mut TestAppContext) {
        let first = cx.update(|cx| cx.new(|_| ()));
        let replacement = cx.update(|cx| cx.new(|_| ()));
        let mut a11y = new_a11y();
        a11y.retain_owner("owner".into(), first.downgrade().into());
        a11y.retain_owner("owner".into(), first.downgrade().into());
        assert_eq!(a11y.retained_owners.len(), 1);
        let collision = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            a11y.retain_owner("owner".into(), replacement.downgrade().into());
        }));
        assert!(collision.is_err());
        push_authored_node(&mut a11y, 1, Role::Dialog, "owner");
        push_authored_node(&mut a11y, 2, Role::Heading, "title");
        a11y.register_name("owner".into(), "title".into(), true);
        a11y.end_frame(Default::default());
        assert_eq!(a11y.registration_order.len(), 1);
        let weak = first.downgrade();
        drop(first);
        assert!(
            weak.upgrade().is_none(),
            "owner registration must not retain its entity"
        );
        // The window invokes cleanup after old element states drop, even without active AX.
        a11y.active_flag
            .store(false, std::sync::atomic::Ordering::SeqCst);
        a11y.sync_active_flag();
        a11y.prune_released_owners();
        assert!(a11y.retained_owners.is_empty());
        assert!(a11y.registration_order.is_empty());
        a11y.retain_owner("owner".into(), replacement.downgrade().into());
        assert_eq!(a11y.retained_owners.len(), 1);

        let mut ordinary = new_a11y();
        push_authored_node(&mut ordinary, 1, Role::Dialog, "ordinary");
        push_authored_node(&mut ordinary, 2, Role::Heading, "title");
        ordinary.register_name("ordinary".into(), "title".into(), true);
        ordinary.end_frame(Default::default());
        ordinary.begin_frame();
        ordinary.end_frame(Default::default());
        assert!(ordinary.registration_order.is_empty());
    }

    #[test]
    fn owned_relations_resolve_late_targets_and_preserve_explicit_references() {
        let mut a11y = new_a11y();
        let mut owner = accesskit::Node::new(Role::Dialog);
        owner.set_author_id("owner");
        a11y.nodes.push(NodeId(1), owner);
        a11y.nodes.pop();
        let mut explicit = accesskit::Node::new(Role::Heading);
        explicit.set_author_id("explicit");
        a11y.nodes.push(NodeId(2), explicit);
        a11y.nodes.pop();
        a11y.register_name("owner".into(), "late".into(), true);
        a11y.register_description("owner".into(), "late".into(), true);
        let mut late = accesskit::Node::new(Role::Heading);
        late.set_author_id("late");
        a11y.nodes.push(NodeId(3), late);
        a11y.nodes.pop();
        a11y.set_described_by(NodeId(1), vec!["explicit".into()]);
        let mut independent = accesskit::Node::new(Role::Button);
        independent.set_author_id("independent");
        independent.set_labelled_by(vec![NodeId(2)]);
        a11y.nodes.push(NodeId(4), independent);
        a11y.nodes.pop();
        let update = a11y.end_frame(Default::default());
        let owner = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1;
        assert_eq!(owner.labelled_by(), &[NodeId(3)]);
        assert_eq!(owner.described_by(), &[NodeId(2)]);
        assert!(
            a11y.cached
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by()
                .is_empty(),
            "cache stores author declarations, never a resolved relationship to a past tree"
        );
        assert_eq!(
            update
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(4))
                .unwrap()
                .1
                .labelled_by(),
            &[NodeId(2)],
            "owned registration must not overwrite independent direct Node properties"
        );
    }

    #[test]
    fn owned_relations_replay_hidden_declarations_and_cleanup_removed_owners() {
        let mut a11y = new_a11y();
        let owner = || {
            let mut node = accesskit::Node::new(Role::Dialog);
            node.set_author_id("owner");
            node
        };
        a11y.nodes.push(NodeId(1), owner());
        a11y.nodes.pop();
        let nodes_start = a11y.prepaint_index();
        let relations_start = a11y.owned_relation_index();
        let mut title = accesskit::Node::new(Role::Heading);
        title.set_author_id("cached-title");
        a11y.nodes.push(NodeId(2), title);
        a11y.register_name("owner".into(), "cached-title".into(), true);
        a11y.nodes.pop();
        let nodes = nodes_start..a11y.prepaint_index();
        let relations = relations_start..a11y.owned_relation_index();
        let first = a11y.end_frame(Default::default());
        assert_eq!(
            first
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by(),
            &[NodeId(2)]
        );

        // A newly mounted title wins, even when an older cached/deferred title replays later.
        a11y.begin_frame();
        a11y.nodes.push(NodeId(1), owner());
        a11y.nodes.pop();
        let mut secondary = accesskit::Node::new(Role::Heading);
        secondary.set_author_id("secondary");
        a11y.nodes.push(NodeId(3), secondary);
        a11y.nodes.pop();
        a11y.register_name("owner".into(), "secondary".into(), true);
        let cached_nodes_start = a11y.prepaint_index();
        let cached_relations_start = a11y.owned_relation_index();
        a11y.reuse_prepaint(nodes, None);
        a11y.reuse_owned_relations(relations);
        let cached_nodes = cached_nodes_start..a11y.prepaint_index();
        let cached_relations = cached_relations_start..a11y.owned_relation_index();
        let second = a11y.end_frame(Default::default());
        assert_eq!(
            second
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by(),
            &[NodeId(3)]
        );

        a11y.begin_frame();
        a11y.nodes.push(NodeId(1), owner());
        a11y.nodes.pop();
        a11y.reuse_prepaint(cached_nodes, None);
        a11y.reuse_owned_relations(cached_relations);
        let title_nodes = 1..a11y.prepaint_index();
        let title_relations = 0..a11y.owned_relation_index();
        let hidden_start = a11y.owned_relation_index();
        a11y.register_name("owner".into(), "secondary".into(), false);
        let hidden = hidden_start..a11y.owned_relation_index();
        let hidden_frame = a11y.end_frame(Default::default());
        assert!(
            hidden_frame
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by()
                .is_empty(),
            "a declared hidden final title does not fall back to an earlier title"
        );

        a11y.begin_frame();
        a11y.nodes.push(NodeId(1), owner());
        a11y.nodes.pop();
        a11y.reuse_prepaint(title_nodes.clone(), None);
        a11y.reuse_owned_relations(title_relations.clone());
        a11y.reuse_owned_relations(hidden);
        let hidden_cached = a11y.end_frame(Default::default());
        assert!(
            hidden_cached
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by()
                .is_empty(),
            "a hidden cached declaration has no node range but must still replay"
        );

        a11y.begin_frame();
        a11y.nodes.push(NodeId(1), owner());
        a11y.nodes.pop();
        a11y.reuse_prepaint(title_nodes.clone(), None);
        a11y.reuse_owned_relations(title_relations.clone());
        let removed = a11y.end_frame(Default::default());
        assert_eq!(
            removed
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by(),
            &[NodeId(2)],
            "removing the final declaration restores the surviving title"
        );

        a11y.begin_frame();
        a11y.reuse_prepaint(title_nodes, None);
        a11y.reuse_owned_relations(title_relations);
        a11y.end_frame(Default::default());
        assert!(
            a11y.registration_order.is_empty(),
            "a missing owner releases all registrations even if a part remains"
        );
    }
    #[gpui::test]
    fn retained_owner_cleanup_runs_after_window_state_release_with_inactive_accessibility(
        cx: &mut TestAppContext,
    ) {
        use crate::{
            Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
            StatefulInteractiveElement as _, Styled as _, Window, div, px,
        };

        struct OwnerLifetimeView {
            mounted: bool,
        }
        impl Render for OwnerLifetimeView {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                if !self.mounted {
                    return div().id("unmounted-owner");
                }
                let lifetime = window.use_keyed_state("retained-owner-lifetime", cx, |_, _| ());
                window.retain_a11y_owner("window-owner".into(), &lifetime);
                div()
                    .id("owner")
                    .size(px(40.))
                    .role(Role::Dialog)
                    .accessibility_id("window-owner")
                    .child(
                        div()
                            .id("title")
                            .role(Role::Heading)
                            .accessibility_id("window-title")
                            .aria_label("Owned title")
                            .accessibility_name_for("window-owner"),
                    )
            }
        }

        let (view, cx) = cx.add_window_view(|_, _| OwnerLifetimeView { mounted: true });
        cx.update(|window, _| {
            window.simulate_a11y_activation().unwrap();
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.a11y.is_active());
            assert_eq!(window.a11y.retained_owners.len(), 1);
            assert_eq!(window.a11y.registration_order.len(), 1);

            window
                .a11y
                .active_flag
                .store(false, std::sync::atomic::Ordering::SeqCst);
            view.update(cx, |view, cx| {
                view.mounted = false;
                cx.notify();
            });
            window.draw(cx).clear(cx);
            assert!(!window.a11y.is_active());
            assert!(window.a11y.retained_owners.is_empty());
            assert!(window.a11y.registration_order.is_empty());
        });
    }
    #[test]
    fn transaction_restores_existing_nodes_maps_relations_focus_and_nested_commits() {
        let mut a11y = new_a11y();
        assert!(a11y.nodes.push(NodeId(1), test_node()));
        a11y.nodes.pop();
        a11y.set_focusable(NodeId(1), FocusId::default());
        a11y.set_controls(NodeId(1), vec![crate::SharedString::from("original")]);
        a11y.set_labelled_by(NodeId(1), vec![crate::SharedString::from("name")]);
        a11y.set_described_by(NodeId(1), vec![crate::SharedString::from("description")]);
        let initial_bounds = crate::Bounds::new(
            crate::point(crate::px(1.), crate::px(2.)),
            crate::size(crate::px(3.), crate::px(4.)),
        );
        a11y.set_node_bounds(NodeId(1), initial_bounds);
        let outer = a11y.checkpoint();
        a11y.nodes
            .current_node_mut()
            .unwrap()
            .set_label("Rejected root mutation");
        a11y.set_controls(NodeId(1), vec!["replacement".into()]);
        a11y.set_labelled_by(NodeId(1), vec!["replacement".into()]);
        a11y.set_described_by(NodeId(1), vec!["replacement".into()]);
        a11y.set_node_bounds(NodeId(1), crate::Bounds::default());
        let inner = a11y.checkpoint();
        assert!(a11y.nodes.push(NodeId(2), test_node()));
        a11y.set_focusable(NodeId(2), FocusId::default());
        a11y.set_focus(NodeId(2));
        a11y.nodes.set_active_descendant(NodeId(2));
        a11y.set_active_descendant_for(NodeId(2), "query".into());
        a11y.register_name("owner".into(), "title".into(), true);
        a11y.nodes.pop();
        a11y.commit(inner);
        a11y.rollback(outer);
        assert!(!a11y.nodes.has_node(NodeId(2)));
        assert!(a11y.nodes.focus.is_none());
        assert!(a11y.nodes.active_descendant.is_none());
        assert!(a11y.explicit_active_descendants.is_empty());
        assert_eq!(a11y.focus_ids.len(), 1);
        assert_eq!(
            a11y.controls[&NodeId(1)],
            vec![crate::SharedString::from("original")]
        );
        assert_eq!(
            a11y.labelled_by[&NodeId(1)],
            vec![crate::SharedString::from("name")]
        );
        assert_eq!(
            a11y.described_by[&NodeId(1)],
            vec![crate::SharedString::from("description")]
        );
        assert_eq!(a11y.node_bounds[&NodeId(1)], initial_bounds);
        assert!(a11y.owned_relations.is_empty());
        assert_ne!(
            a11y.nodes.nodes_stack[0].label(),
            Some("Rejected root mutation")
        );
        assert_eq!(a11y.nodes.nodes_stack[0].children(), &[NodeId(1)]);
        assert!(a11y.frame_undo.is_empty());
        assert!(a11y.nodes.undo.is_empty());
        let outer = a11y.checkpoint();
        assert!(a11y.nodes.push_leaf(NodeId(2), test_node()));
        let inner = a11y.checkpoint();
        assert!(a11y.nodes.push_leaf(NodeId(3), test_node()));
        a11y.rollback(inner);
        a11y.commit(outer);
        assert!(a11y.nodes.has_node(NodeId(2)));
        assert!(!a11y.nodes.has_node(NodeId(3)));
        assert_eq!(
            a11y.nodes.nodes_stack[0].children(),
            &[NodeId(1), NodeId(2)]
        );
    }
    #[test]
    fn transaction_restores_deferred_finalized_parent_children_before_retry() {
        let mut a11y = new_a11y();
        assert!(a11y.nodes.push(NodeId(1), test_node()));
        let path = a11y.nodes.parent_path();
        a11y.nodes.pop();
        a11y.nodes.deferred_parent = path;
        let checkpoint = a11y.checkpoint();
        assert!(a11y.nodes.push_leaf(NodeId(2), test_node()));
        a11y.rollback(checkpoint);
        let parent = &a11y
            .nodes
            .all_nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1;
        assert!(parent.children().is_empty());
        assert!(a11y.nodes.push_leaf(NodeId(2), test_node()));
        let parent = &a11y
            .nodes
            .all_nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1;
        assert_eq!(parent.children(), &[NodeId(2)]);
    }
    #[test]
    fn transaction_replays_cached_nodes_and_focus_once_after_rollback() {
        let mut a11y = new_a11y();
        let start = a11y.prepaint_index();
        push_query_owner(&mut a11y);
        push_query_choices(&mut a11y);
        a11y.set_active_descendant_for(NodeId(3), "query".into());
        a11y.set_focus(NodeId(1));
        let end = a11y.prepaint_index();
        let first = a11y.end_frame(Default::default());
        assert_eq!(first.focus, NodeId(3));
        a11y.begin_frame();
        let checkpoint = a11y.checkpoint();
        a11y.reuse_prepaint(start..end, Some(FocusId::default()));
        a11y.rollback(checkpoint);
        assert!(a11y.focus_ids.is_empty());
        assert!(a11y.controls.is_empty());
        assert!(a11y.explicit_active_descendants.is_empty());
        assert!(a11y.nodes.focus.is_none());
        a11y.reuse_prepaint(start..end, Some(FocusId::default()));
        let retry = a11y.end_frame(Default::default());
        assert_eq!(retry.focus, NodeId(3));
        assert_eq!(retry.nodes.len(), first.nodes.len());
    }
    #[test]
    fn inactive_accessibility_does_not_open_or_allocate_transaction_journals() {
        let mut a11y = new_a11y();
        a11y.active_flag
            .store(false, std::sync::atomic::Ordering::SeqCst);
        a11y.sync_active_flag();
        let checkpoint = a11y.checkpoint();
        assert!(checkpoint.is_none());
        a11y.commit(checkpoint);
        assert_eq!(a11y.transaction_depth, 0);
        assert_eq!(a11y.frame_undo.capacity(), 0);
        assert_eq!(a11y.nodes.undo.capacity(), 0);
    }
    #[gpui::test]
    fn transaction_keeps_live_owner_binding_for_retry_cached_names_and_release_cleanup(
        cx: &mut TestAppContext,
    ) {
        let lifetime = cx.new(|_| ());
        let mut a11y = new_a11y();
        let checkpoint = a11y.checkpoint();
        a11y.retain_owner("owner".into(), lifetime.downgrade().into());
        push_authored_node(&mut a11y, 1, Role::Dialog, "owner");
        push_authored_node(&mut a11y, 2, Role::Heading, "title");
        a11y.register_name("owner".into(), "title".into(), true);
        a11y.rollback(checkpoint);
        assert_eq!(a11y.retained_owners.len(), 1);
        assert!(a11y.owned_relations.is_empty());
        let start = a11y.prepaint_index();
        push_authored_node(&mut a11y, 1, Role::Dialog, "owner");
        push_authored_node(&mut a11y, 2, Role::Heading, "title");
        a11y.register_name("owner".into(), "title".into(), true);
        let end = a11y.prepaint_index();
        let first = a11y.end_frame(Default::default());
        let first_name = first
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(1))
            .unwrap()
            .1
            .labelled_by()
            .to_vec();
        assert!(!first_name.is_empty());
        a11y.begin_frame();
        a11y.reuse_prepaint(start..end, None);
        a11y.reuse_owned_relations(0..1);
        let cached = a11y.end_frame(Default::default());
        assert_eq!(
            cached
                .nodes
                .iter()
                .find(|(id, _)| *id == NodeId(1))
                .unwrap()
                .1
                .labelled_by(),
            first_name.as_slice()
        );
        assert_eq!(a11y.registration_order.len(), 1);
        drop(lifetime);
        a11y.prune_released_owners();
        assert!(a11y.retained_owners.is_empty());
        assert!(a11y.registration_order.is_empty());
    }
    #[test]
    fn transaction_snapshots_only_nodes_that_existed_at_the_innermost_checkpoint() {
        let mut a11y = new_a11y();
        let outer = a11y.checkpoint();
        assert!(a11y.nodes.push(NodeId(1), test_node()));
        a11y.nodes
            .current_node_mut()
            .unwrap()
            .set_label("Outer-created node");
        assert!(
            !a11y
                .nodes
                .undo
                .iter()
                .any(|entry| matches!(entry, super::NodeUndo::Changed(..)))
        );
        let inner = a11y.checkpoint();
        a11y.nodes
            .current_node_mut()
            .unwrap()
            .set_label("Inner mutation");
        assert_eq!(
            a11y.nodes
                .undo
                .iter()
                .filter(|entry| matches!(entry, super::NodeUndo::Changed(..)))
                .count(),
            1
        );
        a11y.rollback(inner);
        assert_eq!(
            a11y.nodes.nodes_stack.last().unwrap().label(),
            Some("Outer-created node")
        );
        a11y.nodes.pop();
        a11y.rollback(outer);
        assert!(!a11y.nodes.has_node(NodeId(1)));
        assert!(a11y.nodes.checkpoint_depths.is_empty());
    }
}
