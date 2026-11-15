use crate::ui::dialog::{DialogSize, dialog_shell_with_tokens as dialog_shell, dialog_width};
use crate::ui::components::{
    scroll_area::scrollbar,
};
use crate::ui::utils::{
    hover::{HoverHighlight, HoverSnapshot},
    motion::ColorStrokeTween,
    presentation::{CapTrimmed, ThemeScheme, ControlSize, SurfaceLevel, TextRole, ComponentTheme},
};
use crate::ui::icon::{Icon, IconName};
use crate::ui::tabs::{TabStripItem, tab_strip_with_tokens as tab_strip, tab_strip_label_with_tokens as tab_strip_label};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    Refineable, SharedString, SpringState, StyleRefinement, Styled, Window, div, px,
};
use kinu_ui::{
    ColorScheme, CommandAppearance, CommandBoundaryPolicy, CommandEscapePolicy, CommandFooterFacts,
    CommandFrameFacts, CommandItem, CommandListFacts, CommandListLayout, CommandNavigation,
    CommandPartsPresentation, CommandPointerPolicy, CommandRevealPolicy, CommandRowFacts,
    CommandSearch, InputGroupAppearance, InputGroupControlAppearance,
};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

/// One displayed keyboard hint; each key or combination becomes separate caps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandHint {
    pub label: SharedString,
    pub keys: Vec<SharedString>,
}
impl CommandHint {
    pub fn new(label: impl Into<SharedString>, keys: Vec<SharedString>) -> Self {
        Self {
            label: label.into(),
            keys,
        }
    }
}
/// Footer hints use native accepted state, or caller-supplied replacement hints.
#[derive(Clone)]
pub enum CommandFooter {
    Default,
    Hints(Vec<CommandHint>),
}

