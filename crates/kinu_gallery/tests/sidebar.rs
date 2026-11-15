use gpui::{AppContext, Context, IntoElement, Render, TestAppContext, VisualTestContext, Window, div, px, size, prelude::*};
#[path = "support/view.rs"]
pub mod view;

struct Host { child: gpui::AnyView }
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().child(self.child.clone())
    }
}
fn mount<V: Render + 'static>(cx: &mut TestAppContext, create: fn(&mut Context<V>) -> V) -> &mut VisualTestContext {
    cx.update(|cx| { view::install_theme(cx); cx.set_reduce_motion(true); });
    let child = cx.new(create);
    let (_, cx) = cx.add_window_view(|_, _| Host { child: child.into() });
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.update(|window, _| { window.activate_window(); window.simulate_a11y_activation().expect("Activate sidebar AX"); });
    view::draw(cx);
    cx
}
fn controls(cx: &mut VisualTestContext, label: &str) -> Vec<gpui::accesskit::Node> {
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().expect("Sidebar AX tree")).expect("Sidebar AX JSON");
        tree["nodes"].as_object().expect("AX nodes").values()
            .filter(|node| node["aria"]["label"] == label && matches!(node["aria"]["role"].as_str(), Some("Button"|"Link"|"TextInput"|"ComboBox")))
            .map(|node| {
                let id = gpui::accesskit::NodeId(node["accesskit_id"].as_str().expect("AX ID").parse().expect("Numeric AX ID"));
                window.debug_a11y_node(id).expect("Actual Sidebar control")
            }).collect()
    })
}
fn control(cx: &mut VisualTestContext, label: &str) -> gpui::accesskit::Node {
    controls(cx, label).into_iter().next().unwrap_or_else(|| panic!("Missing Sidebar control {label}"))
}
#[gpui::test]
fn flow_full_example_keeps_row_height_and_header_footer_outside_scroll(cx: &mut TestAppContext) {
    let cx = mount(cx, kinu_gallery_components::sidebar::SidebarPreview::new);
    let chat = control(cx, "Chat").bounds().expect("Chat bounds");
    let search = control(cx, "Search").bounds().expect("Search bounds");
    let footer = control(cx, "Open user menu").bounds().expect("Footer bounds");
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    assert!((chat.height() - 32. * scale).abs() < 1., "Flow root row matches reference32px: {chat:?}");
    assert!(search.y1 <= chat.y0 && chat.y1 <= footer.y0, "Header, content and footer must remain ordered");
    assert!(chat.width() > 180. * scale && chat.width() <= 240. * scale, "Row must fill its panel content, not overflow");
}
#[gpui::test]
fn flow_nested_example_uses_smaller_child_rows_and_full_click_labels(cx: &mut TestAppContext) {
    let cx = mount(cx, kinu_gallery_components::sidebar_nesting::SidebarNestingPreview::new);
    let engineering = control(cx, "Engineering").bounds().expect("Engineering root row");
    let today = control(cx, "Today").bounds().expect("Today root row");
    let leaf = control(cx, "Onboarding revamp").bounds().expect("Leaf row");
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    for bounds in [engineering, today] {
        assert!((bounds.height() - 32. * scale).abs() < 1., "Section members remain root rows: {bounds:?}");
    }
    assert!((leaf.height() - 28. * scale).abs() < 1., "Branch leaves match reference 28px: {leaf:?}");
    assert!((leaf.x0 - today.x0 - 24. * scale).abs() < 1., "Branch aligns with parent label: {today:?}, {leaf:?}");
    cx.simulate_click(gpui::point(px(((engineering.x0 + engineering.x1) / (2. * scale)) as f32), px(((engineering.y0 + engineering.y1) / (2. * scale)) as f32)), gpui::Modifiers::default());
    view::draw(cx);
    let nested = control(cx, "API guidelines").bounds().expect("Expanded branch leaf");
    assert!((nested.x0 - engineering.x0 - 24. * scale).abs() < 1., "Expanded branch preserves the same alignment: {engineering:?}, {nested:?}");
}

use kinu_gallery_components::ui::{utils::presentation::{SurfaceLevel, ComponentTheme}, sidebar as styled_sidebar};
use std::{cell::RefCell, rc::Rc};

type SurfaceObservations = Rc<RefCell<Vec<(&'static str, SurfaceLevel)>>>;
struct SurfaceHost { variant: styled_sidebar::SidebarVariant, observed: SurfaceObservations }
impl Render for SurfaceHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        SurfaceLevel::Five.scope(SurfaceContent { variant: self.variant, observed: self.observed.clone() })
    }
}
#[derive(gpui::IntoElement)]
struct SurfaceContent { variant: styled_sidebar::SidebarVariant, observed: SurfaceObservations }
impl gpui::RenderOnce for SurfaceContent {
    fn render(self, window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let panel = self.observed.clone(); let main = self.observed;
        styled_sidebar::sidebar("nested-surface", kinu_ui::SidebarState { open: true, mobile_open: false, width: px(256.) },
            styled_sidebar::SidebarStyle::new(ComponentTheme::current(cx), self.variant), window, cx)
            .sidebar(move |_, _, window, _| {
                panel.borrow_mut().push(("panel", SurfaceLevel::current(window)));
                div().size_full()
            })
            .main(move |_, _, window, _| {
                main.borrow_mut().push(("main", SurfaceLevel::current(window)));
                div().size_full().debug_selector(|| "sidebar-main-content".into())
            }).w_full().h(px(400.))
    }
}
#[gpui::test]
fn flow_sidebar_factory_inherits_the_ambient_surface_and_separates_raised_regions(cx: &mut TestAppContext) {
    cx.update(|cx| { view::install_theme(cx); cx.set_reduce_motion(true); });
    for (variant, panel, main) in [
        (styled_sidebar::SidebarVariant::Sidebar, SurfaceLevel::Five, SurfaceLevel::Five),
        (styled_sidebar::SidebarVariant::Floating, SurfaceLevel::Six, SurfaceLevel::Five),
        (styled_sidebar::SidebarVariant::Inset, SurfaceLevel::Five, SurfaceLevel::Five),
    ] {
        let observed = Rc::new(RefCell::new(Vec::new())); let values = observed.clone();
        let (_, window) = cx.add_window_view(|_, _| SurfaceHost { variant, observed });
        window.simulate_resize(size(px(1000.), px(700.))); view::draw(window);
        if variant == styled_sidebar::SidebarVariant::Inset {
            let main = window.debug_bounds("sidebar-main-content").expect("Inset main content");
            assert_eq!(main.top(), px(8.), "Inset top margin");
            assert_eq!(main.bottom(), px(392.), "Inset bottom margin stays inside the 400px shell");
        }
        let values = values.borrow();
        assert!(values.contains(&("panel", panel)), "Panel must inherit or elevate its actual parent: {values:?}");
        assert!(values.contains(&("main", main)), "Main and panel surfaces must remain independent: {values:?}");
    }
}

