use gpui::{
    AnyElement, Edges, Hsla, IntoElement, ParentElement, Pixels, Refineable, StyleRefinement, StyleTransition,
    Styled, px,
};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComboboxControlState {
    pub disabled: bool,
    pub invalid: bool,
    pub multiple: bool,
    pub has_chips: bool,
}
#[derive(Clone, Default)]
pub struct ComboboxControlAppearance {
    pub base: StyleRefinement,
    pub focus: StyleRefinement,
    pub transition: Option<StyleTransition>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxGlyph {
    Trigger,
    Clear,
    Indicator,
    ChipRemove,
}

#[derive(Clone, Default)]
pub struct ComboboxActionAppearance {
    pub base: StyleRefinement,
    pub hover: StyleRefinement,
    pub active: StyleRefinement,
    pub focus: StyleRefinement,
}

/// Native facts for a field's visual surface, independent of keyboard focus indication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComboboxControlPresentation {
    pub control: ComboboxControlState,
    pub hovered: bool,
    pub focused: bool,
    pub open: bool,
}

/// Native facts for a fresh decorative glyph. Input and selection remain owned by Combobox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComboboxGlyphPresentation {
    pub id: gpui::ElementId,
    pub selected: bool,
    pub highlighted: bool,
    pub disabled: bool,
    pub focused: bool,
    pub open: bool,
}

type ControlRenderer = Rc<dyn Fn(&ComboboxControlPresentation) -> ComboboxControlAppearance>;
type GlyphRenderer = Rc<
    dyn Fn(
        ComboboxGlyph,
        &ComboboxGlyphPresentation,
        &mut gpui::Window,
        &mut gpui::App,
    ) -> AnyElement,
>;

/// Optional part presentation without changing the original appearance's struct-literal contract.
#[derive(Clone, Default)]
pub struct ComboboxPartsPresentation {
    pub(super) empty: Option<Rc<dyn Fn(ComboboxEmptyReason) -> AnyElement>>,
    pub(super) control: Option<ControlRenderer>,
    pub(super) control_prefix: Option<
        Rc<dyn Fn(&ComboboxControlPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement>,
    >,
    pub(super) indicator: Option<
        Rc<
            dyn Fn(
                &ComboboxGlyphPresentation,
                &ComboboxIndicatorPresentation,
                &mut gpui::Window,
                &mut gpui::App,
            ) -> AnyElement,
        >,
    >,
    pub(super) glyph: Option<GlyphRenderer>,
    pub(super) item_selected: StyleRefinement,
    pub(super) item_transition: Option<StyleTransition>,
    pub(super) indicator_keep_mounted: bool,
    pub(super) separate_clear_slot: bool,
    pub(super) input_text_alignment: Option<crate::InputTextAlignment>,
    pub(super) action: Option<Rc<dyn Fn(ComboboxGlyph) -> ComboboxActionAppearance>>,
    pub(super) label: Option<Rc<dyn Fn(gpui::SharedString) -> AnyElement>>,
    pub(super) chip_list: Option<Rc<dyn Fn(&ComboboxControlPresentation) -> StyleRefinement>>,
    pub(super) chip_input: StyleRefinement,
    pub(super) chip_label: StyleRefinement,
    pub(super) retain_empty_height: bool,
    pub(super) chip_motion: Option<ComboboxChipMotion>,
}

impl ComboboxPartsPresentation {
    pub fn chip_label(mut self, style: StyleRefinement) -> Self {
        self.chip_label = style;
        self
    }
    pub(super) fn render_chip_label(&self, label: gpui::SharedString) -> AnyElement {
        let child = match &self.label {
            Some(render) => render(label),
            None => label.into_any_element(),
        };
        let mut wrapper = gpui::div().child(child);
        wrapper.style().refine(&self.chip_label);
        wrapper.into_any_element()
    }
    /// Renders native empty results from their reason. Explicit Combobox::empty content wins.
    /// With neither source configured, no empty content is rendered.
    pub fn empty(mut self, render: impl Fn(ComboboxEmptyReason) -> AnyElement + 'static) -> Self {
        self.empty = Some(Rc::new(render));
        self
    }