/// Editable presentation of a native command collection.
#[derive(Clone)]
pub struct CommandStyle {
    pub tokens: ComponentTheme,
    pub surface: SurfaceLevel,
    pub max_height: Pixels,
    pub footer: Option<CommandFooter>,
}
impl CommandStyle {
    /// Reads presentation settings from the application's shared theme.
    pub fn current(surface: SurfaceLevel, cx: &gpui::App) -> Self {
        Self::new(ComponentTheme::current(cx), surface)
    }
    pub fn new(tokens: ComponentTheme, surface: SurfaceLevel) -> Self {
        Self {
            tokens,
            surface,
            max_height: px(360.),
            footer: None,
        }
    }
}
fn item_padding(size: ControlSize) -> f32 {
    match size {
        ControlSize::Default => 8.,
        ControlSize::Compact => 6.,
    }
}
fn icon_size(size: ControlSize) -> f32 {
    match size {
        ControlSize::Default => 16.,
        ControlSize::Compact => 14.,
    }
}
fn scheme(window: &Window, cx: &App) -> ThemeScheme {
    if ColorScheme::current(window, cx) == ColorScheme::Dark {
        ThemeScheme::Dark
    } else {
        ThemeScheme::Light
    }
}
/// Returns the native collection; filtering, editing, selection, focus and AX remain native.
pub fn command<T: Clone + 'static>(
    id: impl Into<ElementId>,
    query: impl Into<SharedString>,
    style: CommandStyle,
    window: &Window,
    cx: &App,
) -> kinu_ui::Command<T> {
    let id = id.into();
    kinu_ui::Command::new(id.clone(), query)
        .search(CommandSearch::AllWordsInSourceOrder)
        .navigation(CommandNavigation::Wrap)
        .pointer_navigation(CommandPointerPolicy::NearestEnabled)
        .scroll_reveal(CommandRevealPolicy::CenteredSpring(
            style.tokens.motion.fast.spring,
        ))
        .boundary_navigation(CommandBoundaryPolicy::EmptyQuery)
        .escape_behavior(CommandEscapePolicy::ClearQuery)
        .appearance(appearance(style.clone(), scheme(window, cx)))
        .parts_presentation(parts(id, style))
}
fn appearance(style: CommandStyle, scheme: ThemeScheme) -> CommandAppearance {
    let tokens = style.tokens;
    let colors = tokens.extras(scheme);
    let metrics = tokens.size.metrics(&tokens);
    let compact = tokens.size == ControlSize::Compact;
    let header = if compact { 40. } else { 48. };
    let subtitle = TextRole::Subtitle.metrics(tokens.size, &tokens);
    let caption = TextRole::Caption.metrics(tokens.size, &tokens);
    let mut p = CommandAppearance::default();
    p.root = StyleRefinement::default()
        .w_full()
        .min_w(px(0.))
        .max_h(style.max_height)
        .overflow_hidden()
        .rounded(px(tokens.shape.popup().radii(&tokens).container))
        .font_family(tokens.typography.family.clone())
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(metrics.text_size))
        .line_height(px(metrics.line_height))
        .text_color(gpui::Hsla::from(colors.foreground));
    p.input_group = Some(InputGroupAppearance {
        control: Rc::new(move |_| InputGroupControlAppearance {
            root: StyleRefinement::default()
                .w_full()
                .h(px(header))
                .border_0()
                .rounded_none()
                .p(px(0.))
                .gap(px(if compact { 8. } else { 10. })),
            input: StyleRefinement::default()
                .w_full()
                .min_w(px(0.))
                .flex_1()
                .border_0()
                .rounded_none()
                .bg(gpui::transparent_black())
                .text_size(px(subtitle.size))
                .line_height(px(if compact { 20. } else { 24. })),
            ..Default::default()
        }),
        addon: Rc::new(move |align, _| {
            let style = StyleRefinement::default().flex().items_center();
            let gap = px(if compact { 8. } else { 10. });
            match align {
                kinu_ui::InputGroupAddonAlign::Start => style.pr(gap),
                kinu_ui::InputGroupAddonAlign::End => style.pl(gap),
                _ => style,
            }
        }),
        placeholder: Some(gpui::Hsla::from(colors.muted_foreground)),
    });
    p.input_wrapper =
        StyleRefinement::default()
            .h(px(header))
            .px(px(if compact { 12. } else { 16. }));
    p.input = StyleRefinement::default().h_full();
    p.scroll_padding = gpui::Edges::all(px(4.));
    p.row = StyleRefinement::default()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(px(metrics.control_height))
        .px(px(item_padding(tokens.size)))
        .gap(px(metrics.gap))
        .rounded(px(tokens.shape.popup().radii(&tokens).item))
        .text_color(gpui::Hsla::from(colors.muted_foreground))
        .cursor_pointer();
    p.highlighted = StyleRefinement::default().text_color(gpui::Hsla::from(colors.foreground));
    p.disabled = StyleRefinement::default().opacity(0.5).cursor_default();
    p.heading = StyleRefinement::default()
        .flex()
        .flex_none()
        .items_center()
        .h(px(if compact { 24. } else { 28. }))
        .px(px(item_padding(tokens.size)))
        .text_size(px(caption.size))
        .line_height(px(caption.line_height))
        .text_color(gpui::Hsla::from(colors.muted_foreground));
    p.empty = StyleRefinement::default()
        .px(px(12.))
        .py(px(24.))
        .text_center()
        .text_color(gpui::Hsla::from(colors.muted_foreground));

    p
}
fn parts(id: ElementId, style: CommandStyle) -> CommandPartsPresentation {
    let search_style = style.clone();
    let layer_id = id.clone();
    let layer_style = style.clone();
    let frame_style = style.clone();
    let shortcut_style = style.clone();
    let list_style = style.clone();
    let viewport_tokens = style.tokens.clone();
    let footer_style = style.clone();
    let tab_id: ElementId = (id.clone(), "tabs").into();
    let tab_label_id = tab_id.clone();
    let mut tab_tokens = style.tokens.clone();
    tab_tokens.size = ControlSize::Compact;
    let tab_label_tokens = tab_tokens.clone();
    let tab_items = Rc::new(RefCell::new(Vec::<TabStripItem>::new()));
    let staged_items = tab_items.clone();
    let tabs_size = style.tokens.size;
    let header_tokens = style.tokens.clone();
    let mut presentation = CommandPartsPresentation::new()
        .tab(move |facts, window, cx| {
            let item = TabStripItem {
                id: facts.id.clone(),
                label: facts.label.clone(),
                selected: facts.selected,
                disabled: facts.disabled,
                focus: facts.focus.clone(),
            };
            let label = tab_strip_label(&tab_label_id, &item, tab_label_tokens.clone(), window, cx);
            staged_items.borrow_mut().push(item);
            label
        })
        .tabs_with_filters(move |prepared, filters, window, cx| {
            let items = std::mem::take(&mut *tab_items.borrow_mut());
            let mut row = div()
                .flex()
                .items_center()
                .flex_none()
                .min_w(px(0.))
                .gap(px(if tabs_size == ControlSize::Compact {
                    4.
                } else {
                    8.
                }))
                .px(px(if tabs_size == ControlSize::Compact {
                    8.
                } else {
                    10.
                }))
                .pb(px(if tabs_size == ControlSize::Compact {
                    6.
                } else {
                    8.
                }))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w(px(0.))
                        .items_center()
                        .child(tab_strip(tab_id, prepared, items, tab_tokens, window, cx)),
                );
            if let Some(filters) = filters {
                row = row.child(gpui::ElementContextScope::new(
                    FiltersInTabRow,
                    div().flex().flex_none().items_center().child(filters),
                ));
            }
            row.into_any_element()
        })
        .header(move |prepared, _, window, cx| {
            div()
                .flex_none()
                .border_b_1()
                .border_color(gpui::Hsla::from((header_tokens.extras(scheme(window, cx))).border).opacity(0.6))
                .child(prepared)
                .into_any_element()
        })
        .viewport(move |viewport, window, cx| {
            viewport
                .scrollbar(scrollbar(
                    gpui::Axis::Vertical,
                    viewport_tokens.clone(),
                    scheme(window, cx),
                ))
                .scroll_fade(kinu_ui::ScrollFade::new(gpui::Axis::Vertical, px(32.)))
        })
        .list_layout(move |_| CommandListLayout {
            viewport: StyleRefinement::default()
                .relative()
                .min_h(px(0.))
                .max_h(list_style.max_height),
            content: StyleRefinement::default()
                .relative()
                .flex()
                .flex_col()
                .p(px(4.))
                .gap(px(4.)),
            empty_content: StyleRefinement::default().p(px(0.)),
        })
        .shortcut(move |keys, window, cx| shortcut(keys, shortcut_style.tokens.clone(), window, cx))
        .search(move |facts, window, cx| {
            animated_icon(
                &facts.id,
                IconName::Search,
                facts.focused,
                search_style.tokens.clone(),
                window,
                cx,
            )
        })
        .row(move |facts, _, _| {
            div()
                .min_w(px(0.))
                .flex_1()
                .child(facts.label.clone())
                .into_any_element()
        })
        .behind(move |facts, window, cx| {
            highlight(&layer_id, facts, layer_style.clone(), window, cx)
        })
        .frame(move |prepared, facts, window, cx| {
            height_frame(id, prepared, facts, frame_style, window, cx)
        });
    if let Some(footer) = footer_style.footer {
        presentation = presentation.footer(move |facts, window, cx| {
            command_footer_with_tokens(facts, &footer, footer_style.tokens.clone(), window, cx)
        });
    }
    presentation
}
fn command_footer_height(size: ControlSize) -> Pixels {
    px(match size {
        ControlSize::Default => 40.,
        ControlSize::Compact => 32.,
    })
}