fn open_sidebar_settings(cx: &mut VisualTestContext) {
    let open = control(cx, "Open settings").bounds().expect("Dialog trigger");
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    cx.simulate_click(gpui::point(px(((open.x0 + open.x1) / (2. * scale)) as f32), px(((open.y0 + open.y1) / (2. * scale)) as f32)), gpui::Modifiers::default());
    view::draw(cx);
}

#[gpui::test]
fn flow_sidebar_dialog_uses_the_dialog_content_edge(cx: &mut TestAppContext) {
    let cx = mount(cx, kinu_gallery_components::sidebar_dialog::SidebarDialogPreview::new);
    open_sidebar_settings(cx);
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    let general = control(cx, "General").bounds().expect("Sidebar first row");
    let dialog = cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().expect("Dialog AX tree")).expect("Dialog AX JSON");
        let node = tree["nodes"].as_object().expect("AX nodes").values().find(|node| node["aria"]["role"] == "Dialog").expect("Open settings dialog");
        let id = gpui::accesskit::NodeId(node["accesskit_id"].as_str().expect("Dialog AX ID").parse().expect("Numeric AX ID"));
        window.debug_a11y_node(id).expect("Dialog node").bounds().expect("Dialog bounds")
    });
    assert!((general.x0 - dialog.x0 - 8. * scale).abs() < 1., "Sidebar uses the dialog edge with only its own 8px panel inset: {general:?}, {dialog:?}");
    cx.update(|window, cx| {
        let tokens = ComponentTheme::current(cx);
        let scheme = if kinu_ui::ColorScheme::current(window,cx) == kinu_ui::ColorScheme::Dark { kinu_gallery_components::ui::utils::presentation::ThemeScheme::Dark } else { kinu_gallery_components::ui::utils::presentation::ThemeScheme::Light };
        let panel = [(dialog.x0 / scale) as f32, (dialog.y0 / scale) as f32, 208., (dialog.height() / scale) as f32];
        assert!(variant_surface_painted(window, gpui::Hsla::from((tokens.extras(scheme)).overlay).opacity(0.03), panel), "Dialog sidebar must retain its translucent overlay");
        assert!(!variant_surface_painted(window, SurfaceLevel::One.color(scheme,&tokens), panel), "Dialog sidebar must not cover its overlay with the page surface");
    });
}

#[gpui::test]
fn flow_sidebar_callout_keeps_dismiss_inside_the_panel(cx: &mut TestAppContext) {
    let cx = mount(cx, kinu_gallery_components::sidebar_callout::SidebarCalloutPreview::new);
    cx.simulate_resize(size(px(1000.), px(1100.)));
    view::draw(cx);
    let search = control(cx, "Search").bounds().expect("Panel search bounds");
    let dismiss = controls(cx, "Dismiss").into_iter().map(|node| node.bounds().expect("Callout dismiss bounds"))
        .max_by(|left, right| left.y1.total_cmp(&right.y1)).expect("Front card dismiss");
    assert!(dismiss.x0 >= search.x0 && dismiss.x1 <= search.x1, "Callout dismiss must remain inside the sidebar content: {search:?}, {dismiss:?}");
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    let viewport = cx.update(|window, _| window.viewport_size());
    assert!((dismiss.y0 + dismiss.y1) * 0.5 <= f64::from(f32::from(viewport.height)) * scale,
        "Callout dismiss centre is outside the visible viewport: viewport={viewport:?} scale={scale}, dismiss={dismiss:?}");
    let position = gpui::point(px(((dismiss.x0 + dismiss.x1) / (2. * scale)) as f32), px(((dismiss.y0 + dismiss.y1) / (2. * scale)) as f32));
    cx.simulate_mouse_move(position, None, gpui::Modifiers::default());
    view::draw(cx);
    cx.run_until_parked();
    view::draw(cx);
    cx.simulate_click(position, gpui::Modifiers::default());
    view::draw(cx);
    cx.update(|window, _| {
        let tree: gpui::private::serde_json::Value = gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().expect("Sidebar AX tree")).expect("Sidebar AX JSON");
        let remaining = tree["nodes"].as_object().expect("AX nodes").values()
            .filter(|node| node["aria"]["label"] == "Dismiss").count();
        assert_eq!(remaining, 2, "Dismiss removes only its card and promotes the two remaining cards");
    });
}

fn assert_search_height(cx: &mut VisualTestContext, label: &str, expected: f64) {
    let search = control(cx, label).bounds().expect("Sidebar input bounds");
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    assert!((search.height() - expected * scale).abs() < 1., "Sidebar search matches its local density: {search:?}");
}

#[gpui::test]
fn flow_sidebar_search_respects_local_density(cx: &mut TestAppContext) {
    assert_search_height(mount(cx, kinu_gallery_components::sidebar::SidebarPreview::new), "Search", 32.);
    assert_search_height(mount(cx, kinu_gallery_components::sidebar_compact::SidebarCompactPreview::new), "Search navigation", 28.);
    assert_search_height(mount(cx, kinu_gallery_components::sidebar_sharp::SidebarSharpPreview::new), "Search navigation", 32.);
}

