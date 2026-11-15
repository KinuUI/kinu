use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area, scroll_fade};
use crate::ui::sidebar::{SidebarState, SidebarStyle, SidebarVariant, SidebarChange, SidebarMenuItem, SidebarMenuSuffixSpacing, SidebarThreadStatus, sidebar_thread_dot_with_state, sidebar, sidebar_inset_topbar, sidebar_menu, sidebar_menu_badge_with_tokens as sidebar_menu_badge, sidebar_input_with_tokens as sidebar_input, sidebar_search_field, sidebar_workspace_peek_header, sidebar_workspace_tile_with_tokens as sidebar_workspace_tile, sidebar_workspace_menu_tile_with_tokens as sidebar_workspace_menu_tile, };
use gpui::prelude::*;
use gpui::{Context, IntoElement, Render, SharedString, Window, div, px};
use kinu_ui::{ColorScheme, MenuItem, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};


pub struct SidebarPeekClickPreview {
    sidebar: SidebarState,
    narrow: bool,
    query: SharedString,
    workspace_open: bool,
    cursor_inside: bool,
    in_view: bool,
}
impl SidebarPeekClickPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { narrow: false, sidebar: SidebarState {open: false, mobile_open: false, width: px(256.)}, query: "".into(), workspace_open: false, cursor_inside: false, in_view: false }
    }
}
impl Render for SidebarPeekClickPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width < px(768.);
        if self.narrow != narrow { self.sidebar.width=px(if narrow{176.}else{256.}); self.narrow=narrow; }
        let tokens = ComponentTheme::current(cx);
        let colors = tokens.extras(match ColorScheme::current(window,cx) {ColorScheme::Dark=>ThemeScheme::Dark,ColorScheme::Light=>ThemeScheme::Light});
        let mut style = SidebarStyle::new(tokens.clone(), SidebarVariant::Inset);
        style.rail_tooltip = (self.in_view && !self.cursor_inside && self.sidebar.open).then_some(true);
        let workspace_change = cx.listener(|this,open:&bool,_,cx| {this.workspace_open=*open;cx.notify();});
        let input=sidebar_input("search",self.query.clone(),tokens.clone(),window,cx).placeholder("Search…").accessibility_label("Search")
            .on_change(cx.listener(|this,value:&SharedString,_,cx|{this.query=value.clone();cx.notify();}));
        let search=sidebar_search_field("search-field",input,Some("⌘K".into()),style.clone(),window,cx);

        let workspace_open=self.workspace_open;
        let header_tokens=tokens.clone();let header_style=style.clone();
        let header={
            let __theme_colors_foreground = colors.foreground;
            let __theme_colors_muted_foreground = colors.muted_foreground;
            move|facts:&crate::ui::sidebar::SidebarFacts,actions:crate::ui::sidebar::SidebarActions,window:&mut Window,cx:&mut gpui::App|{
            let tokens=header_tokens;let style=header_style;
        let mut workspace = sidebar_workspace_peek_header::<SharedString>("workspace",workspace_open,"Aurora AI",sidebar_workspace_tile("A",tokens.clone(),window,cx),facts,actions,style.clone(),window,cx)
            .on_open_change(move |open,_,window,cx|workspace_change(&open,window,cx));
        let mut workspaces=kinu_ui::MenuChoices::new("workspaces",kinu_ui::Selection::Single(Some(SharedString::from("Acme Inc"))));
        for (index,(letter,label)) in [("A","Acme Inc"),("K","Kinu UI"),("P","Personal")].into_iter().enumerate() {
            let tile_tokens=tokens.clone();
            workspaces=workspaces.item(kinu_ui::MenuChoice::new(label,SharedString::from(label),label).close_on_activate(true)
                .icon_with_state(move|_,window,cx|sidebar_workspace_menu_tile(letter,if index==0{gpui::Hsla::from(__theme_colors_foreground)}else{gpui::Hsla::from(__theme_colors_muted_foreground).opacity(if index==2{0.6}else{1.})},tile_tokens.clone(),window,cx).into_any_element())
                .row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        }
        workspace=workspace.choices(workspaces).item(MenuItem::new("new-workspace",SharedString::from("new-workspace"),"New workspace")
            .icon(||Icon::new(IconName::Plus).size(16.).stroke_width(1.5)).row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
            div().flex().flex_col().flex_none().gap(px(8.)).p(px(8.)).child(workspace).child(search)
        }
        };
        let mut menu=sidebar_menu("threads",style.clone(),window,cx).accessibility_label("Threads").hover_enabled(!self.workspace_open);
        for (index,(label,status,badge)) in [
            ("Summarise the Q3 board deck",SidebarThreadStatus::Active,"12"),
            ("Migration plan for Postgres 16",SidebarThreadStatus::Unread,"4"),
            ("Why does retrieval miss the changelog?",SidebarThreadStatus::Idle,"6"),
            ("Rewrite the onboarding emails",SidebarThreadStatus::Idle,"8"),
            ("Debug the eval harness timeout",SidebarThreadStatus::Unread,"9"),
        ].into_iter().enumerate(){
            let item=SidebarMenuItem::new(("thread",index),label).selected(index==0)
                .accessibility_label(if status==SidebarThreadStatus::Unread{format!("{label}, unread")}else{label.to_owned()})
                .icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(status, facts, style, window, cx).into_any_element() })
                .suffix_spacing(SidebarMenuSuffixSpacing{resting:px(36.),revealed:px(36.)})
                .suffix_with(sidebar_menu_badge(badge,tokens.clone()));
            menu=menu.item(item);
        }
        let caption=crate::ui::utils::presentation::TextRole::Caption.metrics(tokens.size,&tokens);
        let group=div().p(px(8.)).flex().flex_col().child(div().h(px(32.)).px(px(8.)).flex().items_center()
            .text_size(px(caption.size)).line_height(px(caption.line_height)).text_color(gpui::Hsla::from(colors.muted_foreground)).child("Threads")).child(menu);
        let content=scroll_area("navigation-scroll",scroll_fade(ScrollAreaViewport::new().accessibility_label("Thread navigation")
            .child(ScrollAreaContent::new().w_full().min_w_0().child(group)),gpui::Axis::Vertical),ScrollAreaAxes::Vertical,tokens.clone(),window,cx).min_h_0().flex_1().w_full();
        let main_style=style.clone();
        let shell=sidebar("workspace-sidebar",self.sidebar,style,window,cx).peek(crate::ui::sidebar::SidebarPeek::Click).breakpoint(px(0.))
            .on_change(cx.listener(|this,change:&SidebarChange,_,cx|{this.sidebar=change.state;cx.notify();}))
            .sidebar(move|facts,actions,window,cx|div().flex().flex_col().size_full().min_h_0().child(header(facts,actions,window,cx)).child(content))
            .main(move|facts,actions,window,cx|div().size_full().min_w_0().child(sidebar_inset_topbar("inset-topbar",facts,actions,main_style,window,cx)));

        let hover = cx.entity().downgrade();
        let visibility = cx.entity().downgrade();
        div().id("peek-click-preview-frame").relative().w_full().aspect_square().child(shell)
            .on_hover(move |inside, _, cx| {
                if let Some(view) = hover.upgrade() {
                    view.update(cx, |this, cx| {
                        if this.cursor_inside != *inside { this.cursor_inside = *inside; cx.notify(); }
                    });
                }
            })
            .on_mouse_move(cx.listener(|this, _, _, cx| {
                if !this.cursor_inside { this.cursor_inside = true; cx.notify(); }
            }))
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, cx| {
                if !this.cursor_inside { this.cursor_inside = true; cx.notify(); }
            }))
            .on_prepainted(move |bounds, window, cx| {
                let bounds = window.element_to_window(bounds);
                let clip = window.content_mask().bounds;
                let shown = bounds.intersect(&clip);
                let area = f32::from(bounds.size.width) * f32::from(bounds.size.height);
                let in_view = area > 0. && f32::from(shown.size.width) * f32::from(shown.size.height) >= area * 0.5;
                let cursor_inside = bounds.contains(&window.mouse_position()) && clip.contains(&window.mouse_position());
                if let Some(view) = visibility.upgrade() {
                    view.update(cx, |this, cx| {
                        if this.in_view != in_view || this.cursor_inside != cursor_inside {
                            this.in_view = in_view; this.cursor_inside = cursor_inside; cx.notify();
                        }
                    });
                }
            })
    }
}