fn highlight(
    id: &ElementId,
    facts: &CommandListFacts,
    style: CommandStyle,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let bounds = facts
        .active_id
        .as_ref()
        .and_then(|id| facts.rows.iter().find(|row| &row.id == id))
        .and_then(|row| row.bounds);
    let snapshot = HoverSnapshot {
        active: facts.active_id.clone(),
        bounds: bounds.map(|b| gpui::Bounds::new(b.origin - facts.viewport_bounds.origin, b.size)),
        session: 1,
    };
    let colors = style.tokens.extras(scheme(window, cx));
    HoverHighlight::new(
        (id.clone(), "fill"),
        snapshot,
        colors.hover(),
        px(style.tokens.shape.popup().radii(&style.tokens).item),
        style.tokens.motion.fast,
    )
    .into_any_element()
}
struct HeightMotion {
    target: f32,
    spring: SpringState,
    tick: Instant,
}
fn height_frame(
    id: ElementId,
    prepared: AnyElement,
    facts: &CommandFrameFacts,
    style: CommandStyle,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let now = cx.background_executor().now();
    let state = window.use_keyed_state((id.clone(), "height"), cx, |_, _| None::<HeightMotion>);
    let config = style.tokens.motion.moderate.spring;
    let reduced = cx.reduce_motion();
    let height = state.update(cx, |state, _| {
        state.as_mut().map(|state| {
            let elapsed = now.saturating_duration_since(state.tick).as_secs_f32();
            state.tick = now;
            state.spring = if reduced {
                SpringState {
                    position: state.target,
                    velocity: 0.,
                }
            } else {
                config.step(state.spring, state.target, elapsed)
            };
            if config.is_settled(state.spring, state.target, 0.01) {
                state.spring = SpringState {
                    position: state.target,
                    velocity: 0.,
                };
            }
            state.spring.position
        })
    });
    if state
        .read(cx)
        .as_ref()
        .is_some_and(|s| !config.is_settled(s.spring, s.target, 0.01))
    {
        window.request_animation_frame();
    }
    let measured = state.clone();
    let content = div()
        .id((id, "natural-height"))
        .w_full()
        .flex_none()
        .on_prepainted(move |bounds, window, cx| {
            let h = f32::from(bounds.size.height);
            measured.update(cx, |state, _| match state {
                Some(state) if state.target != h => {
                    state.target = h;
                    window.request_animation_frame();
                }
                None => {
                    *state = Some(HeightMotion {
                        target: h,
                        spring: SpringState {
                            position: h,
                            velocity: 0.,
                        },
                        tick: now,
                    });
                }
                _ => {}
            });
        })
        .child(prepared);
    let (shape, shadow) = match facts.environment {
        kinu_ui::CommandEnvironment::Inline => (style.tokens.shape.popup(), SurfaceLevel::Three),
        kinu_ui::CommandEnvironment::Dialog => (style.tokens.shape, style.surface),
    };
    let mut frame = div()
        .w_full()
        .min_w(px(0.))
        .rounded(px(shape.radii(&style.tokens).container))
        .bg(style.surface.color(scheme(window, cx), &style.tokens))
        .shadow(shadow.shadows(scheme(window, cx), &style.tokens))
        .overflow_hidden()
        .child(content);
    if let Some(height) = height {
        frame = frame.h(px(height));
    }
    frame.into_any_element()
}
/// Fresh row content receives the primitive's accepted facts; its callback stays native.
pub fn command_item<T>(
    id: impl Into<ElementId>,
    value: T,
    label: impl Into<SharedString>,
    icon: IconName,
    style: CommandStyle,
) -> CommandItem<T> {
    CommandItem::new(id, value, label)
        .content_with_state(move |facts, window, cx| row(facts, icon, style.clone(), window, cx))
}
/// Replaces the label content while keeping the shared icon and native row shell.
pub fn command_item_with_content<T>(
    id: impl Into<ElementId>,
    value: T,
    label: impl Into<SharedString>,
    icon: IconName,
    style: CommandStyle,
    render: impl Fn(&CommandRowFacts, &mut Window, &mut App) -> AnyElement + 'static,
) -> CommandItem<T> {
    CommandItem::new(id, value, label).content_with_state(move |facts, window, cx| {
        let content = render(facts, window, cx);
        row_shell(facts, icon, style.tokens.clone(), content, window, cx)
    })
}
fn row(
    facts: &CommandRowFacts,
    icon: IconName,
    style: CommandStyle,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = style.tokens.extras(scheme(window, cx));
    let mut content = div()
        .flex()
        .min_w(px(0.))
        .flex_1()
        .items_baseline()
        .gap(px(8.))
        .child(
            div()
                .min_w(px(0.))
                .py(px(4.))
                .my(px(-4.))
                .truncate()
                .child(CapTrimmed::new(
                    facts.label.clone(),
                    div().child(facts.label.clone()),
                )),
        );
    if let Some(description) = &facts.description {
        content = content.child(
            div()
                .min_w(px(0.))
                .text_color(gpui::Hsla::from(colors.muted_foreground))
                .py(px(4.))
                .my(px(-4.))
                .truncate()
                .child(CapTrimmed::new(
                    description.clone(),
                    div().child(description.clone()),
                )),
        );
    }
    row_shell(
        facts,
        icon,
        style.tokens,
        content.into_any_element(),
        window,
        cx,
    )
}
fn row_shell(
    facts: &CommandRowFacts,
    icon: IconName,
    tokens: ComponentTheme,
    content: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let icon_id = ElementId::NamedChild(
        std::sync::Arc::new(facts.owner.clone()),
        format!("icon-{}", facts.id).into(),
    );
    let icon = animated_icon(
        &icon_id,
        icon,
        facts.highlighted,
        tokens.clone(),
        window,
        cx,
    );
    div()
        .flex()
        .w_full()
        .min_w(px(0.))
        .items_center()
        .gap(px(tokens.size.metrics(&tokens).gap))
        .child(icon)
        .child(content)
        .into_any_element()
}