#[cfg(target_os = "macos")]
struct FlowSidebarLabelClipFixture {
    character: &'static str,
    compact: bool,
    selected: bool,
    branch: bool,
    long: bool,
}
#[cfg(target_os = "macos")]
impl FlowSidebarLabelClipFixture {
    fn label(&self) -> &'static str {
        if self.long { "jgyÅÉ unusually long navigation title" } else { self.character }
    }
}
#[cfg(target_os = "macos")]
impl Render for FlowSidebarLabelClipFixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use kinu_gallery_components::ui::sidebar::{SidebarMenuItem, SidebarStyle, SidebarVariant, sidebar_menu};
        let mut tokens = view::tokens();
        tokens.typography.family = "Inter Variable".into();
        tokens.size = if self.compact { kinu_gallery::ui::utils::presentation::ControlSize::Compact } else { kinu_gallery::ui::utils::presentation::ControlSize::Default };
        let mut item = SidebarMenuItem::new("label", self.label()).selected(self.selected);
        if self.branch { item = item.expanded(false).child(SidebarMenuItem::new("child", "Hidden child")); }
        div().p(px(20.)).child(sidebar_menu("clip-menu", SidebarStyle::new(tokens, SidebarVariant::Sidebar), window, cx).w(px(140.)).item(item))
    }
}
#[cfg(target_os = "macos")]
#[gpui::test]
fn flow_sidebar_clip_padding_preserves_row_geometry_ellipsis_and_branch_icon(cx: &mut TestAppContext) {
    let mut real = TestAppContext::build_with_text_system(cx.dispatcher.clone(), cx.test_function_name(),
        std::sync::Arc::new(gpui_apple::AppleTextSystem::new()));
    real.update(|cx| {
        kinu_gallery::theme::install(cx).unwrap();
        view::install_theme(cx);
        kinu_gallery::ui::utils::presentation::install_fonts(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    for compact in [false, true] {
        for selected in [false, true] {
            for branch in [false, true] {
                for long in [false, true] {
                    let (fixture, visual) = real.add_window_view(|_, _| FlowSidebarLabelClipFixture { character: "jgyÅÉ", compact, selected, branch, long });
                    visual.update(|window, _| { window.activate_window(); window.simulate_a11y_activation().unwrap(); });
                    for scale in [1., 2.] {
                        visual.simulate_scale_factor_change(scale);
                        visual.update(|window, cx| window.blur(cx));
                        view::draw(visual);
                        let label = fixture.read_with(visual, |fixture, _| fixture.label());
                        let before = control(visual, label).bounds().expect("Live Sidebar input owner bounds");
                        for focused in [false, true] {
                            if focused { visual.update(|window, cx| window.focus_next(cx)); view::draw(visual); }
                            let current = control(visual, label).bounds().unwrap();
                            assert_eq!(current, before, "Focus and label clipping must not move or resize the row");
                            assert!((current.height() - (if compact { 28. } else { 32. }) * f64::from(scale)).abs() < 1.);
                            assert!((current.width() - 140. * f64::from(scale)).abs() < 1., "Horizontal ellipsis keeps the configured row width");
                            visual.update(|window, _| {
                                let glyphs = window.painted_monochrome_sprites().into_iter().map(|sprite| (sprite.bounds, sprite.content_mask.bounds))
                                    .chain(window.painted_subpixel_sprites().into_iter().map(|sprite| (sprite.bounds, sprite.content_mask.bounds))).collect::<Vec<_>>();
                                assert!(glyphs.len() >= 4, "The real Inter label must paint glyphs even when it ellipsizes");
                                if branch {
                                    let side = (if compact { 14. } else { 16. }) * scale;
                                    let icon = glyphs.iter().find(|(bounds, _)| (bounds.size.width.0 - side).abs() < 0.01 && (bounds.size.height.0 - side).abs() < 0.01
                                        && (f64::from(bounds.center().x.0) - (current.x1 - 18. * f64::from(scale))).abs() < 1.)
                                        .expect("The trailing branch glyph retains its prescribed size");
                                    assert!((f64::from((icon.0.top().0 + icon.0.bottom().0) / 2.) - (current.y0 + current.y1) / 2.).abs() < 1.,
                                        "Clip padding must not displace the centered branch chevron");
                                }
                            });
                        }
                    }
                }
            }
        }
    }
}

struct VariantGeometryHost {
    variant: styled_sidebar::SidebarVariant,
    side: kinu_ui::SidebarSide,
    state: kinu_ui::SidebarState,
    mobile: bool,
    observed: SurfaceObservations,
}
impl Render for VariantGeometryHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        SurfaceLevel::Five.scope(VariantGeometryContent {
            variant: self.variant, side: self.side, state: self.state, mobile: self.mobile, observed: self.observed.clone(),
        })
    }
}
#[derive(gpui::IntoElement)]
struct VariantGeometryContent {
    variant: styled_sidebar::SidebarVariant,
    side: kinu_ui::SidebarSide,
    state: kinu_ui::SidebarState,
    mobile: bool,
    observed: SurfaceObservations,
}
impl gpui::RenderOnce for VariantGeometryContent {
    fn render(self, window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let panel = self.observed.clone(); let main = self.observed;
        styled_sidebar::sidebar("variant-geometry", self.state,
            styled_sidebar::SidebarStyle::new(ComponentTheme::current(cx), self.variant), window, cx)
            .side(self.side).breakpoint(px(if self.mobile { 700. } else { 0. }))
            .peek(kinu_ui::SidebarPeek::Click)
            .sidebar(move |_, _, window, _| {
                panel.borrow_mut().push(("panel", SurfaceLevel::current(window)));
                div().size_full().min_h_0().debug_selector(|| "variant-panel-body".into())
            })
            .main(move |_, _, window, _| {
                main.borrow_mut().push(("main", SurfaceLevel::current(window)));
                div().size_full().min_h_0().debug_selector(|| "variant-main-body".into())
            }).size_full()
    }
}
fn assert_variant_box(actual: gpui::Bounds<gpui::Pixels>, expected: [f32; 4], reason: &str) {
    let current = [f32::from(actual.origin.x), f32::from(actual.origin.y), f32::from(actual.size.width), f32::from(actual.size.height)];
    for (current, expected) in current.into_iter().zip(expected) { assert!((current-expected).abs()<0.1, "{reason}: {actual:?} versus {expected:?}"); }
}
fn variant_surface_painted(window: &Window, color: gpui::Hsla, expected: [f32; 4]) -> bool {
    let scale=window.scale_factor();
    window.painted_quads().iter().any(|quad| {
        if quad.background.as_solid()!=Some(color) { return false; }
        let current=[quad.bounds.origin.x.0/scale,quad.bounds.origin.y.0/scale,quad.bounds.size.width.0/scale,quad.bounds.size.height.0/scale];
        current.into_iter().zip(expected).all(|(actual,expected)|(actual-expected).abs()<0.1)
    })
}
#[gpui::test]
fn flow_sidebar_variants_keep_256_columns_and_the_reference_card_gutters_on_both_sides(cx: &mut TestAppContext) {
    cx.update(|cx| { view::install_theme(cx); cx.set_reduce_motion(true); });
    for variant in [styled_sidebar::SidebarVariant::Sidebar,styled_sidebar::SidebarVariant::Floating,styled_sidebar::SidebarVariant::Inset] {
        for side in [kinu_ui::SidebarSide::Left,kinu_ui::SidebarSide::Right] {
            let observed=Rc::new(RefCell::new(Vec::new())); let values=observed.clone();
            let (_,visual)=cx.add_window_view(|_,_|VariantGeometryHost {variant,side,state:kinu_ui::SidebarState{open:true,mobile_open:false,width:px(256.)},mobile:false,observed});
            visual.simulate_resize(size(px(600.),px(300.))); view::draw(visual);
            let right=side==kinu_ui::SidebarSide::Right;
            let panel_x=if right{344.}else{0.};
            let (body,surface)=match variant {
                styled_sidebar::SidebarVariant::Sidebar=>([panel_x+if right{1.}else{0.},0.,255.,300.],SurfaceLevel::Five),
                styled_sidebar::SidebarVariant::Floating=>([panel_x+8.,8.,240.,284.],SurfaceLevel::Six),
                styled_sidebar::SidebarVariant::Inset=>([panel_x,8.,256.,284.],SurfaceLevel::Five),
            };
            assert_variant_box(visual.debug_bounds("variant-panel-body").expect("Docked body"),body,&format!("{variant:?}/{side:?}: actual panel content must fit the original shell gutter"));
            let main=if variant==styled_sidebar::SidebarVariant::Inset {[if right{8.}else{256.},8.,336.,284.]}else{[if right{0.}else{256.},0.,344.,300.]};
            assert_variant_box(visual.debug_bounds("variant-main-body").expect("Main body"),main,&format!("{variant:?}/{side:?}: column must not acquire Floating root padding or gap"));
            assert!(values.borrow().contains(&("panel",surface)),"Panel slot creation receives its original context: {:?}",values.borrow());
            assert!(values.borrow().contains(&("main",SurfaceLevel::Five)),"Physical inset background must not change the inherited Main context");
            visual.update(|window,cx| {
                let tokens=ComponentTheme::current(cx); let scheme=if kinu_ui::ColorScheme::current(window,cx)==kinu_ui::ColorScheme::Dark {kinu_gallery_components::ui::utils::presentation::ThemeScheme::Dark}else{kinu_gallery_components::ui::utils::presentation::ThemeScheme::Light};
                if variant == styled_sidebar::SidebarVariant::Sidebar {
                    let scale=window.scale_factor();
                    let outer=[panel_x,0.,256.,300.];
                    assert!(window.painted_quads().iter().any(|quad| {
                        let bounds=[quad.bounds.origin.x.0/scale,quad.bounds.origin.y.0/scale,quad.bounds.size.width.0/scale,quad.bounds.size.height.0/scale];
                        let border=if right{quad.border_widths.left.0}else{quad.border_widths.right.0};
                        border==scale && bounds.into_iter().zip(outer).all(|(actual,expected)|(actual-expected).abs()<0.1)
                    }),"{variant:?}/{side:?}: native border box remains256px though content excludes1px edge");
                    assert!(window.painted_quads().iter().any(|quad| {
                        if quad.background.as_solid()!=Some(surface.color(scheme,&tokens)){return false;}
                        let left=quad.bounds.origin.x.0/scale;let top=quad.bounds.origin.y.0/scale;
                        let right_edge=quad.bounds.right().0/scale;let bottom=quad.bounds.bottom().0/scale;
                        left>=outer[0]-0.1 && right_edge<=outer[0]+outer[2]+0.1 && top>=-0.1 && bottom<=300.1
                            && left<=body[0]+0.1 && right_edge>=body[0]+body[2]-0.1 && top<=body[1]+0.1 && bottom>=body[1]+body[3]-0.1
                    }),"{variant:?}/{side:?}: Sidebar background covers content; paint underneath its border is immaterial");
                } else {
                    let surface_box=if variant==styled_sidebar::SidebarVariant::Inset {[panel_x,0.,256.,300.]}else{body};
                    assert!(variant_surface_painted(window,surface.color(scheme,&tokens),surface_box),"{variant:?}/{side:?}: expected surface={surface:?}, color={:?}, content_bounds={body:?}, surface_bounds={surface_box:?}; paints={:?}",surface.color(scheme,&tokens),window.painted_quads().iter().map(|q|(q.background.as_solid(),q.bounds,q.border_widths,q.corner_radii,q.content_mask.bounds)).collect::<Vec<_>>());
                }
                if variant == styled_sidebar::SidebarVariant::Inset {
                    assert!(variant_surface_painted(window,SurfaceLevel::Five.color(scheme,&tokens),[0.,0.,600.,300.]), "Inset root must paint its background underneath the main card margins");
                }
                let main_color=if variant==styled_sidebar::SidebarVariant::Inset{SurfaceLevel::Two.color(scheme,&tokens)}else{gpui::Hsla::from((tokens.extras(scheme)).background)};
                assert!(variant_surface_painted(window,main_color,main),"{variant:?}/{side:?}: Main color={main_color:?}, bounds={main:?}; paints={:?}", window.painted_quads().iter().map(|q|(q.background.as_solid(),q.bounds,q.border_widths,q.corner_radii,q.content_mask.bounds)).collect::<Vec<_>>());
            });
        }
    }
}
#[gpui::test]
fn flow_sidebar_peek_and_mobile_surfaces_use_their_actual_widths_and_contexts(cx: &mut TestAppContext) {
    cx.update(|cx| { view::install_theme(cx); cx.set_reduce_motion(true); });
    for mobile in [false,true] {
        for variant in [styled_sidebar::SidebarVariant::Sidebar,styled_sidebar::SidebarVariant::Floating,styled_sidebar::SidebarVariant::Inset] {
            for side in [kinu_ui::SidebarSide::Left,kinu_ui::SidebarSide::Right] {
                let observed=Rc::new(RefCell::new(Vec::new()));let values=observed.clone();
                let (_,visual)=cx.add_window_view(|_,_|VariantGeometryHost {variant,side,state:kinu_ui::SidebarState{open:false,mobile_open:mobile,width:px(256.)},mobile,observed});
                visual.simulate_resize(size(px(600.),px(300.)));
                visual.update(|window,_|window.activate_window());view::draw(visual);
                if !mobile { visual.simulate_click(gpui::point(px(if side==kinu_ui::SidebarSide::Left{6.}else{594.}),px(100.)),gpui::Modifiers::default());view::draw(visual); }
                let width=if mobile{288.}else if variant==styled_sidebar::SidebarVariant::Floating{240.}else{248.};
                let inset=if !mobile&&variant==styled_sidebar::SidebarVariant::Floating{8.}else{0.};
                let x=if side==kinu_ui::SidebarSide::Right{600.-inset-width}else{inset};
                let bounds=[x,if mobile{0.}else{8.},width,if mobile{300.}else{284.}];
                assert_variant_box(visual.debug_bounds("variant-panel-body").expect("Visible peek/mobile body"),bounds,"Peek must resize its actual panel; mobile must ignore desktop gutters");
                let surface=if mobile{SurfaceLevel::Seven}else{SurfaceLevel::Six};
                assert!(values.borrow().contains(&("panel",surface)),"The correct surface context must be active during slot construction");
                visual.update(|window,cx| {
                    let tokens=ComponentTheme::current(cx);let scheme=if kinu_ui::ColorScheme::current(window,cx)==kinu_ui::ColorScheme::Dark {kinu_gallery_components::ui::utils::presentation::ThemeScheme::Dark}else{kinu_gallery_components::ui::utils::presentation::ThemeScheme::Light};
                    assert!(variant_surface_painted(window,surface.color(scheme,&tokens),bounds),"The visible overlay card must match its actual body bounds and surface level");
                });
            }
        }
    }
}
#[gpui::test]
fn flow_floating_layout_places_only_its_main_content_eight_pixels_below_the_root(cx: &mut TestAppContext) {
    let visual=mount(cx,kinu_gallery_components::sidebar_floating::SidebarFloatingPreview::new);
    let toggle=control(visual,"Toggle Sidebar").bounds().expect("Main toggle");
    let scale=visual.update(|window,_|f64::from(window.scale_factor()));
    assert!((toggle.x0-262.*scale).abs()<1.,"Floating column stays256px; only the topbar's6px content inset is added: {toggle:?}");
    assert!((toggle.y0-14.*scale).abs()<1.,"The main's8px inset is added once before centering36px control in48px topbar: {toggle:?}");
}

#[cfg(target_os = "macos")]
#[gpui::test]
fn flow_sidebar_clip_padding_preserves_actual_inter_ink_not_transparent_atlas_padding(cx: &mut TestAppContext) {
    use gpui::PlatformTextSystem;
    let system = std::sync::Arc::new(gpui_apple::AppleTextSystem::new());
    let mut real = TestAppContext::build_with_text_system(cx.dispatcher.clone(), cx.test_function_name(), system.clone());
    real.update(|cx| {
        kinu_gallery::theme::install(cx).unwrap();
        view::install_theme(cx);
        kinu_gallery::ui::utils::presentation::install_fonts(cx).unwrap();
        cx.set_reduce_motion(true);
    });
    for compact in [false, true] {
        for selected in [false, true] {
            for character in ["j", "g", "y", "Å", "É"] {
                let (_, visual) = real.add_window_view(|_, _| FlowSidebarLabelClipFixture { character, compact, selected, branch: false, long: false });
                visual.update(|window, _| { window.activate_window(); window.simulate_a11y_activation().unwrap(); });
                for scale in [1., 2.] {
                    visual.simulate_scale_factor_change(scale);
                    visual.update(|window, cx| window.blur(cx));
                    view::draw(visual);
                    for focused in [false, true] {
                        if focused { visual.update(|window, cx| window.focus_next(cx)); view::draw(visual); }
                        visual.update(|window, _| {
                            let sprites = window.painted_monochrome_sprites().into_iter().map(|sprite| (sprite.bounds, sprite.content_mask.bounds, sprite.color))
                                .chain(window.painted_subpixel_sprites().into_iter().map(|sprite| (sprite.bounds, sprite.content_mask.bounds, sprite.color))).collect::<Vec<_>>();
                            assert_eq!(sprites.len(), 1, "A one-character leaf paints exactly its visible glyph, allowing an unambiguous Sprite-to-glyph comparison");
                            let (bounds, mask, color) = sprites[0];
                            let tokens = view::tokens();
                            let weight = if selected { tokens.typography.semibold } else { tokens.typography.normal };
                            let mut font = gpui::font("Inter Variable");
                            font.weight = weight.weight;
                            font.variations = weight.variations();
                            let font_id = system.font_id(&font).unwrap();
                            let glyph_id = system.glyph_for_char(font_id, character.chars().next().unwrap()).unwrap();
                            let params = gpui::RenderGlyphParams {
                                font_id, glyph_id, font_size: px(if compact { 12. } else { 13. }), scale_factor: scale,
                                subpixel_variant: gpui::point(0, 0), is_emoji: false, subpixel_rendering: false,
                                dilation: system.glyph_dilation_for_color(color),
                            };
                            let raster = system.glyph_raster_bounds(&params).unwrap();
                            let (bitmap, bytes) = system.rasterize_glyph(&params, raster).unwrap();
                            assert_eq!(bounds.size.width.0, bitmap.width.0 as f32, "The actual Sprite must match this exact glyph's bitmap width");
                            assert_eq!(bounds.size.height.0, bitmap.height.0 as f32, "The actual Sprite must match this exact glyph's bitmap height");
                            // The leaf starts on the integral 20px frame + 8px row-inset axis.
                            // Verify the measured Sprite origin rather than assuming another glyph's tile.
                            assert_eq!(bounds.origin.x.0, 28. * scale + raster.origin.x.0 as f32);
                            let width = bitmap.width.0 as usize;
                            assert_eq!(bytes.len(), width * bitmap.height.0 as usize);
                            let mut ink = 0;
                            for (row, alphas) in bytes.chunks_exact(width).enumerate() {
                                if alphas.iter().any(|alpha| *alpha != 0) {
                                    ink += 1;
                                    let top = bounds.origin.y.0 + row as f32;
                                    let bottom = top + 1.;
                                    assert!(top >= mask.origin.y.0 && bottom <= mask.bottom().0,
                                        "Nontransparent Sidebar ink clipped: char={character}, compact={compact}, selected={selected}, focused={focused}, scale={scale}, alpha-row={row}, Sprite={bounds:?}, mask={mask:?}");
                                }
                            }
                            assert!(ink > 0, "A real glyph must contain nontransparent pixels");
                        });
                    }
                }
            }
        }
    }
}

#[derive(Clone,Copy)]
enum SidebarIdentityPopupKind { Workspace, User, PeekHeader }
struct SidebarIdentityPopupHost { kind: SidebarIdentityPopupKind, compact: bool, column_width: gpui::Pixels }
impl Render for SidebarIdentityPopupHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kind=self.kind;
        let mut tokens=ComponentTheme::current(cx);
        tokens.size=if self.compact {kinu_gallery_components::ui::utils::presentation::ControlSize::Compact}else{kinu_gallery_components::ui::utils::presentation::ControlSize::Default};
        let style=styled_sidebar::SidebarStyle::new(tokens,styled_sidebar::SidebarVariant::Floating);
        let slot_style=style.clone();
        styled_sidebar::sidebar("identity-width",kinu_ui::SidebarState{open:true,mobile_open:false,width:self.column_width},style,window,cx)
            .breakpoint(px(0.)).resizable(false)
            .sidebar(move |facts,actions,window,cx| {
                let content=match kind {
                    SidebarIdentityPopupKind::Workspace=>styled_sidebar::sidebar_workspace_header::<()>("workspace",true,"Aurora AI",styled_sidebar::sidebar_workspace_tile_with_tokens("A",slot_style.tokens.clone(),window,cx),slot_style,window,cx),
                    SidebarIdentityPopupKind::User=>styled_sidebar::sidebar_user_footer::<()>("user",true,"Micka Touillaud",div().size(px(20.)),slot_style,window,cx),
                    SidebarIdentityPopupKind::PeekHeader=>styled_sidebar::sidebar_workspace_peek_header::<()>("workspace-peek",true,"Aurora AI",styled_sidebar::sidebar_workspace_tile_with_tokens("A",slot_style.tokens.clone(),window,cx),facts,actions,slot_style,window,cx),
                }.item(kinu_ui::MenuItem::new("menu-entry",(),"Profile"));
                div().p(px(8.)).size_full().child(content)
            })
            .main(|_,_,_,_|div().size_full())
            .w_full().h(px(300.))
    }
}
#[gpui::test]
fn flow_sidebar_identity_popups_follow_the_browser_used_width(cx:&mut TestAppContext) {
    cx.update(|cx|{view::install_theme(cx);cx.set_reduce_motion(true);});
    for compact in [false,true] {
      for (column_width,trigger_width,popup_width) in [(266.,234.,240.),(272.,240.,246.),(316.,284.,290.)] {
       for kind in [SidebarIdentityPopupKind::Workspace,SidebarIdentityPopupKind::User,SidebarIdentityPopupKind::PeekHeader] {
        let(_,visual)=cx.add_window_view(|_,_|SidebarIdentityPopupHost{kind,compact,column_width:px(column_width)});
        visual.simulate_resize(size(px(800.),px(400.)));
        visual.update(|window,_|{window.activate_window();window.simulate_a11y_activation().expect("Activate identity popup AX");});
        view::draw(visual);view::draw(visual);
        let label=if matches!(kind,SidebarIdentityPopupKind::User){"Open user menu"}else{"Switch workspace"};
        let trigger=control(visual,label).bounds().expect("Identity trigger bounds");
        let popup=visual.update(|window,_| {
            let tree:gpui::private::serde_json::Value=gpui::private::serde_json::from_str(&window.debug_a11y_tree_json().expect("Identity popup AX")).unwrap();
            let node=tree["nodes"].as_object().unwrap().values().find(|node|node["aria"]["role"]=="Menu").expect("Open identity menu");
            let id=gpui::accesskit::NodeId(node["accesskit_id"].as_str().unwrap().parse().unwrap());
            window.debug_a11y_node(id).unwrap().bounds().expect("Identity popup bounds")
        });
        let scale=visual.update(|window,_|f64::from(window.scale_factor()));
        assert!((trigger.width()-trigger_width*scale).abs()<1.,"The Floating surface and header insets must preserve the actual trigger width: {trigger:?}");
        assert!((trigger.height()-(if compact{28.}else{32.})*scale).abs()<1.,"The test must use the requested source density");
        assert!((popup.width()-popup_width*scale).abs()<1.,"The popup must match the browser's used width after its negative-margin/max-width interaction: {popup:?}");
        assert!((popup.x0-(trigger.x0-4.*scale)).abs()<1.,"The popup grid starts4px before the trigger: {trigger:?} / {popup:?}");
    }
      }
    }
}