    /// Renders a leading decoration from native focus and control facts.
    pub fn control_prefix(
        mut self,
        render: impl Fn(&ComboboxControlPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement
        + 'static,
    ) -> Self {
        self.control_prefix = Some(Rc::new(render));
        self
    }
    /// Animates chip presentation inside the explicitly styled wrapping chip list.
    pub fn chip_motion(mut self, motion: ComboboxChipMotion) -> Self {
        assert!(
            motion.initial_opacity.is_finite() && (0.0..=1.0).contains(&motion.initial_opacity),
            "Chip initial opacity must be finite and in 0..=1"
        );
        assert!(
            motion.initial_scale.is_finite() && motion.initial_scale >= 0.,
            "Chip initial scale must be finite and nonnegative"
        );
        self.chip_motion = Some(motion);
        self
    }
    /// Keeps the last nonempty popup height while an empty result is displayed.
    pub fn retain_empty_height(mut self) -> Self {
        self.retain_empty_height = true;
        self
    }
    pub fn label(mut self, render: impl Fn(gpui::SharedString) -> AnyElement + 'static) -> Self {
        self.label = Some(Rc::new(render));
        self
    }
    pub fn chip_list(
        mut self,
        render: impl Fn(&ComboboxControlPresentation) -> StyleRefinement + 'static,
    ) -> Self {
        self.chip_list = Some(Rc::new(render));
        self
    }
    pub fn chip_input(mut self, style: StyleRefinement) -> Self {
        self.chip_input = style;
        self
    }
    pub fn action(
        mut self,
        render: impl Fn(ComboboxGlyph) -> ComboboxActionAppearance + 'static,
    ) -> Self {
        self.action = Some(Rc::new(render));
        self
    }
    pub fn input_text_alignment(mut self, alignment: crate::InputTextAlignment) -> Self {
        self.input_text_alignment = Some(alignment);
        self
    }
    /// Presents an indicator from accepted selection facts without changing its input owner.
    pub fn indicator(
        mut self,
        render: impl Fn(
            &ComboboxGlyphPresentation,
            &ComboboxIndicatorPresentation,
            &mut gpui::Window,
            &mut gpui::App,
        ) -> AnyElement
        + 'static,
    ) -> Self {
        self.indicator = Some(Rc::new(render));
        self
    }
    pub fn new() -> Self {
        Self::default()
    }
    pub fn control(
        mut self,
        render: impl Fn(&ComboboxControlPresentation) -> ComboboxControlAppearance + 'static,
    ) -> Self {
        self.control = Some(Rc::new(render));
        self
    }
    pub fn glyph_with_state(
        mut self,
        render: impl Fn(
            ComboboxGlyph,
            &ComboboxGlyphPresentation,
            &mut gpui::Window,
            &mut gpui::App,
        ) -> AnyElement
        + 'static,
    ) -> Self {
        self.glyph = Some(Rc::new(render));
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
    pub fn indicator_keep_mounted(mut self, keep_mounted: bool) -> Self {
        self.indicator_keep_mounted = keep_mounted;
        self
    }
    /// Reserves the clear button's width and retains the trigger alongside it.
    pub fn separate_clear_slot(mut self, separate: bool) -> Self {
        self.separate_clear_slot = separate;
        self
    }
}
/// Source-owned presentation facts; filtering, selection, and input remain native.
#[derive(Clone)]
pub struct ComboboxAppearance {
    pub control: Rc<dyn Fn(ComboboxControlState) -> ComboboxControlAppearance>,
    pub glyph: Rc<dyn Fn(ComboboxGlyph) -> AnyElement>,
    pub input: StyleRefinement,
    pub input_disabled: StyleRefinement,
    pub input_placeholder_color: Option<Hsla>,
    pub action: StyleRefinement,
    pub action_disabled: StyleRefinement,
    pub action_hover: StyleRefinement,
    pub action_focus: StyleRefinement,
    pub action_active: StyleRefinement,
    pub action_transition: Option<StyleTransition>,
    pub icon: StyleRefinement,
    pub popup: StyleRefinement,
    pub list: StyleRefinement,
    pub scroll_padding: Edges<Pixels>,
    pub item: StyleRefinement,
    pub item_text: StyleRefinement,
    pub item_highlighted: StyleRefinement,
    pub item_disabled: StyleRefinement,
    pub indicator: StyleRefinement,
    pub empty: StyleRefinement,
    pub chip: StyleRefinement,
    pub chip_disabled: StyleRefinement,
    pub chip_remove: StyleRefinement,
    pub chip_remove_hover: StyleRefinement,
}
impl ComboboxAppearance {
    pub fn new(
        control: impl Fn(ComboboxControlState) -> ComboboxControlAppearance + 'static,
        glyph: impl Fn(ComboboxGlyph) -> AnyElement + 'static,
    ) -> Self {
        Self {
            control: Rc::new(control),
            glyph: Rc::new(glyph),
            input: StyleRefinement::default(),
            input_disabled: StyleRefinement::default(),
            input_placeholder_color: None,
            action: StyleRefinement::default(),
            action_disabled: StyleRefinement::default(),
            action_hover: StyleRefinement::default(),
            action_focus: StyleRefinement::default(),
            action_active: StyleRefinement::default(),
            action_transition: None,
            icon: StyleRefinement::default(),
            popup: StyleRefinement::default(),
            list: StyleRefinement::default(),
            scroll_padding: Edges::all(px(0.)),
            item: StyleRefinement::default(),
            item_text: StyleRefinement::default(),
            item_highlighted: StyleRefinement::default(),
            item_disabled: StyleRefinement::default(),
            indicator: StyleRefinement::default(),
            empty: StyleRefinement::default(),
            chip: StyleRefinement::default(),
            chip_disabled: StyleRefinement::default(),
            chip_remove: StyleRefinement::default(),
            chip_remove_hover: StyleRefinement::default(),
        }
    }
}

/// Selection facts accepted by the native owner for the current popup session.
#[derive(Clone, Debug, PartialEq)]
pub struct ComboboxIndicatorPresentation {
    pub selected: bool,
    pub initially_selected: bool,
    pub selection_revision: u64,
    pub open_session: u64,
}
/// A native option measured in window coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct ComboboxRowPresentation {
    pub id: gpui::ElementId,
    pub bounds: Option<gpui::Bounds<Pixels>>,
    pub enabled: bool,
    pub selected: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboboxEmptyReason {
    NoMatches,
    AllSelected,
}
/// Native geometry supplied to inert layers after viewport prepaint.
#[derive(Clone, Debug, PartialEq)]
pub struct ComboboxListPresentation {
    pub multiple: bool,
    pub query: gpui::SharedString,
    pub empty_reason: Option<ComboboxEmptyReason>,
    pub rows: Rc<[ComboboxRowPresentation]>,
    pub active_id: Option<gpui::ElementId>,
    pub keyboard_origin: bool,
    pub pointer_position: Option<gpui::Point<Pixels>>,
    pub viewport_bounds: gpui::Bounds<Pixels>,
    pub open: bool,
    pub open_session: u64,
}
type ListLayer =
    Rc<dyn Fn(&ComboboxListPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement>;
#[derive(Clone, Default)]
pub struct ComboboxListLayers {
    pub(super) behind: Option<ListLayer>,
    pub(super) above: Option<ListLayer>,
}
impl ComboboxListLayers {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn behind(
        mut self,
        render: impl Fn(&ComboboxListPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement
        + 'static,
    ) -> Self {
        self.behind = Some(Rc::new(render));
        self
    }
    pub fn above(
        mut self,
        render: impl Fn(&ComboboxListPresentation, &mut gpui::Window, &mut gpui::App) -> AnyElement
        + 'static,
    ) -> Self {
        self.above = Some(Rc::new(render));
        self
    }
}

/// Source-owned transition values for multiple-selection chips and their field.
#[derive(Clone)]
pub struct ComboboxChipMotion {
    pub enter: gpui::Animation,
    pub exit: gpui::Animation,
    pub initial_opacity: f32,
    pub initial_scale: f32,
    pub layout: gpui::SpringConfig,
}

struct ChipMotionEntry {
    id: gpui::ElementId,
    label: gpui::SharedString,
    present: bool,
    bounds: Option<gpui::Bounds<Pixels>>,
    fade: Option<crate::popup::PopupMotionState>,
    x: Option<gpui::SpringState>,
    y: Option<gpui::SpringState>,
    updated_at: std::time::Instant,
}

#[derive(Default)]
pub(super) struct ChipAnimations {
    entries: Vec<Rc<std::cell::RefCell<ChipMotionEntry>>>,
    initialized: bool,
    height: Option<gpui::SpringState>,
    height_target: Pixels,
    height_updated: Option<std::time::Instant>,
    frame_requested: bool,
}

fn hidden_chip(motion: &ComboboxChipMotion) -> crate::popup::PopupMotionValue {
    crate::popup::PopupMotionValue {
        opacity: motion.initial_opacity,
        scale: motion.initial_scale,
        offset: px(0.),
        offset_fraction: 0.,
    }
}

impl ChipAnimations {
    pub(super) fn synchronize(
        &mut self,
        selected: &[(gpui::ElementId, gpui::SharedString)],
        motion: &ComboboxChipMotion,
        now: std::time::Instant,
    ) {
        let selected_by_id = selected
            .iter()
            .map(|(id, label)| (id, label))
            .collect::<std::collections::HashMap<_, _>>();
        for entry in &self.entries {
            let mut entry = entry.borrow_mut();
            let selected = selected_by_id.get(&entry.id);
            let present = selected.is_some();
            if let Some(label) = selected {
                entry.label = (*label).clone();
            }
            if present != entry.present {
                let from = entry
                    .fade
                    .as_ref()
                    .map_or(crate::popup::PopupMotionValue::visible(), |fade| {
                        fade.value(now, false)
                    });
                let (to, animation) = if present {
                    (
                        crate::popup::PopupMotionValue::visible(),
                        motion.enter.clone(),
                    )
                } else {
                    (hidden_chip(motion), motion.exit.clone())
                };
                entry.fade = Some(crate::popup::PopupMotionState::new(
                    from, to, animation, now,
                ));
                entry.present = present;
            }
        }
        self.entries.retain(|entry| {
            let entry = entry.borrow();
            entry.present
                || (entry.bounds.is_some()
                    && entry.fade.as_ref().is_some_and(|fade| !fade.finished(now)))
        });
        let mut existing = self
            .entries
            .iter()
            .map(|entry| entry.borrow().id.clone())
            .collect::<std::collections::HashSet<_>>();
        for (id, label) in selected {
            if existing.insert(id.clone()) {
                let fade = self.initialized.then(|| {
                    crate::popup::PopupMotionState::new(
                        hidden_chip(motion),
                        crate::popup::PopupMotionValue::visible(),
                        motion.enter.clone(),
                        now,
                    )
                });
                self.entries
                    .push(Rc::new(std::cell::RefCell::new(ChipMotionEntry {
                        id: id.clone(),
                        label: label.clone(),
                        present: true,
                        bounds: None,
                        fade,
                        x: None,
                        y: None,
                        updated_at: now,
                    })));
            }
        }
        self.initialized = true;
    }

    fn entry(&self, id: &gpui::ElementId) -> Rc<std::cell::RefCell<ChipMotionEntry>> {
        self.entries
            .iter()
            .find(|entry| entry.borrow().id == *id)
            .expect("Accepted chip has a presentation registration")
            .clone()
    }

    pub(super) fn retiring(
        &self,
    ) -> Vec<(gpui::ElementId, gpui::SharedString, gpui::Bounds<Pixels>)> {
        self.entries
            .iter()
            .filter_map(|entry| {
                let entry = entry.borrow();
                if entry.present {
                    None
                } else {
                    entry
                        .bounds
                        .map(|bounds| (entry.id.clone(), entry.label.clone(), bounds))
                }
            })
            .collect()
    }

    pub(super) fn sample_height(
        &mut self,
        now: std::time::Instant,
        motion: &ComboboxChipMotion,
        reduced: bool,
    ) -> (Option<Pixels>, bool) {
        let Some(mut height) = self.height else {
            return (None, false);
        };
        let elapsed = now
            .saturating_duration_since(
                self.height_updated
                    .expect("Measured height has a timestamp"),
            )
            .as_secs_f32();
        let target = f32::from(self.height_target);
        if reduced {
            height = gpui::SpringState {
                position: target,
                velocity: 0.,
            };
        } else {
            height = motion.layout.step(height, target, elapsed);
        }
        let moving = !motion.layout.is_settled(height, target, 0.001);
        if !moving {
            height = gpui::SpringState {
                position: target,
                velocity: 0.,
            };
        }
        self.height = Some(height);
        self.height_updated = Some(now);
        (Some(px(height.position.max(0.))), moving)
    }

    fn measure_height(&mut self, target: Pixels, now: std::time::Instant) -> bool {
        if self.height.is_none() {
            self.height = Some(gpui::SpringState {
                position: f32::from(target),
                velocity: 0.,
            });
            self.height_target = target;
            self.height_updated = Some(now);
            false
        } else if self.height_target != target {
            self.height_target = target;
            true
        } else {
            false
        }
    }
}

pub(super) fn request_chip_frame(
    state: &gpui::Entity<ChipAnimations>,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    let request = state.update(cx, |state, _| {
        if state.frame_requested {
            false
        } else {
            state.frame_requested = true;
            true
        }
    });
    if request {
        let weak = state.downgrade();
        window.on_next_frame(move |_, cx| {
            if let Some(state) = weak.upgrade() {
                state.update(cx, |state, cx| {
                    state.frame_requested = false;
                    cx.notify();
                });
            }
        });
    }
}

pub(super) struct ChipFrame {
    child: AnyElement,
    entry: Rc<std::cell::RefCell<ChipMotionEntry>>,
    state: gpui::Entity<ChipAnimations>,
    parent: Rc<std::cell::Cell<Option<gpui::LayoutId>>>,
    motion: ComboboxChipMotion,
}
impl ChipFrame {
    pub(super) fn new(
        child: impl gpui::IntoElement,
        id: &gpui::ElementId,
        state: gpui::Entity<ChipAnimations>,
        parent: Rc<std::cell::Cell<Option<gpui::LayoutId>>>,
        motion: ComboboxChipMotion,
        cx: &gpui::App,
    ) -> Self {
        let entry = state.read(cx).entry(id);
        Self {
            child: child.into_any_element(),
            entry,
            state,
            parent,
            motion,
        }
    }
}
pub(super) struct ChipPaint {
    translation: gpui::Point<Pixels>,
    pivot: gpui::Point<Pixels>,
    opacity: f32,
    scale: f32,
}
impl ChipPaint {
    fn transformed<R>(
        &self,
        window: &mut gpui::Window,
        draw: impl FnOnce(&mut gpui::Window) -> R,
    ) -> R {
        window.with_element_translation(self.translation, |window| {
            window.with_element_scale_xy(self.pivot, gpui::point(self.scale, self.scale), draw)
        })
    }
}
impl gpui::IntoElement for ChipFrame {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl gpui::Element for ChipFrame {
    type RequestLayoutState = ();
    type PrepaintState = ChipPaint;
    fn id(&self) -> Option<gpui::ElementId> {
        Some((self.entry.borrow().id.clone(), "chip-motion").into())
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
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<Pixels>,
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> ChipPaint {
        let now = cx.background_executor().now();
        let parent = window.layout_bounds(self.parent.get().expect("Chip list owns its layout"));
        let target = bounds.origin - parent.origin;
        let mut entry = self.entry.borrow_mut();
        let elapsed = now
            .saturating_duration_since(entry.updated_at)
            .as_secs_f32();
        let mut x = entry.x.unwrap_or(gpui::SpringState {
            position: f32::from(target.x),
            velocity: 0.,
        });
        let mut y = entry.y.unwrap_or(gpui::SpringState {
            position: f32::from(target.y),
            velocity: 0.,
        });
        if cx.reduce_motion() {
            x = gpui::SpringState {
                position: f32::from(target.x),
                velocity: 0.,
            };
            y = gpui::SpringState {
                position: f32::from(target.y),
                velocity: 0.,
            };
        } else {
            x = self.motion.layout.step(x, f32::from(target.x), elapsed);
            y = self.motion.layout.step(y, f32::from(target.y), elapsed);
        }
        let settled = self.motion.layout.is_settled(x, f32::from(target.x), 0.001)
            && self.motion.layout.is_settled(y, f32::from(target.y), 0.001);
        if settled {
            x = gpui::SpringState {
                position: f32::from(target.x),
                velocity: 0.,
            };
            y = gpui::SpringState {
                position: f32::from(target.y),
                velocity: 0.,
            };
        }
        entry.x = Some(x);
        entry.y = Some(y);
        entry.updated_at = now;
        let value = entry
            .fade
            .as_ref()
            .map_or(crate::popup::PopupMotionValue::visible(), |fade| {
                fade.value(now, false)
            });
        let fading = entry.fade.as_ref().is_some_and(|fade| !fade.finished(now));
        entry.bounds = Some(gpui::Bounds::new(target, bounds.size));
        drop(entry);
        if fading || !settled {
            request_chip_frame(&self.state, window, cx);
        }
        let frame = ChipPaint {
            translation: gpui::point(px(x.position) - target.x, px(y.position) - target.y),
            pivot: gpui::point(bounds.left(), bounds.center().y),
            opacity: value.opacity,
            scale: if cx.reduce_motion() { 1. } else { value.scale },
        };
        frame.transformed(window, |window| self.child.prepaint(window, cx));
        frame
    }
    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        _: &mut (),
        frame: &mut ChipPaint,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        frame.transformed(window, |window| {
            window.with_group_opacity(Some(frame.opacity), |window| self.child.paint(window, cx))
        });
    }
}

pub(super) struct ChipHeightInsets {
    pub(super) padding: gpui::Edges<gpui::DefiniteLength>,
    pub(super) border: gpui::Edges<gpui::AbsoluteLength>,
}

pub(super) struct ChipFieldMeasurement {
    pub(super) state: gpui::Entity<ChipAnimations>,
    pub(super) list_bounds: Rc<std::cell::Cell<Option<gpui::Bounds<Pixels>>>>,
    pub(super) insets: ChipHeightInsets,
}
impl ChipFieldMeasurement {
    pub(super) fn measure(
        &self,
        bounds: gpui::Bounds<Pixels>,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        let Some(list) = self.list_bounds.get() else {
            return;
        };
        let rem = window.rem_size();
        let padding = self
            .insets
            .padding
            .top
            .to_pixels(bounds.size.width.into(), rem)
            + self
                .insets
                .padding
                .bottom
                .to_pixels(bounds.size.width.into(), rem);
        let border =
            self.insets.border.top.to_pixels(rem) + self.insets.border.bottom.to_pixels(rem);
        let target = list.size.height + padding + border;
        let now = cx.background_executor().now();
        let changed = self
            .state
            .update(cx, |state, _| state.measure_height(target, now));
        if changed {
            request_chip_frame(&self.state, window, cx);
        }
    }
}

pub(super) struct ChipListFrame {
    child: AnyElement,
    parent: Rc<std::cell::Cell<Option<gpui::LayoutId>>>,
    bounds: Rc<std::cell::Cell<Option<gpui::Bounds<Pixels>>>>,
}
impl ChipListFrame {
    pub(super) fn new(
        child: impl gpui::IntoElement,
        parent: Rc<std::cell::Cell<Option<gpui::LayoutId>>>,
        bounds: Rc<std::cell::Cell<Option<gpui::Bounds<Pixels>>>>,
    ) -> Self {
        Self {
            child: child.into_any_element(),
            parent,
            bounds,
        }
    }
}
impl gpui::IntoElement for ChipListFrame {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl gpui::Element for ChipListFrame {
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
        let layout = self.child.request_layout(window, cx);
        self.parent.set(Some(layout));
        (layout, ())
    }
    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<Pixels>,
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        self.bounds.set(Some(bounds));
        self.child.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod chip_motion_tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn motion() -> ComboboxChipMotion {
        ComboboxChipMotion {
            enter: gpui::Animation::new(Duration::from_millis(80)),
            exit: gpui::Animation::new(Duration::from_millis(60)),
            initial_opacity: 0.,
            initial_scale: 0.9,
            layout: gpui::SpringConfig::new(800., 60., 1.),
        }
    }

    #[test]
    fn existing_chips_start_settled_and_removed_chips_leave_layout_until_exit_finishes() {
        let now = Instant::now();
        let mut state = ChipAnimations::default();
        let first = vec![
            ("alpha".into(), "Alpha".into()),
            ("beta".into(), "Beta".into()),
        ];
        state.synchronize(&first, &motion(), now);
        let alpha = state.entry(&"alpha".into());
        let beta = state.entry(&"beta".into());
        assert!(alpha.borrow().fade.is_none());
        let bounds = gpui::Bounds::new(gpui::point(px(0.), px(0.)), gpui::size(px(60.), px(24.)));
        alpha.borrow_mut().bounds = Some(bounds);
        state.synchronize(&first[1..], &motion(), now);
        assert_eq!(
            state.retiring(),
            vec![("alpha".into(), "Alpha".into(), bounds)]
        );
        assert!(Rc::ptr_eq(&beta, &state.entry(&"beta".into())));
        state.synchronize(&first[1..], &motion(), now + Duration::from_millis(61));
        assert!(state.retiring().is_empty());
        assert_eq!(state.entries.len(), 1);
    }

    #[test]
    fn reinserting_an_exiting_chip_reverses_from_the_current_visual_value() {
        let now = Instant::now();
        let mut state = ChipAnimations::default();
        let selected = vec![("alpha".into(), "Alpha".into())];
        state.synchronize(&selected, &motion(), now);
        let alpha = state.entry(&"alpha".into());
        alpha.borrow_mut().bounds = Some(gpui::Bounds::new(
            gpui::point(px(0.), px(0.)),
            gpui::size(px(60.), px(24.)),
        ));
        state.synchronize(&[], &motion(), now);
        let halfway = now + Duration::from_millis(30);
        let before = alpha.borrow().fade.as_ref().unwrap().value(halfway, false);
        state.synchronize(&selected, &motion(), halfway);
        let after = alpha.borrow().fade.as_ref().unwrap().value(halfway, false);
        assert_eq!(before, after);
        assert!(state.retiring().is_empty());
        assert!(Rc::ptr_eq(&alpha, &state.entry(&"alpha".into())));
    }

    #[test]
    fn field_height_stays_pinned_until_the_spring_advances_and_reduced_motion_snaps() {
        let now = Instant::now();
        let mut state = ChipAnimations::default();
        assert!(!state.measure_height(px(36.), now));
        assert!(state.measure_height(px(64.), now));
        assert_eq!(state.sample_height(now, &motion(), false).0, Some(px(36.)));
        let halfway = state
            .sample_height(now + Duration::from_millis(20), &motion(), false)
            .0
            .unwrap();
        assert!(halfway > px(36.) && halfway < px(64.));
        assert_eq!(
            state.sample_height(now + Duration::from_millis(21), &motion(), true),
            (Some(px(64.)), false)
        );
    }
}