fn animated_icon(
    id: &ElementId,
    name: IconName,
    active: bool,
    tokens: ComponentTheme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = tokens.extras(scheme(window, cx));
    let color = if active {
        gpui::Hsla::from(colors.foreground)
    } else {
        gpui::Hsla::from(colors.muted_foreground)
    };
    let stroke = if active { 2. } else { 1.5 };
    let now = cx.background_executor().now();
    let animation = window.use_keyed_state((id.clone(), "command-icon"), cx, |_, _| {
        ColorStrokeTween::new(color, stroke, now, tokens.motion.animations.color.easing)
    });
    let (color, stroke, done) = animation.update(cx, |state, _| {
        state.retarget(
            color,
            stroke,
            now,
            Duration::from_millis(tokens.motion.animations.color.duration_ms),
            tokens.motion.animations.color.easing,
        );
        state.sample(now)
    });
    if !done {
        window.request_animation_frame();
    }
    Icon::new(name)
        .size(icon_size(tokens.size))
        .stroke_width(stroke)
        .text_color(color)
        .into_any_element()
}

fn shortcut(keys: &SharedString, tokens: ComponentTheme, window: &Window, cx: &App) -> AnyElement {
    div()
        .flex()
        .ml_auto()
        .child(command_shortcut_with_tokens(
            std::slice::from_ref(keys),
            tokens,
            window,
            cx,
        ))
        .into_any_element()
}
/// Displays keyboard caps without adding key bindings or changing input ownership.
pub fn command_shortcut_with_tokens(
    keys: &[SharedString],
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let style = crate::ui::components::kbd::presentation_with_tokens(
        crate::ui::components::kbd::KbdSurface::Default, &tokens, window, cx,
    ).key;
    div().flex().flex_none().items_center().gap(px(2.))
        .children(shortcut_caps(keys).into_iter().map(|label| {
            let mut key = div().child(label);
            key.style().refine(&style);
            key
        }))
        .into_any_element()
}