#[derive(Clone,Copy,Debug)]
enum SidebarActionWrapping { Bare, Tooltip, Dropdown }
struct SidebarActionGeometryHost {
    compact: bool,
    wrapping: SidebarActionWrapping,
}
impl Render for SidebarActionGeometryHost {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement {
        let mut tokens=ComponentTheme::current(cx);
        tokens.size=if self.compact{kinu_gallery_components::ui::utils::presentation::ControlSize::Compact}else{kinu_gallery_components::ui::utils::presentation::ControlSize::Default};
        let button=styled_sidebar::sidebar_action_button_with_tokens("action","Sidebar action",kinu_gallery_components::ui::icon::IconName::Plus,tokens.clone());
        let content=match self.wrapping {
            SidebarActionWrapping::Bare=>button.into_any_element(),
            SidebarActionWrapping::Tooltip=>kinu_gallery_components::ui::tooltip::Tooltip::new("action-tooltip",false,button.into_primitive(window,cx),"Sidebar action").tokens(tokens).into_any_element(),
            SidebarActionWrapping::Dropdown=>kinu_gallery_components::ui::dropdown_menu::dropdown_menu::<()>("action-menu",false,button,kinu_gallery_components::ui::dropdown_menu::DropdownStyle::new(tokens),window,cx)
                .item(kinu_ui::MenuItem::new("rename",(),"Rename")).into_any_element(),
        };
        div().p(px(20.)).child(content)
    }
}
#[gpui::test]
fn flow_sidebar_action_frames_and_real_glyphs_share_a_center_at_both_densities(cx:&mut TestAppContext) {
    let mut raster=view::text_context(cx);
    raster.update(|cx|{view::install_theme(cx);cx.set_reduce_motion(true);});
    for compact in [false,true] {
        for wrapping in [SidebarActionWrapping::Bare,SidebarActionWrapping::Tooltip,SidebarActionWrapping::Dropdown] {
            let(_,visual)=raster.add_window_view(|_,_|SidebarActionGeometryHost{compact,wrapping});
            visual.simulate_resize(size(px(240.),px(120.)));
            visual.update(|window,_|{window.activate_window();window.simulate_a11y_activation().expect("Activate action AX");});
            view::draw(visual);view::draw(visual);
            let bounds=control(visual,"Sidebar action").bounds().expect("Action frame");
            let scale=visual.update(|window,_|f64::from(window.scale_factor()));
            assert!((bounds.width()-24.*scale).abs()<0.1 && (bounds.height()-24.*scale).abs()<0.1,"compact={compact}, wrapping={wrapping:?}: action frame must remain24px: {bounds:?}");
            visual.update(|window,_|{
                let glyphs=window.painted_monochrome_sprites();
                assert_eq!(glyphs.len(),1,"compact={compact}, wrapping={wrapping:?}: closed wrappers must leave exactly the action's real SVG");
                let glyph=glyphs[0].bounds;
                let expected=(if compact{14.}else{16.})*scale;
                assert!((f64::from(glyph.size.width.0)-expected).abs()<0.1 && (f64::from(glyph.size.height.0)-expected).abs()<0.1,"compact={compact}, wrapping={wrapping:?}: glyph follows sidebar density: {glyph:?}");
                assert!((f64::from(glyph.center().x.0)-(bounds.x0+bounds.x1)/2.).abs()<0.1 && (f64::from(glyph.center().y.0)-(bounds.y0+bounds.y1)/2.).abs()<0.1,"compact={compact}, wrapping={wrapping:?}: SVG must be centered in the actual native hit frame: {glyph:?} / {bounds:?}");
            });
        }
    }
}

