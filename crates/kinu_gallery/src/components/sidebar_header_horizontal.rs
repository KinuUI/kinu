use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::utils::presentation::{ThemeScheme, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area, scroll_fade};
use crate::ui::sidebar::{SidebarState, SidebarStyle, SidebarVariant, SidebarCollapse, SidebarShortcut, SidebarMenuItem, sidebar, sidebar_inset_topbar, sidebar_menu, sidebar_workspace_header, sidebar_workspace_tile_with_tokens as sidebar_workspace_tile, sidebar_workspace_menu_tile_with_tokens as sidebar_workspace_menu_tile, sidebar_user_footer, sidebar_thread_dot_with_state, SidebarThreadStatus};
use crate::ui::tooltip::{tooltip_caption_with_tokens as tooltip_caption, tooltip_with_content_with_tokens as tooltip_with_content};
use gpui::prelude::*;
use gpui::{Context, IntoElement, Render, SharedString, Window, div, px};
use kinu_ui::{ColorScheme, MenuItem, ScrollAreaAxes, ScrollAreaContent, ScrollAreaViewport};
use std::{collections::HashSet, sync::Arc, time::Duration};

fn profile_image() -> Arc<gpui::Image> {
    static IMAGE: std::sync::OnceLock<Arc<gpui::Image>> = std::sync::OnceLock::new();
    IMAGE.get_or_init(||Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png,include_bytes!("assets/sidebar/github-profile.png").to_vec()))).clone()
}

pub struct SidebarHeaderHorizontalPreview {
    workspace_open: bool,
    user_open: bool,
    tooltips: HashSet<SharedString>,
    callout_dismissed: bool,
}
impl SidebarHeaderHorizontalPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { workspace_open: false, user_open: false, tooltips: HashSet::new(), callout_dismissed: false }
    }
    fn tip(&self, id: SharedString, text: &'static str, shortcut: Option<&'static str>, button: Button, side: kinu_ui::PopupSide, mut tokens: ComponentTheme, window: &mut Window, cx: &mut Context<Self>) -> kinu_ui::Tooltip {
        let open = self.tooltips.contains(&id);
        tokens.size = crate::ui::utils::presentation::ControlSize::Default;
        let view = cx.entity().downgrade();
        let key = id.clone();
        let mut content = div().flex().items_center().gap(px(8.)).child(tooltip_caption(text.into_any_element(), &tokens, cx));
        if let Some(shortcut) = shortcut {
            content = content.child(crate::ui::tooltip::tooltip_shortcut_with_tokens(shortcut, crate::ui::utils::presentation::TypographyMetrics { size: 10., line_height: 16. }, &tokens, window, cx));
        }
        tooltip_with_content(id, open, text, content, tokens, window, cx).trigger(button.into_primitive(window,cx)).side(side)
            .on_open_change(move |open,_,_,cx| { if let Some(view) = view.upgrade() { view.update(cx,|this,cx| { let changed=if open {this.tooltips.insert(key.clone())} else {this.tooltips.remove(&key)}; if changed {cx.notify();} }); } })
    }
}
impl Render for SidebarHeaderHorizontalPreview {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let caption = crate::ui::utils::presentation::TextRole::Caption.metrics(tokens.size, &tokens);
        let colors = tokens.extras(match ColorScheme::current(window,cx) {ColorScheme::Dark=>ThemeScheme::Dark,ColorScheme::Light=>ThemeScheme::Light});
        let style = SidebarStyle::new(tokens.clone(),SidebarVariant::Sidebar);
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
        let header=div().flex().items_center().gap(px(4.)).pr(px(6.)).child(div().flex_1().min_w_0().child(workspace))
            .child(self.tip("search-tip".into(),"Search",Some("⌘K"),Button::new("search-button").accessibility_label("Search").variant(ButtonVariant::Ghost).size(ButtonSize::IconCompact).tokens(tokens.clone()).w(px(24.)).h(px(24.)).icon_start(Icon::new(IconName::Search).size(16.)),kinu_ui::PopupSide::Bottom,tokens.clone(),window,cx))
            .child(self.tip("new-tip".into(),"New thread",Some("⇧⌘O"),Button::new("new-thread").accessibility_label("New thread").variant(ButtonVariant::Ghost).size(ButtonSize::IconCompact).tokens(tokens.clone()).w(px(24.)).h(px(24.)).icon_start(Icon::new(IconName::Plus).size(16.)),kinu_ui::PopupSide::Bottom,tokens.clone(),window,cx));
        let mut footer=div().flex().flex_col().gap(px(8.));
        if !self.callout_dismissed {
            let view=cx.entity().downgrade();
            let mut card_tokens=tokens.clone();card_tokens.size=crate::ui::utils::presentation::ControlSize::Compact;
            let caption=crate::ui::utils::presentation::TextRole::Caption.metrics(tokens.size,&tokens);
            let card=crate::ui::card::Card::new("release-card","Aurora 2 is here").accessibility_label("Aurora 2 is here — Longer context, faster agents").description_content(div().truncate().text_size(px(caption.size)).line_height(px(caption.line_height)).text_color(gpui::Hsla::from(colors.muted_foreground)).child("See what changed"))
                .tokens(card_tokens.clone()).href("/docs/sidebar").min_h_0().rounded(px(tokens.shape.radii(&tokens).container)).overflow_hidden().surface_style(crate::ui::card::CardSurfaceStyle::elevated(crate::ui::utils::presentation::SurfaceLevel::current(window),match ColorScheme::current(window,cx){ColorScheme::Dark=>ThemeScheme::Dark,ColorScheme::Light=>ThemeScheme::Light},&tokens)).header_style(crate::ui::card::CardHeaderStyle{layout:gpui::StyleRefinement::default().py(px(12.)),text:gpui::StyleRefinement::default().gap(px(2.)),title:gpui::StyleRefinement::default().truncate()}).pl(px(10.)).media(crate::ui::card::CardMedia::new(Icon::new(IconName::Brain).size(18.)).tokens(tokens.clone()))
                .on_dismiss(move|_,cx|{if let Some(view)=view.upgrade(){view.update(cx,|this,cx|{this.callout_dismissed=true;cx.notify();});
                    cx.spawn(async move|cx|{cx.background_executor().timer(Duration::from_millis(1600)).await;let _=view.update(cx,|this,cx|{this.callout_dismissed=false;cx.notify();});}).detach();}});
            footer=footer.child(crate::ui::card::CardGroup::new("release-inline").orientation(crate::ui::card::CardOrientation::Inline).fluid_hover(false).tokens(card_tokens).w_full().card(card));
        }
        let footer=footer.child(div().flex().items_center().gap(px(4.)).pr(px(6.)).child(div().min_w_0().flex_1().child(user))
            .child(Button::new("settings").accessibility_label("Settings").tokens(tokens.clone()).variant(ButtonVariant::Ghost).size(ButtonSize::IconCompact).w(px(24.)).h(px(24.)).icon_start(Icon::new(IconName::Settings).size(16.))));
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
