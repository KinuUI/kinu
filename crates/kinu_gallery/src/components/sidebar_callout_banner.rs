use crate::ui::card::{Card, CardHeaderStyle, CardStack, CardStackItem, CardSurfaceStyle};
use crate::ui::utils::presentation::{ThemeScheme, ControlSize, SurfaceLevel, TextRole, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::{scroll_area_with_tokens as scroll_area, scroll_fade};
use crate::ui::sidebar::{
    SidebarChange, SidebarCollapse, SidebarState, SidebarStyle, SidebarThreadStatus,
    SidebarVariant, sidebar, sidebar_input, sidebar_menu, sidebar_menu_badge, sidebar_search_field, sidebar_thread_dot_with_state,
    sidebar_inset_topbar, sidebar_user_footer, sidebar_workspace_header, sidebar_workspace_tile, sidebar_workspace_menu_tile,
};
use gpui::{
    Context, IntoElement, Render, SharedString, StyleRefinement, Window, div, prelude::*, px,
};
use kinu_ui::{
    ColorScheme, MenuChoice, MenuChoices, MenuItem, ScrollAreaAxes, ScrollAreaContent,
    ScrollAreaViewport, Selection,
};
use std::time::Duration;

const CALLOUTS: [(&str, IconName, &str, &str); 3] = [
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
];

fn avatar_image() -> std::sync::Arc<gpui::Image> {
    static IMAGE: std::sync::OnceLock<std::sync::Arc<gpui::Image>> = std::sync::OnceLock::new();
    IMAGE.get_or_init(|| std::sync::Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png, include_bytes!("assets/sidebar/github-profile.png").to_vec(),
    ))).clone()
}