struct BadgeLayoutHost;
impl Render for BadgeLayoutHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let badge = styled_sidebar::sidebar_menu_badge_with_tokens("4", tokens.clone());
        styled_sidebar::sidebar_menu("badge-layout", styled_sidebar::SidebarStyle::new(tokens, styled_sidebar::SidebarVariant::Sidebar), window, cx)
            .item(kinu_ui::SidebarMenuItem::new("alpha", "Alpha").selected(true)
                .suffix_spacing(kinu_ui::SidebarMenuSuffixSpacing { resting: px(36.), revealed: px(36.) })
                .suffix_with(move |facts, window, cx| div().debug_selector(|| "badge-slot".into()).child(badge(facts, window, cx)).into_any_element()))
    }
}
#[gpui::test]
fn flow_sidebar_badge_uses_the_reference_twenty_pixel_box(cx: &mut TestAppContext) {
    let cx = mount(cx, |_| BadgeLayoutHost);
    let slot = cx.debug_bounds("badge-slot").expect("Actual badge wrapper");
    assert!((f32::from(slot.size.height) - 20.).abs() < 0.1, "Badge must have its own20px line box: {slot:?}");
    assert!((f32::from(slot.size.width) - 28.).abs() < 0.1, "Badge20px minimum plus8px right margin: {slot:?}");
}

