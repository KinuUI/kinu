//! Retained application panels arranged as movable tabs and nested splits.
mod layout;
pub use layout::*;

use crate::{
    Button, Resizable, ResizableAppearance, ResizablePanel, ResizeCollapseEdge, ResizeMotion,
    TabActivation, TabItem, Tabs,
};
use gpui::{
    AnyElement, AnyView, App, Axis, Bounds, Context, ElementId, Entity, EntityId, EventEmitter,
    FocusHandle, Focusable, Pixels, Point, Refineable, Render, RenderOnce, SharedString,
    StyleRefinement, Window, div, prelude::*, px,
};
use std::{collections::HashMap, rc::Rc};

/// A registered panel retains its entity even when its layout entry is closed.
#[derive(Clone)]
pub struct DockPanel {
    pub id: DockPanelId,
    pub title: SharedString,
    pub closable: bool,
    view: AnyView,
    focus: FocusHandle,
    tab_focus: FocusHandle,
}
impl DockPanel {
    pub fn new<T: Render + Focusable>(
        id: impl Into<DockPanelId>,
        title: impl Into<SharedString>,
        view: Entity<T>,
        cx: &App,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            closable: true,
            focus: view.read(cx).focus_handle(cx),
            tab_focus: cx.focus_handle(),
            view: view.into(),
        }
    }
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }
    pub fn entity_id(&self) -> EntityId {
        self.view.entity_id()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DockEvent {
    LayoutChanged,
    Activated(DockPanelId),
    CloseRequested(DockPanelId),
    Rejected(DockError),
}

/// Owns placement and retained view references; applications own document data and close decisions.
pub struct DockState {
    layout: DockSnapshot,
    panels: HashMap<DockPanelId, DockPanel>,
    active: Option<DockPanelId>,
    drop_target: Option<DockPlacement>,
}
impl EventEmitter<DockEvent> for DockState {}
impl DockState {
    pub fn new(root: DockNode, panels: Vec<DockPanel>) -> Result<Self, DockError> {
        let layout = DockSnapshot::new(root)?;
        let mut registered = HashMap::new();
        for panel in panels {
            validate_registration(&registered, &panel)?;
            registered.insert(panel.id.clone(), panel);
        }
        validate_registered(&layout, &registered)?;
        let active = layout.root.selected_panels().first().cloned();
        Ok(Self {
            layout,
            panels: registered,
            active,
            drop_target: None,
        })
    }
    pub fn snapshot(&self) -> DockSnapshot {
        self.layout.clone()
    }
    pub fn active_panel(&self) -> Option<&DockPanelId> {
        self.active.as_ref()
    }
    pub fn panel(&self, id: &DockPanelId) -> Option<&DockPanel> {
        self.panels.get(id)
    }
    pub fn register_panel(&mut self, panel: DockPanel) -> Result<(), DockError> {
        validate_registration(&self.panels, &panel)?;
        self.panels.insert(panel.id.clone(), panel);
        Ok(())
    }
    /// Releases the dock's reference to a closed panel; an open panel must be closed first.
    pub fn unregister_panel(
        &mut self,
        panel: &DockPanelId,
        cx: &mut Context<Self>,
    ) -> Result<DockPanel, DockError> {
        if self.layout.root.panel_group(panel).is_some() {
            return Err(DockError(format!(
                "Cannot unregister open dock panel {panel:?}"
            )));
        }
        let removed = self
            .panels
            .remove(panel)
            .ok_or_else(|| DockError(format!("Unregistered dock panel {panel:?}")))?;
        cx.notify();
        Ok(removed)
    }
    fn commit(&mut self, layout: DockSnapshot, cx: &mut Context<Self>) {
        if self.layout == layout {
            return;
        }
        self.layout = layout;
        self.drop_target = None;
        let visible = self.layout.visible_selected_panels();
        if self.active.as_ref().is_none_or(|p| !visible.contains(p)) {
            self.active = visible.first().cloned();
            if let Some(panel) = &self.active {
                cx.emit(DockEvent::Activated(panel.clone()));
            }
        }
        cx.emit(DockEvent::LayoutChanged);
        cx.notify();
    }
    pub fn request_close(
        &self,
        panel: &DockPanelId,
        cx: &mut Context<Self>,
    ) -> Result<(), DockError> {
        let registered = self
            .panels
            .get(panel)
            .ok_or_else(|| DockError(format!("Unregistered dock panel {panel:?}")))?;
        if !registered.closable {
            return Err(DockError(format!("Dock panel {panel:?} is not closable")));
        }
        if self.layout.root.panel_group(panel).is_none() {
            return Err(DockError(format!("Dock panel {panel:?} is not open")));
        }
        cx.emit(DockEvent::CloseRequested(panel.clone()));
        Ok(())
    }
    /// Removes placement only after the application has approved the close request.
    pub fn close_panel(
        &mut self,
        panel: &DockPanelId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), DockError> {
        if self.layout.root.panel_group(panel).is_none() {
            return Err(DockError(format!("Dock panel {panel:?} is not open")));
        }
        let was_focused = self
            .panels
            .get(panel)
            .is_some_and(|p| p.focus.contains_focused(window, cx));
        let next = self.layout.remove(panel)?;
        self.commit(next, cx);
        if was_focused {
            if let Some(active) = &self.active {
                window.focus(&self.panels[active].focus, cx);
            }
        }
        Ok(())
    }
    /// Hides or reveals an existing region while retaining its layout and panel entities.
    pub fn set_collapsed(
        &mut self,
        node: DockNodeId,
        collapsed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), DockError> {
        let next = self.layout.set_collapsed(node, collapsed)?;
        let focused = self
            .layout
            .root
            .find(node)
            .expect("Validated dock region")
            .panels()
            .iter()
            .any(|id| {
                self.panels.get(id).is_some_and(|panel| {
                    panel.focus.contains_focused(window, cx) || panel.tab_focus.is_focused(window)
                })
            });
        self.commit(next, cx);
        if collapsed && focused {
            if let Some(active) = self.active.as_ref().and_then(|id| self.panels.get(id)) {
                window.focus(&active.focus, cx);
            } else {
                window.blur(cx);
            }
        }
        Ok(())
    }
    /// Looks up a currently placed region without cloning the layout snapshot.
    pub fn region(&self, node: DockNodeId) -> Option<&DockNode> {
        self.layout.root.find(node)
    }
    /// Only placed children of a split have a resizable allocation to collapse.
    pub fn can_collapse(&self, node: DockNodeId) -> bool {
        node != self.layout.root.id() && self.region(node).is_some()
    }
    pub fn is_collapsed(&self, node: DockNodeId) -> bool {
        self.layout.is_collapsed(node)
    }
    pub fn resize(
        &mut self,
        node: DockNodeId,
        sizes: Vec<f32>,
        cx: &mut Context<Self>,
    ) -> Result<(), DockError> {
        let next = self.layout.resize(node, sizes)?;
        self.commit(next, cx);
        Ok(())
    }
    /// Validates the entire snapshot before replacing placement; retained views are untouched.
    pub fn restore(
        &mut self,
        layout: DockSnapshot,
        cx: &mut Context<Self>,
    ) -> Result<(), DockError> {
        layout.validate()?;
        validate_registered(&layout, &self.panels)?;
        self.commit(layout, cx);
        Ok(())
    }
    pub fn select(
        &mut self,
        panel: &DockPanelId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), DockError> {
        let next = self.layout.select(panel)?;
        self.commit(next, cx);
        let focus = self
            .panels
            .get(panel)
            .expect("Validated registered dock panel")
            .focus
            .clone();
        if self.active.as_ref() != Some(panel) {
            self.active = Some(panel.clone());
            cx.emit(DockEvent::Activated(panel.clone()));
        }
        window.focus(&focus, cx);
        Ok(())
    }
    /// Moves an existing or registered closed panel without recreating its view.
    pub fn place(
        &mut self,
        panel: &DockPanelId,
        placement: DockPlacement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), DockError> {
        if !self.panels.contains_key(panel) {
            return Err(DockError(format!("Unregistered dock panel {panel:?}")));
        }
        let next = self.layout.place(panel, &placement)?;
        self.commit(next, cx);
        self.select(panel, window, cx)
    }
}
fn validate_registration(
    panels: &HashMap<DockPanelId, DockPanel>,
    panel: &DockPanel,
) -> Result<(), DockError> {
    if panel.id.0.is_empty() || panels.contains_key(&panel.id) {
        return Err(DockError(format!(
            "Duplicate or empty registered dock panel {:?}",
            panel.id
        )));
    }
    if panels
        .values()
        .any(|existing| existing.entity_id() == panel.entity_id())
    {
        return Err(DockError(format!(
            "Dock entity {:?} is already registered under another panel ID",
            panel.entity_id()
        )));
    }
    Ok(())
}
fn validate_registered(
    layout: &DockSnapshot,
    panels: &HashMap<DockPanelId, DockPanel>,
) -> Result<(), DockError> {
    for id in layout.root.panels() {
        if !panels.contains_key(&id) {
            return Err(DockError(format!(
                "Snapshot references unregistered dock panel {id:?}"
            )));
        }
    }
    Ok(())
}

/// Appearance only; tab input, drag/drop, focus and resize remain primitive-owned.
#[derive(Clone, Default)]
pub struct DockAppearance {
    pub tab: StyleRefinement,
    pub selected_tab: StyleRefinement,
    pub tab_bar: StyleRefinement,
    pub close_button: StyleRefinement,
    pub panel: StyleRefinement,
    pub drop_indicator: StyleRefinement,
    pub resize: ResizableAppearance,
}

/// Presentation metadata for a native Dock tab; input and selection remain Dock-owned.
#[derive(Clone)]
pub struct DockTabPresentation {
    pub id: ElementId,
    pub label: SharedString,
    pub selected: bool,
    pub focus: FocusHandle,
}

type TabLabelRenderer =
    Rc<dyn Fn(&ElementId, &DockTabPresentation, &mut Window, &mut App) -> AnyElement>;
type TabStripRenderer = Rc<
    dyn Fn(
        ElementId,
        Tabs<DockPanelId>,
        Vec<DockTabPresentation>,
        &mut Window,
        &mut App,
    ) -> AnyElement,
>;
type CloseButtonRenderer = Rc<dyn Fn(ElementId, &mut Window, &mut App) -> Button>;

#[derive(Clone, Default)]
struct DockPresentation {
    tab_label: Option<TabLabelRenderer>,
    tab_strip: Option<TabStripRenderer>,
    close_button: Option<CloseButtonRenderer>,
    collapse_motion: Option<ResizeMotion>,
}

#[derive(IntoElement)]
pub struct Dock {
    state: Entity<DockState>,
    appearance: DockAppearance,
    presentation: DockPresentation,
    style: StyleRefinement,
}
impl Dock {
    pub fn new(state: &Entity<DockState>) -> Self {
        Self {
            state: state.clone(),
            appearance: DockAppearance::default(),
            presentation: DockPresentation::default(),
            style: StyleRefinement::default(),
        }
    }
    /// Supplies visible tab content without replacing the native trigger or drag target.
    pub fn tab_label(
        mut self,
        render: impl Fn(&ElementId, &DockTabPresentation, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.presentation.tab_label = Some(Rc::new(render));
        self
    }
    /// Decorates the native Tabs instance while retaining its input and AX ownership.
    pub fn tab_strip(
        mut self,
        render: impl Fn(
            ElementId,
            Tabs<DockPanelId>,
            Vec<DockTabPresentation>,
            &mut Window,
            &mut App,
        ) -> AnyElement
        + 'static,
    ) -> Self {
        self.presentation.tab_strip = Some(Rc::new(render));
        self
    }
    /// Supplies a native button; Dock attaches its accessible name and close request.
    pub fn close_button(
        mut self,
        render: impl Fn(ElementId, &mut Window, &mut App) -> Button + 'static,
    ) -> Self {
        self.presentation.close_button = Some(Rc::new(render));
        self
    }
    /// Uses shared Resizable motion for region toggles; direct resize remains immediate.
    pub fn collapse_motion(mut self, motion: ResizeMotion) -> Self {
        self.presentation.collapse_motion = Some(motion);
        self
    }
    pub fn appearance(mut self, appearance: DockAppearance) -> Self {
        self.appearance = appearance;
        self
    }
}
impl Styled for Dock {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
struct DockSurface {
    state: Entity<DockState>,
    appearance: DockAppearance,
    presentation: DockPresentation,
    focus_subscriptions: HashMap<EntityId, gpui::Subscription>,
}
impl Render for DockSurface {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panels: Vec<_> = self.state.read(cx).panels.values().cloned().collect();
        let current_entities: std::collections::HashSet<_> =
            panels.iter().map(DockPanel::entity_id).collect();
        self.focus_subscriptions
            .retain(|entity, _| current_entities.contains(entity));
        for panel in panels {
            self.focus_subscriptions
                .entry(panel.entity_id())
                .or_insert_with(|| {
                    let owner = self.state.clone();
                    let id = panel.id.clone();
                    cx.on_focus_in(&panel.focus, window, move |_, _, cx| {
                        owner.update(cx, |state, cx| {
                            if state.layout.visible_selected_panels().contains(&id)
                                && state.active.as_ref() != Some(&id)
                            {
                                state.active = Some(id.clone());
                                cx.emit(DockEvent::Activated(id.clone()));
                            }
                        });
                    })
                });
        }
        let root = self.state.read(cx).layout.root.clone();
        div().size_full().min_w_0().min_h_0().child(render_node(
            &root,
            &self.state,
            &self.appearance,
            &self.presentation,
            window,
            cx,
        ))
    }
}
impl RenderOnce for Dock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let owner = self.state.clone();
        let surface = window.use_keyed_state(
            ("dock-surface", self.state.entity_id()),
            cx,
            move |_, cx: &mut Context<DockSurface>| {
                cx.observe(&owner, |_, _, cx| cx.notify()).detach();
                DockSurface {
                    state: owner,
                    appearance: DockAppearance::default(),
                    presentation: DockPresentation::default(),
                    focus_subscriptions: HashMap::new(),
                }
            },
        );
        surface.update(cx, |view, _| {
            view.appearance = self.appearance;
            view.presentation = self.presentation;
        });
        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .map(|mut element| {
                element.style().refine(&self.style);
                element
            })
            .child(surface)
    }
}

