use crate::ui::sidebar::sidebar_group_panel_with_tokens as sidebar_group_panel;
use crate::ui::button::{Button};
use crate::ui::dropdown_menu::{DropdownStyle, dropdown_menu};
use crate::ui::utils::presentation::{ThemeScheme, TextRole, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area, scroll_fade};
use crate::ui::sidebar::{SidebarState, SidebarStyle, SidebarVariant, SidebarCollapse, SidebarShortcut, SidebarMenuItem, SidebarMenuSuffixSpacing, sidebar, sidebar_inset_topbar, sidebar_menu, sidebar_action_button_with_tokens as sidebar_action_button, sidebar_input_with_tokens as sidebar_input, sidebar_search_field, sidebar_workspace_header, sidebar_workspace_tile_with_tokens as sidebar_workspace_tile, sidebar_workspace_menu_tile_with_tokens as sidebar_workspace_menu_tile, sidebar_user_footer, sidebar_thread_dot_with_state, SidebarThreadStatus};
use crate::ui::tooltip::{tooltip_caption_with_tokens as tooltip_caption, tooltip_shortcut_with_tokens as tooltip_shortcut, tooltip_with_content_with_tokens as tooltip_with_content};
use gpui::prelude::*;
use gpui::{Context, IntoElement, Render, SharedString, Window, div, px};
use kinu_ui::{ColorScheme, MenuItem, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};
use std::{collections::HashSet, sync::Arc};

fn profile_image() -> Arc<gpui::Image> {
    static IMAGE: std::sync::OnceLock<Arc<gpui::Image>> = std::sync::OnceLock::new();
    IMAGE.get_or_init(||Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png,include_bytes!("assets/sidebar/github-profile.png").to_vec()))).clone()
}