#[gpui::test]
fn flow_sidebar_narrow_dialog_section_fills_its_header(cx: &mut TestAppContext) {
    let cx = mount(cx, kinu_gallery_components::sidebar_dialog::SidebarDialogPreview::new);
    cx.simulate_resize(size(px(600.), px(700.)));
    view::draw(cx);
    open_sidebar_settings(cx);
    let section = control(cx, "Section").bounds().expect("Narrow section selector");
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    assert!((section.x0 / scale - 40.).abs() < 0.1, "Section follows the16px dialog edge plus24px header padding: {section:?}");
    assert!((section.width() / scale - 496.).abs() < 0.1, "Section fills568px dialog minus24/48px header padding: {section:?}");
    assert!((section.y0 / scale - 86.).abs() < 0.1, "Section follows the title with12px spacing, without an extra flex gap: {section:?}");
}


struct GroupMotionHost {
    open: bool,
    alpha: std::rc::Rc<std::cell::Cell<f32>>,
    state: std::rc::Rc<std::cell::Cell<Option<kinu_ui::PanelState>>>,
}
impl Render for GroupMotionHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut panel = styled_sidebar::sidebar_group_panel_with_tokens(
            "motion-group", self.open, &ComponentTheme::current(cx), window, cx,
        );
        self.alpha.set(panel.style().opacity.expect("Group opacity"));
        let state = self.state.clone();
        kinu_ui::Collapsible::new(
            "motion-group", self.open,
            kinu_ui::Button::new("motion-trigger").h(px(32.)).child("Group"),
            panel.on_state_change(move |snapshot, _, _| state.set(Some(*snapshot)))
                .child(div().h(px(80.)).w(px(160.)).child("Content")),
        )
    }
}
#[gpui::test]
fn flow_sidebar_reduced_motion_snaps_group_height_but_keeps_enter_fade(cx: &mut TestAppContext) {
    cx.update(|cx| { view::install_theme(cx); cx.set_reduce_motion(true); });
    let alpha = std::rc::Rc::new(std::cell::Cell::new(0.));
    let state = std::rc::Rc::new(std::cell::Cell::new(None));
    let (host, cx) = cx.add_window_view(|_, _| GroupMotionHost {
        open: false, alpha: alpha.clone(), state: state.clone(),
    });
    view::draw(cx);
    host.update(cx, |host, cx| { host.open = true; cx.notify(); });
    view::draw(cx);
    let opened = state.get().expect("Open group state");
    assert_eq!(opened.phase, kinu_ui::PanelPhase::Open);
    assert_eq!(opened.visible_height, px(80.));
    assert_eq!(alpha.get(), 0.);
    cx.executor().advance_clock(std::time::Duration::from_millis(40));
    host.update(cx, |_, cx| cx.notify());
    view::draw(cx);
    assert!(alpha.get() > 0. && alpha.get() < 1., "Opacity still fades: {}", alpha.get());
    host.update(cx, |host, cx| { host.open = false; cx.notify(); });
    view::draw(cx);
    let closed = state.get().expect("Closed group state");
    assert_eq!(closed.phase, kinu_ui::PanelPhase::Closed);
    assert_eq!(closed.visible_height, px(0.));
}