pub struct SidebarCalloutBannerPreview {
    sidebar: SidebarState,
    query: SharedString,
    workspace_open: bool,
    user_open: bool,
    cards: [bool; 3],
    hidden: bool,
    generation: usize,
    restock: Option<gpui::Task<()>>,
}
impl SidebarCalloutBannerPreview {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            sidebar: SidebarState {
                open: true,
                mobile_open: false,
                width: px(256.),
            },
            query: "".into(),
            workspace_open: false,
            user_open: false,
            cards: [true; 3],
            hidden: false,
            generation: 0,
            restock: None,
        }
    }
    fn dismiss(&mut self, index: usize, cx: &mut Context<Self>) {
        self.cards[index] = false;
        if self.cards.iter().all(|visible| !visible) {
            self.hidden = true;
            self.restock = Some(cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(1600))
                    .await;
                view.update(cx, |this, cx| {
                    this.cards = [true; 3];
                    this.hidden = false;
                    this.generation = this
                        .generation
                        .checked_add(1)
                        .expect("Callout demo generation overflow");
                    this.restock = None;
                    cx.notify();
                })
                .expect("The callout view owns its restock task");
            }));
        }
        cx.notify();
    }
}
fn banner(index: usize) -> std::sync::Arc<gpui::Image> {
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

impl Render for SidebarCalloutBannerPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let caption = TextRole::Caption.metrics(tokens.size, &tokens);
        let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark {
            ThemeScheme::Dark
        } else {
            ThemeScheme::Light
        };
        let colors = tokens.extras(scheme);
        let style = SidebarStyle::new(tokens.clone(), SidebarVariant::Sidebar);
        let workspace_change = cx.listener(|this, open: &bool, _, cx| {
            this.workspace_open = *open;
            cx.notify();
        });
        let mut choices = MenuChoices::new("workspaces", Selection::Single(Some("acme")));
        for (id, letter, label) in [
            ("acme", "A", "Acme Inc"),
            ("kinu", "K", "Kinu UI"),
            ("personal", "P", "Personal"),
        ] {

            let tile_color=match id {"acme"=>gpui::Hsla::from(colors.foreground),"personal"=>gpui::Hsla::from(colors.muted_foreground).opacity(0.6),_=>gpui::Hsla::from(colors.muted_foreground)};
            choices = choices.item(MenuChoice::new(id, id, label).icon_with_state(
                move |_, window, cx| {
                    sidebar_workspace_menu_tile(letter, tile_color, window, cx)
                        .into_any_element()
                },
            ).row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}));
        }
        let workspace = sidebar_workspace_header::<()>(
            "workspace",
            self.workspace_open,
            "Aurora AI",
            sidebar_workspace_tile("A", window, cx),
            style.clone(),
            window,
            cx,
        )
        .choices(choices)
        .item(
            MenuItem::new("new-workspace", (), "New workspace")
                .icon(|| Icon::new(IconName::Plus).size(16.).stroke_width(1.5)).row_appearance(|_,mut parts|{parts.row=parts.row.pl(px(8.)).pr(px(6.)).gap(px(8.));parts}),
        )
        .on_open_change(move |open, _, window, cx| workspace_change(&open, window, cx));
        let input = sidebar_input("search", self.query.clone(), window, cx)
            .placeholder("Search…")
            .accessibility_label("Search")
            .on_change(cx.listener(|this, query: &SharedString, _, cx| {
                this.query = query.clone();
                cx.notify();
            }));
        let search = sidebar_search_field(
            "search-field",
            input,
            Some("⌘K".into()),
            style.clone(),
            window,
            cx,
        );
        let mut threads =
            sidebar_menu("threads", style.clone(), window, cx).accessibility_label("Threads");
        for (index, label, status, badge) in [
            (
                0usize,
                "Summarise the Q3 board deck",
                SidebarThreadStatus::Active,
                "12",
            ),
            (
                1,
                "Migration plan for Postgres 16",
                SidebarThreadStatus::Unread,
                "4",
            ),
            (
                2,
                "Why does retrieval miss the changelog?",
                SidebarThreadStatus::Idle,
                "6",
            ),
        ] {
            threads = threads.item(
                crate::ui::sidebar::SidebarMenuItem::new(("thread", index), label)
                    .selected(index == 0)
                    .suffix_spacing(kinu_ui::SidebarMenuSuffixSpacing { resting: px(36.), revealed: px(36.) })
                    .icon_with({ let style = style.clone(); move |facts, window, cx| sidebar_thread_dot_with_state(status, facts, style, window, cx).into_any_element() })
                    .suffix_with(sidebar_menu_badge(badge, cx))
                    .on_click(|_, _, _| {}),
            );
        }
        let content = scroll_area(
            "thread-scroll",
            scroll_fade(
                ScrollAreaViewport::new().child(
                    ScrollAreaContent::new().w_full().min_w_0().child(
                        div()
                            .flex()
                            .flex_col()
                            .p(px(8.))
                            .child(
                                div()
                                    .h(px(32.))
                                    .px(px(8.))
                                    .flex()
                                    .items_center()
                                    .text_size(px(caption.size))
                                    .line_height(px(caption.line_height))
                                    .text_color(gpui::Hsla::from(colors.muted_foreground))
                                    .child("Threads"),
                            )
                            .child(threads),
                    ),
                ),
                gpui::Axis::Vertical,
            ),
            ScrollAreaAxes::Vertical,
            tokens.clone(),
            window,
            cx,
        )
        .flex_1()
        .min_h_0()
        .w_full();
        let mut compact = tokens.clone();
        compact.size = ControlSize::Compact;
        let substrate = SurfaceLevel::current(window);
        let mut stack = CardStack::new(("callouts", self.generation), px(180.), tokens.clone())
            .expand_on_hover(false);
        for (index, (id, icon, title, description)) in CALLOUTS.into_iter().enumerate() {
            let dismiss = cx.listener(move |this, _: &(), _, cx| this.dismiss(index, cx));
            let card = Card::new(id, title)
                .tokens(compact.clone())
                .accessibility_label(format!("{title} — {description}"))
                .href("https://github.com/KinuUI/kinu")
                .description_content(
                    div()
                        .truncate()
                        .text_size(px(caption.size))
                        .line_height(px(caption.line_height))
                        .text_color(gpui::Hsla::from(colors.muted_foreground))
                        .child(description),
                )
                .header_style(CardHeaderStyle {
                    layout: StyleRefinement::default().pt(px(12.)),
                    text: StyleRefinement::default().gap(px(0.)),
                    title: StyleRefinement::default().truncate(),
                })
                .surface_style(CardSurfaceStyle::elevated(substrate, scheme, &tokens))
                .on_dismiss(move |window, cx| dismiss(&(), window, cx))
                .min_h_0()
                .rounded(px(tokens.shape.radii(&tokens).container))
                .overflow_hidden();
            let _ = icon;
            let card = card
                .image_style(StyleRefinement::default().aspect_ratio(2.).max_h(px(112.)))
                .image(crate::ui::card::CardImage::new(banner(index), ""));
            stack = stack.item(CardStackItem::new(id, self.cards[index], card));
        }
        let user_change = cx.listener(|this, open: &bool, _, cx| {
            this.user_open = *open;
            cx.notify();
        });
        let avatar = div()
            .size(px(20.))
            .relative()
            .rounded_full()
            .overflow_hidden()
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
            "user",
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
        .on_open_change(move |open, _, window, cx| user_change(&open, window, cx));
        let hidden = self.hidden;
        let main_tokens = tokens.clone();
        let narrow = window.viewport_size().width < px(768.);
        let state = self.sidebar;
        let sidebar_changed = cx.listener(|this, change: &SidebarChange, _, cx| {
            this.sidebar = change.state;
            cx.notify();
        });
        gpui::container_query(move |allocated, window, cx| {
            let state = SidebarState {
                width: if narrow { allocated.width } else { state.width },
                ..state
            };
            let shell = sidebar("callout-sidebar", state, style, window, cx)
                .main_presentation(move |_| {
                    if narrow {
                        StyleRefinement::default().hidden()
                    } else {
                        StyleRefinement::default()
                    }
                })
                .collapse(SidebarCollapse::None)
                .resizable(false)
                .breakpoint(px(0.))
                .on_change(move |change, window, cx| sidebar_changed(change, window, cx))
                .sidebar(move |_, _, _, _| {
                    div()
                        .flex()
                        .flex_col()
                        .size_full()
                        .min_h_0()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .p(px(8.))
                                .child(workspace)
                                .child(search),
                        )
                        .child(content)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .p(px(8.))
                                .when(!hidden, |footer| footer.child(stack))
                                .child(user),
                        )
                })
                .main(move |facts, actions, window, cx| {
                    if narrow { return gpui::Empty.into_any_element(); }
                    div().size_full().min_w_0()
                        .child(sidebar_inset_topbar("inset-topbar", facts, actions, SidebarStyle::new(main_tokens, SidebarVariant::Sidebar), window, cx))
                        .into_any_element()
                });
            shell
        })
        .w_full()
        .h_auto()
        .aspect_ratio(1.)
    }
}
