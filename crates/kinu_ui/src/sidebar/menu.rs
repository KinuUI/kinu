use crate::{Button, ChoiceFocus, choice_entries};
use crate::collapsible::{CollapsiblePanel, Disclosure, PanelRetention, PanelTransition};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Div, ElementId, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, Pixels, Point, Refineable, RenderOnce, Role, SharedString,
    Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
};
use std::{cell::Cell, collections::{HashMap, HashSet}, rc::Rc, time::Instant};

/// How navigation rows participate in Tab and arrow-key traversal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarMenuNavigation {
    /// Every enabled row is an ordinary Tab stop. Arrows remain available to the app.
    Tab,
    /// Current pages are Tab stops; with no current page, the first enabled row is.
    /// Arrows wrap over visible enabled rows without activating or expanding them.
    Roving,
}

/// The caller-selected presentation of navigation rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarMenuDisplay {
    Full,
    /// Labels and secondary actions are hidden; only root navigation rows remain.
    /// Every row retains its explicit accessibility name.
    Icons,
}

/// Editable trailing-label clearance for ordinary and revealed row actions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SidebarMenuSuffixSpacing {
    pub resting: Pixels,
    pub revealed: Pixels,
}

enum RowContent {
    Element(AnyElement),
    Render(Box<dyn FnOnce(&SidebarMenuRowFacts, &mut Window, &mut App) -> AnyElement>),
}

impl RowContent {
    fn render(self, facts: &SidebarMenuRowFacts, window: &mut Window, cx: &mut App) -> AnyElement {
        match self {
            Self::Element(element) => element,
            Self::Render(render) => render(facts, window, cx),
        }
    }
}

/// A caller-owned navigation row. Child visibility is controlled by `expanded`.
pub struct SidebarMenuItem {
    id: ElementId,
    label: SharedString,
    accessibility_label: Option<SharedString>,
    selected: bool,
    navigation_link: bool,
    disabled: bool,
    expanded: Option<bool>,
    icon: Option<RowContent>,
    suffix: Option<RowContent>,
    suffix_spacing: Option<SidebarMenuSuffixSpacing>,
    children: Vec<SidebarMenuItem>,
    activation: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}
