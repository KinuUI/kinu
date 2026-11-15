use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area, scroll_fade};
use crate::ui::sidebar::{SidebarState, SidebarStyle, SidebarVariant, SidebarCollapse, SidebarShortcut, SidebarMenuItem, SidebarMenuSuffixSpacing, sidebar, sidebar_inset_topbar, sidebar_menu, sidebar_menu_icon, sidebar_input, sidebar_search_field, sidebar_workspace_header, sidebar_workspace_tile, sidebar_workspace_menu_tile, sidebar_user_footer, sidebar_thread_dot_with_state, SidebarThreadStatus};
use gpui::prelude::*;
use gpui::{Context, IntoElement, Render, SharedString, Window, div, px};
use kinu_ui::{ColorScheme, MenuItem, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};
use std::sync::Arc;

fn profile_image() -> Arc<gpui::Image> {
    static IMAGE: std::sync::OnceLock<Arc<gpui::Image>> = std::sync::OnceLock::new();
    IMAGE.get_or_init(||Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png,include_bytes!("assets/sidebar/github-profile.png").to_vec()))).clone()
}

pub struct SidebarHeaderVerticalPreview {
    query: SharedString,
    workspace_open: bool,
    user_open: bool,
}
impl SidebarHeaderVerticalPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { query: "".into(), workspace_open: false, user_open: false,  }
    }

}
impl Render for SidebarHeaderVerticalPreview {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let caption = crate::ui::utils::presentation::TextRole::Caption.metrics(tokens.size, &tokens);
        let colors = tokens.extras(match ColorScheme::current(window,cx) {ColorScheme::Dark=>ThemeScheme::Dark,ColorScheme::Light=>ThemeScheme::Light});
        let style = SidebarStyle::new(tokens.clone(),SidebarVariant::Sidebar);
        let workspace_change = cx.listener(|this,open:&bool,_,cx| {this.workspace_open=*open;cx.notify();});
        let mut workspace = sidebar_workspace_header::<SharedString>("workspace",self.workspace_open,"Aurora AI",sidebar_workspace_tile("A",window,cx),style.clone(),window,cx)
            .on_open_change(move |open,_,window,cx|workspace_change(&open,window,cx));
        let mut workspaces=kinu_ui::MenuChoices::new("workspaces",kinu_ui::Selection::Single(Some(SharedString::from("Acme Inc"))));
        for (index,(letter,label)) in [("A","Acme Inc"),("K","Kinu UI"),("P","Personal")].into_iter().enumerate() {

            workspaces=workspaces.item(kinu_ui::MenuChoice::new(label,SharedString::from(label),label).close_on_activate(true)
                .icon_with_state({
                    let __theme_colors_foreground = colors.foreground;
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|_,window,cx|sidebar_workspace_menu_tile(letter,if index==0{gpui::Hsla::from(__theme_colors_foreground)}else{gpui::Hsla::from(__theme_colors_muted_foreground).opacity(if index==2{0.6}else{1.})},window,cx).into_any_element()
                })
                .row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        }
        workspace=workspace.choices(workspaces).item(MenuItem::new("new-workspace",SharedString::from("new-workspace"),"New workspace")
            .icon(||Icon::new(IconName::Plus).size(16.).stroke_width(1.5)).row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        let user_change=cx.listener(|this,open:&bool,_,cx|{this.user_open=*open;cx.notify();});
        let avatar=gpui::img(profile_image()).size(px(20.)).rounded_full();
        let mut user=sidebar_user_footer::<SharedString>("user",self.user_open,"okao",avatar,style.clone(),window,cx)
            .on_open_change(move|open,_,window,cx|user_change(&open,window,cx));
        for (label,icon) in [("Profile",IconName::User),("Settings",IconName::Settings),("Log out",IconName::ArrowLeft)] {
            user=user.item(MenuItem::new(label,SharedString::from(label),label).icon(move||Icon::new(icon).size(16.).stroke_width(1.5))
                .row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        }
        let input=sidebar_input("search",self.query.clone(),window,cx).placeholder("Search…").accessibility_label("Search")
            .on_change(cx.listener(|this,value:&SharedString,_,cx|{this.query=value.clone();cx.notify();}));
        let search=sidebar_search_field("search-field",input,Some("⌘K".into()),style.clone(),window,cx);
        let header_actions=sidebar_menu("header-actions",style.clone(),window,cx).accessibility_label("Header actions")
            .item(SidebarMenuItem::new("new-thread","New thread").icon_with(sidebar_menu_icon(IconName::Plus, style.clone()))
                .suffix_spacing(SidebarMenuSuffixSpacing{resting:px(8.),revealed:px(48.)})
                .suffix_with({
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|facts,_,_|div().pr(px(8.)).text_size(px(11.)).line_height(px(14.)).text_color(gpui::Hsla::from(__theme_colors_muted_foreground))
                    .opacity(if facts.hovered||facts.focus_within{1.}else{0.}).child("⇧⌘O").into_any_element()
                }));
        let header=div().flex().flex_col().gap(px(8.)).child(workspace).child(div().flex().flex_col().child(search).child(header_actions));
        let footer_actions=sidebar_menu("footer-actions",style.clone(),window,cx).accessibility_label("Footer actions")
            .item(SidebarMenuItem::new("settings","Settings").icon_with(sidebar_menu_icon(IconName::Settings, style.clone())))
            .item(SidebarMenuItem::new("whats-new","What's new").icon_with(sidebar_menu_icon(IconName::Lightbulb, style.clone())));
        let footer=div().flex().flex_col().gap(px(8.)).child(footer_actions).child(user);
        let mut menu=sidebar_menu("threads",style.clone(),window,cx).accessibility_label("Threads");
        menu=menu.item(SidebarMenuItem::new("thread-0","Summarise the Q3 board deck").selected(true).icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(SidebarThreadStatus::Active, facts, style, window, cx).into_any_element() }));
        menu=menu.item(SidebarMenuItem::new("thread-1","Migration plan for Postgres 16").accessibility_label("Migration plan for Postgres 16, unread").selected(false).icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(SidebarThreadStatus::Unread, facts, style, window, cx).into_any_element() }));
        menu=menu.item(SidebarMenuItem::new("thread-2","Why does retrieval miss the changelog?").selected(false).icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(SidebarThreadStatus::Idle, facts, style, window, cx).into_any_element() }));
        let body=div().flex().flex_col().child(div().h(px(32.)).px(px(8.)).flex().items_center().text_size(px(caption.size)).line_height(px(caption.line_height)).text_color(gpui::Hsla::from(colors.muted_foreground)).child("Threads")).child(menu);
        let content=scroll_area("threads-scroll",scroll_fade(ScrollAreaViewport::new().child(ScrollAreaContent::new().w_full().min_w_0().child(div().p(px(8.)).child(body))),gpui::Axis::Vertical),ScrollAreaAxes::Vertical,tokens.clone(),window,cx).min_h_0().flex_1().w_full();
        let narrow=window.viewport_size().width<px(768.);
        let shell=gpui::container_query(move|allocated,window,cx|{
            let main_style=style.clone();
            sidebar("sidebar",SidebarState{open:true,mobile_open:false,width:if narrow{allocated.width}else{px(256.)}},style,window,cx)
                .collapse(SidebarCollapse::None).resizable(false).breakpoint(px(0.)).shortcut(SidebarShortcut::None)
                .sidebar(move|_,_,_,_|div().flex().flex_col().size_full().min_h_0().gap(px(0.)).child(div().p(px(8.)).child(header)).child(content).child(div().p(px(8.)).child(footer)))
                .main(move|facts,actions,window,cx|{
                    if narrow{div().w(px(0.)).h_full().into_any_element()}
                    else{div().size_full().child(sidebar_inset_topbar("inset-topbar",facts,actions,main_style,window,cx)).into_any_element()}
                })
        });
        div().w_full().aspect_square().child(shell)
    }
}