fn shortcut_caps(keys: &[SharedString]) -> Vec<SharedString> {
    let mut caps = Vec::new();
    for combo in keys {
        for token in shortcut_tokens(combo) {
            let symbols = token
                .chars()
                .take_while(|ch| "⌘⌃⌥⇧↵⌫⌦⇥↑↓←→".contains(*ch))
                .count();
            let suffix = token.chars().skip(symbols).collect::<Vec<_>>();
            let preformatted = symbols > 0
                && (suffix.is_empty() || suffix.len() == 1 && suffix[0].is_ascii_alphanumeric());
            if preformatted {
                caps.extend(token.chars().map(|ch| ch.to_string().into()));
            } else {
                caps.push(shortcut_cap(&token));
            }
        }
    }
    caps
}
fn shortcut_tokens(combo: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for (index, token) in combo.trim().split('+').enumerate() {
        let token = token.trim();
        if !token.is_empty() {
            tokens.push(token.to_owned());
        } else if index > 0 && tokens.last().is_none_or(|token| token != "+") {
            tokens.push("+".into());
        }
    }
    tokens
}
fn shortcut_cap(token: &str) -> SharedString {
    let lower = token.to_lowercase();
    let label = match lower.as_str() {
        "mod" => {
            if cfg!(target_os = "macos") {
                "⌘"
            } else {
                "Ctrl"
            }
        }
        "meta" | "cmd" | "command" | "win" | "super" => {
            if cfg!(target_os = "macos") {
                "⌘"
            } else {
                "Win"
            }
        }
        "ctrl" | "control" => {
            if cfg!(target_os = "macos") {
                "⌃"
            } else {
                "Ctrl"
            }
        }
        "alt" | "option" | "opt" => {
            if cfg!(target_os = "macos") {
                "⌥"
            } else {
                "Alt"
            }
        }
        "shift" => {
            if cfg!(target_os = "macos") {
                "⇧"
            } else {
                "Shift"
            }
        }
        "enter" | "return" => {
            if cfg!(target_os = "macos") {
                "↵"
            } else {
                "Enter"
            }
        }
        "escape" | "esc" => "Esc",
        "backspace" => {
            if cfg!(target_os = "macos") {
                "⌫"
            } else {
                "Backspace"
            }
        }
        "delete" | "del" => {
            if cfg!(target_os = "macos") {
                "⌦"
            } else {
                "Del"
            }
        }
        "tab" => {
            if cfg!(target_os = "macos") {
                "⇥"
            } else {
                "Tab"
            }
        }
        "space" | "spacebar" => "Space",
        "arrowup" | "up" => "↑",
        "arrowdown" | "down" => "↓",
        "arrowleft" | "left" => "←",
        "arrowright" | "right" => "→",
        "plus" => "+",
        _ => {
            return {
                let mut letters = lower.chars();
                match letters.next() {
                    Some(first) => format!("{}{}", first.to_uppercase(), letters.as_str()).into(),
                    None => "".into(),
                }
            };
        }
    };
    label.into()
}
/// Renders hints from accepted native state without installing input handlers.
pub fn command_footer_with_tokens(
    facts: &CommandFooterFacts,
    footer: &CommandFooter,
    tokens: ComponentTheme,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let colors = tokens.extras(scheme(window, cx));
    let compact = tokens.size == ControlSize::Compact;
    let typography = TextRole::Caption.metrics(tokens.size, &tokens);
    let hints = resolved_footer_hints(facts, footer);
    let mut strip = div()
        .flex()
        .flex_none()
        .items_center()
        .overflow_hidden()
        .h(command_footer_height(tokens.size))
        .gap(px(if compact { 12. } else { 16. }))
        .px(px(if compact { 12. } else { 16. }))
        .text_size(px(typography.size))
        .line_height(px(typography.line_height))
        .text_color(gpui::Hsla::from(colors.muted_foreground));
    for hint in hints {
        strip = strip.child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .child(CapTrimmed::new(hint.label.clone(), div().child(hint.label)))
                .child(command_shortcut_with_tokens(&hint.keys, tokens.clone(), window, cx)),
        );
    }
    if matches!(footer, CommandFooter::Default)
        && let Some(action) = facts.active_action.as_ref().or(facts.active_label.as_ref())
    {
        strip = strip.child(
            div()
                .flex()
                .min_w(px(0.))
                .ml_auto()
                .items_center()
                .gap(px(6.))
                .text_color(gpui::Hsla::from(colors.foreground))
                .child(
                    div()
                        .min_w(px(0.))
                        .py(px(4.))
                        .my(px(-4.))
                        .truncate()
                        .child(CapTrimmed::new(action.clone(), div().child(action.clone()))),
                )
                .child(command_shortcut_with_tokens(&["enter".into()], tokens, window, cx)),
        );
    }
    strip.into_any_element()
}
fn resolved_footer_hints(facts: &CommandFooterFacts, footer: &CommandFooter) -> Vec<CommandHint> {
    match footer {
        CommandFooter::Default => {
            let mut hints = vec![CommandHint::new("Select", vec!["up".into(), "down".into()])];
            if facts.tabs_present {
                hints.push(CommandHint::new(
                    "Tabs",
                    vec!["left".into(), "right".into()],
                ));
            }
            if facts.dialog {
                hints.push(CommandHint::new("Close", vec!["esc".into()]));
            }
            hints
        }
        CommandFooter::Hints(hints) => hints.clone(),
    }
}

