mod color;
mod plane;
pub use color::{ColorFormat, ColorPickerError, ColorPickerValue};
pub use plane::{ColorPlaneFacts, ColorPlanePresentation};

use crate::{
    Button, Input, Menu, MenuChoice, MenuChoices, NumberField, NumberFieldChangeReason,
    NumberFieldFormat, NumberFieldInputInteraction, NumberFieldParse, NumberFieldRangeBehavior,
    Selection, Slider, SliderScale, SliderThumb, SliderTrack, SliderValue,
    input::{TextCommand, TextCommandResult, TextComposite},
};
use gpui::{
    AnyElement, App, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Refineable, RenderOnce, Role, SharedString, StatefulInteractiveElement,
    StyleRefinement, Styled, TaskExt, Window, div, px,
};
use std::{collections::HashMap, rc::Rc};

type Change = Rc<dyn Fn(&ColorPickerChange, &mut Window, &mut App)>;
type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type SliderSlot = Rc<dyn Fn(Slider, ColorPickerValue, &mut Window, &mut App) -> AnyElement>;
type FormatSlot = Rc<dyn Fn(Menu<ColorFormat>, &mut Window, &mut App) -> AnyElement>;
type ChannelSlot = Rc<dyn Fn(NumberField, ColorPickerChannel, &mut Window, &mut App) -> AnyElement>;
type HexSlot = Rc<dyn Fn(Input, &mut Window, &mut App) -> AnyElement>;
type SwatchSlot = Rc<dyn Fn(Button, ColorPickerSwatch, bool, &mut Window, &mut App) -> AnyElement>;
type SwatchGroupSlot =
    Rc<dyn Fn(gpui::Div, Vec<ColorPickerSwatchItem>, &mut Window, &mut App) -> AnyElement>;
/// A caller-controlled swatch with its native activation and accessibility already attached.
pub struct ColorPickerSwatchItem {
    pub index: usize,
    pub swatch: ColorPickerSwatch,
    pub selected: bool,
    pub button: Button,
}
type EyeDropperSlot = Rc<dyn Fn(Button, &mut Window, &mut App) -> AnyElement>;
type FormatTriggerSlot = Rc<dyn Fn(Button, ColorFormat, &mut Window, &mut App) -> Button>;

/// The operation proposing a caller-owned color or format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorPickerChangeReason {
    Plane,
    Hue,
    Alpha,
    Channel,
    Hex,
    Swatch,
    Format,
    EyeDropper,
}
/// A color/format proposal; callers accept it by supplying it in their next render.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorPickerChange {
    pub value: ColorPickerValue,
    pub format: ColorFormat,
    pub reason: ColorPickerChangeReason,
}
/// A named color offered by the caller.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorPickerSwatch {
    pub value: ColorPickerValue,
    pub label: SharedString,
}
/// A numeric channel's meaning and units within the selected format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColorPickerChannel {
    Red,
    Green,
    Blue,
    HslHue,
    Saturation,
    Lightness,
    OklchLightness,
    Chroma,
    OklchHue,
    Alpha,
}
impl ColorPickerChannel {
    /// The accessible channel name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Red => "Red",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::HslHue | Self::OklchHue => "Hue",
            Self::Saturation => "Saturation",
            Self::Lightness | Self::OklchLightness => "Lightness",
            Self::Chroma => "Chroma",
            Self::Alpha => "Alpha",
        }
    }
    fn read(self, value: ColorPickerValue) -> f64 {
        let rgb = value.rgba();
        let hsl = value.hsla();
        let oklch = value.oklcha().components();
        match self {
            Self::Red => (f64::from(rgb.r) * 255.).round(),
            Self::Green => (f64::from(rgb.g) * 255.).round(),
            Self::Blue => (f64::from(rgb.b) * 255.).round(),
            Self::HslHue => (f64::from(hsl.h) * 360.).round(),
            Self::Saturation => (f64::from(hsl.s) * 100.).round(),
            Self::Lightness => (f64::from(hsl.l) * 100.).round(),
            Self::OklchLightness => (oklch[0] * 100.).round(),
            Self::Chroma => (oklch[1] * 100.).round() / 100.,
            Self::OklchHue => value.oklch_hue().round(),
            Self::Alpha => (value.alpha() * 100.).round(),
        }
    }
    fn edit(
        self,
        value: ColorPickerValue,
        next: f64,
    ) -> Result<ColorPickerValue, ColorPickerError> {
        let editing = value.editing_color();
        let rgb = editing.rgba();
        let hsl = editing.hsla();
        let oklch = editing.oklcha().components();
        match self {
            Self::Red => value.with_rgb(
                next,
                (f64::from(rgb.g) * 255.).round(),
                (f64::from(rgb.b) * 255.).round(),
            ),
            Self::Green => value.with_rgb(
                (f64::from(rgb.r) * 255.).round(),
                next,
                (f64::from(rgb.b) * 255.).round(),
            ),
            Self::Blue => value.with_rgb(
                (f64::from(rgb.r) * 255.).round(),
                (f64::from(rgb.g) * 255.).round(),
                next,
            ),
            Self::HslHue => editing.with_hsl_hue(next),
            Self::Saturation => {
                editing.with_hsl(f64::from(hsl.h) * 360., next / 100., f64::from(hsl.l))
            }
            Self::Lightness => {
                editing.with_hsl(f64::from(hsl.h) * 360., f64::from(hsl.s), next / 100.)
            }
            Self::OklchLightness => value.with_oklch(next / 100., oklch[1], editing.oklch_hue()),
            Self::Chroma => value.with_oklch(oklch[0], next, editing.oklch_hue()),
            Self::OklchHue => value.with_oklch(oklch[0], oklch[1], next),
            Self::Alpha => value.with_alpha(next / 100.),
        }
    }
}