#[gpui::test]
fn flow_sidebar_responsive_example_opens_the_mobile_drawer(cx: &mut TestAppContext) {
    let cx = mount(cx, kinu_gallery_components::sidebar::SidebarPreview::responsive);
    cx.simulate_resize(size(px(600.), px(700.)));
    view::draw(cx);
    assert!(controls(cx, "Switch workspace").is_empty(), "Mobile drawer starts closed");
    let toggle = control(cx, "Toggle Sidebar").bounds().expect("Mobile trigger");
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    cx.simulate_click(gpui::point(
        px(((toggle.x0 + toggle.x1) / (2. * scale)) as f32),
        px(((toggle.y0 + toggle.y1) / (2. * scale)) as f32),
    ), gpui::Modifiers::default());
    view::draw(cx);
    let workspace = control(cx, "Switch workspace").bounds().expect("Drawer workspace");
    assert!((workspace.width() / scale - 272.).abs() < 1., "288px drawer with8px padding per side: {workspace:?}");
    assert!(!controls(cx, "Chat").is_empty(), "Drawer navigation is exposed");
}


fn observe_sidebar_idle_baseline(cx: &mut VisualTestContext, label: &str) {
    cx.update(|_, cx| cx.set_reduce_motion(false));
    for _ in 0..20 {
        cx.executor().advance_clock(std::time::Duration::from_micros(16_667));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        view::draw(cx);
    }
    let mut callbacks = 0;
    let mut durations = Vec::with_capacity(120);
    for _ in 0..120 {
        cx.executor().advance_clock(std::time::Duration::from_micros(16_667));
        callbacks += cx.update(|window, cx| window.simulate_next_frame(cx));
        let start = std::time::Instant::now();
        view::draw(cx);
        durations.push(start.elapsed().as_secs_f64() * 1000.);
    }
    durations.sort_by(f64::total_cmp);
    eprintln!("Sidebar baseline {label}:120 simulated60Hz frames; animation_callbacks={callbacks}; forced_headless_draw_wall_ms p50={:.3} p95={:.3} max={:.3}; GPU/FPS not measured", durations[59], durations[113], durations[119]);
    assert_eq!(callbacks, 0, "Settled {label} must stop requesting animation frames");
}
#[gpui::test]
fn flow_sidebar_idle_frame_demand_and_forced_draw_baseline(cx: &mut TestAppContext) {
    let visual = mount(cx, kinu_gallery_components::sidebar::SidebarPreview::new);
    observe_sidebar_idle_baseline(visual, "Workspace");
    let visual = mount(cx, kinu_gallery_components::sidebar_playground::SidebarPlaygroundPreview::new);
    observe_sidebar_idle_baseline(visual, "Playground");
}