struct CommandDialogGeometry {
    width: Pixels,
    maximum_height: Pixels,
    anchor: kinu_ui::PopupViewportAnchor,
}
fn command_dialog_geometry(viewport: gpui::Size<Pixels>, step: ControlSize) -> CommandDialogGeometry {
    let height = f32::from(viewport.height);
    CommandDialogGeometry {
        width: dialog_width(DialogSize::Large, step, viewport.width),
        maximum_height: px((height * 0.76).min(440.)),
        anchor: kinu_ui::PopupViewportAnchor {
            viewport: gpui::point(0.5, (0.5 - 220. / height.max(1.)).max(0.12)),
            surface: gpui::point(0.5, 0.),
        },
    }
}
/// Presents a controlled command collection in the shared native modal shell.
/// The builder receives the viewport-constrained style before creating its native command.
pub fn command_dialog<T: Clone + 'static>(
    id: impl Into<ElementId>,
    open: bool,
    mut style: CommandStyle,
    build: impl FnOnce(CommandStyle, &mut Window, &mut App) -> kinu_ui::Command<T>,
    window: &mut Window,
    cx: &mut App,
) -> kinu_ui::Dialog {
    let geometry = command_dialog_geometry(window.fully_visible_bounds().size, style.tokens.size);
    style.max_height = geometry.maximum_height;
    let tokens = style.tokens.clone();
    let commands = build(style, window, cx).environment(kinu_ui::CommandEnvironment::Dialog);
    dialog_shell(id, open, tokens, window, cx)
        .title("Command menu")
        .description("Search for a command to run.")
        .viewport_anchor(geometry.anchor)
        .content(
            div()
                .w(geometry.width)
                .max_h(geometry.maximum_height)
                .child(commands),
        )
}

