use gpui::{AnyElement, IntoElement, Refineable, StyleRefinement, Styled};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuSurfaceKind {
    Root,
    Submenu,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRowKind {
    Command,
    Checkbox { checked: bool },
    Radio { checked: bool },
    Submenu { open: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuRowState {
    pub kind: MenuRowKind,
    pub highlighted: bool,
    pub disabled: bool,
    pub inset: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuIndicatorKind {
    Checkbox,
    Radio,
    Submenu,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuIndicatorPlacement {
    Leading,
    Trailing,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuGroupLabelState {
    pub inset: bool,
}

/// Source-owned styles for the parts assembled by a native command row.
#[derive(Clone)]
pub struct MenuRowAppearance {
    pub row: StyleRefinement,
    pub label: StyleRefinement,
    pub icon: StyleRefinement,
    pub shortcut: StyleRefinement,
    pub indicator: StyleRefinement,
    pub indicator_placement: MenuIndicatorPlacement,
}
impl Default for MenuRowAppearance {
    fn default() -> Self {
        Self {
            row: StyleRefinement::default(),
            label: StyleRefinement::default(),
            icon: StyleRefinement::default(),
            shortcut: StyleRefinement::default(),
            indicator: StyleRefinement::default(),
            indicator_placement: MenuIndicatorPlacement::Trailing,
        }
    }
}

/// Provides appearance and fresh glyphs without owning input or command values.
#[derive(Clone)]
pub struct MenuAppearance {
    pub(super) surface: Rc<dyn Fn(MenuSurfaceKind) -> StyleRefinement>,
    pub(super) row: Rc<dyn Fn(MenuRowState) -> MenuRowAppearance>,
    pub(super) group: StyleRefinement,
    pub(super) group_label: Rc<dyn Fn(MenuGroupLabelState) -> StyleRefinement>,
    pub(super) separator: StyleRefinement,
    pub(super) indicator: Option<Rc<dyn Fn(MenuIndicatorKind) -> AnyElement>>,
}
impl MenuAppearance {
    pub fn new(
        surface: impl Fn(MenuSurfaceKind) -> StyleRefinement + 'static,
        row: impl Fn(MenuRowState) -> MenuRowAppearance + 'static,
    ) -> Self {
        Self {
            surface: Rc::new(surface),
            row: Rc::new(row),
            group: StyleRefinement::default(),
            group_label: Rc::new(|_| StyleRefinement::default()),
            separator: StyleRefinement::default(),
            indicator: None,
        }
    }
    pub fn group_style(mut self, style: StyleRefinement) -> Self {
        self.group = style;
        self
    }
    pub fn group_label_style(
        mut self,
        style: impl Fn(MenuGroupLabelState) -> StyleRefinement + 'static,
    ) -> Self {
        self.group_label = Rc::new(style);
        self
    }
    pub fn separator_style(mut self, style: StyleRefinement) -> Self {
        self.separator = style;
        self
    }
    pub fn indicator(mut self, render: impl Fn(MenuIndicatorKind) -> AnyElement + 'static) -> Self {
        self.indicator = Some(Rc::new(render));
        self
    }
}

/// Data and fresh leading artwork; no element is cloned across rendering frames.
#[derive(Clone)]
pub(super) struct RowData {
    pub appearance: Option<Rc<dyn Fn(MenuRowState, MenuRowAppearance) -> MenuRowAppearance>>,
    pub inset: bool,
    pub shortcut: Option<gpui::SharedString>,
    pub icon: Option<Rc<dyn Fn(&StyleRefinement) -> AnyElement>>,
    pub icon_with_state: Option<MenuIconRenderer>,
}
impl Default for RowData {
    fn default() -> Self {
        Self {
            appearance: None,
            inset: false,
            shortcut: None,
            icon: None,
            icon_with_state: None,
        }
    }
}
impl RowData {
    pub fn presentation(
        &self,
        facts: MenuRowState,
        global: Option<&MenuAppearance>,
    ) -> Option<MenuRowAppearance> {
        let defaults = global.map(|appearance| (appearance.row)(facts));
        match &self.appearance {
            Some(appearance) => Some(appearance(facts, defaults.unwrap_or_default())),
            None => defaults,
        }
    }
    pub fn icon<E: IntoElement + Styled + 'static>(&mut self, render: impl Fn() -> E + 'static) {
        self.icon = Some(Rc::new(move |defaults| {
            let mut icon = render();
            let caller = icon.style().clone();
            let mut resolved = defaults.clone();
            resolved.refine(&caller);
            *icon.style() = resolved;
            icon.into_any_element()
        }));
    }
}

/// Keeps the visual group caption out of AX while the owner supplies its name.
pub(super) struct GroupLabel(pub AnyElement);
impl IntoElement for GroupLabel {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl gpui::Element for GroupLabel {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<gpui::ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> (gpui::LayoutId, ()) {
        (
            window.with_a11y_hidden_content(|window| self.0.request_layout(window, cx)),
            (),
        )
    }
    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        window.with_a11y_hidden_content(|window| self.0.prepaint(window, cx));
    }
    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        window.with_a11y_hidden_content(|window| self.0.paint(window, cx));
    }
}

/// A measured command row registered by its native menu owner.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuRowPresentation {
    pub id: gpui::ElementId,
    pub bounds: Option<gpui::Bounds<gpui::Pixels>>,
    pub kind: MenuRowKind,
    pub enabled: bool,
}

/// Native facts shared by row visuals and decorative popup layers.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuListPresentation {
    pub owner_id: gpui::ElementId,
    pub rows: Rc<[MenuRowPresentation]>,
    pub decorative_active_id: Option<gpui::ElementId>,
    pub focused: Option<gpui::ElementId>,
    pub keyboard_focused: Option<gpui::ElementId>,
    pub keyboard_origin: bool,
    pub pointer_position: Option<gpui::Point<gpui::Pixels>>,
    pub viewport_bounds: gpui::Bounds<gpui::Pixels>,
    pub open: bool,
    pub open_session: u64,
}

/// Facts for a fresh icon owned by a registered native command row.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuIconPresentation {
    pub owner_id: gpui::ElementId,
    pub id: gpui::ElementId,
    pub kind: MenuRowKind,
    pub disabled: bool,
    pub decorative_active: bool,
    pub initially_checked: bool,
    pub open_session: u64,
}

pub(super) type MenuIconRenderer = Rc<
    dyn Fn(&MenuIconPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement,
>;
pub(super) type MenuLayer = Rc<
    dyn Fn(&MenuListPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement,
>;

/// Fresh, inert decorative layers; native focus and activation remain independent.
#[derive(Clone, Default)]
pub struct MenuListLayers {
    pub(super) behind: Option<MenuLayer>,
    pub(super) above: Option<MenuLayer>,
}
impl MenuListLayers {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn behind(
        mut self,
        render: impl Fn(&MenuListPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement
        + 'static,
    ) -> Self {
        self.behind = Some(Rc::new(render));
        self
    }
    pub fn above(
        mut self,
        render: impl Fn(&MenuListPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement
        + 'static,
    ) -> Self {
        self.above = Some(Rc::new(render));
        self
    }
}

/// Optional styling of native default parts, without changing the original appearance contract.
#[derive(Clone, Default)]
pub struct MenuPartsPresentation {
    pub(super) list_style: Option<StyleRefinement>,
    pub(super) row_transition: Option<gpui::StyleTransition>,
    pub(super) label_transition: Option<gpui::StyleTransition>,
    pub(super) decorative_active_row:
        Option<Rc<dyn Fn(&MenuListPresentation) -> Option<gpui::ElementId>>>,
    pub(super) row: Option<Rc<dyn Fn(&MenuIconPresentation, MenuRowAppearance) -> MenuRowAppearance>>,
    pub(super) indicator: Option<MenuIconRenderer>,
}
impl MenuPartsPresentation {
    pub fn new() -> Self {
        Self::default()
    }
    /// Styles an interior scroll list while the native outer surface retains its paint and role.
    pub fn list_style(mut self, style: StyleRefinement) -> Self {
        self.list_style = Some(style);
        self
    }
    pub fn row_transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.row_transition = Some(transition);
        self
    }
    pub fn label_transition(mut self, transition: gpui::StyleTransition) -> Self {
        self.label_transition = Some(transition);
        self
    }
    pub fn decorative_active_row(
        mut self,
        project: impl Fn(&MenuListPresentation) -> Option<gpui::ElementId> + 'static,
    ) -> Self {
        self.decorative_active_row = Some(Rc::new(project));
        self
    }
    pub fn row(
        mut self,
        render: impl Fn(&MenuIconPresentation, MenuRowAppearance) -> MenuRowAppearance + 'static,
    ) -> Self {
        self.row = Some(Rc::new(render));
        self
    }
    pub fn indicator(
        mut self,
        render: impl Fn(&MenuIconPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement
        + 'static,
    ) -> Self {
        self.indicator = Some(Rc::new(render));
        self
    }
}
