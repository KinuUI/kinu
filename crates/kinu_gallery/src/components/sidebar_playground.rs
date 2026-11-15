use crate::theme::Theme;
use crate::ui::sidebar::sidebar_group_panel_with_tokens as sidebar_group_panel;
use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::card::{
    Card, CardGroup, CardHeaderStyle, CardImage, CardOrientation, CardStack, CardStackItem,
    CardSurfaceStyle,
};
use crate::ui::dropdown_menu::{DropdownStyle, dropdown_menu};
use crate::ui::utils::hover::{HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverTarget};
use crate::ui::utils::presentation::{ThemeScheme, ControlSize, SurfaceLevel, TextRole, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area, scroll_fade};
use crate::ui::select::{SelectStyle, SelectVariant, select};
use crate::ui::sidebar::{
    SidebarActions, SidebarChange, SidebarFacts, SidebarMenuItem, SidebarMenuSuffixSpacing,
    SidebarPeek, SidebarState, SidebarStyle, SidebarThreadStatus, SidebarVariant, sidebar,
    sidebar_group_chevron_with_tokens as sidebar_group_chevron, sidebar_input_with_tokens as sidebar_input, sidebar_inset_topbar, sidebar_logo_header, sidebar_menu, sidebar_action_button_with_tokens as sidebar_action_button, sidebar_menu_icon, sidebar_search_field,
    sidebar_thread_dot_with_state, sidebar_user_footer, sidebar_workspace_peek_header, sidebar_workspace_tile_with_tokens as sidebar_workspace_tile, sidebar_workspace_menu_tile_with_tokens as sidebar_workspace_menu_tile,
};
use crate::ui::switch::Switch;
use crate::ui::tooltip::Tooltip;
use gpui::{
    AnimationExt, AnyElement, App, Context, ElementId, IntoElement, Render, SharedString,
    StyleRefinement, Window, div, prelude::*, px,
};
use kinu_ui::{
    Collapsible, ColorScheme, MenuChoice, MenuChoices, MenuItem, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport, SelectItem, Selection,
};
use rand::{Rng, SeedableRng};

gpui::actions!(sidebar_playground, [Shuffle]);
struct PlaygroundBindings;
impl gpui::Global for PlaygroundBindings {}
use std::collections::HashSet;

trait Choice: Copy + PartialEq + 'static {
    fn options() -> &'static [(Self, &'static str)];
}
macro_rules! choices {
    ($name:ident { $($value:ident => $label:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum $name { $($value),+ }
        impl Choice for $name { fn options() -> &'static [(Self, &'static str)] { &[$((Self::$value, $label)),+] } }
    };
}
choices!(Design { Sidebar => "Sidebar", Floating => "Floating", Inset => "Inset" });
choices!(Peek { None => "None", Hover => "On hover", Click => "On click" });
choices!(Fixture { Opened => "Opened", Closed => "Closed", Loading => "Loading" });
choices!(HeaderPrimary { Dropdown => "Dropdown", Logo => "Brand logo", None => "None" });
choices!(Stacking { Horizontal => "Horizontal", Vertical => "Vertical" });
choices!(Count2 { None => "None", One => "One", Two => "Two" });
choices!(Count3 { None => "None", One => "One", Two => "Two", Three => "Three" });
choices!(Primary { Menu => "Menu", Threads => "Thread" });
choices!(FooterPrimary { Dropdown => "Dropdown", None => "None" });
choices!(Callout { None => "None", Inline => "Inline", Banner => "Banner" });
impl Count2 {
    fn count(self) -> usize {
        match self {
            Self::None => 0,
            Self::One => 1,
            Self::Two => 2,
        }
    }
}
impl Count3 {
    fn count(self) -> usize {
        match self {
            Self::None => 0,
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
        }
    }
}
#[derive(Clone, Copy)]
struct Settings {
    design: Design,
    peek: Peek,
    fixture: Fixture,
    header_primary: HeaderPrimary,
    header_stack: Stacking,
    header_actions: Count2,
    sections_collapsible: bool,
    section_actions: Count3,
    primary: Primary,
    children: bool,
    row_actions: Count3,
    row_badges: bool,
    child_icons: bool,
    child_actions: Count3,
    child_badges: bool,
    footer_primary: FooterPrimary,
    footer_stack: Stacking,
    footer_actions: Count2,
    callout: Callout,
    callout_stacked: bool,
}
impl Settings {
    fn initial() -> Self {
        Self {
            design: Design::Inset,
            peek: Peek::None,
            fixture: Fixture::Opened,
            header_primary: HeaderPrimary::Dropdown,
            header_stack: Stacking::Vertical,
            header_actions: Count2::One,
            sections_collapsible: true,
            section_actions: Count3::One,
            primary: Primary::Threads,
            children: false,
            row_actions: Count3::One,
            row_badges: false,
            child_icons: true,
            child_actions: Count3::One,
            child_badges: true,
            footer_primary: FooterPrimary::Dropdown,
            footer_stack: Stacking::Horizontal,
            footer_actions: Count2::Two,
            callout: Callout::None,
            callout_stacked: false,
        }
    }
}
struct Row {
    label: &'static str,
    icon: Option<IconName>,
    status: Option<SidebarThreadStatus>,
    badge: Option<&'static str>,
    active: bool,
}
const THREADS: [Row; 5] = [
    Row {
        label: "Sidebar component height in demo",
        icon: None,
        status: Some(SidebarThreadStatus::Active),
        badge: Some("2"),
        active: false,
    },
    Row {
        label: "Sidebar component creation",
        icon: None,
        status: Some(SidebarThreadStatus::Idle),
        badge: Some("5"),
        active: false,
    },
    Row {
        label: "Dark mode token audit",
        icon: None,
        status: Some(SidebarThreadStatus::Unread),
        badge: Some("3"),
        active: false,
    },
    Row {
        label: "Scrollbar fade regression",
        icon: None,
        status: Some(SidebarThreadStatus::Idle),
        badge: Some("1"),
        active: false,
    },
    Row {
        label: "Registry deploy pipeline",
        icon: None,
        status: Some(SidebarThreadStatus::Unread),
        badge: Some("7"),
        active: false,
    },
];
const ITEMS: [Row; 5] = [
    Row {
        label: "Home",
        icon: Some(IconName::Home),
        status: None,
        badge: Some("3"),
        active: true,
    },
    Row {
        label: "Inbox",
        icon: Some(IconName::Inbox),
        status: None,
        badge: Some("12"),
        active: false,
    },
    Row {
        label: "Calendar",
        icon: Some(IconName::Calendar),
        status: None,
        badge: Some("5"),
        active: false,
    },
    Row {
        label: "Notifications",
        icon: Some(IconName::Bell),
        status: None,
        badge: Some("8"),
        active: false,
    },
    Row {
        label: "Favorites",
        icon: Some(IconName::Star),
        status: None,
        badge: Some("2"),
        active: false,
    },
];
const CHILDREN: [(&str, Option<&str>); 3] = [
    ("Design system", Some("4")),
    ("Marketing site", Some("2")),
    ("Travel app", None),
];
const HEADER_ACTIONS: [(IconName, &str, &str); 2] = [
    (IconName::Plus, "New", "⇧⌘O"),
    (IconName::Users, "Invite", "⇧⌘I"),
];
const FOOTER_ACTIONS: [(IconName, &str); 2] =
    [(IconName::Settings, "Settings"), (IconName::Moon, "Theme")];