/// Compact controls placed beside tabs or in a wrapping row below the command field.
/// Controls retain their own native input, value and popup ownership.
pub fn command_filters_with_tokens(
    controls: impl IntoIterator<Item = AnyElement>,
    tokens: ComponentTheme,
) -> AnyElement {
    CommandFilters {
        controls: controls.into_iter().collect(),
        tokens,
    }
    .into_any_element()
}

#[derive(Clone, PartialEq)]
struct FiltersInTabRow;

#[derive(gpui::IntoElement)]
struct CommandFilters {
    controls: Vec<AnyElement>,
    tokens: ComponentTheme,
}
impl gpui::RenderOnce for CommandFilters {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let compact = self.tokens.size == ControlSize::Compact;
        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .children(self.controls);
        if window.element_context::<FiltersInTabRow>().is_some() {
            controls
        } else {
            controls
                .flex_wrap()
                .px(px(if compact { 8. } else { 10. }))
                .pb(px(if compact { 6. } else { 8. }))
        }
    }
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn command_shortcut(
    keys: &[SharedString],
    window: &Window,
    cx: &App,
) -> AnyElement {
    command_shortcut_with_tokens(keys, ComponentTheme::current(cx), window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn command_footer(
    facts: &CommandFooterFacts,
    footer: &CommandFooter,
    window: &Window,
    cx: &App,
) -> AnyElement {
    command_footer_with_tokens(facts, footer, ComponentTheme::current(cx), window, cx)
}

/// Uses the application theme without requiring an explicit presentation configuration.
pub fn command_filters(
    controls: impl IntoIterator<Item = AnyElement>,
    cx: &App,
) -> AnyElement {
    command_filters_with_tokens(controls, ComponentTheme::current(cx))
}
