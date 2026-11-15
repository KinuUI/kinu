use crate::ui::sidebar::sidebar_group_panel_with_tokens as sidebar_group_panel;
use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area, scroll_fade};
use crate::ui::sidebar::{
    SidebarMenuItem, SidebarState, SidebarStyle, SidebarVariant, sidebar, sidebar_inset_topbar,
    sidebar_input_with_tokens as sidebar_input, sidebar_search_field, sidebar_workspace_header, sidebar_workspace_tile_with_tokens as sidebar_workspace_tile, sidebar_workspace_menu_tile_with_tokens as sidebar_workspace_menu_tile, sidebar_menu, sidebar_menu_icon,
};
use gpui::prelude::*;
use gpui::{AnimationExt, AnyElement, Context, ElementId, FocusHandle, IntoElement, Render, SharedString, Subscription, Window, div, px};
use std::collections::HashSet;
use kinu_ui::MenuItem;
use kinu_ui::{Collapsible, ColorScheme, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};



struct WikiBranch {
    icon: IconName,
    label: &'static str,
    children: [(IconName, &'static str); 2],
}
const PRIVATE: [WikiBranch; 2] = [
    WikiBranch { icon: IconName::Pencil, label: "Drafts", children: [(IconName::Star, "Onboarding revamp"), (IconName::Search, "Competitor teardown")] },
    WikiBranch { icon: IconName::Calendar, label: "Weekly notes", children: [(IconName::Clock, "Week 35 — planning"), (IconName::Mail, "Week 34 — retro")] },
];
const SHARED: [WikiBranch; 2] = [
    WikiBranch { icon: IconName::Brain, label: "Engineering", children: [(IconName::Link, "API guidelines"), (IconName::Play, "Release process")] },
    WikiBranch { icon: IconName::Globe, label: "Product hub", children: [(IconName::MessageCircle, "Customer interviews"), (IconName::Star, "Roadmap")] },
];
const RECENT: [WikiBranch; 2] = [
    WikiBranch { icon: IconName::Clock, label: "Today", children: [(IconName::Star, "Onboarding revamp"), (IconName::Link, "API guidelines")] },
    WikiBranch { icon: IconName::Calendar, label: "Yesterday", children: [(IconName::MessageCircle, "Customer interviews"), (IconName::Play, "Release process")] },
];
struct SectionFocus {
    handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

pub struct SidebarNestingPreview {
    sidebar: SidebarState,
    current: SharedString,
    query: SharedString,
    workspace_open: bool,
    private_open: bool,
    shared_open: bool,
    recent_open: bool,
    branches_open: HashSet<&'static str>,
}
impl SidebarNestingPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            sidebar: SidebarState { open: true, mobile_open: false, width: px(256.) },
            current: "".into(), query: "".into(), workspace_open: false,
            private_open: false, shared_open: true, recent_open: true,
            branches_open: HashSet::from(["Today", "Yesterday"]),
        }
    }
    fn wiki_section(
        &self,
        label: &'static str,
        open: bool,
        branches: &'static [WikiBranch],
        style: SidebarStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = style.tokens.clone();
        let caption = crate::ui::utils::presentation::TextRole::Caption.metrics(tokens.size, &tokens);
        let scheme = match ColorScheme::current(window, cx) {
            ColorScheme::Dark => ThemeScheme::Dark,
            ColorScheme::Light => ThemeScheme::Light,
        };
        let colors = tokens.extras(scheme);
        let focus = window.use_keyed_state((ElementId::from(label), "wiki-section-focus"), cx, |window, cx| {
            let handle = cx.focus_handle();
            let subscriptions = vec![
                cx.on_focus_in(&handle, window, |_, _, cx| cx.notify()),
                cx.on_focus_out(&handle, window, |_, _, _, cx| cx.notify()),
            ];
            SectionFocus { handle, _subscriptions: subscriptions }
        });
        let handle = focus.read(cx).handle.clone();
        let focused = handle.is_focused(window);
        let chevron_visible = !open || focused;
        let group: SharedString = format!("wiki-section-{label}").into();
        let chevron = div().id((ElementId::from(label), "section-chevron"))
            .h(px(24.)).w(if chevron_visible { px(24.) } else { px(0.) })
            .opacity(if chevron_visible { 1. } else { 0. })
            .overflow_hidden().flex().items_center().justify_center()
            .group_hover(group.clone(), |element| element.w(px(24.)).opacity(1.))
            .child(
                Icon::new(IconName::ChevronRight).size(16.).stroke_width(1.5)
                    .with_spring("rotation", gpui::SpringAnimation::new(tokens.motion.fast.spring)
                        .to(if open { std::f32::consts::FRAC_PI_2 } else { 0. }),
                        |icon, angle| icon.rotate(gpui::radians(angle))),
            );
        let trigger = kinu_ui::Button::new((ElementId::from(label), "section-toggle"))
            .accessibility_label(label).track_focus(&handle)
            .flex().items_center().justify_between().w_full().h(px(32.)).px(px(8.))
            .text_size(px(caption.size)).line_height(px(caption.line_height))
            .font_family(tokens.typography.family.clone()).text_color(gpui::Hsla::from(colors.muted_foreground))
            .child(label).child(chevron);
        let mut menu = sidebar_menu((ElementId::from(label), "wiki-menu"), style.clone(), window, cx)
            .accessibility_label(format!("{label} pages"));
        for branch in branches {
            let expanded = self.branches_open.contains(branch.label);
            let name = branch.label;
            let mut item = SidebarMenuItem::new(name, name)
                .expanded(expanded)
                .icon_with(sidebar_menu_icon(branch.icon, style.clone()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.branches_open.remove(name) { this.branches_open.insert(name); }
                    cx.notify();
                }));
            for (icon, child) in branch.children {
                item = item.child(SidebarMenuItem::new(child, child)
                    .icon_with(sidebar_menu_icon(icon, style.clone()))
                    .selected(self.current.as_ref() == child)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.current = child.into(); cx.notify();
                    })));
            }
            menu = menu.item(item);
        }
        Collapsible::new((ElementId::from(label), "wiki-section"), open, trigger,
            sidebar_group_panel((ElementId::from(label), "wiki-section"), open, &tokens, window, cx).child(menu))
            .heading_level(3)
            .trigger_layout(move |trigger| div().group(group).child(trigger).into_any_element())
            .on_open_change(cx.listener(move |this, open: &bool, _, cx| {
                match label {
                    "Private" => this.private_open = *open,
                    "Shared" => this.shared_open = *open,
                    "Recent" => this.recent_open = *open,
                    _ => unreachable!("Only explicit wiki sections are rendered"),
                }
                cx.notify();
            }))
            .w_full().into_any_element()
    }
}
impl Render for SidebarNestingPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);

        let style = SidebarStyle::new(tokens.clone(), SidebarVariant::Sidebar);
        let menu = div().flex().flex_col().gap(px(16.)).w_full()
            .child(self.wiki_section("Private", self.private_open, &PRIVATE, style.clone(), window, cx))
            .child(self.wiki_section("Shared", self.shared_open, &SHARED, style.clone(), window, cx))
            .child(self.wiki_section("Recent", self.recent_open, &RECENT, style.clone(), window, cx));
        let viewport = scroll_fade(
            ScrollAreaViewport::new()
                .accessibility_label("Workspace navigation")
                .child(ScrollAreaContent::new().min_w_0().w_full().p(px(8.)).child(menu)),
            gpui::Axis::Vertical,
        );
        let content = scroll_area(
            "navigation-scroll",
            viewport,
            ScrollAreaAxes::Vertical,
            tokens.clone(),
            window,
            cx,
        )
        .min_h_0()
        .flex_1()
        .w_full();
        let colors = tokens.extras(match ColorScheme::current(window,cx) {ColorScheme::Dark=>ThemeScheme::Dark,ColorScheme::Light=>ThemeScheme::Light});
        let workspace_change = cx.listener(|this,open:&bool,_,cx| {this.workspace_open=*open;cx.notify();});
        let mut workspace = sidebar_workspace_header::<SharedString>("workspace",self.workspace_open,"Aurora AI",sidebar_workspace_tile("A",tokens.clone(),window,cx),style.clone(),window,cx)
            .on_open_change(move |open,_,window,cx|workspace_change(&open,window,cx));
        let mut workspaces=kinu_ui::MenuChoices::new("workspaces",kinu_ui::Selection::Single(Some(SharedString::from("Acme Inc"))));
        for (index,(letter,label)) in [("A","Acme Inc"),("K","Kinu UI"),("P","Personal")].into_iter().enumerate() {
            let tile_tokens=tokens.clone();
            workspaces=workspaces.item(kinu_ui::MenuChoice::new(label,SharedString::from(label),label).close_on_activate(true)
                .icon_with_state({
                    let __theme_colors_foreground = colors.foreground;
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|_,window,cx|sidebar_workspace_menu_tile(letter,if index==0{gpui::Hsla::from(__theme_colors_foreground)}else{gpui::Hsla::from(__theme_colors_muted_foreground).opacity(if index==2{0.6}else{1.})},tile_tokens.clone(),window,cx).into_any_element()
                })
                .row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        }
        workspace=workspace.choices(workspaces).item(MenuItem::new("new-workspace",SharedString::from("new-workspace"),"New workspace")
            .icon(||Icon::new(IconName::Plus).size(16.).stroke_width(1.5)).row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        let input=sidebar_input("search",self.query.clone(),tokens.clone(),window,cx).placeholder("Search…").accessibility_label("Search")
            .on_change(cx.listener(|this,value:&SharedString,_,cx|{this.query=value.clone();cx.notify();}));
        let search=sidebar_search_field("search-field",input,Some("⌘K".into()),style.clone(),window,cx);

        let header=div().flex().flex_col().flex_none().p(px(8.)).gap(px(8.)).child(workspace).child(search);
        let narrow=window.viewport_size().width<px(768.);
        let state=self.sidebar;
        let shell=gpui::container_query(move|allocated,window,cx|{
            let main_style=style.clone();
            let state=SidebarState{width:if narrow{allocated.width}else{state.width},..state};
            sidebar("workspace-sidebar",state,style,window,cx).collapse(crate::ui::sidebar::SidebarCollapse::None).resizable(false).breakpoint(px(0.))
                .sidebar(move|_,_,_,_|div().flex().flex_col().size_full().min_h_0().child(header).child(content))
                .main(move|facts,actions,window,cx|if narrow{div().w(px(0.)).h_full().into_any_element()}else{div().size_full().min_w_0().child(sidebar_inset_topbar("inset-topbar",facts,actions,main_style,window,cx)).into_any_element()})
        });
        div().w_full().h(px(if window.viewport_size().width<px(768.){560.}else{640.})).child(shell)
    }
}