impl SidebarMenuItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), label: label.into(), accessibility_label: None, selected: false, navigation_link: false, disabled: false,
            expanded: None, icon: None, suffix: None, suffix_spacing: None, children: Vec::new(), activation: None,
        }
    }
    /// Sets the spoken name independently of the visible navigation label.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into()); self
    }
    /// Gives an application-owned navigation target link semantics and Enter activation.
    /// The caller's on_click handles navigation; no external URL is opened implicitly.
    pub fn navigation_link(mut self) -> Self { self.navigation_link = true; self }
    pub fn selected(mut self, selected: bool) -> Self { self.selected = selected; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn expanded(mut self, expanded: bool) -> Self { self.expanded = Some(expanded); self }
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(RowContent::Element(icon.into_any_element())); self
    }
    /// Builds the leading icon from this row's selection, pointer and focus state.
    pub fn icon_with(mut self, render: impl FnOnce(&SidebarMenuRowFacts, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.icon = Some(RowContent::Render(Box::new(render))); self
    }
    /// Places caller-owned secondary actions beside the row, outside its arrow-key scope.
    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(RowContent::Element(suffix.into_any_element())); self
    }
    /// Builds secondary content from this row's own pointer and focus state.
    /// Keep always-visible badges separate from conditionally revealed actions.
    pub fn suffix_with(mut self, render: impl FnOnce(&SidebarMenuRowFacts, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.suffix = Some(RowContent::Render(Box::new(render))); self
    }
    /// Reserves label space without reducing the primary control's full-row bounds.
    pub fn suffix_spacing(mut self, spacing: SidebarMenuSuffixSpacing) -> Self {
        assert!(f32::from(spacing.resting).is_finite() && f32::from(spacing.revealed).is_finite()
            && spacing.resting >= gpui::px(0.) && spacing.revealed >= gpui::px(0.),
            "SidebarMenu suffix spacing must be finite and nonnegative: {spacing:?}");
        self.suffix_spacing = Some(spacing); self
    }
    pub fn child(mut self, item: SidebarMenuItem) -> Self { self.children.push(item); self }
    pub fn on_click(mut self, activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.activation = Some(Rc::new(activate)); self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidebarMenuRowFacts {
    pub id: ElementId,
    pub label: SharedString,
    pub level_id: ElementId,
    pub depth: usize,
    pub display: SidebarMenuDisplay,
    pub visible: bool,
    pub selected: bool,
    pub disabled: bool,
    pub expanded: Option<bool>,
    pub has_children: bool,
    /// Whether this row was configured with a leading icon or icon renderer.
    pub has_icon: bool,
    /// Whether the pointer is inside this row strip, including its secondary content.
    /// Expanded child rows are outside this strip.
    pub hovered: bool,
    /// Whether this row or its secondary content contains keyboard focus.
    pub focus_within: bool,
    pub focused: bool,
    pub focus_visible: bool,
    pub decorative_active: bool,
    /// Optional resolved label clearance; independent of the primary hit area.
    pub suffix_inset: Option<Pixels>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarMenuRowPresentation {
    pub id: ElementId,
    pub level_id: ElementId,
    pub depth: usize,
    pub bounds: Option<Bounds<Pixels>>,
    pub selected: bool,
    pub enabled: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarMenuListPresentation {
    pub rows: Rc<[SidebarMenuRowPresentation]>,
    pub bounds: Bounds<Pixels>,
    pub pointer_position: Option<Point<Pixels>>,
    pub focused_id: Option<ElementId>,
    pub focus_visible: bool,
    pub decorative_active_id: Option<ElementId>,
}
type ListLayer = Rc<dyn Fn(&SidebarMenuListPresentation, &mut Window, &mut App) -> AnyElement>;
type Projection = Rc<dyn Fn(&SidebarMenuListPresentation) -> Option<ElementId>>;
/// Decorative list layers receive measured row facts; they never own navigation or selection.
#[derive(Clone, Default)]
pub struct SidebarMenuPresentation {
    behind: Option<ListLayer>,
    above: Option<ListLayer>,
    decoration: Option<Projection>,
}
impl SidebarMenuPresentation {
    pub fn new() -> Self { Self::default() }
    pub fn behind(mut self, render: impl Fn(&SidebarMenuListPresentation, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.behind = Some(Rc::new(render)); self
    }
    pub fn above(mut self, render: impl Fn(&SidebarMenuListPresentation, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.above = Some(Rc::new(render)); self
    }
    pub fn decorative_active_row(mut self, project: impl Fn(&SidebarMenuListPresentation) -> Option<ElementId> + 'static) -> Self {
        self.decoration = Some(Rc::new(project)); self
    }
}
/// Explicit identity and activation capability for a descriptive row decoration.
#[derive(Clone)]
pub struct SidebarMenuRowTooltipOwner {
    pub focus: FocusHandle,
    pub accessibility_id: SharedString,
    pub actions: crate::tooltip::TooltipActions,
}
type TooltipRenderer = Rc<dyn Fn(&SidebarMenuRowFacts, &SidebarMenuRowTooltipOwner, AnyElement) -> AnyElement>;
type TooltipDecoration = (TooltipRenderer, SidebarMenuRowTooltipOwner);
fn decorate_tooltip(decoration: Option<&TooltipDecoration>, facts: &SidebarMenuRowFacts, primary: AnyElement) -> AnyElement {
    match decoration { Some((render, owner)) => render(facts, owner, primary), None => primary }
}
type RowRenderer = Rc<dyn Fn(&SidebarMenuRowFacts, Button, &mut Window, &mut App) -> Button>;
type RowLayoutRenderer = Rc<dyn Fn(&SidebarMenuRowFacts, AnyElement, Option<AnyElement>) -> AnyElement>;
type LabelRenderer = Rc<dyn Fn(&SidebarMenuRowFacts, &mut Window, &mut App) -> AnyElement>;

struct Section {
    title: SharedString,
    items: Vec<SidebarMenuItem>,
}
enum Entry {
    Item(SidebarMenuItem),
    Section(Section),
}
#[derive(Clone)]
struct Descriptor {
    id: ElementId,
    label: SharedString,
    level: ElementId,
    depth: usize,
    ancestors: Vec<ElementId>,
    selected: bool,
    disabled: bool,
    expanded: Option<bool>,
    has_children: bool,
    visible: bool,
}
fn validate_items(items: &[SidebarMenuItem], ids: &mut HashSet<ElementId>) {
    for item in items {
        assert!(ids.insert(item.id.clone()), "SidebarMenu row IDs must be unique, received {} twice", item.id);
        assert!(item.children.is_empty() || item.expanded.is_some(), "SidebarMenu row {} has children but no controlled expanded value", item.id);
        validate_items(&item.children, ids);
    }
}
fn describe_items(items: &[SidebarMenuItem], level: &ElementId, ancestors: &[ElementId], disabled: bool, visible: bool, rows: &mut Vec<Descriptor>) {
    for item in items {
        rows.push(Descriptor {
            id: item.id.clone(), label: item.label.clone(), level: level.clone(),
            depth: ancestors.len(), ancestors: ancestors.to_vec(), selected: item.selected,
            disabled: disabled || item.disabled, expanded: item.expanded, has_children: !item.children.is_empty(), visible,
        });
        if !item.children.is_empty() {
            let mut parents = ancestors.to_vec(); parents.push(item.id.clone());
            describe_items(&item.children, &item.id, &parents, disabled, visible && item.expanded == Some(true), rows);
        }
    }
}
fn tab_stops(rows: &[Descriptor], navigation: SidebarMenuNavigation) -> Vec<bool> {
    let has_current = rows.iter().any(|row| row.visible && row.selected && !row.disabled);
    let first = rows.iter().position(|row| row.visible && !row.disabled);
    rows.iter().enumerate().map(|(index, row)| {
        row.visible && !row.disabled && match navigation {
            SidebarMenuNavigation::Tab => true,
            SidebarMenuNavigation::Roving => if has_current { row.selected } else { first == Some(index) },
        }
    }).collect()
}
fn repair_target(old: &Descriptor, rows: &[Descriptor]) -> Option<usize> {
    rows.iter().position(|row| row.visible && row.id == old.id && !row.disabled)
        .or_else(|| old.ancestors.iter().rev().find_map(|id| rows.iter().position(|row| row.visible && &row.id == id && !row.disabled)))
        .or_else(|| rows.iter().position(|row| row.visible && row.selected && !row.disabled))
        .or_else(|| rows.iter().position(|row| row.visible && !row.disabled))
}
struct Registration {
    descriptor: Descriptor,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    focus: FocusHandle,
}
use crate::collapsible::BranchOpacity;

struct Runtime {
    rows: Vec<Registration>,
    bounds: Bounds<Pixels>,
    pointer: Option<Point<Pixels>>,
    decorative_active: Option<ElementId>,
    branch_opacity: HashMap<ElementId, BranchOpacity>,
    display: SidebarMenuDisplay,
}
impl Runtime {
    fn snapshot(&self, active: Option<ElementId>, window: &Window) -> SidebarMenuListPresentation {
        SidebarMenuListPresentation {
            rows: self.rows.iter().filter(|row| row.descriptor.visible).map(|row| SidebarMenuRowPresentation {
                id: row.descriptor.id.clone(), level_id: row.descriptor.level.clone(), depth: row.descriptor.depth,
                bounds: row.bounds.get(), selected: row.descriptor.selected, enabled: !row.descriptor.disabled,
            }).collect(),
            bounds: self.bounds, pointer_position: self.pointer,
            focused_id: self.rows.iter().find(|row| row.descriptor.visible && row.focus.is_focused(window)).map(|row| row.descriptor.id.clone()),
            focus_visible: window.last_input_was_keyboard(), decorative_active_id: active,
        }
    }
    fn project(&mut self, presentation: &SidebarMenuPresentation, window: &Window) -> bool {
        let facts = self.snapshot(self.decorative_active.clone(), window);
        let next = presentation.decoration.as_ref().and_then(|project| project(&facts));
        assert!(next.as_ref().is_none_or(|id| self.rows.iter().any(|row| row.descriptor.visible && &row.descriptor.id == id && !row.descriptor.disabled)),
            "SidebarMenu decorative projection must identify an enabled visible row: {next:?}");
        if next == self.decorative_active { false } else { self.decorative_active = next; true }
    }
}

/// An explicitly registered navigation tree with controlled current pages and expansion.
///
/// Slots style native rows without taking ownership of input, roles, or focus.
/// IDs preserve focus across reordering. Closing a branch returns hidden focus to its
/// nearest enabled visible ancestor; removing a focused row returns focus to the current page.
#[derive(IntoElement)]
pub struct SidebarMenu {
    id: ElementId,
    element: Stateful<Div>,
    entries: Vec<Entry>,
    navigation: SidebarMenuNavigation,
    display: SidebarMenuDisplay,
    branch_transition: PanelTransition,
    branch_exit_transition: PanelTransition,
    branch_style: StyleRefinement,
    list_style: StyleRefinement,
    branch_list_style: StyleRefinement,
    branch_fade: Option<crate::PopupFade>,
    disabled: bool,
    hover_enabled: bool,
    row_renderer: Option<RowRenderer>,
    tooltip_renderer: Option<TooltipRenderer>,
    row_layout: Option<RowLayoutRenderer>,
    label_renderer: Option<LabelRenderer>,
    presentation: Option<SidebarMenuPresentation>,
}
impl SidebarMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self { element: div().id(id.clone()).relative().flex().flex_col(), id,
            entries: Vec::new(), navigation: SidebarMenuNavigation::Tab, display: SidebarMenuDisplay::Full, branch_transition: PanelTransition::Instant, branch_exit_transition: PanelTransition::Instant, branch_style: StyleRefinement::default(), list_style: StyleRefinement::default(), branch_list_style: StyleRefinement::default(), branch_fade: None, disabled: false,
            hover_enabled: true, row_renderer: None, tooltip_renderer: None, row_layout: None, label_renderer: None, presentation: None }
    }
    pub fn item(mut self, item: SidebarMenuItem) -> Self { self.entries.push(Entry::Item(item)); self }
    pub fn section(mut self, title: impl Into<SharedString>, items: Vec<SidebarMenuItem>) -> Self {
        self.entries.push(Entry::Section(Section { title: title.into(), items })); self
    }
    pub fn navigation(mut self, navigation: SidebarMenuNavigation) -> Self { self.navigation = navigation; self }
    pub fn display(mut self, display: SidebarMenuDisplay) -> Self { self.display = display; self }
    /// Animates a branch's own controlled opening. Remeasurement caused by
    /// descendants snaps through the existing disclosure height engine.
    pub fn branch_transition(mut self, transition: PanelTransition) -> Self { self.branch_transition = transition; self }
    /// Sets the height transition for the branch's own controlled closing.
    /// Keeping enter and exit separate supports spring entry and crisp tween exit.
    pub fn branch_exit_transition(mut self, transition: PanelTransition) -> Self { self.branch_exit_transition = transition; self }
    /// Applies editable spacing and border presentation to each child-list panel.
    pub fn branch_style(mut self, style: StyleRefinement) -> Self { self.branch_style = style; self }
    /// Applies editable layout to each root list, independently of section spacing.
    pub fn list_style(mut self, style: StyleRefinement) -> Self { self.list_style = style; self }
    /// Applies editable layout to each nested list, inside its child-list panel.
    pub fn branch_list_style(mut self, style: StyleRefinement) -> Self { self.branch_list_style = style; self }
    /// Fades a branch only when its own controlled expansion changes.
    pub fn branch_fade(mut self, fade: crate::PopupFade) -> Self {
        assert!(fade.initial_opacity.is_finite() && (0. ..=1.).contains(&fade.initial_opacity),
            "SidebarMenu branch initial opacity must be between zero and one, received {}", fade.initial_opacity);
        self.branch_fade = Some(fade); self
    }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    /// Freezes the decorative pointer projection while a caller-owned anchored popup is open.
    pub fn hover_enabled(mut self, enabled: bool) -> Self { self.hover_enabled = enabled; self }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.element = self.element.aria_label(label); self
    }
    pub fn row_presentation(mut self, render: impl Fn(&SidebarMenuRowFacts, Button, &mut Window, &mut App) -> Button + 'static) -> Self {
        self.row_renderer = Some(Rc::new(render)); self
    }
    /// Arranges the native primary control and independent trailing content.
    /// Roles, activation and arrow-key handling remain on the primary control.
    /// The surrounding row strip owns hover, focus-within and overlay geometry.
    pub fn row_layout(mut self, render: impl Fn(&SidebarMenuRowFacts, AnyElement, Option<AnyElement>) -> AnyElement + 'static) -> Self {
        self.row_layout = Some(Rc::new(render)); self
    }
    /// Decorates the already-rendered primary control with a native tooltip.
    /// Registration retains its existing focus, role and activation owner.
    /// The returned Tooltip must register the supplied capability with Tooltip::actions.
    pub fn row_tooltip(mut self, render: impl Fn(&SidebarMenuRowFacts, &SidebarMenuRowTooltipOwner, AnyElement) -> AnyElement + 'static) -> Self {
        self.tooltip_renderer = Some(Rc::new(render)); self
    }
    pub fn label_presentation(mut self, render: impl Fn(&SidebarMenuRowFacts, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.label_renderer = Some(Rc::new(render)); self
    }
    pub fn presentation(mut self, presentation: SidebarMenuPresentation) -> Self {
        self.presentation = Some(presentation); self
    }
}
impl Styled for SidebarMenu {
    fn style(&mut self) -> &mut StyleRefinement { self.element.style() }
}

struct RowInteraction {
    hovered: bool,
    focus: FocusHandle,
    _subscriptions: Vec<gpui::Subscription>,
    tooltip: Option<crate::tooltip::TooltipActions>,
}

fn row_line(
    id: ElementId,
    interaction: gpui::Entity<RowInteraction>,
    content: AnyElement,
    focus: FocusHandle,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
) -> AnyElement {
    div().id((id, "sidebar-menu-row-strip"))
        .focus_scope(&focus).w_full().child(content)
        .on_prepainted(move |measured, window, _| bounds.set(Some(window.element_to_window(measured))))
        .on_hover(move |hovered, _, cx| interaction.update(cx, |state, cx| {
            if state.hovered != *hovered {
                state.hovered = *hovered;
                cx.notify();
            }
        }))
        .into_any_element()
}

fn row_content(
    layout: Option<&RowLayoutRenderer>,
    facts: &SidebarMenuRowFacts,
    primary: AnyElement,
    suffix: Option<AnyElement>,
) -> AnyElement {
    if let Some(layout) = layout {
        layout(facts, primary, suffix)
    } else {
        let mut line = div().flex().items_center().child(primary);
        if let Some(suffix) = suffix { line = line.child(div().flex_none().child(suffix)); }
        line.into_any_element()
    }
}

struct Rows<'a> {
    identity: gpui::EntityId,
    descriptors: &'a [Descriptor],
    entries: Rc<[ChoiceFocus<ElementId>]>,
    stops: &'a [bool],
    registrations: &'a [Registration],
    navigation: SidebarMenuNavigation,
    display: SidebarMenuDisplay,
    branch_transition: PanelTransition,
    branch_exit_transition: PanelTransition,
    branch_style: StyleRefinement,
    list_style: StyleRefinement,
    branch_list_style: StyleRefinement,
    branch_opacity: &'a HashMap<ElementId, f32>,
    row_renderer: Option<RowRenderer>,
    tooltip_renderer: Option<TooltipRenderer>,
    row_layout: Option<RowLayoutRenderer>,
    label_renderer: Option<LabelRenderer>,
    active: Option<ElementId>,
    index: usize,
}
impl Rows<'_> {
    fn list(&mut self, items: Vec<SidebarMenuItem>, level: ElementId, depth: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        let mut list = div().id((level.clone(), "list")).accessibility_id(format!("kinu-sidebar-menu-{:?}-{level}", self.identity))
            .role(Role::List).flex().flex_col();
        list.style().refine(if depth == 0 { &self.list_style } else { &self.branch_list_style });
        for item in items {
            let index = self.index; self.index += 1;
            let descriptor = &self.descriptors[index];
            let entry = &self.entries[index];
            let interaction = window.use_keyed_state((item.id.clone(), "sidebar-menu-row-interaction"), cx, |window, cx| {
                let focus = cx.focus_handle().tab_stop(false);
                let subscriptions = vec![
                    cx.on_focus_in(&focus, window, |_, _, cx| cx.notify()),
                    cx.on_focus_out(&focus, window, |_, _, _, cx| cx.notify()),
                ];
                RowInteraction { hovered: false, focus, _subscriptions: subscriptions, tooltip: None }
            });
            let tooltip = if let Some(render) = &self.tooltip_renderer {
                let actions = interaction.update(cx, |state, _| {
                    if state.tooltip.is_none() { state.tooltip = Some(crate::tooltip::TooltipActions::new()); }
                    state.tooltip.as_ref().expect("Registered row tooltip has an activation capability").clone()
                });
                Some((render.clone(), SidebarMenuRowTooltipOwner {
                    focus: entry.focus.clone(),
                    accessibility_id: format!("kinu-sidebar-menu-row-{:?}", interaction.entity_id()).into(),
                    actions,
                }))
            } else {
                interaction.update(cx, |state, _| state.tooltip = None);
                None
            };
            let facts = SidebarMenuRowFacts {
                id: descriptor.id.clone(), label: descriptor.label.clone(), level_id: descriptor.level.clone(),
                depth: descriptor.depth, display: self.display, visible: descriptor.visible, selected: descriptor.selected, disabled: descriptor.disabled,
                expanded: descriptor.expanded, has_children: descriptor.has_children, has_icon: item.icon.is_some(),
                hovered: interaction.read(cx).hovered,
                focus_within: interaction.read(cx).focus.contains_focused(window, cx),
                focused: entry.focus.is_focused(window),
                focus_visible: entry.focus.is_focused(window) && window.last_input_was_keyboard(),
                decorative_active: self.active.as_ref() == Some(&descriptor.id),
                suffix_inset: item.suffix_spacing.map(|spacing| {
                    if interaction.read(cx).hovered || interaction.read(cx).focus.contains_focused(window, cx) {
                        spacing.revealed
                    } else { spacing.resting }
                }),
            };
            let label = if self.display == SidebarMenuDisplay::Full {
                Some(match &self.label_renderer {
                    Some(render) => render(&facts, window, cx),
                    None => div().min_w_0().flex_1().overflow_hidden().child(item.label).into_any_element(),
                })
            } else { None };
            let accessible_label = item.accessibility_label.clone().unwrap_or_else(|| facts.label.clone());
            let mut button = Button::new(item.id.clone()).accessibility_label(accessible_label.clone())
                .disabled(descriptor.disabled).track_focus(&entry.focus).tab_stop(self.stops[index])
                .flex().items_center().min_w_0().flex_1();
            if let Some(icon) = item.icon { button = button.child(div().flex_none().child(icon.render(&facts, window, cx))); }
            if let Some(label) = label { button = button.child(label); }
            if let Some(activate) = item.activation {
                button = button.on_click(move |event, window, cx| activate(event, window, cx));
            }
            if let Some(render) = &self.row_renderer { button = render(&facts, button, window, cx); }
            // Semantics and input ownership are applied after the editable visual slot.
            button.control = button.control.disabled(descriptor.disabled).track_focus(&entry.focus).tab_stop(self.stops[index]);
            button.control.element = button.control.element.aria_label(accessible_label);
            if let Some((_, owner)) = &tooltip {
                button.control.element = button.control.element.accessibility_id(owner.accessibility_id.clone());
                let activation = button.control.activation.take();
                let actions = owner.actions.clone();
                button.control.activation = Some(Rc::new(move |event, window, cx| {
                    if let Some(activate) = &activation { activate(event, window, cx); }
                    actions.trigger_press(window, cx).expect("A rendered Sidebar row has a mounted tooltip activation owner");
                }));
            }
            if facts.selected { button.control.element = button.control.element.aria_current(gpui::accesskit::AriaCurrent::Page); }
            if !facts.has_children {
                if let Some(expanded) = facts.expanded {
                    button.control.element = button.control.element.aria_expanded(expanded && self.display == SidebarMenuDisplay::Full && facts.visible);
                }
            }
            if self.navigation == SidebarMenuNavigation::Roving {
                let targets = self.entries.clone();
                button.control = crate::choice_navigation_control(button.control, gpui::Orientation::Vertical, window, cx,
                    move |direction, window, cx| {
                        if let Some(next) = crate::choice_neighbor(&targets, index, direction) {
                            targets[next].focus.focus(window, cx); window.refresh();
                        }
                    });
                if !entry.disabled && entry.focus.is_focused(window) {
                    button.control.element = button.control.element.key_context("KinuChoiceVertical KinuChoiceHorizontal");
                }
            }
            let bounds = self.registrations[index].bounds.clone();
            let role = if item.navigation_link || facts.depth > 0 { Role::Link } else { Role::Button };
            let suffix = if self.display == SidebarMenuDisplay::Full {
                item.suffix.map(|suffix| suffix.render(&facts, window, cx))
            } else { None };
            let row_focus = interaction.read(cx).focus.clone();
            let wrapper = if item.children.is_empty() {
                let row = button.render_with_role(role, window, cx);
                let primary = decorate_tooltip(tooltip.as_ref(), &facts, row.into_any_element());
                let content = row_content(self.row_layout.as_ref(), &facts, primary, suffix);
                let line = row_line(item.id.clone(), interaction, content, row_focus, bounds);
                div().id((item.id.clone(), "sidebar-menu-item")).role(Role::ListItem).flex().flex_col().child(line)
            } else {
                let open = self.display == SidebarMenuDisplay::Full && item.expanded == Some(true);
                let opacity = *self.branch_opacity.get(&item.id).expect("registered branch opacity");
                let transition = if !facts.visible {
                    PanelTransition::Instant
                } else if open {
                    self.branch_transition
                } else {
                    self.branch_exit_transition
                };
                let mut panel = CollapsiblePanel::new(PanelRetention::Unmount).transition(transition);
                panel.style().refine(&self.branch_style);
                panel = panel.opacity(opacity).child(self.list(item.children, item.id.clone(), facts.depth + 1, window, cx));
                button.control.element = button.control.element.role(role);
                let row_id = item.id.clone();
                let layout = self.row_layout.clone();
                // The disclosure supplies its rendered trigger after owning its semantics.
                // Build the editable layout within that callback without moving input ownership.
                let trailing = suffix;
                let facts = facts.clone();
                let disclosure = Disclosure::new((item.id.clone(), "sidebar-menu-branch"), open, button.control, panel)
                    .trigger_layout(move |trigger| {
                        let primary = decorate_tooltip(tooltip.as_ref(), &facts, trigger);
                        let content = row_content(layout.as_ref(), &facts, primary, trailing);
                        row_line(row_id, interaction, content, row_focus, bounds)
                    })
                    .flex().flex_col();
                window.with_element_namespace(("sidebar-menu-owner", self.identity), |window| {
                    disclosure.render(crate::DisabledFocus::RetainCurrent, window, cx)
                }).role(Role::ListItem)
            };
            list = list.child(wrapper);
        }
        list.into_any_element()
    }
}
impl RenderOnce for SidebarMenu {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.disabled |= crate::fieldset::controls_disabled(window);
        let mut ids = HashSet::new();
        let mut descriptors = Vec::new();
        for entry in &self.entries {
            match entry {
                Entry::Item(item) => {
                    validate_items(std::slice::from_ref(item), &mut ids);
                    describe_items(std::slice::from_ref(item), &self.id, &[], self.disabled, true, &mut descriptors);
                }
                Entry::Section(section) => {
                    validate_items(&section.items, &mut ids);
                    describe_items(&section.items, &self.id, &[], self.disabled, true, &mut descriptors);
                }
            }
        }
        if self.display == SidebarMenuDisplay::Icons {
            for row in &mut descriptors { row.visible &= row.depth == 0; }
        }
        let runtime = window.use_keyed_state((self.id.clone(), "sidebar-menu-runtime"), cx, |_, _| Runtime {
            rows: Vec::new(), bounds: Bounds::default(), pointer: None, decorative_active: None, branch_opacity: HashMap::new(), display: self.display,
        });
        let repair = runtime.read(cx).rows.iter().find(|row| row.focus.is_focused(window))
            .filter(|old| !descriptors.iter().any(|row| row.visible && row.id == old.descriptor.id && !row.disabled))
            .and_then(|old| repair_target(&old.descriptor, &descriptors));
        let (identity, entries) = choice_entries(self.id.clone(), descriptors.iter().map(|row| (row.id.clone(), row.id.clone(), row.disabled || !row.visible)), window, cx);
        if let Some(target) = repair { entries[target].focus.focus(window, cx); }
        runtime.update(cx, |state, _| {
            state.rows = descriptors.iter().zip(entries.iter()).map(|(descriptor, entry)| Registration {
                bounds: state.rows.iter().find(|old| old.descriptor.id == descriptor.id)
                    .map(|old| old.bounds.clone()).unwrap_or_else(|| Rc::new(Cell::new(None))),
                descriptor: descriptor.clone(), focus: entry.focus.clone(),
            }).collect();
            if state.decorative_active.as_ref().is_some_and(|id| !state.rows.iter().any(|row| row.descriptor.visible && &row.descriptor.id == id && !row.descriptor.disabled)) {
                state.decorative_active = None;
            }
        });
        let now = Instant::now();
        let reduced = cx.reduce_motion();
        let display_changed = runtime.read(cx).display != self.display;
        runtime.update(cx, |state, _| {
            state.display = self.display;
            state.branch_opacity.retain(|id, _| descriptors.iter().any(|row| &row.id == id && row.has_children));
            for row in descriptors.iter().filter(|row| row.has_children) {
                let open = row.expanded == Some(true);
                state.branch_opacity.entry(row.id.clone()).or_insert_with(|| BranchOpacity::new(open))
                    .update(open, self.branch_fade.as_ref(), reduced || !row.visible || self.display == SidebarMenuDisplay::Icons, now);
            }
        });
        if runtime.read(cx).branch_opacity.values().any(|fade| fade.animating(now)) {
            let state = runtime.downgrade();
            window.on_next_frame(move |_, cx| {
                if let Some(state) = state.upgrade() { state.update(cx, |_, cx| cx.notify()); }
            });
        }
        let active = runtime.read(cx).decorative_active.clone();
        let stops = tab_stops(&descriptors, self.navigation);
        let registrations = runtime.read(cx).rows.iter().map(|row| Registration {
            descriptor: row.descriptor.clone(), bounds: row.bounds.clone(), focus: row.focus.clone(),
        }).collect::<Vec<_>>();
        let branch_opacity = runtime.read(cx).branch_opacity.iter().map(|(id, state)| (id.clone(), state.sample(now, reduced))).collect::<HashMap<_, _>>();
        let mut renderer = Rows { identity, descriptors: &descriptors, entries,
            stops: &stops, registrations: &registrations, navigation: self.navigation, display: self.display,
            branch_transition: if reduced || display_changed || self.display == SidebarMenuDisplay::Icons { PanelTransition::Instant } else { self.branch_transition },
            branch_exit_transition: if reduced || display_changed || self.display == SidebarMenuDisplay::Icons { PanelTransition::Instant } else { self.branch_exit_transition },
            branch_style: self.branch_style, list_style: self.list_style, branch_list_style: self.branch_list_style, branch_opacity: &branch_opacity,
            row_renderer: self.row_renderer, tooltip_renderer: self.tooltip_renderer, row_layout: self.row_layout, label_renderer: self.label_renderer, active: active.clone(), index: 0 };
        let mut element = self.element.role(Role::Navigation);
        let mut run = Vec::new();
        for (index, entry) in self.entries.into_iter().enumerate() {
            match entry {
                Entry::Item(item) => run.push(item),
                Entry::Section(section) => {
                    if let Some(first) = run.first() {
                        let list_id = (first.id.clone(), "root-run").into();
                        element = element.child(renderer.list(std::mem::take(&mut run), list_id, 0, window, cx));
                    }
                    let title: SharedString = format!("kinu-sidebar-section-{identity:?}-{index}").into();
                    let list_id = (self.id.clone(), format!("section-{index}")).into();
                    let mut group = div().id((self.id.clone(), format!("section-group-{index}"))).role(Role::Group);
                    if self.display == SidebarMenuDisplay::Full {
                        group = group.aria_labelled_by(title.clone()).child(
                            div().id((self.id.clone(), format!("section-heading-{index}")))
                                .role(Role::Heading).aria_level(3).accessibility_id(title).child(section.title));
                    } else { group = group.aria_label(section.title); }
                    element = element.child(group.child(renderer.list(section.items, list_id, 0, window, cx)));
                }
            }
        }
        if let Some(first) = run.first() {
            let list_id = (first.id.clone(), "root-run").into();
            element = element.child(renderer.list(run, list_id, 0, window, cx));
        }
        if let Some(presentation) = self.presentation {
            let pointer = runtime.clone(); let pointer_style = presentation.clone();
            let hover = runtime.clone(); let hover_style = presentation.clone();
            if self.hover_enabled {
                element = element.on_mouse_move(move |event, window, cx| {
                    pointer.update(cx, |state, cx| {
                        state.pointer = Some(event.position);
                        if state.project(&pointer_style, window) { cx.notify(); }
                    });
                }).on_hover(move |over, window, cx| {
                    hover.update(cx, |state, cx| {
                        state.pointer = over.then(|| window.mouse_position());
                        if state.project(&hover_style, window) { cx.notify(); }
                    });
                });
            }
            crate::popup::PresentationLayers {
                clip: crate::popup::PresentationLayerClip::Inherited,
                child: element.into_any_element(), behind: presentation.behind.clone(), above: presentation.above.clone(),
                snapshot: Rc::new(move |bounds, window, cx| runtime.update(cx, |state, cx| {
                    state.bounds = bounds;
                    let facts = state.snapshot(active.clone(), window);
                    if (self.hover_enabled || window.last_input_was_keyboard())
                        && state.project(&presentation, window)
                    {
                        cx.notify();
                    }
                    facts
                })),
            }.into_any_element()
        } else { element.into_any_element() }
    }
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
