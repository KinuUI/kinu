use crate::theme::Theme;
use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::dialog::{DialogSize, DialogStyle, dialog};
use crate::ui::utils::presentation::{ThemeScheme, TextRole, ComponentTheme};
use crate::ui::icon::IconName;
use crate::ui::input_group::{InputField, InputGroup};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area, scroll_fade};
use crate::ui::select::{SelectStyle, SelectVariant, select, select_icon_with_tokens as select_icon};
use crate::ui::sidebar::{SidebarStyle, SidebarVariant, sidebar, sidebar_menu, sidebar_menu_icon};
use crate::ui::switch::Switch;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, IntoElement, Render, SharedString, StyleRefinement, Window, div, px};
use kinu_ui::{ColorScheme, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport, SelectItem, Selection, SidebarAppearance, SidebarCollapse, SidebarMenuItem, SidebarShortcut, SidebarState};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section { General, Notifications, Appearance, Security, Members }
impl Section {
    fn value(self) -> &'static str {
        match self { Self::General => "general", Self::Notifications => "notifications", Self::Appearance => "appearance", Self::Security => "security", Self::Members => "members" }
    }
    fn label(self) -> &'static str {
        match self { Self::General => "General", Self::Notifications => "Notifications", Self::Appearance => "Appearance", Self::Security => "Security", Self::Members => "Members" }
    }
    fn icon(self) -> IconName {
        match self { Self::General => IconName::Settings, Self::Notifications => IconName::Bell, Self::Appearance => IconName::Palette, Self::Security => IconName::Shield, Self::Members => IconName::Users }
    }
    fn description(self) -> &'static str {
        match self {
            Self::General => "Workspace name, language, and region.",
            Self::Notifications => "What reaches your inbox and when.",
            Self::Appearance => "Theme and density for this device.",
            Self::Security => "Sign-in protection and active sessions.",
            Self::Members => "Who can access this workspace.",
        }
    }
}
const SECTIONS: [Section; 5] = [Section::General, Section::Notifications, Section::Appearance, Section::Security, Section::Members];
#[derive(Clone, Copy, PartialEq, Eq)]
enum ChoiceKey { Section, Language, Timezone, Theme, Density, JaneRole, SamRole, RaviRole }
impl ChoiceKey {
    fn id(self) -> &'static str {
        match self { Self::Section => "settings-section", Self::Language => "settings-language", Self::Timezone => "settings-timezone", Self::Theme => "settings-theme", Self::Density => "settings-density", Self::JaneRole => "settings-jane-role", Self::SamRole => "settings-sam-role", Self::RaviRole => "settings-ravi-role" }
    }
    fn label(self) -> &'static str {
        match self { Self::Section => "Section", Self::Language => "Language", Self::Timezone => "Timezone", Self::Theme => "Theme", Self::Density => "Density", Self::JaneRole => "Jane Doe role", Self::SamRole => "Sam Park role", Self::RaviRole => "Ravi Patel role" }
    }
}
struct Choice { value: &'static str, label: &'static str, icon: Option<IconName> }
const LANGUAGES: [Choice; 4] = [
    Choice { value: "en", label: "English", icon: None }, Choice { value: "fr", label: "Français", icon: None },
    Choice { value: "de", label: "Deutsch", icon: None }, Choice { value: "ja", label: "日本語", icon: None },
];
const TIMEZONES: [Choice; 5] = [
    Choice { value: "utc-8", label: "(UTC−8) Pacific", icon: None }, Choice { value: "utc-5", label: "(UTC−5) Eastern", icon: None },
    Choice { value: "utc+0", label: "(UTC+0) London", icon: None }, Choice { value: "utc+1", label: "(UTC+1) Paris", icon: None },
    Choice { value: "utc+9", label: "(UTC+9) Tokyo", icon: None },
];
const THEMES: [Choice; 3] = [
    Choice { value: "system", label: "System", icon: Some(IconName::Monitor) },
    Choice { value: "light", label: "Light", icon: Some(IconName::Sun) }, Choice { value: "dark", label: "Dark", icon: Some(IconName::Moon) },
];
const DENSITIES: [Choice; 2] = [Choice { value: "default", label: "Default", icon: None }, Choice { value: "compact", label: "Compact", icon: None }];
const ROLES: [Choice; 3] = [Choice { value: "owner", label: "Owner", icon: None }, Choice { value: "admin", label: "Admin", icon: None }, Choice { value: "member", label: "Member", icon: None }];
struct Preferences {
    name: SharedString, language: &'static str, timezone: &'static str,
    digest: bool, mentions: bool, updates: bool, theme: &'static str, density: &'static str,
    two_factor: bool, alerts: bool, jane_role: &'static str, sam_role: &'static str, ravi_role: &'static str,
}
impl Preferences {
    fn new() -> Self {
        Self { name: "Acme Inc".into(), language: "en", timezone: "utc+1", digest: true, mentions: true, updates: false,
            theme: "system", density: "default", two_factor: true, alerts: true, jane_role: "owner", sam_role: "admin", ravi_role: "member" }
    }
}
pub struct SidebarDialogPreview {
    current: Section,
    dialog_open: bool,
    opened: Option<ChoiceKey>,
    preferences: Preferences,
}
impl SidebarDialogPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { current: Section::General, dialog_open: false, opened: None, preferences: Preferences::new() }
    }
    fn change_section(&mut self, next: Section) {
        if self.current != next {
            self.current = next;
            self.preferences = Preferences::new();
            self.opened = None;
        }
    }
    fn selected(&self, key: ChoiceKey) -> &'static str {
        match key {
            ChoiceKey::Section => self.current.value(), ChoiceKey::Language => self.preferences.language,
            ChoiceKey::Timezone => self.preferences.timezone, ChoiceKey::Theme => self.preferences.theme,
            ChoiceKey::Density => self.preferences.density, ChoiceKey::JaneRole => self.preferences.jane_role,
            ChoiceKey::SamRole => self.preferences.sam_role, ChoiceKey::RaviRole => self.preferences.ravi_role,
        }
    }
    fn apply_choice(&mut self, key: ChoiceKey, value: &'static str) {
        match key {
            ChoiceKey::Section => self.change_section(SECTIONS.into_iter().find(|section| section.value() == value).expect("A settings section option")),
            ChoiceKey::Language => self.preferences.language = value, ChoiceKey::Timezone => self.preferences.timezone = value,
            ChoiceKey::Theme => self.preferences.theme = value, ChoiceKey::Density => self.preferences.density = value,
            ChoiceKey::JaneRole => self.preferences.jane_role = value, ChoiceKey::SamRole => self.preferences.sam_role = value,
            ChoiceKey::RaviRole => self.preferences.ravi_role = value,
        }
    }
    fn choice(&self, key: ChoiceKey, choices: &[Choice], variant: SelectVariant, window: &mut Window, cx: &mut Context<Self>) -> kinu_ui::Select<&'static str> {
        let tokens = ComponentTheme::current(cx);
        let mut style = SelectStyle::new(tokens.clone()); style.variant = variant;
        let opened = cx.listener(move |this, open: &bool, _, cx| {
            if *open { this.opened = Some(key); } else if this.opened == Some(key) { this.opened = None; }
            cx.notify();
        });
        let changed = cx.listener(move |this, selected: &Selection<&'static str>, _, cx| {
            if let Selection::Single(Some(value)) = selected { this.apply_choice(key, *value); cx.notify(); }
        });
        let mut control = select(key.id(), Selection::Single(Some(self.selected(key))), self.opened == Some(key), style, window, cx)
            .placeholder(key.label()).accessibility_label(key.label())
            .on_open_change(move |next, _, window, cx| opened(&next, window, cx))
            .on_value_change(move |next, _, window, cx| changed(next, window, cx));
        for choice in choices {
            let mut item = SelectItem::new(choice.value, choice.value, choice.label);
            if let Some(icon) = choice.icon { item = item.icon(select_icon(icon, tokens.clone())); }
            control = control.item(item);
        }
        control
    }
    fn setting_row(label: &'static str, description: &'static str, control: impl IntoElement, colors: &&Theme, tokens: &ComponentTheme) -> Div {
        let body = TextRole::Body.metrics(tokens.size, tokens);
        let caption = TextRole::Caption.metrics(tokens.size, tokens);
        div().flex().items_center().justify_between().gap(px(24.)).py(px(16.))
            .border_b_1().border_color(gpui::Hsla::from(colors.border).opacity(0.6))
            .child(div().flex().flex_col().min_w_0().gap(px(2.))
                .child(div().text_size(px(body.size)).line_height(px(body.line_height)).text_color(gpui::Hsla::from(colors.foreground)).child(label))
                .child(div().text_size(px(caption.size)).line_height(px(caption.line_height)).text_color(gpui::Hsla::from(colors.muted_foreground)).child(description)))
            .child(div().flex_none().child(control))
    }
    fn section_panel(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tokens = ComponentTheme::current(cx);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light });
        let mut body = div().flex().flex_col().w_full();
        match self.current {
            Section::General => {
                let name = InputGroup::new("settings-workspace-name").tokens(tokens.clone()).w_full().field(
                    InputField::new("workspace-name", "Workspace name", self.preferences.name.clone()).placeholder("Acme Inc")
                        .on_change(cx.listener(|this, name: &SharedString, _, cx| { this.preferences.name = name.clone(); cx.notify(); })));
                let language = self.choice(ChoiceKey::Language, &LANGUAGES, SelectVariant::Bordered, window, cx);
                let timezone = self.choice(ChoiceKey::Timezone, &TIMEZONES, SelectVariant::Bordered, window, cx);
                body = body.gap(px(24.)).child(name).child(div().flex().flex_col()
                    .child(Self::setting_row("Language", "Used for the interface and emails.", language, &colors, &tokens))
                    .child(Self::setting_row("Timezone", "Dates and reminders follow it.", timezone, &colors, &tokens).border_b_0()));
            }
            Section::Notifications => {
                let digest = Switch::new("daily-digest", self.preferences.digest).tokens(tokens.clone()).accessibility_label("Daily digest")
                    .on_change(cx.listener(|this, value: &bool, _, cx| { this.preferences.digest = *value; cx.notify(); })).into_any_element();
                let mentions = Switch::new("mentions", self.preferences.mentions).tokens(tokens.clone()).accessibility_label("Mentions")
                    .on_change(cx.listener(|this, value: &bool, _, cx| { this.preferences.mentions = *value; cx.notify(); })).into_any_element();
                let updates = Switch::new("product-updates", self.preferences.updates).tokens(tokens.clone()).accessibility_label("Product updates")
                    .on_change(cx.listener(|this, value: &bool, _, cx| { this.preferences.updates = *value; cx.notify(); })).into_any_element();
                body = body.child(Self::setting_row("Daily digest", "One email each morning with what changed.", digest, &colors, &tokens))
                    .child(Self::setting_row("Mentions", "When someone @-mentions you.", mentions, &colors, &tokens))
                    .child(Self::setting_row("Product updates", "New features, once a month at most.", updates, &colors, &tokens).border_b_0());
            }
            Section::Appearance => {
                let theme = self.choice(ChoiceKey::Theme, &THEMES, SelectVariant::Bordered, window, cx);
                let density = self.choice(ChoiceKey::Density, &DENSITIES, SelectVariant::Bordered, window, cx);
                body = body.child(Self::setting_row("Theme", "Follows the system unless you pick one.", theme, &colors, &tokens))
                    .child(Self::setting_row("Density", "Row height across lists and tables.", density, &colors, &tokens).border_b_0());
            }
            Section::Security => {
                let two_factor = Switch::new("two-factor", self.preferences.two_factor).tokens(tokens.clone()).accessibility_label("Two-factor authentication")
                    .on_change(cx.listener(|this, value: &bool, _, cx| { this.preferences.two_factor = *value; cx.notify(); })).into_any_element();
                let alerts = Switch::new("sign-in-alerts", self.preferences.alerts).tokens(tokens.clone()).accessibility_label("New sign-in alerts")
                    .on_change(cx.listener(|this, value: &bool, _, cx| { this.preferences.alerts = *value; cx.notify(); })).into_any_element();
                let sign_out = Button::new("sign-out-everywhere").tokens(tokens.clone()).variant(ButtonVariant::Secondary).size(ButtonSize::Compact).label("Sign out everywhere").into_any_element();
                body = body.child(Self::setting_row("Two-factor authentication", "A code from your authenticator app at sign-in.", two_factor, &colors, &tokens))
                    .child(Self::setting_row("New sign-in alerts", "Email when a new device signs in.", alerts, &colors, &tokens))
                    .child(Self::setting_row("Active sessions", "3 devices are signed in right now.", sign_out, &colors, &tokens).border_b_0());
            }
            Section::Members => {
                for (key, name, email) in [(ChoiceKey::JaneRole, "Jane Doe", "jane@acme.com"), (ChoiceKey::SamRole, "Sam Park", "sam@acme.com"), (ChoiceKey::RaviRole, "Ravi Patel", "ravi@acme.com")] {
                    let role = self.choice(key, &ROLES, SelectVariant::Borderless, window, cx);
                    let row = Self::setting_row(name, email, role, &colors, &tokens);
                    body = body.child(row);
                }
                body = body.child(div().flex().items_start().pt(px(16.)).child(Button::new("invite-people").tokens(tokens.clone()).variant(ButtonVariant::Secondary).size(ButtonSize::Compact).label("Invite people")));
            }
        }
        body.into_any_element()
    }
}
impl Render for SidebarDialogPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let mut style = DialogStyle::new(tokens.clone());
        style.size = DialogSize::ExtraLarge;
        let caption = TextRole::Caption.metrics(tokens.size, &tokens);
        let title = TextRole::Title.metrics(tokens.size, &tokens);
        let body_type = TextRole::Body.metrics(tokens.size, &tokens);
        let colors = tokens.extras(if ColorScheme::current(window, cx) == ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light });
        let narrow = window.viewport_size().width < px(640.);
        let height = px(640.).min((window.viewport_size().height - px(64.)).max(px(0.)));
        let header = if narrow {
            let options = SECTIONS.map(|section| Choice { value: section.value(), label: section.label(), icon: Some(section.icon()) });
            div().flex().flex_col().gap(px(4.)).px(px(24.)).pt(px(20.)).pb(px(16.)).pr(px(48.))
                .child(div().flex().flex_col().w_full()
                    .child(div().mb(px(12.)).text_size(px(title.size)).line_height(px(title.line_height)).child("Settings"))
                    .child(self.choice(ChoiceKey::Section, &options, SelectVariant::Bordered, window, cx)
                        .w_full().trigger_style(StyleRefinement::default().w_full())))
        } else {
            div().flex().flex_col().gap(px(4.)).px(px(24.)).pt(px(20.)).pb(px(16.)).pr(px(48.))
                .child(div().text_size(px(title.size)).line_height(px(title.line_height)).font_weight(tokens.typography.normal.weight).font_variations(tokens.typography.normal.variations()).child(self.current.label()))
                .child(div().text_size(px(body_type.size)).line_height(px(body_type.line_height)).text_color(gpui::Hsla::from(colors.muted_foreground)).child(self.current.description()))
        };
        let body = self.section_panel(window, cx);
        let scrolling = scroll_area("settings-panel-scroll", scroll_fade(ScrollAreaViewport::new().accessibility_label("Settings controls")
            .child(ScrollAreaContent::new().w_full().min_w_0().child(div().flex().flex_col().gap(px(24.)).px(px(24.)).pb(px(24.)).child(body))), gpui::Axis::Vertical),
            ScrollAreaAxes::Vertical, tokens.clone(), window, cx).min_h_0().flex_1().w_full();
        let panel = div().flex().flex_col().flex_1().min_w_0().min_h_0().h_full().child(header).child(scrolling);
        let shell = if narrow {
            div().w_full().h(height).child(panel).into_any_element()
        } else {
            let mut menu_style = SidebarStyle::new(tokens.clone(), SidebarVariant::Sidebar);
            menu_style.focus_ring = false;
            menu_style.surface = Some(style.surface);
            let mut menu = sidebar_menu("settings-sections", menu_style.clone(), window, cx).accessibility_label("Workspace settings");
            for section in SECTIONS {
                menu = menu.item(SidebarMenuItem::new(section.value(), section.label()).selected(self.current == section)
                    .icon_with(sidebar_menu_icon(section.icon(), menu_style.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| { this.change_section(section); cx.notify(); })));
            }
            let panel_bg = gpui::Hsla::from(colors.overlay).opacity(0.03);
            let root_tokens = tokens.clone();
            sidebar("settings-sidebar", SidebarState { open: true, mobile_open: false, width: px(208.) }, menu_style, window, cx)
                .collapse(SidebarCollapse::None).shortcut(SidebarShortcut::None).resizable(false).breakpoint(px(0.))
                .appearance(SidebarAppearance {
                    root: StyleRefinement::default().flex().size_full().text_color(gpui::Hsla::from(colors.foreground)).font_family(tokens.typography.family.clone())
                        .font_weight(tokens.typography.normal.weight).font_variations(tokens.typography.normal.variations()).text_size(px(body_type.size)).line_height(px(body_type.line_height)),
                    panel: StyleRefinement::default().bg(panel_bg).border_r_1().border_color(gpui::Hsla::from(colors.border)).min_w_0().min_h_0(),
                    main: StyleRefinement::default().flex_1().min_w_0().min_h_0(),
                    ..Default::default()
                })
                .panel_presentation(|_, _, content, _, _| content)
                .sidebar({
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move |_, _, _, _| div().flex().flex_col().size_full().min_h_0()
                    .child(div().px(px(16.)).pt(px(20.)).pb(px(8.)).text_size(px(title.size)).line_height(px(title.line_height)).font_weight(root_tokens.typography.normal.weight).child("Settings"))
                    .child(div().px(px(8.)).py(px(8.)).flex().flex_col()
                        .child(div().flex().items_center().h(px(32.)).px(px(8.)).text_size(px(caption.size)).line_height(px(caption.line_height)).text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).child("Workspace"))
                        .child(menu))
                })
                .main(move |_, _, _, _| panel)
                .w_full().h(height).into_any_element()
        };
        style.panel = StyleRefinement::default().p(px(0.)).overflow_hidden();
        let changed = cx.listener(|this, open: &bool, _, cx| { this.dialog_open = *open; if !*open { this.opened = None; this.preferences = Preferences::new(); } cx.notify(); });
        dialog("sidebar-settings-dialog", self.dialog_open, div().w_full().h(height).child(shell), style, window, cx)
            .title("Settings").description("Workspace and account settings.")
            .trigger(Button::new("open-sidebar-dialog").label("Open settings").variant(ButtonVariant::Secondary).tokens(tokens).into_primitive(window, cx))
            .on_open_change(move |open, _, window, cx| changed(&open, window, cx))
    }
}