/// Presentation callbacks receive controls with their native behavior already attached.
#[derive(Clone)]
pub struct ColorPickerPresentation {
    root: StyleRefinement,
    popup: StyleRefinement,
    rails: StyleRefinement,
    toolbar: StyleRefinement,
    channels: StyleRefinement,
    swatches: StyleRefinement,
    format_trigger: Option<FormatTriggerSlot>,
    plane: Option<ColorPlanePresentation>,
    hue: Option<SliderSlot>,
    alpha: Option<SliderSlot>,
    format: Option<FormatSlot>,
    channel: Option<ChannelSlot>,
    hex: Option<HexSlot>,
    swatch: Option<SwatchSlot>,
    swatch_group: Option<SwatchGroupSlot>,
    eyedropper: Option<EyeDropperSlot>,
}
impl ColorPickerPresentation {
    /// Creates an unstyled presentation with structural native defaults.
    pub fn new() -> Self {
        Self {
            root: StyleRefinement::default(),
            popup: StyleRefinement::default(),
            rails: StyleRefinement::default(),
            toolbar: StyleRefinement::default(),
            channels: StyleRefinement::default(),
            swatches: StyleRefinement::default(),
            format_trigger: None,
            plane: None,
            hue: None,
            alpha: None,
            format: None,
            channel: None,
            hex: None,
            swatch: None,
            swatch_group: None,
            eyedropper: None,
        }
    }
    pub fn root(mut self, style: StyleRefinement) -> Self {
        self.root = style;
        self
    }
    pub fn popup(mut self, style: StyleRefinement) -> Self {
        self.popup = style;
        self
    }
    pub fn format_trigger(
        mut self,
        present: impl Fn(Button, ColorFormat, &mut Window, &mut App) -> Button + 'static,
    ) -> Self {
        self.format_trigger = Some(Rc::new(present));
        self
    }
    pub fn rails(mut self, style: StyleRefinement) -> Self {
        self.rails = style;
        self
    }
    pub fn toolbar(mut self, style: StyleRefinement) -> Self {
        self.toolbar = style;
        self
    }
    pub fn channels(mut self, style: StyleRefinement) -> Self {
        self.channels = style;
        self
    }
    pub fn swatches_style(mut self, style: StyleRefinement) -> Self {
        self.swatches = style;
        self
    }
    pub fn plane(mut self, present: ColorPlanePresentation) -> Self {
        self.plane = Some(present);
        self
    }
    pub fn hue(
        mut self,
        present: impl Fn(Slider, ColorPickerValue, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.hue = Some(Rc::new(present));
        self
    }
    pub fn alpha(
        mut self,
        present: impl Fn(Slider, ColorPickerValue, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.alpha = Some(Rc::new(present));
        self
    }
    pub fn format(
        mut self,
        present: impl Fn(Menu<ColorFormat>, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.format = Some(Rc::new(present));
        self
    }
    pub fn channel(
        mut self,
        present: impl Fn(NumberField, ColorPickerChannel, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.channel = Some(Rc::new(present));
        self
    }
    pub fn hex(
        mut self,
        present: impl Fn(Input, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.hex = Some(Rc::new(present));
        self
    }
    pub fn swatch(
        mut self,
        present: impl Fn(Button, ColorPickerSwatch, bool, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.swatch = Some(Rc::new(present));
        self
    }
    /// Presents the complete strip while retaining native swatch behavior.
    pub fn swatch_group(
        mut self,
        present: impl Fn(gpui::Div, Vec<ColorPickerSwatchItem>, &mut Window, &mut App) -> AnyElement
        + 'static,
    ) -> Self {
        self.swatch_group = Some(Rc::new(present));
        self
    }
    pub fn eyedropper(
        mut self,
        present: impl Fn(Button, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.eyedropper = Some(Rc::new(present));
        self
    }
}

struct Runtime {
    accepted: ColorPickerValue,
    format: ColorFormat,
    hex: SharedString,
    hex_dirty: bool,
    channel_drafts: HashMap<ColorPickerChannel, Option<f64>>,
    error: Option<SharedString>,
    focus: FocusHandle,
    panel_focus: FocusHandle,
    sampling: bool,
    change: Option<Change>,
}
impl Runtime {
    fn proposal(
        &mut self,
        value: Result<ColorPickerValue, ColorPickerError>,
        reason: ColorPickerChangeReason,
    ) -> Option<ColorPickerChange> {
        match value {
            Ok(value) => {
                self.error = None;
                Some(ColorPickerChange {
                    value,
                    format: self.format,
                    reason,
                })
            }
            Err(error) => {
                self.error = Some(error.to_string().into());
                None
            }
        }
    }
}
fn emit(
    state: &Entity<Runtime>,
    result: Result<ColorPickerValue, ColorPickerError>,
    reason: ColorPickerChangeReason,
    window: &mut Window,
    cx: &mut App,
) {
    let (proposal, change) = state.update(cx, |state, cx| {
        let proposal = state.proposal(result, reason);
        cx.notify();
        (proposal, state.change.clone())
    });
    if let (Some(proposal), Some(change)) = (proposal, change) {
        change(&proposal, window, cx);
    }
}
fn commit_hex(state: &Entity<Runtime>, window: &mut Window, cx: &mut App) {
    let pending = state.update(cx, |state, _| {
        if !state.hex_dirty {
            return None;
        }
        state.hex_dirty = false;
        let text = state.hex.trim();
        let text = if text.starts_with('#') {
            text.to_owned()
        } else {
            format!("#{text}")
        };
        Some(state.accepted.with_css(&text))
    });
    if let Some(result) = pending {
        emit(state, result, ColorPickerChangeReason::Hex, window, cx);
    }
}
fn field_value(state: &Entity<Runtime>, channel: ColorPickerChannel, cx: &App) -> Option<f64> {
    state
        .read(cx)
        .channel_drafts
        .get(&channel)
        .copied()
        .unwrap_or_else(|| Some(channel.read(state.read(cx).accepted)))
}
fn format_label(format: ColorFormat) -> &'static str {
    match format {
        ColorFormat::Hex => "HEX",
        ColorFormat::Rgb => "RGB",
        ColorFormat::Hsl => "HSL",
        ColorFormat::Oklch => "OKLCH",
    }
}

/// A controlled color panel; visual composition and native editing have separate owners.
#[derive(IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    value: ColorPickerValue,
    format: ColorFormat,
    format_open: bool,
    disabled: bool,
    swatches: Vec<ColorPickerSwatch>,
    presentation: ColorPickerPresentation,
    change: Option<Change>,
    open_change: Option<OpenChange>,
}
impl ColorPicker {
    pub fn new(
        id: impl Into<ElementId>,
        value: ColorPickerValue,
        format: ColorFormat,
        format_open: bool,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            format,
            format_open,
            disabled: false,
            swatches: Vec::new(),
            presentation: ColorPickerPresentation::new(),
            change: None,
            open_change: None,
        }
    }
    /// Anchors this prepared panel in the shared native popover owner.
    pub fn into_popover(
        self,
        id: impl Into<ElementId>,
        open: bool,
        trigger: Button,
    ) -> crate::Popover {
        let id = id.into();
        let mut popup =
            crate::PopoverPopup::new((id.clone(), "popup")).accessibility_label("Color picker");
        popup.style().refine(&self.presentation.popup);
        crate::Popover::new(id, open)
            .trigger(trigger.into())
            .popup(popup.child(self))
    }
    pub fn on_change(
        mut self,
        change: impl Fn(&ColorPickerChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
    pub fn on_format_open_change(
        mut self,
        change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.open_change = Some(Rc::new(change));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn swatches(mut self, swatches: Vec<ColorPickerSwatch>) -> Self {
        self.swatches = swatches;
        self
    }
    pub fn presentation(mut self, presentation: ColorPickerPresentation) -> Self {
        self.presentation = presentation;
        self
    }
}
impl RenderOnce for ColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled || crate::fieldset::controls_disabled(window);
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, cx| Runtime {
            accepted: self.value,
            format: self.format,
            hex: self
                .value
                .format(ColorFormat::Hex)
                .trim_start_matches('#')
                .to_ascii_uppercase()
                .into(),
            hex_dirty: false,
            channel_drafts: HashMap::new(),
            error: None,
            focus: cx.focus_handle(),
            panel_focus: cx.focus_handle(),
            sampling: false,
            change: self.change.clone(),
        });
        state.update(cx, |runtime, _| {
            if runtime.accepted != self.value || runtime.format != self.format {
                runtime.error = None;
            }
            runtime.accepted = self.value;
            runtime.change = self.change.clone();
            if runtime.format != self.format {
                runtime.channel_drafts.clear();
                runtime.hex_dirty = false;
            }
            runtime.format = self.format;
            if !runtime.hex_dirty {
                runtime.hex = self
                    .value
                    .format(ColorFormat::Hex)
                    .trim_start_matches('#')
                    .to_ascii_uppercase()
                    .into();
            }
        });
        let owner = state.clone();
        let mut plane = plane::ColorPlane::new(
            (self.id.clone(), "plane").into(),
            self.value,
            disabled,
            Rc::new(move |value, window, cx| {
                emit(
                    &owner,
                    Ok(value),
                    ColorPickerChangeReason::Plane,
                    window,
                    cx,
                )
            }),
        );
        if let Some(present) = self.presentation.plane {
            plane = plane.presentation(present);
        }
        let panel_focus = state.read(cx).panel_focus.clone().tab_stop(false);
        let mut root = div()
            .id(self.id.clone())
            .track_focus(&panel_focus)
            .flex()
            .flex_col()
            .w(px(256.))
            .child(plane);
        root.style().refine(&self.presentation.root);
        let mut rails = div().flex().flex_col();
        rails.style().refine(&self.presentation.rails);
        let owner = state.clone();
        let hue = Slider::new(
            (self.id.clone(), "hue"),
            SliderValue::Single(self.value.hue()),
            SliderScale::new(0., 360., 1., 10.),
            SliderTrack::new(div()),
        )
        .disabled(disabled)
        .center_on_press()
        .thumb(
            SliderThumb::new((self.id.clone(), "hue-thumb"), "Hue")
                .value_text(format!("{:.0} degrees", self.value.hue())),
        )
        .on_change(move |change, window, cx| {
            let next = change.value.values()[0];
            let value = owner.read(cx).accepted.with_hue(next);
            emit(&owner, value, ColorPickerChangeReason::Hue, window, cx);
        });
        rails = rails.child(match self.presentation.hue {
            Some(present) => present(hue, self.value, window, cx),
            None => hue.into_any_element(),
        });
        let owner = state.clone();
        let alpha = Slider::new(
            (self.id.clone(), "alpha"),
            SliderValue::Single(self.value.alpha()),
            SliderScale::new(0., 1., 0.01, 0.1),
            SliderTrack::new(div()),
        )
        .disabled(disabled)
        .center_on_press()
        .thumb(
            SliderThumb::new((self.id.clone(), "alpha-thumb"), "Alpha")
                .value_text(format!("{:.0}%", self.value.alpha() * 100.)),
        )
        .on_change(move |change, window, cx| {
            let next = change.value.values()[0];
            let value = owner.read(cx).accepted.with_alpha(next);
            emit(&owner, value, ColorPickerChangeReason::Alpha, window, cx);
        });
        rails = rails.child(match self.presentation.alpha {
            Some(present) => present(alpha, self.value, window, cx),
            None => alpha.into_any_element(),
        });
        root = root.child(rails);
        let owner = state.clone();
        let mut choices = MenuChoices::new(
            (self.id.clone(), "formats"),
            Selection::Single(Some(self.format)),
        )
        .label("Color format")
        .disabled(disabled);
        for format in [
            ColorFormat::Hex,
            ColorFormat::Rgb,
            ColorFormat::Hsl,
            ColorFormat::Oklch,
        ] {
            choices = choices.item(MenuChoice::new(
                (self.id.clone(), format_label(format)),
                format,
                format_label(format),
            ));
        }
        let close_format = self.open_change.clone();
        choices = choices.on_value_change(move |selected, window, cx| {
            if let Selection::Single(Some(format)) = selected {
                let runtime = owner.read(cx);
                let proposal = ColorPickerChange {
                    value: runtime.accepted,
                    format: *format,
                    reason: ColorPickerChangeReason::Format,
                };
                let handler = runtime.change.clone();
                if let Some(handler) = handler {
                    handler(&proposal, window, cx);
                }
                if let Some(close) = &close_format {
                    close(&false, window, cx);
                }
            }
        });
        let open_change = self.open_change.clone();
        let trigger = Button::new((self.id.clone(), "format-trigger"))
            .accessibility_label("Color format")
            .child(format_label(self.format));
        let trigger = match self.presentation.format_trigger {
            Some(present) => present(trigger, self.format, window, cx),
            None => trigger,
        };
        let menu = Menu::<ColorFormat>::new((self.id.clone(), "format-menu"), self.format_open)
            .disabled(disabled)
            .trigger(trigger)
            .content(div())
            .choices(choices)
            .on_open_change(move |open, _, window, cx| {
                if let Some(change) = &open_change {
                    change(&open, window, cx);
                }
            });
        let mut toolbar = div().flex().items_center();
        toolbar.style().refine(&self.presentation.toolbar);
        toolbar = toolbar.child(match self.presentation.format {
            Some(present) => present(menu, window, cx),
            None => menu.into_any_element(),
        });
        if cx.supports_color_sampling() {
            let owner = state.clone();
            let eyedropper = Button::new((self.id.clone(), "eyedropper"))
                .accessibility_label("Pick color from screen")
                .disabled(disabled || state.read(cx).sampling)
                .busy(state.read(cx).sampling)
                .size(px(28.))
                .on_click(move |_, window, cx| {
                    owner.update(cx, |runtime, cx| {
                        runtime.sampling = true;
                        cx.notify();
                    });
                    let task = cx.sample_color();
                    let weak = owner.downgrade();
                    window
                        .spawn(cx, async move |cx| {
                            let result = task.await;
                            cx.update(|window, cx| {
                                let Some(owner) = weak.upgrade() else {
                                    return;
                                };
                                owner.update(cx, |runtime, cx| {
                                    runtime.sampling = false;
                                    cx.notify();
                                });
                                match result {
                                    Ok(Some(color)) => {
                                        let value = owner
                                            .read(cx)
                                            .accepted
                                            .with_rgb(
                                                f64::from(color.r) * 255.,
                                                f64::from(color.g) * 255.,
                                                f64::from(color.b) * 255.,
                                            )
                                            .and_then(|value| value.with_alpha(1.));
                                        emit(
                                            &owner,
                                            value,
                                            ColorPickerChangeReason::EyeDropper,
                                            window,
                                            cx,
                                        );
                                    }
                                    Ok(None) => {}
                                    Err(error) => emit(
                                        &owner,
                                        Err(ColorPickerError::invalid(format!(
                                            "Color sampling failed: {error:#}"
                                        ))),
                                        ColorPickerChangeReason::EyeDropper,
                                        window,
                                        cx,
                                    ),
                                }
                            })
                        })
                        .detach_and_log_err(cx);
                });
            toolbar = toolbar.child(match self.presentation.eyedropper {
                Some(present) => present(eyedropper, window, cx),
                None => eyedropper.into_any_element(),
            });
        }
        root = root.child(toolbar);
        let mut channels = div().flex().items_center();
        channels.style().refine(&self.presentation.channels);
        if self.format == ColorFormat::Hex {
            let owner = state.clone();
            let commands = state.clone();
            let blur = state.clone();
            let input = Input::new((self.id.clone(), "hex"), state.read(cx).hex.clone())
                .accessibility_label("Hex value")
                .select_all_on_focus(true)
                .disabled(disabled)
                .invalid(state.read(cx).error.is_some())
                .composite(TextComposite {
                    value: state.read(cx).hex.clone(),
                    focus: state.read(cx).focus.clone(),
                    disabled,
                    read_only: false,
                    on_edit: Rc::new(move |text, _, _, cx| {
                        owner.update(cx, |runtime, cx| {
                            runtime.hex = text.clone();
                            runtime.hex_dirty = true;
                            cx.notify();
                        })
                    }),
                    on_command: Rc::new(move |command, window, cx| match command {
                        TextCommand::Submit { modifiers } if !modifiers.modified() => {
                            commit_hex(&commands, window, cx);
                            if commands.read(cx).error.is_none() {
                                let focus = commands.read(cx).panel_focus.clone();
                                focus.focus(window, cx);
                            }
                            TextCommandResult::Handled
                        }
                        TextCommand::Cancel { modifiers } if !modifiers.modified() => {
                            commands.update(cx, |runtime, cx| {
                                runtime.hex_dirty = false;
                                runtime.hex = runtime
                                    .accepted
                                    .format(ColorFormat::Hex)
                                    .trim_start_matches('#')
                                    .to_ascii_uppercase()
                                    .into();
                                runtime.error = None;
                                cx.notify();
                            });
                            let focus = commands.read(cx).panel_focus.clone();
                            focus.focus(window, cx);
                            TextCommandResult::Handled
                        }
                        _ => TextCommandResult::ContinueToInput,
                    }),
                    decorate: None,
                })
                .on_blur(move |window, cx| commit_hex(&blur, window, cx));
            channels = channels.child(match self.presentation.hex {
                Some(present) => present(input, window, cx),
                None => input.into_any_element(),
            });
        }
        let channel_kinds: &[ColorPickerChannel] = match self.format {
            ColorFormat::Hex => &[ColorPickerChannel::Alpha],
            ColorFormat::Rgb => &[
                ColorPickerChannel::Red,
                ColorPickerChannel::Green,
                ColorPickerChannel::Blue,
                ColorPickerChannel::Alpha,
            ],
            ColorFormat::Hsl => &[
                ColorPickerChannel::HslHue,
                ColorPickerChannel::Saturation,
                ColorPickerChannel::Lightness,
                ColorPickerChannel::Alpha,
            ],
            ColorFormat::Oklch => &[
                ColorPickerChannel::OklchLightness,
                ColorPickerChannel::Chroma,
                ColorPickerChannel::OklchHue,
                ColorPickerChannel::Alpha,
            ],
        };
        for &channel in channel_kinds {
            let owner = state.clone();
            let finish = state.clone();
            let cancel = state.clone();
            let mut field = NumberField::new(
                (self.id.clone(), channel.label()),
                field_value(&state, channel, cx),
            )
            .disabled(disabled)
            .accessibility_label(channel.label())
            .select_all_on_focus(true)
            .edit_focus_return(&panel_focus)
            .allow_wheel_scrub(true)
            .input_interaction(NumberFieldInputInteraction::ScrubThenEdit {
                direction: gpui::Axis::Horizontal,
                pixel_sensitivity: 1.,
            })
            .min(0.)
            .max(match channel {
                ColorPickerChannel::Red | ColorPickerChannel::Green | ColorPickerChannel::Blue => {
                    255.
                }
                ColorPickerChannel::HslHue | ColorPickerChannel::OklchHue => 360.,
                ColorPickerChannel::Chroma => 0.4,
                _ => 100.,
            })
            .range_behavior(
                if matches!(
                    channel,
                    ColorPickerChannel::HslHue | ColorPickerChannel::OklchHue
                ) {
                    NumberFieldRangeBehavior::Wrap
                } else {
                    NumberFieldRangeBehavior::Clamp
                },
            )
            .on_interaction_error({
                let state = state.clone();
                move |message, _, cx| {
                    state.update(cx, |runtime, cx| {
                        runtime.error = Some(message.clone());
                        cx.notify();
                    })
                }
            })
            .step(if channel == ColorPickerChannel::Chroma {
                0.01
            } else {
                1.
            })
            .large_step(if channel == ColorPickerChannel::Chroma {
                0.1
            } else {
                10.
            })
            .on_change(move |change, window, cx| {
                if change.reason == NumberFieldChangeReason::Input {
                    owner.update(cx, |runtime, cx| {
                        runtime.channel_drafts.insert(channel, change.value);
                        cx.notify();
                    });
                } else if change.reason == NumberFieldChangeReason::Blur {
                    owner.update(cx, |runtime, cx| {
                        if let Some(draft) = runtime.channel_drafts.get_mut(&channel) {
                            *draft = change.value;
                            cx.notify();
                        }
                    });
                } else if let Some(next) = change.value {
                    let value = owner.read(cx).accepted;
                    owner.update(cx, |runtime, _| {
                        runtime.channel_drafts.remove(&channel);
                    });
                    emit(
                        &owner,
                        channel.edit(value, next),
                        ColorPickerChangeReason::Channel,
                        window,
                        cx,
                    );
                }
            })
            .on_edit_finished(move |change, window, cx| {
                let pending =
                    finish.update(cx, |runtime, _| runtime.channel_drafts.remove(&channel));
                if pending.is_some() || change.value.is_none() {
                    let value = finish.read(cx).accepted;
                    let result = change
                        .value
                        .ok_or_else(|| {
                            ColorPickerError::invalid(format!(
                                "{} requires a complete number",
                                channel.label()
                            ))
                        })
                        .and_then(|next| channel.edit(value, next));
                    emit(
                        &finish,
                        result,
                        ColorPickerChangeReason::Channel,
                        window,
                        cx,
                    );
                }
            })
            .on_cancel(move |_, cx| {
                cancel.update(cx, |runtime, cx| {
                    runtime.channel_drafts.remove(&channel);
                    runtime.error = None;
                    cx.notify();
                })
            });
            field = match channel {
                ColorPickerChannel::Red | ColorPickerChannel::Green | ColorPickerChannel::Blue => {
                    field.min(0.).max(255.)
                }
                ColorPickerChannel::Chroma => field.min(0.).max(0.4),
                ColorPickerChannel::HslHue | ColorPickerChannel::OklchHue => field,
                _ => field.min(0.).max(100.),
            };
            if channel == ColorPickerChannel::Alpha {
                field = field.format(NumberFieldFormat::new(
                    |value| format!("{value:.0}%").into(),
                    |text| match text.trim().trim_end_matches('%').parse::<f64>() {
                        Ok(value) if value.is_finite() => NumberFieldParse::Value(value),
                        _ => NumberFieldParse::Invalid,
                    },
                ));
            }
            channels = channels.child(match &self.presentation.channel {
                Some(present) => present(field, channel, window, cx),
                None => field.into_any_element(),
            });
        }
        root = root.child(channels);
        if !self.swatches.is_empty() {
            let mut strip = div().flex().flex_wrap();
            strip.style().refine(&self.presentation.swatches);
            let selected_index = self.swatches.iter().position(|swatch| {
                self.value.format(ColorFormat::Hex) == swatch.value.format(ColorFormat::Hex)
            });
            let mut items = Vec::with_capacity(self.swatches.len());
            for (index, swatch) in self.swatches.into_iter().enumerate() {
                let selected = selected_index == Some(index);
                let owner = state.clone();
                let value = swatch.value;
                let button = Button::new((self.id.clone(), format!("swatch-{index}")))
                    .accessibility_label(if swatch.label.is_empty() {
                        format!("Select color {}", swatch.value.format(ColorFormat::Hex)).into()
                    } else {
                        swatch.label.clone()
                    })
                    .disabled(disabled)
                    .pressed(Some(selected))
                    .on_click(move |_, window, cx| {
                        emit(
                            &owner,
                            Ok(value),
                            ColorPickerChangeReason::Swatch,
                            window,
                            cx,
                        )
                    });
                items.push(ColorPickerSwatchItem {
                    index,
                    swatch,
                    selected,
                    button,
                });
            }
            root = root.child(match self.presentation.swatch_group {
                Some(present) => present(strip, items, window, cx),
                None => {
                    for item in items {
                        strip = strip.child(match &self.presentation.swatch {
                            Some(present) => {
                                present(item.button, item.swatch, item.selected, window, cx)
                            }
                            None => item.button.child(item.swatch.label).into_any_element(),
                        });
                    }
                    strip.into_any_element()
                }
            });
        }
        if let Some(error) = state.read(cx).error.clone() {
            root = root.child(
                div()
                    .id((self.id.clone(), "error"))
                    .role(Role::Alert)
                    .aria_label(error.clone())
                    .child(error),
            );
        }
        root
    }
}

#[cfg(test)]
mod tests;