struct ControlHover {
    hover: HoverMotion,
    items: Vec<HoverItem>,
    origin: gpui::Point<gpui::Pixels>,
}
fn controls_hover(window: &mut Window, cx: &mut App) -> gpui::Entity<ControlHover> {
    window.use_keyed_state("sidebar-playground-controls-hover", cx, |_, _| {
        ControlHover {
            hover: HoverMotion::new(),
            items: Vec::new(),
            origin: gpui::point(px(0.), px(0.)),
        }
    })
}
fn measured_control(
    id: &'static str,
    enabled: bool,
    content: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = controls_hover(window, cx);
    div()
        .id((ElementId::from(id), "control-measure"))
        .min_w_0()
        .child(content)
        .on_prepainted(move |bounds, _, cx| {
            state.update(cx, |state, cx| {
                let key = ElementId::from(id);
                if let Some(item) = state.items.iter_mut().find(|item| item.id == key) {
                    let resized = item.bounds.size != bounds.size || item.enabled != enabled;
                    item.bounds = bounds;
                    item.enabled = enabled;
                    if resized {
                        cx.notify();
                    }
                } else {
                    state.items.push(HoverItem {
                        id: key,
                        bounds,
                        enabled,
                    });
                    cx.notify();
                }
            });
        })
        .into_any_element()
}


fn avatar_image() -> std::sync::Arc<gpui::Image> {
    static IMAGE: std::sync::OnceLock<std::sync::Arc<gpui::Image>> = std::sync::OnceLock::new();
    IMAGE.get_or_init(|| std::sync::Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png, include_bytes!("assets/sidebar/github-profile.png").to_vec(),
    ))).clone()
}