pub struct SidebarActionsPreview {
    query: SharedString,
    workspace_open: bool,
    user_open: bool,
    tooltips: HashSet<SharedString>,
    more: Option<SharedString>,
    threads_open: bool,
    cursor_inside: bool,
    in_view: bool,
}
impl SidebarActionsPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { query: "".into(), workspace_open: false, user_open: false, tooltips: HashSet::new(), more: None, threads_open: true, cursor_inside: false, in_view: false }
    }
    fn tip(&self, id: SharedString, text: &'static str, shortcut: Option<&'static str>, button: Button, side: kinu_ui::PopupSide, mut tokens: ComponentTheme, window: &mut Window, cx: &mut Context<Self>) -> kinu_ui::Tooltip {
        let open = self.tooltips.contains(&id) || (self.in_view && !self.cursor_inside && id.as_ref() == "branch-tip-3");
        let view = cx.entity().downgrade();
        let key = id.clone();
        tokens.size = crate::ui::utils::presentation::ControlSize::Default;
        let label = tooltip_caption(text.into_any_element(), &tokens, cx);
        let content = match shortcut {
            Some(shortcut) => div().flex().items_center().gap(px(8.)).child(label)
                .child(tooltip_shortcut(shortcut, crate::ui::utils::presentation::TypographyMetrics { size: 10., line_height: 16. }, &tokens, window, cx)).into_any_element(),
            None => label.into_any_element(),
        };
        tooltip_with_content(id, open, text, content, tokens, window, cx)
            .trigger(button.into_primitive(window, cx)).side(side)
            .on_open_change(move |open, _, _, cx| { if let Some(view) = view.upgrade() { view.update(cx, |this, cx| { if open { this.tooltips.insert(key.clone()); } else { this.tooltips.remove(&key); } cx.notify(); }); } })
    }
}
impl Render for SidebarActionsPreview {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let caption = crate::ui::utils::presentation::TextRole::Caption.metrics(tokens.size, &tokens);
        let colors = tokens.extras(match ColorScheme::current(window,cx) {ColorScheme::Dark=>ThemeScheme::Dark,ColorScheme::Light=>ThemeScheme::Light});
        let mut style = SidebarStyle::new(tokens.clone(),SidebarVariant::Sidebar);
        let pinned = self.in_view && !self.cursor_inside;
        if pinned { style.spotlight = Some("Rewrite the onboarding emails".into()); }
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
        let avatar=gpui::img(profile_image()).size(px(20.)).rounded_full();
        let mut user=sidebar_user_footer::<SharedString>("user",self.user_open,"okao",avatar,style.clone(),window,cx)
            .on_open_change(move|open,_,window,cx|user_change(&open,window,cx));
        for (label,icon) in [("Profile",IconName::User),("Settings",IconName::Settings),("Log out",IconName::ArrowLeft)] {
            user=user.item(MenuItem::new(label,SharedString::from(label),label).icon(move||Icon::new(icon).size(16.).stroke_width(1.5))
                .row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        }
        let input=sidebar_input("search",self.query.clone(),tokens.clone(),window,cx).placeholder("Search…").accessibility_label("Search")
            .on_change(cx.listener(|this,value:&SharedString,_,cx|{this.query=value.clone();cx.notify();}));
        let search=sidebar_search_field("search-field",input,Some("⌘K".into()),style.clone(),window,cx);
        let header=div().flex().flex_col().gap(px(8.)).child(workspace).child(search);
        let footer=user.into_any_element();
        let mut menu=sidebar_menu("threads",style.clone(),window,cx).accessibility_label("Threads").hover_enabled(self.more.is_none());
        {
            let label:SharedString="Summarise the Q3 board deck".into();
            let mut row=SidebarMenuItem::new(label.clone(),label.clone()).accessibility_label(format!("{}, unread",label)).icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(SidebarThreadStatus::Unread, facts, style, window, cx).into_any_element() });
            let branch=self.tip(format!("branch-tip-0").into(),"Branch thread",None,sidebar_action_button("branch-0","Branch thread",IconName::CornerDownRight,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let share=self.tip(format!("share-tip-0").into(),"Share thread",None,sidebar_action_button("share-0","Share thread",IconName::Link,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let key=label.clone();let open=self.more.as_ref()==Some(&label);
            let more_change=cx.listener(move|this,open:&bool,_,cx|{if *open{this.more=Some(key.clone());}else{this.more=None;}cx.notify();});
            let more=dropdown_menu("more-0",open,sidebar_action_button("more-trigger-0","More options",IconName::MoreVertical,tokens.clone()),DropdownStyle::new(tokens.clone()),window,cx)
                .content(div().w(px(240.))).min_anchor_width(px(0.)).side_offset(px(4.))
                .item(MenuItem::new("rename",SharedString::from("rename"),"Rename").icon(||Icon::new(IconName::Pencil).size(16.)))
                .item(MenuItem::new("delete",SharedString::from("delete"),"Delete").icon(||Icon::new(IconName::X).size(16.)))
                .on_open_change(move|open,_,window,cx|more_change(&open,window,cx));
            let row_tokens=tokens.clone();
            row=row.suffix_spacing(SidebarMenuSuffixSpacing{resting:if open|| (pinned && label.as_ref()=="Rewrite the onboarding emails"){px(120.)}else{px(36.)},revealed:px(120.)})
                .suffix_with({
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|facts,_,_|{let reveal=facts.hovered||facts.focus_within||open||facts.decorative_active;let micro=TextRole::Micro.metrics(row_tokens.size,&row_tokens);
                    div().relative().w(px(120.)).h_full()
                        .child(div().id((facts.id.clone(),"actions")).absolute().right(px(34.)).top_0().bottom_0().flex().items_center().gap(px(4.))
                            .opacity(if reveal{1.}else{0.}).pointer_events(reveal).transition(gpui::StyleTransition::opacity(row_tokens.motion.fast.entering())).child(branch).child(share).child(more))
                        .child(div().absolute().right(px(8.)).top_0().bottom_0().w(px(24.)).flex().items_center().justify_center().pointer_events(false)
                            .text_size(px(micro.size)).line_height(px(micro.line_height)).text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).child("12")).into_any_element()}
                });
            menu=menu.item(row);
        }
        {
            let label:SharedString="Migration plan for Postgres 16".into();
            let mut row=SidebarMenuItem::new(label.clone(),label.clone()).accessibility_label(format!("{}, unread",label)).icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(SidebarThreadStatus::Unread, facts, style, window, cx).into_any_element() });
            let branch=self.tip(format!("branch-tip-1").into(),"Branch thread",None,sidebar_action_button("branch-1","Branch thread",IconName::CornerDownRight,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let share=self.tip(format!("share-tip-1").into(),"Share thread",None,sidebar_action_button("share-1","Share thread",IconName::Link,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let key=label.clone();let open=self.more.as_ref()==Some(&label);
            let more_change=cx.listener(move|this,open:&bool,_,cx|{if *open{this.more=Some(key.clone());}else{this.more=None;}cx.notify();});
            let more=dropdown_menu("more-1",open,sidebar_action_button("more-trigger-1","More options",IconName::MoreVertical,tokens.clone()),DropdownStyle::new(tokens.clone()),window,cx)
                .content(div().w(px(240.))).min_anchor_width(px(0.)).side_offset(px(4.))
                .item(MenuItem::new("rename",SharedString::from("rename"),"Rename").icon(||Icon::new(IconName::Pencil).size(16.)))
                .item(MenuItem::new("delete",SharedString::from("delete"),"Delete").icon(||Icon::new(IconName::X).size(16.)))
                .on_open_change(move|open,_,window,cx|more_change(&open,window,cx));
            let row_tokens=tokens.clone();
            row=row.suffix_spacing(SidebarMenuSuffixSpacing{resting:if open|| (pinned && label.as_ref()=="Rewrite the onboarding emails"){px(120.)}else{px(36.)},revealed:px(120.)})
                .suffix_with({
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|facts,_,_|{let reveal=facts.hovered||facts.focus_within||open||facts.decorative_active;let micro=TextRole::Micro.metrics(row_tokens.size,&row_tokens);
                    div().relative().w(px(120.)).h_full()
                        .child(div().id((facts.id.clone(),"actions")).absolute().right(px(34.)).top_0().bottom_0().flex().items_center().gap(px(4.))
                            .opacity(if reveal{1.}else{0.}).pointer_events(reveal).transition(gpui::StyleTransition::opacity(row_tokens.motion.fast.entering())).child(branch).child(share).child(more))
                        .child(div().absolute().right(px(8.)).top_0().bottom_0().w(px(24.)).flex().items_center().justify_center().pointer_events(false)
                            .text_size(px(micro.size)).line_height(px(micro.line_height)).text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).child("4")).into_any_element()}
                });
            menu=menu.item(row);
        }
        {
            let label:SharedString="Why does retrieval miss the changelog?".into();
            let mut row=SidebarMenuItem::new(label.clone(),label.clone()).icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(SidebarThreadStatus::Idle, facts, style, window, cx).into_any_element() });
            let branch=self.tip(format!("branch-tip-2").into(),"Branch thread",None,sidebar_action_button("branch-2","Branch thread",IconName::CornerDownRight,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let share=self.tip(format!("share-tip-2").into(),"Share thread",None,sidebar_action_button("share-2","Share thread",IconName::Link,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let key=label.clone();let open=self.more.as_ref()==Some(&label);
            let more_change=cx.listener(move|this,open:&bool,_,cx|{if *open{this.more=Some(key.clone());}else{this.more=None;}cx.notify();});
            let more=dropdown_menu("more-2",open,sidebar_action_button("more-trigger-2","More options",IconName::MoreVertical,tokens.clone()),DropdownStyle::new(tokens.clone()),window,cx)
                .content(div().w(px(240.))).min_anchor_width(px(0.)).side_offset(px(4.))
                .item(MenuItem::new("rename",SharedString::from("rename"),"Rename").icon(||Icon::new(IconName::Pencil).size(16.)))
                .item(MenuItem::new("delete",SharedString::from("delete"),"Delete").icon(||Icon::new(IconName::X).size(16.)))
                .on_open_change(move|open,_,window,cx|more_change(&open,window,cx));
            let row_tokens=tokens.clone();
            row=row.suffix_spacing(SidebarMenuSuffixSpacing{resting:if open|| (pinned && label.as_ref()=="Rewrite the onboarding emails"){px(120.)}else{px(36.)},revealed:px(120.)})
                .suffix_with({
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|facts,_,_|{let reveal=facts.hovered||facts.focus_within||open||facts.decorative_active;let micro=TextRole::Micro.metrics(row_tokens.size,&row_tokens);
                    div().relative().w(px(120.)).h_full()
                        .child(div().id((facts.id.clone(),"actions")).absolute().right(px(34.)).top_0().bottom_0().flex().items_center().gap(px(4.))
                            .opacity(if reveal{1.}else{0.}).pointer_events(reveal).transition(gpui::StyleTransition::opacity(row_tokens.motion.fast.entering())).child(branch).child(share).child(more))
                        .child(div().absolute().right(px(8.)).top_0().bottom_0().w(px(24.)).flex().items_center().justify_center().pointer_events(false)
                            .text_size(px(micro.size)).line_height(px(micro.line_height)).text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).child("6")).into_any_element()}
                });
            menu=menu.item(row);
        }
        {
            let label:SharedString="Rewrite the onboarding emails".into();
            let mut row=SidebarMenuItem::new(label.clone(),label.clone()).icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(SidebarThreadStatus::Idle, facts, style, window, cx).into_any_element() });
            let branch=self.tip(format!("branch-tip-3").into(),"Branch thread",None,sidebar_action_button("branch-3","Branch thread",IconName::CornerDownRight,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let share=self.tip(format!("share-tip-3").into(),"Share thread",None,sidebar_action_button("share-3","Share thread",IconName::Link,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let key=label.clone();let open=self.more.as_ref()==Some(&label);
            let more_change=cx.listener(move|this,open:&bool,_,cx|{if *open{this.more=Some(key.clone());}else{this.more=None;}cx.notify();});
            let more=dropdown_menu("more-3",open,sidebar_action_button("more-trigger-3","More options",IconName::MoreVertical,tokens.clone()),DropdownStyle::new(tokens.clone()),window,cx)
                .content(div().w(px(240.))).min_anchor_width(px(0.)).side_offset(px(4.))
                .item(MenuItem::new("rename",SharedString::from("rename"),"Rename").icon(||Icon::new(IconName::Pencil).size(16.)))
                .item(MenuItem::new("delete",SharedString::from("delete"),"Delete").icon(||Icon::new(IconName::X).size(16.)))
                .on_open_change(move|open,_,window,cx|more_change(&open,window,cx));
            let row_tokens=tokens.clone();
            row=row.suffix_spacing(SidebarMenuSuffixSpacing{resting:if open|| (pinned && label.as_ref()=="Rewrite the onboarding emails"){px(120.)}else{px(36.)},revealed:px(120.)})
                .suffix_with({
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|facts,_,_|{let reveal=facts.hovered||facts.focus_within||open||facts.decorative_active;let micro=TextRole::Micro.metrics(row_tokens.size,&row_tokens);
                    div().relative().w(px(120.)).h_full()
                        .child(div().id((facts.id.clone(),"actions")).absolute().right(px(34.)).top_0().bottom_0().flex().items_center().gap(px(4.))
                            .opacity(if reveal{1.}else{0.}).pointer_events(reveal).transition(gpui::StyleTransition::opacity(row_tokens.motion.fast.entering())).child(branch).child(share).child(more))
                        .child(div().absolute().right(px(8.)).top_0().bottom_0().w(px(24.)).flex().items_center().justify_center().pointer_events(false)
                            .text_size(px(micro.size)).line_height(px(micro.line_height)).text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).child("8")).into_any_element()}
                });
            menu=menu.item(row);
        }
        {
            let label:SharedString="Debug the eval harness timeout".into();
            let mut row=SidebarMenuItem::new(label.clone(),label.clone()).accessibility_label(format!("{}, unread",label)).icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(SidebarThreadStatus::Unread, facts, style, window, cx).into_any_element() });
            let branch=self.tip(format!("branch-tip-4").into(),"Branch thread",None,sidebar_action_button("branch-4","Branch thread",IconName::CornerDownRight,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let share=self.tip(format!("share-tip-4").into(),"Share thread",None,sidebar_action_button("share-4","Share thread",IconName::Link,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let key=label.clone();let open=self.more.as_ref()==Some(&label);
            let more_change=cx.listener(move|this,open:&bool,_,cx|{if *open{this.more=Some(key.clone());}else{this.more=None;}cx.notify();});
            let more=dropdown_menu("more-4",open,sidebar_action_button("more-trigger-4","More options",IconName::MoreVertical,tokens.clone()),DropdownStyle::new(tokens.clone()),window,cx)
                .content(div().w(px(240.))).min_anchor_width(px(0.)).side_offset(px(4.))
                .item(MenuItem::new("rename",SharedString::from("rename"),"Rename").icon(||Icon::new(IconName::Pencil).size(16.)))
                .item(MenuItem::new("delete",SharedString::from("delete"),"Delete").icon(||Icon::new(IconName::X).size(16.)))
                .on_open_change(move|open,_,window,cx|more_change(&open,window,cx));
            let row_tokens=tokens.clone();
            row=row.suffix_spacing(SidebarMenuSuffixSpacing{resting:if open|| (pinned && label.as_ref()=="Rewrite the onboarding emails"){px(120.)}else{px(36.)},revealed:px(120.)})
                .suffix_with({
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|facts,_,_|{let reveal=facts.hovered||facts.focus_within||open||facts.decorative_active;let micro=TextRole::Micro.metrics(row_tokens.size,&row_tokens);
                    div().relative().w(px(120.)).h_full()
                        .child(div().id((facts.id.clone(),"actions")).absolute().right(px(34.)).top_0().bottom_0().flex().items_center().gap(px(4.))
                            .opacity(if reveal{1.}else{0.}).pointer_events(reveal).transition(gpui::StyleTransition::opacity(row_tokens.motion.fast.entering())).child(branch).child(share).child(more))
                        .child(div().absolute().right(px(8.)).top_0().bottom_0().w(px(24.)).flex().items_center().justify_center().pointer_events(false)
                            .text_size(px(micro.size)).line_height(px(micro.line_height)).text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).child("9")).into_any_element()}
                });
            menu=menu.item(row);
        }
        {
            let label:SharedString="Draft the launch announcement".into();
            let mut row=SidebarMenuItem::new(label.clone(),label.clone()).icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(SidebarThreadStatus::Idle, facts, style, window, cx).into_any_element() });
            let branch=self.tip(format!("branch-tip-5").into(),"Branch thread",None,sidebar_action_button("branch-5","Branch thread",IconName::CornerDownRight,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let share=self.tip(format!("share-tip-5").into(),"Share thread",None,sidebar_action_button("share-5","Share thread",IconName::Link,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let key=label.clone();let open=self.more.as_ref()==Some(&label);
            let more_change=cx.listener(move|this,open:&bool,_,cx|{if *open{this.more=Some(key.clone());}else{this.more=None;}cx.notify();});
            let more=dropdown_menu("more-5",open,sidebar_action_button("more-trigger-5","More options",IconName::MoreVertical,tokens.clone()),DropdownStyle::new(tokens.clone()),window,cx)
                .content(div().w(px(240.))).min_anchor_width(px(0.)).side_offset(px(4.))
                .item(MenuItem::new("rename",SharedString::from("rename"),"Rename").icon(||Icon::new(IconName::Pencil).size(16.)))
                .item(MenuItem::new("delete",SharedString::from("delete"),"Delete").icon(||Icon::new(IconName::X).size(16.)))
                .on_open_change(move|open,_,window,cx|more_change(&open,window,cx));
            let row_tokens=tokens.clone();
            row=row.suffix_spacing(SidebarMenuSuffixSpacing{resting:if open|| (pinned && label.as_ref()=="Rewrite the onboarding emails"){px(120.)}else{px(36.)},revealed:px(120.)})
                .suffix_with({
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|facts,_,_|{let reveal=facts.hovered||facts.focus_within||open||facts.decorative_active;let micro=TextRole::Micro.metrics(row_tokens.size,&row_tokens);
                    div().relative().w(px(120.)).h_full()
                        .child(div().id((facts.id.clone(),"actions")).absolute().right(px(34.)).top_0().bottom_0().flex().items_center().gap(px(4.))
                            .opacity(if reveal{1.}else{0.}).pointer_events(reveal).transition(gpui::StyleTransition::opacity(row_tokens.motion.fast.entering())).child(branch).child(share).child(more))
                        .child(div().absolute().right(px(8.)).top_0().bottom_0().w(px(24.)).flex().items_center().justify_center().pointer_events(false)
                            .text_size(px(micro.size)).line_height(px(micro.line_height)).text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).child("5")).into_any_element()}
                });
            menu=menu.item(row);
        }
        {
            let label:SharedString="Compare embedding models".into();
            let mut row=SidebarMenuItem::new(label.clone(),label.clone()).icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(SidebarThreadStatus::Idle, facts, style, window, cx).into_any_element() });
            let branch=self.tip(format!("branch-tip-6").into(),"Branch thread",None,sidebar_action_button("branch-6","Branch thread",IconName::CornerDownRight,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let share=self.tip(format!("share-tip-6").into(),"Share thread",None,sidebar_action_button("share-6","Share thread",IconName::Link,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx);
            let key=label.clone();let open=self.more.as_ref()==Some(&label);
            let more_change=cx.listener(move|this,open:&bool,_,cx|{if *open{this.more=Some(key.clone());}else{this.more=None;}cx.notify();});
            let more=dropdown_menu("more-6",open,sidebar_action_button("more-trigger-6","More options",IconName::MoreVertical,tokens.clone()),DropdownStyle::new(tokens.clone()),window,cx)
                .content(div().w(px(240.))).min_anchor_width(px(0.)).side_offset(px(4.))
                .item(MenuItem::new("rename",SharedString::from("rename"),"Rename").icon(||Icon::new(IconName::Pencil).size(16.)))
                .item(MenuItem::new("delete",SharedString::from("delete"),"Delete").icon(||Icon::new(IconName::X).size(16.)))
                .on_open_change(move|open,_,window,cx|more_change(&open,window,cx));
            let row_tokens=tokens.clone();
            row=row.suffix_spacing(SidebarMenuSuffixSpacing{resting:if open|| (pinned && label.as_ref()=="Rewrite the onboarding emails"){px(120.)}else{px(36.)},revealed:px(120.)})
                .suffix_with({
                    let __theme_colors_muted_foreground = colors.muted_foreground;
                    move|facts,_,_|{let reveal=facts.hovered||facts.focus_within||open||facts.decorative_active;let micro=TextRole::Micro.metrics(row_tokens.size,&row_tokens);
                    div().relative().w(px(120.)).h_full()
                        .child(div().id((facts.id.clone(),"actions")).absolute().right(px(34.)).top_0().bottom_0().flex().items_center().gap(px(4.))
                            .opacity(if reveal{1.}else{0.}).pointer_events(reveal).transition(gpui::StyleTransition::opacity(row_tokens.motion.fast.entering())).child(branch).child(share).child(more))
                        .child(div().absolute().right(px(8.)).top_0().bottom_0().w(px(24.)).flex().items_center().justify_center().pointer_events(false)
                            .text_size(px(micro.size)).line_height(px(micro.line_height)).text_color(gpui::Hsla::from(__theme_colors_muted_foreground)).child("3")).into_any_element()}
                });
            menu=menu.item(row);
        }
        let group_actions=div().flex().items_center().gap(px(4.))
            .child(self.tip("new-thread-tip".into(),"New thread",None,sidebar_action_button("new-thread","New thread",IconName::Plus,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx))
            .child(self.tip("filter-tip".into(),"Filter threads",None,sidebar_action_button("filter-threads","Filter threads",IconName::SlidersHorizontal,tokens.clone()),kinu_ui::PopupSide::Top,tokens.clone(),window,cx));
        let trigger=kinu_ui::Button::new("threads-heading").w_full().h(px(32.)).px(px(8.)).flex().items_center().gap(px(4.)).text_size(px(caption.size)).line_height(px(caption.line_height)).text_color(gpui::Hsla::from(colors.muted_foreground))
            .child("Threads").child(Icon::new(if self.threads_open { IconName::ChevronDown } else { IconName::ChevronRight }).size(12.));
        let body=kinu_ui::Collapsible::new("threads-group",self.threads_open,trigger,
            sidebar_group_panel("threads-group", self.threads_open, &tokens, window, cx).child(menu))
            .heading_level(3)
            .trigger_layout(move|trigger|div().relative().w_full().child(trigger).child(div().absolute().right(px(6.)).top_0().bottom_0().flex().items_center().child(group_actions)).into_any_element())
            .on_open_change(cx.listener(|this,open:&bool,_,cx|{this.threads_open=*open;cx.notify();}));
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
        let hover=cx.entity().downgrade();
        let visible=cx.entity().downgrade();
        div().id("actions-preview-frame").w_full().h(px(if narrow{560.}else{640.})).child(shell)
            .on_hover(move|inside,_,cx|{if let Some(view)=hover.upgrade(){view.update(cx,|this,cx|{if this.cursor_inside!=*inside{this.cursor_inside=*inside;cx.notify();}});}})
            .on_prepainted(move|bounds,window,cx|{let bounds=window.element_to_window(bounds);let clip=window.content_mask().bounds;
                let intersection=bounds.intersect(&clip);let area=f32::from(bounds.size.width)*f32::from(bounds.size.height);
                let shown=area>0. && f32::from(intersection.size.width)*f32::from(intersection.size.height)>=area*0.5;
                if let Some(view)=visible.upgrade(){view.update(cx,|this,cx|{if this.in_view!=shown{this.in_view=shown;cx.notify();}});}})
    }
}