#[derive(Clone)]
struct PanelDrag {
    owner: EntityId,
    panel: DockPanelId,
    title: SharedString,
}
struct DragPreview(SharedString);
impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(self.0.clone())
    }
}
fn report(result: Result<(), DockError>, cx: &mut Context<DockState>) {
    if let Err(error) = result {
        cx.emit(DockEvent::Rejected(error));
    }
}

fn render_node(
    node: &DockNode,
    state: &Entity<DockState>,
    appearance: &DockAppearance,
    presentation: &DockPresentation,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match node {
        DockNode::Split {
            id,
            axis,
            children,
            sizes,
        } => {
            let owner = state.clone();
            let split = *id;
            let mut group = Resizable::new(("dock-split", id.0), sizes.clone())
                .axis(match axis {
                    DockAxis::Horizontal => Axis::Horizontal,
                    DockAxis::Vertical => Axis::Vertical,
                })
                .appearance(appearance.resize.clone())
                .size_full()
                .on_change(move |change, _, cx| {
                    owner.update(cx, |state, cx| {
                        let result = state.resize(split, change.sizes.clone(), cx);
                        report(result, cx);
                    })
                });
            if let Some(motion) = &presentation.collapse_motion {
                group = group.collapse_motion(motion.clone());
            }
            for (index, child) in children.iter().enumerate() {
                group = group.panel(
                    ResizablePanel::new(render_node(
                        child,
                        state,
                        appearance,
                        presentation,
                        window,
                        cx,
                    ))
                    .collapsed(state.read(cx).is_collapsed(child.id()))
                    .collapse_edge(if index == 0 {
                        ResizeCollapseEdge::Start
                    } else {
                        ResizeCollapseEdge::End
                    }),
                );
            }
            group.into_any_element()
        }
        DockNode::Tabs {
            id,
            panels,
            selected,
        } => render_group(
            *id,
            panels,
            selected,
            state,
            appearance,
            presentation,
            window,
            cx,
        ),
    }
}
fn render_group(
    id: DockNodeId,
    panels: &[DockPanelId],
    selected: &Option<DockPanelId>,
    state: &Entity<DockState>,
    appearance: &DockAppearance,
    presentation: &DockPresentation,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let panel_id: SharedString = format!("dock-panel-{}-{}", state.entity_id(), id.0).into();
    let strip_id: ElementId = ("dock-tabs", id.0).into();
    let mut visible_tabs = Vec::with_capacity(panels.len());
    let mut tabs = Tabs::new(strip_id.clone(), selected.clone())
        .activation(TabActivation::Automatic)
        .min_w_0()
        .flex_1()
        .list(div().flex().min_w_0().map(|mut element| {
            element.style().overflow.x = Some(gpui::Overflow::Scroll);
            element
        }));
    for (index, panel) in panels.iter().enumerate() {
        let registered = state
            .read(cx)
            .panels
            .get(panel)
            .expect("Validated dock registry")
            .clone();
        let drag = PanelDrag {
            owner: state.entity_id(),
            panel: panel.clone(),
            title: registered.title.clone(),
        };
        let owner = state.clone();
        let accepts = state.entity_id();
        let target = DockPlacement::Tab { group: id, index };
        let item = DockTabPresentation {
            id: SharedString::from(format!("dock-tab-{}", panel.0)).into(),
            label: registered.title.clone(),
            selected: selected.as_ref() == Some(panel),
            focus: registered.tab_focus.clone(),
        };
        let content = match &presentation.tab_label {
            Some(render) => render(&strip_id, &item, window, cx),
            None => div().child(registered.title.clone()).into_any_element(),
        };
        visible_tabs.push(item.clone());
        let label = div()
            .id(SharedString::from(format!("dock-tab-drop-{}", panel.0)))
            .size_full()
            .child(content)
            .on_drag(drag, |drag: &PanelDrag, _, _, cx| {
                cx.new(|_| DragPreview(drag.title.clone()))
            })
            .can_drop(move |value, _, _| {
                value
                    .downcast_ref::<PanelDrag>()
                    .is_some_and(|drag| drag.owner == accepts)
            })
            .on_drop(move |drag: &PanelDrag, window, cx| {
                owner.update(cx, |state, cx| {
                    let result = state.place(&drag.panel, target.clone(), window, cx);
                    report(result, cx);
                })
            });
        let mut trigger = Button::new(item.id)
            .track_focus(&item.focus)
            .accessibility_label(registered.title.clone())
            .child(label)
            .map(|mut element| {
                element.style().refine(&appearance.tab);
                element
            });
        if selected.as_ref() == Some(panel) {
            trigger = trigger.map(|mut element| {
                element.style().refine(&appearance.selected_tab);
                element
            });
        }
        tabs = tabs.item(TabItem::linked(
            SharedString::from(format!("dock-tab-item-{}", panel.0)),
            panel.clone(),
            trigger,
            panel_id.clone(),
        ));
    }
    let owner = state.clone();
    tabs = tabs.on_change(move |panel, _, cx| {
        owner.update(cx, |state, cx| {
            let result = state.layout.select(panel);
            match result {
                Ok(next) => {
                    state.commit(next, cx);
                    if state.active.as_ref() != Some(panel) {
                        state.active = Some(panel.clone());
                        cx.emit(DockEvent::Activated(panel.clone()));
                    }
                }
                Err(error) => cx.emit(DockEvent::Rejected(error)),
            }
        })
    });
    let strip = match &presentation.tab_strip {
        Some(render) => render(strip_id, tabs, visible_tabs, window, cx),
        None => tabs.into_any_element(),
    };
    let mut header = div()
        .flex()
        .flex_none()
        .min_w_0()
        .map(|mut element| {
            element.style().refine(&appearance.tab_bar);
            element
        })
        .child(strip);
    if let Some(panel) = selected {
        if state.read(cx).panels.get(panel).is_some_and(|p| p.closable) {
            let panel = panel.clone();
            let owner = state.clone();
            let close_id: ElementId = ("dock-close", id.0).into();
            let close = match &presentation.close_button {
                Some(render) => render(close_id, window, cx),
                None => Button::new(close_id).px(px(8.)).child("×"),
            };
            header = header.child(
                close
                    .accessibility_label("Close active panel")
                    .map(|mut element| {
                        element.style().refine(&appearance.close_button);
                        element
                    })
                    .on_click(move |_, _, cx| {
                        owner.update(cx, |state, cx| {
                            let result = state.request_close(&panel, cx);
                            report(result, cx);
                        })
                    }),
            );
        }
    }
    let panel_label = selected
        .as_ref()
        .and_then(|panel| state.read(cx).panels.get(panel))
        .map(|panel| panel.title.clone());
    let active_view = selected
        .as_ref()
        .and_then(|p| state.read(cx).panels.get(p))
        .map(|p| p.view.clone().cached(div().size_full().style().clone()));
    let bounds = Rc::new(std::cell::Cell::new(Bounds::default()));
    let capture = bounds.clone();
    let drop_bounds = bounds.clone();
    let owner = state.clone();
    let drop_owner = state.clone();
    let accepts = state.entity_id();
    let count = panels.len();
    let mut group = div()
        .id(("dock-group", id.0))
        .relative()
        .flex()
        .flex_col()
        .size_full()
        .min_w_0()
        .min_h_0()
        .child(header)
        .child(
            div()
                .id(panel_id.clone())
                .role(gpui::Role::TabPanel)
                .accessibility_id(panel_id)
                .when_some(panel_label, |panel, label| panel.aria_label(label))
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .map(|mut element| {
                    element.style().refine(&appearance.panel);
                    element
                })
                .children(active_view),
        )
        .on_prepainted(move |b, window, _| capture.set(window.element_to_window(b)))
        .can_drop(move |value, _, _| {
            value
                .downcast_ref::<PanelDrag>()
                .is_some_and(|drag| drag.owner == accepts)
        })
        .on_drag_move(move |event: &gpui::DragMoveEvent<PanelDrag>, _, cx| {
            if event.drag(cx).owner != owner.entity_id() {
                return;
            }
            let target = drop_placement(id, count, bounds.get(), event.event.position);
            owner.update(cx, |state, cx| {
                if state.drop_target.as_ref() != Some(&target) {
                    state.drop_target = Some(target);
                    cx.notify();
                }
            });
        })
        .on_drop(move |drag: &PanelDrag, window, cx| {
            drop_owner.update(cx, |state, cx| {
                let target = drop_placement(id, count, drop_bounds.get(), window.mouse_position());
                let result = state.place(&drag.panel, target, window, cx);
                report(result, cx);
            })
        });
    if let Some(target) = state
        .read(cx)
        .drop_target
        .as_ref()
        .filter(|_| cx.has_active_drag())
    {
        let (target_id, side) = match target {
            DockPlacement::Tab { group, .. } => (*group, None),
            DockPlacement::Split { group, side } => (*group, Some(*side)),
        };
        if target_id == id {
            let mut indicator =
                div()
                    .absolute()
                    .inset_0()
                    .pointer_interactive(false)
                    .map(|mut element| {
                        element.style().refine(&appearance.drop_indicator);
                        element
                    });
            match side {
                Some(DockSide::Left) => indicator = indicator.w(gpui::relative(0.5)),
                Some(DockSide::Right) => indicator = indicator.left(gpui::relative(0.5)),
                Some(DockSide::Top) => indicator = indicator.h(gpui::relative(0.5)),
                Some(DockSide::Bottom) => indicator = indicator.top(gpui::relative(0.5)),
                None => {}
            }
            group = group.child(indicator);
        }
    }
    let _ = window;
    group.into_any_element()
}
fn drop_placement(
    group: DockNodeId,
    count: usize,
    bounds: Bounds<Pixels>,
    point: Point<Pixels>,
) -> DockPlacement {
    let x = (point.x - bounds.origin.x) / bounds.size.width;
    let y = (point.y - bounds.origin.y) / bounds.size.height;
    let side = if x < 0.2 {
        Some(DockSide::Left)
    } else if x > 0.8 {
        Some(DockSide::Right)
    } else if y < 0.2 {
        Some(DockSide::Top)
    } else if y > 0.8 {
        Some(DockSide::Bottom)
    } else {
        None
    };
    match side {
        Some(side) => DockPlacement::Split { group, side },
        None => DockPlacement::Tab {
            group,
            index: count,
        },
    }
}

#[cfg(test)]
mod tests;
