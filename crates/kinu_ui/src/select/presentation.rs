use gpui::{AnyElement, Edges, Pixels, StyleRefinement, StyleTransition, px};
use std::rc::Rc;

/// Facts read while presenting a native select trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectTriggerState {
    pub placeholder: bool,
    pub disabled: bool,
    pub invalid: bool,
    pub open: bool,
}
#[derive(Clone, Default)]
pub struct SelectTriggerAppearance {
    pub base: StyleRefinement,
    pub hover: StyleRefinement,
    pub focus: StyleRefinement,
    pub disabled: StyleRefinement,
    pub transition: Option<StyleTransition>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectGlyph {
    Trigger,
    Indicator,
    ScrollUp,
    ScrollDown,
}

/// Palette-free styles and fresh decorative glyphs; selection and input stay native.
#[derive(Clone)]
pub struct SelectAppearance {
    pub trigger: Rc<dyn Fn(SelectTriggerState) -> SelectTriggerAppearance>,
    pub glyph: Rc<dyn Fn(SelectGlyph) -> AnyElement>,
    pub value: StyleRefinement,
    pub icon: StyleRefinement,
    pub popup: StyleRefinement,
    pub list: StyleRefinement,
    pub scroll_padding: Edges<Pixels>,
    pub group: StyleRefinement,
    pub group_label: StyleRefinement,
    pub item: StyleRefinement,
    pub item_text: StyleRefinement,
    pub item_highlighted: StyleRefinement,
    pub item_disabled: StyleRefinement,
    pub indicator: StyleRefinement,
    pub separator: StyleRefinement,
    pub scroll_arrow: StyleRefinement,
}
impl SelectAppearance {
    pub fn new(
        trigger: impl Fn(SelectTriggerState) -> SelectTriggerAppearance + 'static,
        glyph: impl Fn(SelectGlyph) -> AnyElement + 'static,
    ) -> Self {
        Self {
            trigger: Rc::new(trigger),
            glyph: Rc::new(glyph),
            value: StyleRefinement::default(),
            icon: StyleRefinement::default(),
            popup: StyleRefinement::default(),
            list: StyleRefinement::default(),
            scroll_padding: Edges::all(px(0.)),
            group: StyleRefinement::default(),
            group_label: StyleRefinement::default(),
            item: StyleRefinement::default(),
            item_text: StyleRefinement::default(),
            item_highlighted: StyleRefinement::default(),
            item_disabled: StyleRefinement::default(),
            indicator: StyleRefinement::default(),
            separator: StyleRefinement::default(),
            scroll_arrow: StyleRefinement::default(),
        }
    }
}

/// A registered native option; bounds are in window coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectRowPresentation {
    pub id: gpui::ElementId,
    pub bounds: Option<gpui::Bounds<Pixels>>,
    pub enabled: bool,
    pub selected: bool,
}

/// A snapshot resolved after the native viewport has completed prepaint.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectListPresentation {
    pub rows: Rc<[SelectRowPresentation]>,
    pub selected_ids: Rc<[gpui::ElementId]>,
    pub pointer_highlighted: Option<gpui::ElementId>,
    pub pointer_position: Option<gpui::Point<Pixels>>,
    pub decorative_active_id: Option<gpui::ElementId>,
    pub keyboard_focused: Option<gpui::ElementId>,
    pub keyboard_origin: bool,
    pub list_bounds: Option<gpui::Bounds<Pixels>>,
    pub viewport_bounds: gpui::Bounds<Pixels>,
    pub open: bool,
    pub open_session: u64,
}