#[gpui::test]
fn flow_sidebar_compact_example_uses_the_compact_control_height(cx: &mut TestAppContext) {
    let cx = mount(cx, kinu_gallery_components::sidebar::SidebarPreview::compact);
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    for label in ["Chat", "Search", "Switch workspace", "Open user menu"] {
        let bounds = control(cx, label).bounds().expect("Compact control bounds");
        assert!((bounds.height() / scale - 28.).abs() < 1., "{label} must use compact28px height: {bounds:?}");
    }
}

#[gpui::test]
fn flow_sidebar_closed_mobile_trigger_names_the_open_action(cx: &mut TestAppContext) {
    let cx = mount(cx, kinu_gallery_components::sidebar::SidebarPreview::responsive);
    cx.simulate_resize(size(px(600.), px(700.)));
    view::draw(cx);
    let toggle = control(cx, "Toggle Sidebar").bounds().expect("Mobile trigger");
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    cx.simulate_mouse_move(gpui::point(
        px(((toggle.x0 + toggle.x1) / (2. * scale)) as f32),
        px(((toggle.y0 + toggle.y1) / (2. * scale)) as f32),
    ), None, gpui::Modifiers::default());
    view::draw(cx);
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    view::draw(cx);
    let tree = cx.update(|window, _| window.debug_a11y_tree_json().expect("Sidebar tooltip AX"));
    assert!(tree.contains("Expand sidebar"), "Closed mobile trigger must name its opening action: {tree}");
    assert!(!tree.contains("Collapse sidebar"), "Desktop open state must not name a closed mobile trigger");
}