pub struct SidebarPlaygroundPreview {
    settings: Settings,
    sidebar: SidebarState,
    search: SharedString,
    selected: Option<SharedString>,
    closed_rows: HashSet<SharedString>,
    section_open: [bool; 2],
    open_control: Option<&'static str>,
    workspace_open: bool,
    user_open: bool,
    menus: HashSet<SharedString>,
    tooltips: HashSet<SharedString>,
    callouts: [bool; 3],
    callout_generation: usize,
    shuffle_key_at: Option<std::time::Instant>,
}
impl SidebarPlaygroundPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        if !cx.has_global::<PlaygroundBindings>() {
            cx.bind_keys([gpui::KeyBinding::new(
                "x",
                Shuffle,
                Some("KinuSidebarPlayground && !KinuTextInput"),
            )]);
            cx.set_global(PlaygroundBindings);
        }
        Self {
            settings: Settings::initial(),
            sidebar: SidebarState {
                open: true,
                mobile_open: false,
                width: px(256.),
            },
            search: "".into(),
            selected: None,
            closed_rows: HashSet::new(),
            section_open: [true; 2],
            open_control: None,
            workspace_open: false,
            user_open: false,
            menus: HashSet::new(),
            tooltips: HashSet::new(),
            callouts: [true; 3],
            callout_generation: 0,
            shuffle_key_at: None,
        }
    }
    fn choose<T: Choice>(
        &self,
        id: &'static str,
        label: &'static str,
        value: T,
        update: impl Fn(&mut Self, T) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let changed = cx.listener(move |this, value: &Selection<T>, _, cx| {
            if let Selection::Single(Some(value)) = value {
                update(this, *value);
                cx.notify();
            }
        });
        let opened = cx.listener(move |this, open: &bool, _, cx| {
            if *open {
                this.open_control = Some(id);
            } else if this.open_control == Some(id) {
                this.open_control = None;
            }
            cx.notify();
        });
        let mut style = SelectStyle::current(cx);
        style.variant = SelectVariant::Borderless;
        let mut control = select(
            id,
            Selection::Single(Some(value)),
            self.open_control == Some(id),
            style,
            window,
            cx,
        )
        .accessibility_label(label)
        .trigger(
            kinu_ui::SelectTrigger::new((ElementId::from(id), "select-trigger"))
                .w_auto()
                .min_w_0()
                .px(px(8.))
                .hover(|style| style.bg(gpui::transparent_black())),
        );
        for (index, (value, title)) in T::options().iter().enumerate() {
            control = control.item(SelectItem::new((id, index), *value, *title));
        }
        let control = control
            .on_open_change(move |open, _, window, cx| opened(&open, window, cx))
            .on_value_change(move |value, _, window, cx| changed(value, window, cx));
        div()
            .flex()
            .items_center()
            .justify_between()
            .pl(px(8.))
            .min_h(px(36.))
            .child(
                div()
                    .text_color(Theme::current(window, cx).muted_foreground)
                    .child(label),
            )
            .child(measured_control(
                id,
                id != "child-actions"
                    || (self.settings.primary == Primary::Menu && self.settings.children),
                control,
                window,
                cx,
            ))
            .into_any_element()
    }
    fn toggle(
        &self,
        id: &'static str,
        label: &'static str,
        checked: bool,
        enabled: bool,
        update: impl Fn(&mut Self, bool) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let changed = cx.listener(move |this, value: &bool, _, cx| {
            update(this, *value);
            cx.notify();
        });
        let control = Switch::new(id, checked)
            .label(label)
            .disabled(!enabled)
            .on_change(move |value, window, cx| changed(value, window, cx))
            .flex_row_reverse()
            .justify_between()
            .w_full()
            .min_h(px(28.))
            .px(px(8.))
            .into_any_element();
        measured_control(id, enabled, control, window, cx)
    }
    fn shuffle(&mut self) {
        let mut random = rand::rngs::StdRng::from_os_rng();
        fn pick<T: Copy>(random: &mut impl rand::Rng, values: &[T]) -> T {
            values[random.random_range(0..values.len())]
        }
        let previous = self.settings;
        let fixture = previous.fixture;
        self.settings = Settings {
            fixture,
            design: pick(
                &mut random,
                &[Design::Sidebar, Design::Floating, Design::Inset],
            ),
            peek: pick(
                &mut random,
                &[Peek::None, Peek::None, Peek::Hover, Peek::Click],
            ),
            header_primary: pick(
                &mut random,
                &[
                    HeaderPrimary::Dropdown,
                    HeaderPrimary::Dropdown,
                    HeaderPrimary::Logo,
                    HeaderPrimary::None,
                ],
            ),
            header_stack: pick(&mut random, &[Stacking::Horizontal, Stacking::Vertical]),
            header_actions: pick(
                &mut random,
                &[Count2::None, Count2::One, Count2::Two, Count2::Two],
            ),
            sections_collapsible: random.random_bool(0.75),
            section_actions: pick(
                &mut random,
                &[Count3::None, Count3::One, Count3::Two, Count3::Three],
            ),
            primary: pick(&mut random, &[Primary::Threads, Primary::Menu]),
            children: random.random_bool(0.5),
            row_actions: pick(
                &mut random,
                &[
                    Count3::None,
                    Count3::One,
                    Count3::One,
                    Count3::Two,
                    Count3::Three,
                ],
            ),
            row_badges: random.random_bool(0.5),
            child_icons: random.random_bool(0.6),
            child_actions: pick(&mut random, &[Count3::None, Count3::One, Count3::Two]),
            child_badges: random.random_bool(0.5),
            footer_primary: pick(
                &mut random,
                &[
                    FooterPrimary::Dropdown,
                    FooterPrimary::Dropdown,
                    FooterPrimary::None,
                ],
            ),
            footer_stack: pick(
                &mut random,
                &[
                    Stacking::Horizontal,
                    Stacking::Horizontal,
                    Stacking::Vertical,
                ],
            ),
            footer_actions: pick(
                &mut random,
                &[Count2::None, Count2::One, Count2::Two, Count2::Two],
            ),
            callout: pick(
                &mut random,
                &[
                    Callout::None,
                    Callout::Inline,
                    Callout::Banner,
                    Callout::Banner,
                ],
            ),
            callout_stacked: random.random_bool(0.35),
        };
        self.selected = None;
        if previous.callout == Callout::None
            || self.settings.callout == Callout::None
            || previous.callout_stacked != self.settings.callout_stacked
        {
            self.callouts = [true; 3];
            self.callout_generation = self
                .callout_generation
                .checked_add(1)
                .expect("Playground callout identity overflow");
        }
    }
    /// Renders the settings surface separately so the gallery can keep it outside the preview frame.
    pub fn render_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let settings = self.settings;
        let tokens = ComponentTheme::current(cx);
        let theme = Theme::current(window, cx);
        let metrics = TextRole::Body.metrics(tokens.size, &tokens);
        let key_scale = if let Some(started) = self.shuffle_key_at {
            let elapsed = cx
                .background_executor()
                .now()
                .saturating_duration_since(started);
            let release = tokens.motion.fast.enter;
            let spring = tokens.motion.fast.spring;
            let pressed = spring.step(
                gpui::SpringState {
                    position: 1.,
                    velocity: 0.,
                },
                0.85,
                elapsed.min(release).as_secs_f32(),
            );
            let sample = if elapsed < release {
                pressed
            } else {
                spring.step(pressed, 1., elapsed.saturating_sub(release).as_secs_f32())
            };
            if cx.reduce_motion() || (elapsed >= release && spring.is_settled(sample, 1., 0.001)) {
                self.shuffle_key_at = None;
                1.
            } else {
                window.request_animation_frame();
                cx.notify();
                sample.position
            }
        } else {
            1.
        };
        let shuffle = Button::new("shuffle")
            .accessibility_label("Shuffle the playground")
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Compact)
            .tokens(tokens.clone())
            .h(px(28.))
            .px(px(6.))
            .gap(px(6.))
            .mr(px(2.))
            .child(
                div()
                    .scale(key_scale)
                    .h(px(18.))
                    .min_w(px(18.))
                    .px(px(4.))
                    .rounded(px(2.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(gpui::Hsla::from(theme.foreground).opacity(0.08))
                    .font_family(theme.font_mono)
                    .text_size(px(TextRole::Micro.metrics(tokens.size, &tokens).size))
                    .line_height(px(TextRole::Micro.metrics(tokens.size, &tokens).size))
                    .child("X"),
            )
            .icon_end(Icon::new(IconName::Shuffle).size(16.).stroke_width(1.5))
            .on_click(cx.listener(|this, _, _, cx| {
                this.shuffle();
                cx.notify();
            }));
        let shuffle = self.tip_button(
            "shuffle-tip".into(),
            shuffle,
            "Shuffle".into(),
            "Shuffle".into_any_element(),
            tokens.clone(),
            kinu_ui::PopupSide::Top,
            window,
            cx,
        );
        let header = div()
            .flex()
            .h(px(32.))
            .items_center()
            .justify_between()
            .pl(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .child("Playground variant"),
            )
            .child(shuffle);
        let weight = tokens.typography.semibold;
        let heading = |title: &'static str| {
            div()
                .px(px(8.))
                .pt(px(8.))
                .pb(px(4.))
                .font_variations(weight.variations())
                .child(title)
        };
        let border = Theme::current(window, cx).border;
        let divider = move || div().mx(px(8.)).my(px(8.)).h(px(1.)).bg(border);
        let nested = settings.primary == Primary::Menu && settings.children;
        let hover = controls_hover(window, cx);
        let mut snapshot = hover.read(cx).hover.snapshot();
        let origin = hover.read(cx).origin;
        if let Some(bounds) = &mut snapshot.bounds {
            bounds.origin -= origin;
        }
        let background = HoverHighlight::new(
            "controls-hover",
            snapshot,
            (tokens
                .extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
                    ThemeScheme::Dark
                } else {
                    ThemeScheme::Light
                })).hover(),
            px(tokens.shape.radii(&tokens).item),
            tokens.motion.fast,
        );
        let mut controls = div()
            .font_family(tokens.typography.family.clone())
            .font_variations(tokens.typography.normal.variations())
            .text_size(px(metrics.size))
            .line_height(px(metrics.line_height))
            .flex()
            .flex_col()
            .w_full()
            .relative()
            .child(background)
            .child(header)
            .child(heading("Layout"));
        controls = controls.child(self.choose(
            "design",
            "Design",
            settings.design,
            |this, value| this.settings.design = value,
            window,
            cx,
        ));
        controls = controls.child(self.choose(
            "peek",
            "Collapsed behavior",
            settings.peek,
            |this, value| this.settings.peek = value,
            window,
            cx,
        ));
        controls = controls.child(self.choose(
            "fixture",
            "State",
            settings.fixture,
            |this, value| this.settings.fixture = value,
            window,
            cx,
        ));
        controls = controls.child(divider()).child(heading("Header"));
        controls = controls.child(self.choose(
            "header-primary",
            "Primary element",
            settings.header_primary,
            |this, value| this.settings.header_primary = value,
            window,
            cx,
        ));
        controls = controls.child(self.choose(
            "header-stack",
            "Stacking",
            settings.header_stack,
            |this, value| this.settings.header_stack = value,
            window,
            cx,
        ));
        controls = controls.child(self.choose(
            "header-actions",
            "Header actions",
            settings.header_actions,
            |this, value| this.settings.header_actions = value,
            window,
            cx,
        ));
        controls = controls.child(divider()).child(heading("Sections"));
        controls = controls.child(self.toggle(
            "sections-collapsible",
            "Collapsible",
            settings.sections_collapsible,
            true,
            |this, value| this.settings.sections_collapsible = value,
            window,
            cx,
        ));
        controls = controls.child(self.choose(
            "section-actions",
            "Section actions",
            settings.section_actions,
            |this, value| this.settings.section_actions = value,
            window,
            cx,
        ));
        controls = controls.child(divider()).child(heading("Content level 1"));
        controls = controls.child(self.choose(
            "primary",
            "Primary element",
            settings.primary,
            |this, value| {
                this.settings.primary = value;
                this.selected = None;
            },
            window,
            cx,
        ));
        controls = controls.child(self.toggle(
            "has-children",
            "Has children",
            settings.primary == Primary::Menu && settings.children,
            settings.primary == Primary::Menu,
            |this, value| this.settings.children = value,
            window,
            cx,
        ));
        controls = controls.child(self.choose(
            "row-actions",
            "Actions",
            settings.row_actions,
            |this, value| this.settings.row_actions = value,
            window,
            cx,
        ));
        controls = controls.child(self.toggle(
            "row-badges",
            "Badges",
            settings.row_badges,
            true,
            |this, value| this.settings.row_badges = value,
            window,
            cx,
        ));
        controls = controls.child(divider()).child(heading("Content level 2"));
        controls = controls.child(self.toggle(
            "child-icons",
            "Leading icon",
            nested && settings.child_icons,
            nested,
            |this, value| this.settings.child_icons = value,
            window,
            cx,
        ));
        controls = controls.child(
            div()
                .opacity(if nested { 1. } else { 0.4 })
                .pointer_events(nested)
                .child(self.choose(
                    "child-actions",
                    "Actions",
                    settings.child_actions,
                    |this, value| this.settings.child_actions = value,
                    window,
                    cx,
                )),
        );
        controls = controls.child(self.toggle(
            "child-badges",
            "Badges",
            nested && settings.child_badges,
            nested,
            |this, value| this.settings.child_badges = value,
            window,
            cx,
        ));
        controls = controls.child(divider()).child(heading("Footer"));
        controls = controls.child(self.choose(
            "footer-primary",
            "Primary element",
            settings.footer_primary,
            |this, value| this.settings.footer_primary = value,
            window,
            cx,
        ));
        controls = controls.child(self.choose(
            "footer-stack",
            "Stacking",
            settings.footer_stack,
            |this, value| this.settings.footer_stack = value,
            window,
            cx,
        ));
        controls = controls.child(self.choose(
            "footer-actions",
            "Footer actions",
            settings.footer_actions,
            |this, value| this.settings.footer_actions = value,
            window,
            cx,
        ));
        controls = controls.child(self.choose(
            "callout",
            "Callout",
            settings.callout,
            |this, value| {
                if this.settings.callout == Callout::None || value == Callout::None {
                    this.callouts = [true; 3];
                    this.callout_generation = this
                        .callout_generation
                        .checked_add(1)
                        .expect("Playground callout identity overflow");
                }
                this.settings.callout = value;
            },
            window,
            cx,
        ));
        controls = controls.child(self.toggle(
            "callout-stacked",
            "Stacked",
            settings.callout != Callout::None && settings.callout_stacked,
            settings.callout != Callout::None,
            |this, value| {
                this.settings.callout_stacked = value;
                this.callouts = [true; 3];
                this.callout_generation = this
                    .callout_generation
                    .checked_add(1)
                    .expect("Playground callout identity overflow");
            },
            window,
            cx,
        ));
        let moved = hover.clone();
        let leave = hover.clone();
        controls
            .id("playground-controls")
            .on_prepainted(move |bounds, _, cx| {
                hover.update(cx, |state, _| state.origin = bounds.origin)
            })
            .on_mouse_move(move |event, _, cx| {
                moved.update(cx, |state, cx| {
                    let ControlHover { hover, items, .. } = state;
                    if hover.update(
                        event.position,
                        items.iter().map(|item| HoverItem {
                            id: item.id.clone(),
                            bounds: item.bounds,
                            enabled: item.enabled,
                        }),
                        HoverAxis::Vertical,
                        HoverTarget::Containing,
                    ) {
                        cx.notify();
                    }
                })
            })
            .on_hover(move |hovered, _, cx| {
                if !hovered {
                    leave.update(cx, |state, cx| {
                        if state.hover.clear() {
                            cx.notify();
                        }
                    });
                }
            })
            .key_context("KinuSidebarPlayground")
            .on_action(cx.listener(|this, _: &Shuffle, window, cx| {
                if window.action_invocation() == Some(gpui::ActionInvocation::KeyRepeat) {
                    return;
                }
                this.shuffle_key_at = Some(cx.background_executor().now());
                this.shuffle();
                cx.notify();
            }))
            .into_any_element()
    }
    fn icon_button(
        &self,
        id: SharedString,
        icon: IconName,
        label: SharedString,
        tokens: ComponentTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let button = sidebar_action_button(id.clone(),label.clone(),icon,tokens.clone());
        self.tip_button(
            id,
            button,
            label.clone(),
            label.into_any_element(),
            tokens,
            kinu_ui::PopupSide::Top,
            window,
            cx,
        )
    }
    fn shortcut_button(
        &self,
        id: SharedString,
        icon: IconName,
        label: &'static str,
        shortcut: &'static str,
        tokens: ComponentTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let button = sidebar_action_button(id.clone(),label,icon,tokens.clone());
        let mut tooltip_tokens = tokens.clone();
        tooltip_tokens.size = ControlSize::Default;
        let content = div().flex().items_center().gap(px(8.))
            .child(crate::ui::tooltip::tooltip_caption_with_tokens(label.into_any_element(), &tooltip_tokens, cx))
            .child(crate::ui::tooltip::tooltip_shortcut_with_tokens(shortcut,
                crate::ui::utils::presentation::TypographyMetrics { size: 10., line_height: 16. }, &tooltip_tokens, window, cx));
        let key = id.clone();
        let view = cx.entity().downgrade();
        crate::ui::tooltip::tooltip_with_content_with_tokens(id, self.tooltips.contains(&key), format!("{label} {shortcut}"), content, tooltip_tokens, window, cx)
            .trigger(button.into_primitive(window, cx)).side(kinu_ui::PopupSide::Bottom)
            .on_open_change(move |open, _, _, cx| { if let Some(view) = view.upgrade() { view.update(cx, |this, cx| { if open { this.tooltips.insert(key.clone()); } else { this.tooltips.remove(&key); } cx.notify(); }); } })
            .into_any_element()
    }

    fn tip_button(
        &self,
        id: SharedString,
        button: Button,
        description: SharedString,
        content: AnyElement,
        tokens: ComponentTheme,
        side: kinu_ui::PopupSide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tip_id = id.clone();
        let view = cx.entity().downgrade();
        Tooltip::new(
            id.clone(),
            self.tooltips.contains(&id),
            button.into_primitive(window, cx),
            description,
        )
        .content(content)
        .tokens(tokens)
        .side(side)
        .on_open_change(move |open, _, _, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |this, cx| {
                    if open {
                        this.tooltips.insert(tip_id.clone());
                    } else {
                        this.tooltips.remove(&tip_id);
                    }
                    cx.notify();
                });
            }
        })
        .into_any_element()
    }
    fn row_suffix(
        &self,
        id: SharedString,
        actions: Count3,
        badge: Option<&'static str>,
        tokens: ComponentTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (gpui::Div, SidebarMenuSuffixSpacing, bool) {
        let count = actions.count();
        let badge_width = if badge.is_some() { 24. } else { 0. };
        let width = count as f32 * 24. + count.saturating_sub(1) as f32 * 4.;
        let mut cluster = div().flex().items_center().gap(px(4.));
        let mut menu_open = false;
        for (index, (icon, label)) in [
            (IconName::Plus, "Add"),
            (IconName::Pencil, "Rename"),
            (IconName::MoreVertical, "More options"),
        ]
        .into_iter()
        .enumerate()
        .skip(3 - count)
        {
            let action_id: SharedString = format!("{id}/action/{index}").into();
            if index == 2 {
                menu_open = self.menus.contains(&action_id);
                let view = cx.entity().downgrade();
                let key = action_id.clone();
                let popup = dropdown_menu::<()>(
                    action_id.clone(),
                    menu_open,
                    sidebar_action_button(action_id,label,icon,tokens.clone()),
                    DropdownStyle::new(tokens.clone()),
                    window,
                    cx,
                )
                .content(div().w(px(240.)).min_w_0())
                .item(
                    MenuItem::new("rename", (), "Rename")
                        .icon(|| Icon::new(IconName::Pencil).size(16.).stroke_width(1.5)),
                )
                .item(
                    MenuItem::new("share", (), "Share")
                        .icon(|| Icon::new(IconName::Link).size(16.).stroke_width(1.5)),
                )
                .item(
                    MenuItem::new("delete", (), "Delete")
                        .icon(|| Icon::new(IconName::X).size(16.).stroke_width(1.5)),
                )
                .on_open_change(move |open, _, _, cx| {
                    if let Some(view) = view.upgrade() {
                        view.update(cx, |this, cx| {
                            if open {
                                this.menus.insert(key.clone());
                            } else {
                                this.menus.remove(&key);
                            }
                            cx.notify();
                        });
                    }
                });
                cluster = cluster.child(popup);
            } else {
                cluster = cluster.child(self.icon_button(
                    action_id,
                    icon,
                    label.into(),
                    tokens.clone(),
                    window,
                    cx,
                ));
            }
        }
        (
            cluster,
            SidebarMenuSuffixSpacing {
                resting: px(badge_width + 8.),
                revealed: px(width
                    + badge_width
                    + if badge.is_some() && count > 0 { 4. } else { 0. }
                    + 8.),
            },
            menu_open,
        )
    }
    fn entry(
        &mut self,
        id: SharedString,
        label: &'static str,
        active: bool,
        icon: Option<IconName>,
        status: Option<SidebarThreadStatus>,
        badge: Option<&'static str>,
        actions: Count3,
        style: SidebarStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> SidebarMenuItem {
        let mut row = SidebarMenuItem::new(id.clone(), label).selected(active);
        if let Some(icon) = icon {
            row = row.icon_with(sidebar_menu_icon(icon, style.clone()));
        }
        if let Some(status) = status {
            row = row.icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(status, facts, style, window, cx).into_any_element() });
            if status == SidebarThreadStatus::Unread {
                row = row.accessibility_label(format!("{label}, unread"));
            }
        }
        let (actions_element, spacing, popup_open) =
            self.row_suffix(id.clone(), actions, badge, style.tokens.clone(), window, cx);
        let selected = id.clone();
        let colors =
            style
                .tokens
                .extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
                    ThemeScheme::Dark
                } else {
                    ThemeScheme::Light
                });
        let metrics = TextRole::Micro.metrics(style.tokens.size, &style.tokens);
        row.suffix_spacing(spacing)
            .suffix_with({
                let __theme_colors_foreground = colors.foreground;
                let __theme_colors_muted_foreground = colors.muted_foreground;
                move |facts, _, _| {
                let visible = facts.hovered || facts.focus_within || popup_open;
                let badge_width = if badge.is_some() { 24. } else { 0. };
                let mut suffix = div().relative().w(spacing.revealed).h_full().child(
                    div()
                        .id((facts.id.clone(), "playground-row-actions"))
                        .absolute()
                        .right(px(8.
                            + badge_width
                            + if badge.is_some() && actions != Count3::None {
                                4.
                            } else {
                                0.
                            }))
                        .top_0()
                        .bottom_0()
                        .flex()
                        .items_center()
                        .opacity(if visible { 1. } else { 0. })
                        .pointer_events(visible)
                        .transition(gpui::StyleTransition::opacity(
                            style.tokens.motion.fast.entering(),
                        ))
                        .child(actions_element),
                );
                if let Some(badge) = badge {
                    suffix = suffix.child(
                        div()
                            .absolute()
                            .right(px(8.))
                            .top_0()
                            .bottom_0()
                            .w(px(24.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .pointer_events(false)
                            .text_size(px(metrics.size))
                            .line_height(px(metrics.line_height))
                            .text_color(if facts.selected {
                                gpui::Hsla::from(__theme_colors_foreground)
                            } else {
                                gpui::Hsla::from(__theme_colors_muted_foreground)
                            })
                            .child(badge),
                    );
                }
                suffix.into_any_element()
            }
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected = Some(selected.clone());
                cx.notify();
            }))
    }
    fn content_section(
        &mut self,
        section: usize,
        style: SidebarStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let settings = self.settings;
        let label = match (settings.primary, section) {
            (Primary::Threads, 0) => "kinu",
            (Primary::Threads, _) => "portfolio-site",
            (Primary::Menu, 0) => "Platform",
            (Primary::Menu, _) => "Workspace",
        };
        let mut menu = sidebar_menu(format!("section/{section}"), style.clone(), window, cx)
            .accessibility_label(label)
            .hover_enabled(self.menus.is_empty());
        let rows = if settings.primary == Primary::Threads {
            &THREADS
        } else {
            &ITEMS
        };
        let nested = settings.primary == Primary::Menu && settings.children;
        let range = if settings.fixture == Fixture::Loading {
            0..0
        } else if section == 0 {
            0..3
        } else {
            3..5
        };
        for index in range {
            let data = &rows[index];
            let key: SharedString = format!("{section}/{}", data.label).into();
            let selected = self
                .selected
                .as_ref()
                .map_or(data.active, |selected| selected == &key);
            let status = data.status.map(|status| {
                if status == SidebarThreadStatus::Active
                    && self
                        .selected
                        .as_ref()
                        .is_some_and(|selected| selected != &key)
                {
                    SidebarThreadStatus::Unread
                } else {
                    status
                }
            });
            let active = selected || status == Some(SidebarThreadStatus::Active);
            let mut row = self.entry(
                key.clone(),
                data.label,
                active,
                data.icon,
                status,
                if settings.row_badges {
                    data.badge
                } else {
                    None
                },
                if nested {
                    Count3::None
                } else {
                    settings.row_actions
                },
                style.clone(),
                window,
                cx,
            );
            if nested {
                let parent = key.clone();
                let expanded = !self.closed_rows.contains(&key);
                row = row
                    .expanded(expanded)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.closed_rows.remove(&parent) {
                            this.closed_rows.insert(parent.clone());
                        }
                        cx.notify();
                    }));
                for (child, badge) in CHILDREN {
                    let child_key: SharedString = format!("{key}/{child}").into();
                    let active = self.selected.as_ref() == Some(&child_key);
                    row = row.child(self.entry(
                        child_key,
                        child,
                        active,
                        settings.child_icons.then_some(IconName::Folder),
                        None,
                        if settings.child_badges { badge } else { None },
                        settings.child_actions,
                        style.clone(),
                        window,
                        cx,
                    ));
                }
            }
            menu = menu.item(row);
        }
        let body = if settings.fixture == Fixture::Loading {
            self.skeleton_rows(style.clone(), window, cx)
        } else {
            menu.into_any_element()
        };
        let tokens = style.tokens.clone();
        let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        };
        let colors = tokens.extras(scheme);
        let mut group_actions = div().flex().items_center().gap(px(4.));
        for (index, (icon, title)) in [
            (IconName::Plus, "Add item"),
            (IconName::SlidersHorizontal, "Section settings"),
            (IconName::MoreVertical, "More options"),
        ]
        .into_iter()
        .take(settings.section_actions.count())
        .enumerate()
        {
            group_actions = group_actions.child(self.icon_button(
                format!("group/{section}/{index}").into(),
                icon,
                title.into(),
                tokens.clone(),
                window,
                cx,
            ));
        }
        let caption = crate::ui::utils::presentation::TextRole::Caption.metrics(tokens.size, &tokens);
        let group_actions = group_actions.into_any_element();
        let label_content = div()
            .h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .text_size(px(caption.size))
            .line_height(px(caption.line_height))
            .text_color(gpui::Hsla::from(colors.muted_foreground))
            .child(label);
        let header = if settings.sections_collapsible {
            let open = self.section_open[section];
            let group: SharedString = format!("section-label/{section}").into();
            let chevron = sidebar_group_chevron(
                ElementId::from(label), open, group.clone(), tokens.clone(), window, cx,
            );
            let group_scope = chevron.scope;
            let trigger = kinu_ui::Button::new(format!("section-trigger/{section}"))
                .accessibility_label(label)
                .track_focus(&chevron.focus)
                .w_full()
                .h(px(32.))
                .flex()
                .items_center()
                .pl(px(8.))
                .pr(px(8. + settings.section_actions.count() as f32 * 28. - if settings.section_actions.count() > 0 { 2. } else { 0. }))
                .gap(px(8.))
                .text_color(gpui::Hsla::from(colors.muted_foreground))
                .text_size(px(caption.size))
                .line_height(px(caption.line_height))
                .child(div().min_w_0().truncate().child(label))
                .child(chevron.element);
            let change = cx.listener(move |this, open: &bool, _, cx| {
                this.section_open[section] = *open;
                cx.notify();
            });
            Collapsible::new(
                format!("section-collapse/{section}"),
                open,
                trigger,
                sidebar_group_panel(format!("section-collapse/{section}"), open, &tokens, window, cx)
                    .child(body),
            )
            .trigger_layout(move |trigger| {
                div()
                    .relative()
                    .focus_scope(&group_scope)
                    .group(group)
                    .child(trigger)
                    .child(
                        div()
                            .absolute()
                            .right(px(6.))
                            .top_0()
                            .h(px(32.))
                            .flex()
                            .items_center()
                            .child(group_actions),
                    )
                    .into_any_element()
            })
            .on_open_change(move |open, window, cx| change(&open, window, cx))
            .into_any_element()
        } else {
            div()
                .child(
                    div().relative().child(label_content).child(
                        div()
                            .absolute()
                            .right(px(6.))
                            .top_0()
                            .h(px(32.))
                            .flex()
                            .items_center()
                            .child(group_actions),
                    ),
                )
                .child(body)
                .into_any_element()
        };
        div().p(px(8.)).child(header).into_any_element()
    }
    fn callout_card(
        &self,
        index: usize,
        title: &'static str,
        description: &'static str,
        tokens: ComponentTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Card {
        let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        };
        let caption = TextRole::Caption.metrics(tokens.size, &tokens);
        let muted_foreground = gpui::Hsla::from(tokens.extras(scheme).muted_foreground);
        let surface = CardSurfaceStyle::elevated(SurfaceLevel::current(window), scheme, &tokens);
        let radius = tokens.shape.radii(&tokens).container;
        let mut compact = tokens;
        compact.size = ControlSize::Compact;
        let dismiss = cx.listener(move |this, _: &(), _, cx| {
            this.callouts[index] = false;
            if !this.settings.callout_stacked || this.callouts.iter().all(|visible| !visible) {
                this.settings.callout = Callout::None;
            }
            cx.notify();
        });
        Card::new(("playground-card", index), title)
            .tokens(compact)
            .accessibility_label(format!("{title} — {description}"))
            .href("https://github.com/KinuUI/kinu")
            .description_content(
                div()
                    .truncate()
                    .text_size(px(caption.size))
                    .line_height(px(caption.line_height))
                    .text_color(muted_foreground)
                    .child(description),
            )
            .surface_style(surface)
            .min_h_0()
            .rounded(px(radius))
            .overflow_hidden()
            .on_dismiss(move |window, cx| dismiss(&(), window, cx))
    }
    fn inline_callout(
        &self,
        index: usize,
        title: &'static str,
        description: &'static str,
        icon: IconName,
        tokens: ComponentTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let color = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let brand: gpui::Hsla = gpui::rgb(0x6B97FF).into();
        let (background, foreground) = if self.settings.callout_stacked {
            (brand.opacity([0.25, 0.08, 0.15][index]), brand)
        } else {
            (color.hover(), gpui::Hsla::from(color.muted_foreground))
        };
        let card = self
            .callout_card(index, title, description, tokens.clone(), window, cx)
            .header_style(CardHeaderStyle {
                layout: StyleRefinement::default().py(px(12.)),
                text: StyleRefinement::default().gap(px(2.)),
                title: StyleRefinement::default().truncate(),
            })
            .pl(px(10.))
            .media(
                div()
                    .size(px(32.))
                    .flex_none()
                    .rounded(px(tokens.shape.radii(&tokens).item))
                    .bg(background)
                    .text_color(foreground)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Icon::new(icon).size(18.).stroke_width(1.5)),
            );
        let mut compact = tokens;
        compact.size = ControlSize::Compact;
        CardGroup::new(("playground-inline", index))
            .orientation(CardOrientation::Inline)
            .fluid_hover(false)
            .tokens(compact)
            .w_full()
            .card(card)
            .into_any_element()
    }
    fn banner_callout(
        &self,
        index: usize,
        title: &'static str,
        description: &'static str,
        tokens: ComponentTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let card = self
            .callout_card(index, title, description, tokens, window, cx)
            .header_style(CardHeaderStyle {
                layout: StyleRefinement::default().pt(px(12.)),
                text: StyleRefinement::default().gap(px(0.)),
                title: StyleRefinement::default().truncate(),
            })
            .image_style(StyleRefinement::default().aspect_ratio(2.).max_h(px(112.)))
            .image(CardImage::new(callout_banner(index), ""));
        card.into_any_element()
    }
    fn footer_callout(
        &self,
        tokens: ComponentTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.settings.callout_stacked {
            let height = match self.settings.callout {
                Callout::Inline => px(64.),
                Callout::Banner => px(180.),
                Callout::None => unreachable!("Only visible callouts are rendered"),
            };
            let mut stack = CardStack::new(
                ("playground-callout-stack", self.callout_generation),
                height,
                tokens.clone(),
            )
            .expand_on_hover(self.settings.callout == Callout::Inline);
            for (index, (id, icon, title, description)) in [
                (
                    "sidebar",
                    IconName::Panel,
                    "Sidebar is here",
                    "New in Kinu",
                ),
                (
                    "stars",
                    IconName::Star,
                    "500 stars",
                    "Find the hidden mosaic",
                ),
                (
                    "motion",
                    IconName::Play,
                    "Motion guidelines",
                    "Three spring tiers, one page",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let card = match self.settings.callout {
                    Callout::Inline => self.inline_callout(
                        index,
                        title,
                        description,
                        icon,
                        tokens.clone(),
                        window,
                        cx,
                    ),
                    Callout::Banner => {
                        self.banner_callout(index, title, description, tokens.clone(), window, cx)
                    }
                    Callout::None => unreachable!("Only visible callouts are rendered"),
                };
                stack = stack.item(CardStackItem::new(id, self.callouts[index], card));
            }
            stack.into_any_element()
        } else {
            match self.settings.callout {
                Callout::Inline => self.inline_callout(
                    0,
                    "Sidebar is here",
                    "New in Kinu",
                    IconName::Panel,
                    tokens,
                    window,
                    cx,
                ),
                Callout::Banner => self.banner_callout(
                    0,
                    "Sidebar is here",
                    "New in Kinu",
                    tokens,
                    window,
                    cx,
                ),
                Callout::None => unreachable!("Only visible callouts are rendered"),
            }
        }
    }
    pub fn render_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let settings = self.settings;
        let tokens = ComponentTheme::current(cx);
        let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        };
        let colors = tokens.extras(scheme);
        let variant = match settings.design {
            Design::Sidebar => SidebarVariant::Sidebar,
            Design::Floating => SidebarVariant::Floating,
            Design::Inset => SidebarVariant::Inset,
        };
        let style = SidebarStyle::new(tokens.clone(), variant);
        let workspace_open = self.workspace_open;
        let workspace_changed = cx.listener(|this, open: &bool, _, cx| {
            this.workspace_open = *open;
            cx.notify();
        });
        let brand_style = style.clone();
        let brand_tokens = tokens.clone();
        let brand: Box<
            dyn FnOnce(&SidebarFacts, SidebarActions, &mut Window, &mut App) -> AnyElement,
        > = match settings.header_primary {
            HeaderPrimary::Dropdown => {
                let mut choices =
                    MenuChoices::new("playground-workspaces", Selection::Single(Some("acme")));
                for (id, letter, label) in [
                    ("acme", "A", "Acme Inc"),
                    ("kinu", "K", "Kinu UI"),
                    ("personal", "P", "Personal"),
                ] {
                    let tile_tokens = tokens.clone();
                    let tile_color=match id {"acme"=>gpui::Hsla::from(colors.foreground),"personal"=>gpui::Hsla::from(colors.muted_foreground).opacity(0.6),_=>gpui::Hsla::from(colors.muted_foreground)};
                    choices = choices.item(MenuChoice::new(id, id, label).icon_with_state(
                        move |_, window, cx| {
                            sidebar_workspace_menu_tile(letter, tile_color, tile_tokens.clone(), window, cx)
                                .into_any_element()
                        },
                    ).row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
                }
                Box::new(move |facts, actions, window, cx| {
                    sidebar_workspace_peek_header::<()>(
                        "playground-workspace",
                        workspace_open,
                        "Acme Inc",
                        sidebar_workspace_tile("A", brand_tokens, window, cx),
                        facts,
                        actions,
                        brand_style,
                        window,
                        cx,
                    )
                    .choices(choices)
                    .item(
                        MenuItem::new("new-workspace", (), "New workspace")
                            .icon(|| Icon::new(IconName::Plus).size(16.).stroke_width(1.5)).row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}),
                    )
                    .on_open_change(move |open, _, window, cx| workspace_changed(&open, window, cx))
                    .into_any_element()
                })
            }
            HeaderPrimary::Logo => Box::new(move |facts, actions, window, cx| {
                sidebar_logo_header(
                    "playground-logo",
                    "Acme Inc",
                    sidebar_workspace_tile("A", brand_tokens, window, cx),
                    facts,
                    actions,
                    brand_style,
                    window,
                    cx,
                )
                .into_any_element()
            }),
            HeaderPrimary::None => Box::new(|_, _, _, _| gpui::Empty.into_any_element()),
        };
        let mut horizontal_actions = div().flex().items_center().gap(px(4.));
        let mut vertical_search = div().flex().flex_col();
        if settings.header_stack == Stacking::Horizontal {
            horizontal_actions = horizontal_actions.child(self.shortcut_button(
                "header-search".into(),
                IconName::Search,
                "Search",
                "⌘K",
                tokens.clone(),
                window,
                cx,
            ));
            for (index, (icon, label, shortcut)) in HEADER_ACTIONS
                .into_iter()
                .take(settings.header_actions.count())
                .enumerate()
            {
                horizontal_actions = horizontal_actions.child(self.shortcut_button(
                    format!("header/{index}").into(),
                    icon,
                    label,
                    shortcut,
                    tokens.clone(),
                    window,
                    cx,
                ));
            }
        } else {
            let input = sidebar_input(
                "playground-search",
                self.search.clone(),
                tokens.clone(),
                window,
                cx,
            )
            .placeholder("Search…")
            .accessibility_label("Search")
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.search = value.clone();
                cx.notify();
            }));
            vertical_search = vertical_search.child(sidebar_search_field(
                "playground-search-field",
                input,
                Some("⌘K".into()),
                style.clone(),
                window,
                cx,
            ));
            if settings.header_actions != Count2::None {
                let mut actions = sidebar_menu("header-actions", style.clone(), window, cx)
                    .accessibility_label("Actions");
                for (index, (icon, label, shortcut)) in HEADER_ACTIONS
                    .into_iter()
                    .take(settings.header_actions.count())
                    .enumerate()
                {
                    let motion = tokens.motion.fast;
                    actions = actions.item(
                        SidebarMenuItem::new(("header-action", index), label)
                            .icon_with(sidebar_menu_icon(icon, style.clone()))
                            .suffix_with({
                                let __theme_colors_muted_foreground = colors.muted_foreground;
                                move |facts, _, _| {
                                div()
                                    .id(("header-action-shortcut", index))
                                    .opacity(if facts.hovered || facts.focus_within {
                                        1.
                                    } else {
                                        0.
                                    })
                                    .transition(gpui::StyleTransition::opacity(motion.entering()))
                                    .mr(px(8.))
                                    .text_color(gpui::Hsla::from(__theme_colors_muted_foreground))
                                    .text_size(px(11.))
                                    .line_height(px(14.))
                                    .child(shortcut)
                                    .into_any_element()
                            }
                            })
                            .on_click(|_, _, _| {}),
                    );
                }
                vertical_search = vertical_search.child(actions);
            }
        }
        let content = if settings.fixture == Fixture::Loading {
            self.content_section(0, style.clone(), window, cx)
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(self.content_section(0, style.clone(), window, cx))
                .child(self.content_section(1, style.clone(), window, cx))
                .into_any_element()
        };
        let content = scroll_area(
            "playground-scroll",
            scroll_fade(
                ScrollAreaViewport::new()
                    .child(ScrollAreaContent::new().w_full().min_w_0().child(content)),
                gpui::Axis::Vertical,
            ),
            ScrollAreaAxes::Vertical,
            tokens.clone(),
            window,
            cx,
        )
        .min_h_0()
        .flex_1()
        .w_full();
        let mut footer = div().flex().flex_col().gap(px(8.)).p(px(8.));
        if settings.callout != Callout::None {
            footer = footer.child(self.footer_callout(tokens.clone(), window, cx));
        }
        let has_user = settings.footer_primary == FooterPrimary::Dropdown;
        let has_footer = has_user
            || settings.footer_actions != Count2::None
            || settings.callout != Callout::None;
        if settings.callout != Callout::None
            && !has_user
            && settings.footer_actions == Count2::None
            && settings.design == Design::Inset
        {
            footer = footer.pb(px(0.));
        }
        let mut footer_row = div().flex().items_center().gap(px(4.)).pr(px(6.));
        if settings.footer_stack == Stacking::Vertical && settings.footer_actions != Count2::None {
            let mut actions = sidebar_menu("footer-actions", style.clone(), window, cx)
                .accessibility_label("Footer actions");
            for (index, (icon, label)) in FOOTER_ACTIONS
                .into_iter()
                .take(settings.footer_actions.count())
                .enumerate()
            {
                actions = actions.item(
                    SidebarMenuItem::new(("footer-action", index), label)
                        .icon_with(sidebar_menu_icon(icon, style.clone()))
                        .on_click(|_, _, _| {}),
                );
            }
            footer = footer.child(actions);
        }
        if has_user {
            let change = cx.listener(|this, open: &bool, _, cx| {
                this.user_open = *open;
                cx.notify();
            });
            let avatar = div()
                .size(px(20.))
                .rounded_full()
                .overflow_hidden()
                .relative()
                .child(
                    gpui::img(avatar_image())
                        .size(px(20.))
                        .object_fit(gpui::ObjectFit::Cover),
                )
                .child(div().absolute().inset_0().rounded_full().shadow(vec![
                        gpui::BoxShadow::new(px(0.), px(0.), gpui::Hsla::from(colors.overlay).opacity(0.1))
                            .spread_radius(px(1.))
                            .inset(),
                    ]));
            let user = sidebar_user_footer::<()>(
                "playground-user",
                self.user_open,
                "okao",
                avatar,
                style.clone(),
                window,
                cx,
            )
            .item(
                MenuItem::new("profile", (), "Profile")
                    .icon(|| Icon::new(IconName::User).size(16.).stroke_width(1.5)),
            )
            .item(
                MenuItem::new("settings", (), "Settings")
                    .icon(|| Icon::new(IconName::Settings).size(16.).stroke_width(1.5)),
            )
            .item(
                MenuItem::new("logout", (), "Log out")
                    .icon(|| Icon::new(IconName::ArrowLeft).size(16.).stroke_width(1.5)),
            )
            .on_open_change(move |open, _, window, cx| change(&open, window, cx));
            if settings.footer_stack == Stacking::Horizontal {
                footer_row = footer_row.child(div().flex_1().min_w_0().child(user));
            } else {
                footer = footer.child(user);
            }
        }
        if settings.footer_stack == Stacking::Horizontal {
            for (index, (icon, label)) in FOOTER_ACTIONS
                .into_iter()
                .take(settings.footer_actions.count())
                .enumerate()
            {
                footer_row = footer_row.child(self.icon_button(
                    format!("footer/{index}").into(),
                    icon,
                    label.into(),
                    tokens.clone(),
                    window,
                    cx,
                ));
            }
            if has_user || settings.footer_actions != Count2::None {
                footer = footer.child(footer_row);
            }
        }
        let state = SidebarState {
            open: settings.fixture != Fixture::Closed,
            ..self.sidebar
        };
        let peek = match settings.peek {
            Peek::None => SidebarPeek::None,
            Peek::Hover => SidebarPeek::Hover,
            Peek::Click => SidebarPeek::Click,
        };
        let main_style = style.clone();
        let shell = sidebar("sidebar-playground", state, style, window, cx)
            .peek(peek)
            .breakpoint(px(0.))
            .on_change(cx.listener(|this, change: &SidebarChange, _, cx| {
                this.sidebar = change.state;
                this.settings.fixture = if change.state.open {
                    Fixture::Opened
                } else {
                    Fixture::Closed
                };
                cx.notify();
            }))
            .sidebar(move |facts, actions, window, cx| {
                let brand = brand(facts, actions, window, cx);
                let mut header = div().flex().flex_col().gap(px(8.)).p(px(8.));
                if settings.header_stack == Stacking::Horizontal {
                    header = header.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .pr(px(6.))
                            .child(div().flex_1().min_w_0().child(brand))
                            .child(horizontal_actions),
                    );
                } else {
                    if settings.header_primary != HeaderPrimary::None {
                        header = header.child(brand);
                    }
                    header = header.child(vertical_search);
                }
                div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .min_h_0()
                    .child(header)
                    .child(content)
                    .when(has_footer, |root| root.child(footer))
            })
            .main(move |facts, actions, window, cx| {
                div()
                    .size_full()
                    .min_w_0()
                    .when(settings.design == Design::Floating, |root| root.pt(px(8.)))
                    .child(sidebar_inset_topbar(
                        "playground-topbar",
                        facts,
                        actions,
                        main_style,
                        window,
                        cx,
                    ))
            });
        div()
            .id("playground-preview")
            .key_context("KinuSidebarPlayground")
            .on_action(cx.listener(|this, _: &Shuffle, window, cx| {
                if window.action_invocation() == Some(gpui::ActionInvocation::KeyRepeat) {
                    return;
                }
                this.shuffle_key_at = Some(cx.background_executor().now());
                this.shuffle();
                cx.notify();
            }))
            .w_full()
            .h(px(if window.viewport_size().width < px(768.) {
                560.
            } else {
                640.
            }))
            .overflow_hidden()
            .child(shell)
            .into_any_element()
    }
    fn skeleton_rows(
        &self,
        style: SidebarStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = style.tokens;
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        });
        let mut group = div().flex().flex_col().gap(px(4.));
        for (index, width) in [0.62, 0.74, 0.55, 0.82].into_iter().enumerate() {
            let skeleton = div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .h(px(if tokens.size == ControlSize::Compact {
                    28.
                } else {
                    32.
                }))
                .child(
                    div()
                        .size(px(16.))
                        .flex_none()
                        .rounded(px(6.))
                        .bg(colors.hover()),
                )
                .child(
                    div()
                        .h(px(16.))
                        .w(gpui::relative(width))
                        .rounded(px(6.))
                        .bg(colors.hover()),
                );
            let skeleton = if cx.reduce_motion() {
                skeleton.into_any_element()
            } else {
                skeleton
                    .with_animation(
                        ("sidebar-skeleton", index),
                        gpui::Animation::new(std::time::Duration::from_secs(2)).repeat(),
                        |element, progress| {
                            element.opacity(
                                1. - 0.5
                                    * gpui::bounce(gpui::cubic_bezier(0.4, 0., 0.6, 1.))(progress),
                            )
                        },
                    )
                    .into_any_element()
            };
            group = group.child(skeleton);
        }
        group.into_any_element()
    }
}
impl Render for SidebarPlaygroundPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_preview(window, cx)
    }
}
fn callout_banner(index: usize) -> std::sync::Arc<gpui::Image> {
    static IMAGES: std::sync::LazyLock<[std::sync::Arc<gpui::Image>; 3]> =
        std::sync::LazyLock::new(|| {
            [
                include_bytes!("assets/card/banner.svg").as_slice(),
                include_bytes!("assets/card/banner-stack-stars.svg").as_slice(),
                include_bytes!("assets/card/banner-stack-motion.svg").as_slice(),
            ]
            .map(|bytes| {
                std::sync::Arc::new(gpui::Image::from_bytes(
                    gpui::ImageFormat::Svg,
                    bytes.to_vec(),
                ))
            })
        });
    IMAGES[index].clone()
}

/// A separate view observes the same state owner while keeping the controls in their own render boundary.
pub struct SidebarPlaygroundControls {
    preview: gpui::Entity<SidebarPlaygroundPreview>,
    _subscription: gpui::Subscription,
}
impl SidebarPlaygroundControls {
    pub fn new(
        preview: gpui::Entity<SidebarPlaygroundPreview>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscription = cx.observe(&preview, |_, _, cx| cx.notify());
        Self {
            preview,
            _subscription: subscription,
        }
    }
}
impl Render for SidebarPlaygroundControls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.preview
            .update(cx, |preview, cx| preview.render_controls(window, cx))
    }
}
