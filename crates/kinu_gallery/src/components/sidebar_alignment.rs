use crate::ui::sidebar::sidebar_group_panel;
use crate::ui::utils::presentation::{ThemeScheme,TextRole,ComponentTheme};
use crate::ui::icon::{Icon,IconName};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area,scroll_fade};
use crate::ui::sidebar::{SidebarState,SidebarStyle,SidebarVariant,SidebarCollapse,SidebarShortcut,SidebarMenuItem,SidebarMenuSuffixSpacing,SidebarThreadStatus,sidebar,sidebar_inset_topbar,sidebar_menu,sidebar_action_button,sidebar_group_chevron,sidebar_identity_slots,sidebar_workspace_tile,sidebar_workspace_menu_tile,sidebar_workspace_header_with_slots,sidebar_user_footer_with_slots,sidebar_thread_dot_with_state};
use gpui::prelude::*;
use gpui::{Context,IntoElement,Render,SharedString,Window,div,px};
use kinu_ui::{ColorScheme,MenuChoice,MenuChoices,MenuItem,Selection,ScrollAreaAxes,ScrollAreaContent,ScrollAreaViewport};
use std::{sync::{Arc,OnceLock}};

fn profile_image()->Arc<gpui::Image>{static IMAGE:OnceLock<Arc<gpui::Image>>=OnceLock::new();IMAGE.get_or_init(||Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png,include_bytes!("assets/sidebar/github-profile.png").to_vec()))).clone()}
pub struct SidebarAlignmentPreview {
    workspace_open:bool,
    user_open:bool,
    threads_open:bool,
    cursor_inside:bool,
    in_view:bool,
}
impl SidebarAlignmentPreview {
    pub fn new(_: &mut Context<Self>)->Self{Self{workspace_open:false,user_open:false,threads_open:true,cursor_inside:false,in_view:false}}

}
impl Render for SidebarAlignmentPreview {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement {
        let tokens=ComponentTheme::current(cx);
        let caption = crate::ui::utils::presentation::TextRole::Caption.metrics(tokens.size, &tokens);
        let colors=tokens.extras(match ColorScheme::current(window,cx){ColorScheme::Dark=>ThemeScheme::Dark,ColorScheme::Light=>ThemeScheme::Light});
        let mut style=SidebarStyle::new(tokens.clone(),SidebarVariant::Sidebar);
        if self.in_view&&!self.cursor_inside{style.spotlight=Some("Sidebar component creation".into());}
        let slots=sidebar_identity_slots("Aurora AI",sidebar_workspace_tile("A",window,cx),IconName::ChevronDown,&style,window,cx);
        let change=cx.listener(|this,open:&bool,_,cx|{this.workspace_open=*open;cx.notify();});
        let mut workspace=sidebar_workspace_header_with_slots::<SharedString>("workspace",self.workspace_open,slots,style.clone(),window,cx)
            .on_open_change(move|open,_,window,cx|change(&open,window,cx));
        let mut choices=MenuChoices::new("workspaces",Selection::Single(Some(SharedString::from("Acme Inc"))));
        for (index,(letter,label)) in [("A","Acme Inc"),("K","Kinu UI"),("P","Personal")].into_iter().enumerate(){
            let color=if index==0{gpui::Hsla::from(colors.foreground)}else{gpui::Hsla::from(colors.muted_foreground).opacity(if index==2{0.6}else{1.})};

            choices=choices.item(MenuChoice::new(label,SharedString::from(label),label).close_on_activate(true).icon_with_state(move|_,window,cx|sidebar_workspace_menu_tile(letter,color,window,cx).into_any_element())
                .row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        }
        workspace=workspace.choices(choices).item(MenuItem::new("new-workspace",SharedString::from("new-workspace"),"New workspace").icon(||Icon::new(IconName::Plus).size(16.).stroke_width(1.5)).row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        let mut header_icons=div().flex().items_center().gap(px(4.));
        for (label,icon) in [("Search",IconName::Search),("New thread",IconName::Plus),("Filters",IconName::SlidersHorizontal)]{
            let glyph=div().flex_none();
            header_icons=header_icons.child(sidebar_action_button(label,label,icon,cx).leading_icon(move|slot|glyph.size(slot.size).child(Icon::new(icon).size(f32::from(slot.size)).stroke_width(slot.stroke_width)).into_any_element()));
        }
        let header=div().p(px(8.)).child(div().flex().items_center().gap(px(4.)).pr(px(6.)).child(div().min_w_0().flex_1().mr(px(-6.)).child(workspace)).child(header_icons));
        let mut menu=sidebar_menu("alignment-threads",style.clone(),window,cx).accessibility_label("Threads").hover_enabled(!self.workspace_open&&!self.user_open);
        for (index,(label,status,badge)) in [("Sidebar component height in demo",SidebarThreadStatus::Unread,"2"),("Sidebar component creation",SidebarThreadStatus::Idle,"5"),("Dark mode token audit",SidebarThreadStatus::Unread,"3"),("Scrollbar fade regression",SidebarThreadStatus::Idle,"1"),("Registry deploy pipeline",SidebarThreadStatus::Unread,"7")].into_iter().enumerate(){
            let dot=div().size(px(if tokens.size==crate::ui::utils::presentation::ControlSize::Default{16.}else{14.}));
            let mut cluster=div().flex().items_center().gap(px(4.));
            for (label,icon) in [("Branch thread",IconName::CornerDownRight),("Share thread",IconName::Link),("More options",IconName::MoreVertical)]{
                let glyph=div().flex_none();
                cluster=cluster.child(sidebar_action_button(format!("row-{index}-{label}"),label,icon,cx).leading_icon(move|slot|glyph.size(slot.size).child(Icon::new(icon).size(f32::from(slot.size)).stroke_width(slot.stroke_width)).into_any_element()));
            }
            let row_tokens=tokens.clone();let pinned=self.in_view&&!self.cursor_inside&&index==1;
            let mut row=SidebarMenuItem::new(label,label).icon_with({ let style=style.clone(); move |facts,window,cx|dot.child(sidebar_thread_dot_with_state(status,facts,style,window,cx)).into_any_element() }).suffix_spacing(SidebarMenuSuffixSpacing{resting:if pinned{px(120.)}else{px(36.)},revealed:px(120.)})
                .suffix_with({
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|facts,_,_|{let shown=pinned||facts.hovered||facts.focus_within;let metrics=TextRole::Micro.metrics(row_tokens.size,&row_tokens);
                    div().relative().w(px(120.)).h_full().child(div().id((facts.id.clone(),"cluster")).absolute().right(px(34.)).top_0().bottom_0().flex().items_center().opacity(if shown{1.}else{0.}).pointer_events(shown).transition(gpui::StyleTransition::opacity(row_tokens.motion.fast.entering())).child(cluster))
                        .child(div().absolute().right(px(8.)).top_0().bottom_0().w(px(24.)).flex().items_center().justify_center().pointer_events(false).text_size(px(metrics.size)).line_height(px(metrics.line_height)).text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).child(badge)).into_any_element()}
                });
            if status==SidebarThreadStatus::Unread{row=row.accessibility_label(format!("{label}, unread"));}
            menu=menu.item(row);
        }
        let group_label=div().child("Threads");
        let hover_group: SharedString="alignment-group-header".into();
        let chevron=sidebar_group_chevron("threads-group",self.threads_open,hover_group.clone(),window,cx);
        let group_scope=chevron.scope;
        let trigger=kinu_ui::Button::new("threads-heading").track_focus(&chevron.focus).w_full().h(px(32.)).pl(px(8.)).pr(px(90.)).flex().items_center().gap(px(8.)).text_size(px(caption.size)).line_height(px(caption.line_height)).text_color(gpui::Hsla::from(colors.muted_foreground)).child(group_label).child(chevron.element);
        let mut group_actions=div().flex().items_center().gap(px(4.));
        for (label,icon) in [("New thread",IconName::Plus),("Filter threads",IconName::SlidersHorizontal),("More options",IconName::MoreHorizontal)]{
            let glyph=div().flex_none();
            group_actions=group_actions.child(sidebar_action_button(format!("group-{label}"),label,icon,cx).leading_icon(move|slot|glyph.size(slot.size).child(Icon::new(icon).size(f32::from(slot.size)).stroke_width(slot.stroke_width)).into_any_element()));
        }
        let group=kinu_ui::Collapsible::new("thread-group",self.threads_open,trigger,sidebar_group_panel("thread-group", self.threads_open, window, cx).child(menu)).heading_level(3)
            .trigger_layout(move|trigger|div().id("alignment-group-header").focus_scope(&group_scope).group(hover_group).relative().child(trigger).child(div().absolute().right(px(6.)).top_0().bottom_0().flex().items_center().child(group_actions)).into_any_element())
            .on_open_change(cx.listener(|this,open:&bool,_,cx|{this.threads_open=*open;cx.notify();}));
        let content=scroll_area("threads-scroll",scroll_fade(ScrollAreaViewport::new().child(ScrollAreaContent::new().w_full().min_w_0().child(div().p(px(8.)).child(group))),gpui::Axis::Vertical),ScrollAreaAxes::Vertical,tokens.clone(),window,cx).flex_1().min_h_0().w_full();
        let image_border=if ColorScheme::current(window,cx)==ColorScheme::Dark{gpui::white().opacity(0.1)}else{gpui::black().opacity(0.1)};
        let avatar=div().relative().size(px(20.)).child(gpui::img(profile_image()).size(px(20.)).rounded_full()).child(div().absolute().inset_0().rounded_full().border_1().border_color(image_border).pointer_events(false));
        let slots=sidebar_identity_slots("okao",avatar,IconName::ChevronsUpDown,&style,window,cx);
        let change=cx.listener(|this,open:&bool,_,cx|{this.user_open=*open;cx.notify();});
        let mut user=sidebar_user_footer_with_slots::<SharedString>("user",self.user_open,slots,style.clone(),window,cx).on_open_change(move|open,_,window,cx|change(&open,window,cx));
        for(label,icon)in[("Profile",IconName::User),("Settings",IconName::Settings),("Log out",IconName::ArrowLeft)]{user=user.item(MenuItem::new(label,SharedString::from(label),label).icon(move||Icon::new(icon).size(16.).stroke_width(1.5)).row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));}
        let mut footer_icons=div().flex().items_center().gap(px(4.));
        for(label,icon)in[("Settings",IconName::Settings),("Inbox",IconName::Inbox)]{
            let glyph=div().flex_none();
            footer_icons=footer_icons.child(sidebar_action_button(format!("footer-{label}"),label,icon,cx).leading_icon(move|slot|glyph.size(slot.size).child(Icon::new(icon).size(f32::from(slot.size)).stroke_width(slot.stroke_width)).into_any_element()));
        }
        let footer=div().p(px(8.)).child(div().flex().items_center().gap(px(4.)).pr(px(6.)).child(div().flex_1().min_w_0().mr(px(-6.)).child(user)).child(footer_icons));
        let narrow=window.viewport_size().width<px(768.);
        let shell=gpui::container_query(move|allocated,window,cx|{
            let main_style=style.clone();
            sidebar("alignment-sidebar",SidebarState{open:true,mobile_open:false,width:if narrow{allocated.width}else{px(256.)}},style,window,cx).collapse(SidebarCollapse::None).resizable(false).breakpoint(px(0.)).shortcut(SidebarShortcut::None)
                .sidebar(move|_,_,_,_|div().size_full().min_h_0().flex().flex_col().child(header).child(content).child(footer))
                .main(move|facts,actions,window,cx|{
                    if narrow{div().w(px(0.)).h_full().into_any_element()}
                    else{div().size_full().child(sidebar_inset_topbar("inset-topbar",facts,actions,main_style,window,cx)).into_any_element()}
                })
        });
        let hover=cx.entity().downgrade();let measure=cx.entity().downgrade();
        div().id("alignment-frame").relative().w_full().h(px(if narrow{560.}else{640.})).child(shell)
            .on_hover(move|inside,_,cx|{if let Some(view)=hover.upgrade(){view.update(cx,|this,cx|{if this.cursor_inside!=*inside{this.cursor_inside=*inside;cx.notify();}});}})
            .on_prepainted(move|bounds,window,cx|{let bounds=window.element_to_window(bounds);let intersection=bounds.intersect(&window.content_mask().bounds);let area=f32::from(bounds.size.width)*f32::from(bounds.size.height);let shown=area>0.&&f32::from(intersection.size.width)*f32::from(intersection.size.height)>=area*0.5;
                if let Some(view)=measure.upgrade(){view.update(cx,|this,cx|{if this.in_view!=shown{this.in_view=shown;cx.notify();}});}})
    }
}