pub(super) type ListLayer =
    Rc<dyn Fn(&SelectListPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement>;

/// Decorative layers receive native measurements and never participate in input or accessibility.
#[derive(Clone, Default)]
pub struct SelectListLayers {
    pub(super) behind: Option<ListLayer>,
    pub(super) above: Option<ListLayer>,
}
impl SelectListLayers {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn behind(
        mut self,
        render: impl Fn(&SelectListPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement
        + 'static,
    ) -> Self {
        self.behind = Some(Rc::new(render));
        self
    }
    pub fn above(
        mut self,
        render: impl Fn(&SelectListPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement
        + 'static,
    ) -> Self {
        self.above = Some(Rc::new(render));
        self
    }
}

/// Stable selection facts for a decorative indicator inside its registered option.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectIndicatorPresentation {
    pub selected: bool,
    pub initially_selected: bool,
    pub selection_revision: u64,
    pub open_session: u64,
}

/// Native facts for a decorative icon in a default select part.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectIconPresentation {
    pub id: gpui::ElementId,
    pub hovered: bool,
    pub selected: bool,
    pub highlighted: bool,
    pub disabled: bool,
    pub open: bool,
    pub decorative_active: bool,
}
impl SelectIconPresentation {
    pub fn new(
        id: gpui::ElementId,
        hovered: bool,
        selected: bool,
        highlighted: bool,
        disabled: bool,
        open: bool,
    ) -> Self {
        Self {
            id,
            hovered,
            selected,
            highlighted,
            disabled,
            open,
            decorative_active: false,
        }
    }
}
pub(super) type LabelRenderer = Rc<dyn Fn(gpui::SharedString) -> AnyElement>;

pub(super) type IconRenderer =
    Rc<dyn Fn(&SelectIconPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement>;

/// Additional default-part presentation, independent of the original appearance contract.
#[derive(Clone, Default)]
pub struct SelectPartsPresentation {
    pub(super) value_label: Option<LabelRenderer>,
    pub(super) item_selected: StyleRefinement,
    pub(super) item_decorative_active: StyleRefinement,
    pub(super) decorative_active_row:
        Option<Rc<dyn Fn(&SelectListPresentation) -> Option<gpui::ElementId>>>,
    pub(super) item_transition: Option<StyleTransition>,
    pub(super) indicator_keep_mounted: bool,
    pub(super) trigger_leading_icon: StyleRefinement,
    pub(super) item_icon: StyleRefinement,
    pub(super) glyph: Option<
        Rc<
            dyn Fn(
                SelectGlyph,
                &SelectIconPresentation,
                &mut gpui::Window,
                &mut gpui::App,
            ) -> AnyElement,
        >,
    >,
}
impl SelectPartsPresentation {
    pub fn new() -> Self {
        Self::default()
    }
    /// Presents resolved trigger labels without changing native selection or placeholder resolution.
    pub fn value_label(
        mut self,
        render: impl Fn(gpui::SharedString) -> AnyElement + 'static,
    ) -> Self {
        self.value_label = Some(Rc::new(render));
        self
    }

    /// Projects visual hover from registered native geometry without changing focus or selection.
    pub fn decorative_active_row(
        mut self,
        project: impl Fn(&SelectListPresentation) -> Option<gpui::ElementId> + 'static,
    ) -> Self {
        self.decorative_active_row = Some(Rc::new(project));
        self
    }
    pub fn item_decorative_active(mut self, style: StyleRefinement) -> Self {
        self.item_decorative_active = style;
        self
    }
    pub fn item_selected(mut self, style: StyleRefinement) -> Self {
        self.item_selected = style;
        self
    }
    pub fn item_transition(mut self, transition: StyleTransition) -> Self {
        self.item_transition = Some(transition);
        self
    }
    pub fn indicator_keep_mounted(mut self, keep: bool) -> Self {
        self.indicator_keep_mounted = keep;
        self
    }
    pub fn trigger_leading_icon_style(mut self, style: StyleRefinement) -> Self {
        self.trigger_leading_icon = style;
        self
    }
    pub fn item_icon_style(mut self, style: StyleRefinement) -> Self {
        self.item_icon = style;
        self
    }
    pub fn glyph_with_state(
        mut self,
        render: impl Fn(
            SelectGlyph,
            &SelectIconPresentation,
            &mut gpui::Window,
            &mut gpui::App,
        ) -> AnyElement
        + 'static,
    ) -> Self {
        self.glyph = Some(Rc::new(render));
        self
    }
    pub(super) fn glyph(&self, appearance: &SelectAppearance, part: SelectGlyph) -> AnyElement {
        use gpui::IntoElement as _;
        match &self.glyph {
            Some(render) => {
                let render = render.clone();
                super::parts::PresentedIcon::new(
                    Rc::new(move |facts, window, cx| {
                        let mut facts = facts.clone();
                        let slot = match part {
                            SelectGlyph::Trigger => "trigger-glyph",
                            SelectGlyph::Indicator => "indicator-glyph",
                            SelectGlyph::ScrollUp => "scroll-up-glyph",
                            SelectGlyph::ScrollDown => "scroll-down-glyph",
                        };
                        facts.id = (facts.id, slot).into();
                        render(part, &facts, window, cx)
                    }),
                    StyleRefinement::default(),
                )
                .into_any_element()
            }
            None => (appearance.glyph)(part),
        }
    }
}
