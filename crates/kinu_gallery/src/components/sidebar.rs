use crate::ui::sidebar::sidebar_group_panel_with_tokens as sidebar_group_panel;
use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area, scroll_fade};
use crate::ui::sidebar::{SidebarState, SidebarStyle, SidebarVariant, SidebarChange, SidebarMenuItem, sidebar, sidebar_inset_topbar, sidebar_menu, sidebar_group_chevron_with_tokens as sidebar_group_chevron, sidebar_menu_icon, sidebar_input_with_tokens as sidebar_input, sidebar_search_field, sidebar_workspace_header, sidebar_workspace_tile_with_tokens as sidebar_workspace_tile, sidebar_workspace_menu_tile_with_tokens as sidebar_workspace_menu_tile, sidebar_user_footer};
use gpui::prelude::*;
use gpui::{Context, IntoElement, Render, SharedString, Window, div, px};
use kinu_ui::{ColorScheme, Collapsible, MenuItem, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};
use std::sync::{Arc, OnceLock};

fn avatar_image() -> Arc<gpui::Image> {
    static IMAGE: OnceLock<Arc<gpui::Image>> = OnceLock::new();
    IMAGE.get_or_init(|| Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, include_bytes!("assets/sidebar/github-profile.png").to_vec()))).clone()
}

pub struct SidebarPreview {
    sidebar: SidebarState,
    breakpoint: gpui::Pixels,
    density: Option<crate::ui::utils::presentation::ControlSize>,
    narrow: bool,
    current: SharedString,
    query: SharedString,
    workspace_open: bool,
    user_open: bool,
    group_open: bool,
}
impl SidebarPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { density: None, breakpoint: px(0.), narrow: false, sidebar: SidebarState {open: true, mobile_open: false, width: px(256.)}, current: "Chat".into(), query: "".into(), workspace_open: false, user_open: false, group_open: true }
    }
    pub fn compact(cx: &mut Context<Self>) -> Self {
        let mut preview = Self::new(cx);
        preview.density = Some(crate::ui::utils::presentation::ControlSize::Compact);
        preview
    }
    pub fn responsive(cx: &mut Context<Self>) -> Self {
        let mut preview = Self::new(cx);
        preview.breakpoint = px(768.);
        preview
    }
}
impl Render for SidebarPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width < px(768.);
        if self.narrow != narrow { self.sidebar.width=px(if narrow{176.}else{256.}); self.narrow=narrow; }
        let mut tokens = ComponentTheme::current(cx);
        if let Some(density) = self.density { tokens.size = density; }
        let caption = crate::ui::utils::presentation::TextRole::Caption.metrics(tokens.size, &tokens);
        let colors = tokens.extras(match ColorScheme::current(window,cx) {ColorScheme::Dark=>ThemeScheme::Dark,ColorScheme::Light=>ThemeScheme::Light});
        let style = SidebarStyle::new(tokens.clone(), SidebarVariant::Sidebar);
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
        let user_change=cx.listener(|this,open:&bool,_,cx|{this.user_open=*open;cx.notify();});
        let avatar=gpui::img(avatar_image()).size(px(20.)).rounded_full();
        let mut user=sidebar_user_footer::<SharedString>("user",self.user_open,"okao",avatar,style.clone(),window,cx)
            .on_open_change(move|open,_,window,cx|user_change(&open,window,cx));
        for (label,icon) in [("Profile",IconName::User),("Settings",IconName::Settings),("Log out",IconName::ArrowLeft)] {
            user=user.item(MenuItem::new(label,SharedString::from(label),label).icon(move||Icon::new(icon).size(16.).stroke_width(1.5))
                .row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        }
        let input=sidebar_input("search",self.query.clone(),tokens.clone(),window,cx).placeholder("Search…").accessibility_label("Search")
            .on_change(cx.listener(|this,value:&SharedString,_,cx|{this.query=value.clone();cx.notify();}));
        let search=sidebar_search_field("search-field",input,Some("⌘K".into()),style.clone(),window,cx);

        let header = div().flex().flex_col().flex_none().gap(px(8.)).p(px(8.)).child(workspace).child(search);
        let footer = div().flex().flex_col().flex_none().p(px(8.)).child(user);
        let mut menu = sidebar_menu("navigation",style.clone(),window,cx).accessibility_label("Workspace").hover_enabled(!self.workspace_open && !self.user_open);
        for (label, icon) in [("Chat",IconName::MessageCircle),("Agents",IconName::Brain),("Knowledge",IconName::SquareLibrary),("Runs",IconName::Play),("Evals",IconName::Check)] {
            menu = menu.item(SidebarMenuItem::new(label,label).selected(self.current.as_ref()==label)
                .icon_with(sidebar_menu_icon(icon, style.clone()))
                .on_click(cx.listener(move|this,_,_,cx|{this.current=label.into();cx.notify();})));
        }
        let open=self.group_open;
        let group_name: SharedString="workspace-group".into();
        let chevron=sidebar_group_chevron("workspace-group",open,group_name.clone(),tokens.clone(),window,cx);
        let group_scope=chevron.scope;
        let trigger=kinu_ui::Button::new("workspace-group-toggle").accessibility_label("Workspace").track_focus(&chevron.focus)
            .flex().items_center().justify_between().h(px(32.)).w_full().px(px(8.))
            .font_family(tokens.typography.family.clone()).text_size(px(caption.size)).line_height(px(caption.line_height)).text_color(gpui::Hsla::from(colors.muted_foreground))
            .child("Workspace").child(chevron.element);
        let group=Collapsible::new("workspace-group",open,trigger,sidebar_group_panel("workspace-group", open, &tokens, window, cx).child(menu))
            .heading_level(3).trigger_layout(move|trigger|div().id("workspace-header").focus_scope(&group_scope).group(group_name).child(trigger).into_any_element())
            .on_open_change(cx.listener(|this,open:&bool,_,cx|{this.group_open=*open;cx.notify();})).p(px(8.));
        let content=scroll_area("navigation-scroll",scroll_fade(ScrollAreaViewport::new().accessibility_label("Workspace navigation")
            .child(ScrollAreaContent::new().w_full().min_w_0().child(group)),gpui::Axis::Vertical),ScrollAreaAxes::Vertical,tokens.clone(),window,cx).min_h_0().flex_1().w_full();
        let main_style=style.clone();
        let shell=sidebar("workspace-sidebar",self.sidebar,style,window,cx).breakpoint(self.breakpoint)
            .on_change(cx.listener(|this,change:&SidebarChange,_,cx|{this.sidebar=change.state;cx.notify();}))
            .sidebar(move|_,_,_,_|div().flex().flex_col().size_full().min_h_0().child(header).child(content).child(footer))
            .main(move|facts,actions,window,cx|div().size_full().min_w_0().child(sidebar_inset_topbar("inset-topbar",facts,actions,main_style,window,cx)));

        div().w_full().h(px(if window.viewport_size().width<px(768.){560.}else{640.})).child(shell)
    }
}
