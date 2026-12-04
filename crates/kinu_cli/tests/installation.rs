use kinu_cli::{Config, InitOptions};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

fn consumer_cargo() -> Command {
    let mut command = Command::new("cargo");
    command
        .env(
            "CARGO_TARGET_DIR",
            std::env::var_os("CARGO_TARGET_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| sdk().join("target")),
        )
        .env("CARGO_INCREMENTAL", "0")
        .env("CARGO_PROFILE_DEV_DEBUG", "0");
    command
}
fn sdk() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}
fn project() -> TempDir {
    let project = tempfile::tempdir().unwrap();
    fs::create_dir(project.path().join("src")).unwrap();
    let suffix = project.path().file_name().unwrap().to_str().unwrap().trim_start_matches('.');
    fs::write(project.path().join("Cargo.toml"), format!("# Keep manifest comments.\n[package]\nname = \"kinu-consumer-{suffix}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[lib]\nname = \"kinu_installed_button_test\"\n[workspace]\n")).unwrap();
    fs::write(
        project.path().join("src/lib.rs"),
        "// Existing application code.\npub fn existing() {}\n",
    )
    .unwrap();
    project
}
fn options(project: &Path) -> InitOptions {
    InitOptions {
        project: project.into(),
        sdk: kinu_cli::SdkSource::local(&project.canonicalize().unwrap(), &sdk()).unwrap(),
        base_color: kinu_cli::BaseColor::Neutral,
        root: None,
        ui: "src/ui".into(),
        theme: "src/theme.rs".into(),
    }
}
fn read(project: &Path, path: &str) -> String {
    fs::read_to_string(project.join(path)).unwrap()
}

fn included_files(
    tokens: proc_macro2::TokenStream,
) -> std::collections::BTreeSet<(String, PathBuf)> {
    use proc_macro2::TokenTree;
    let tokens = tokens.into_iter().collect::<Vec<_>>();
    let direct = tokens.windows(3).filter_map(|tokens| {
        let [
            TokenTree::Ident(name),
            TokenTree::Punct(bang),
            TokenTree::Group(arguments),
        ] = tokens
        else {
            return None;
        };
        if bang.as_char() != '!' || !(name == "include_str" || name == "include_bytes") {
            return None;
        }
        let literal = syn::parse2::<syn::LitStr>(arguments.stream())
            .expect("Displayed examples must name their included file with a string literal");
        Some((name.to_string(), PathBuf::from(literal.value())))
    });
    let nested = tokens
        .iter()
        .filter_map(|token| match token {
            TokenTree::Group(group) => Some(group.stream()),
            _ => None,
        })
        .flat_map(included_files);
    direct.chain(nested).collect()
}

const COPIED_FLOW_CONTRACT: &str = r##"use crate::ui::{
    breadcrumb::{Breadcrumb, Step},
    calendar::calendar,
    checkbox_group::{checkbox_group, checkbox_item},
};
use gpui::{Context, IntoElement, Link, Render, StatefulInteractiveElement, TestAppContext, VisualTestContext, Window};
use kinu_ui::{CalendarDate, CalendarValue};

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}
fn tree(cx: &mut VisualTestContext) -> gpui::private::serde_json::Value {
    draw(cx);
    cx.update(|window, _| {
        gpui::private::serde_json::from_str(
            &window
                .debug_a11y_tree_json()
                .expect("Copied consumer AX tree"),
        )
        .expect("Valid AX JSON")
    })
}
fn activate_named(cx: &mut VisualTestContext, label: &str) {
    let tree = tree(cx);
    let nodes = tree["nodes"].as_object().expect("AX nodes");
    let target = nodes
        .values()
        .find(|node| node["aria"]["label"] == label)
        .expect("Named copied control");
    let target_node =
        gpui::accesskit::NodeId(target["accesskit_id"].as_str().unwrap().parse().unwrap());
    cx.update(|window, cx| {
        window.simulate_a11y_action(
            gpui::accesskit::ActionRequest {
                action: gpui::accesskit::Action::Click,
                target_tree: gpui::accesskit::TreeId::ROOT,
                target_node,
                data: None,
            },
            cx,
        )
    });
    draw(cx);
}
struct BreadcrumbExample {
    clicks: usize,
}
impl Render for BreadcrumbExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Breadcrumb::new("copied-trail")
            .step(Step::link_element(
                "docs",
                "Docs",
                Link::new("docs", "https://example.com/docs")
                    .aria_label("Docs")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.clicks += 1;
                        cx.notify();
                    })),
            ))
            .step(Step::current("page", "Breadcrumb"))
    }
}
#[gpui::test]
fn copied_breadcrumb_retains_native_link_input_and_current_page_ax(cx: &mut TestAppContext) {
    cx.update(|cx| crate::theme::load(include_str!("theme.toml"), "src/theme.toml").unwrap().apply(cx));
    let (view, cx) = cx.add_window_view(|_, _| BreadcrumbExample { clicks: 0 });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    activate_named(cx, "Docs");
    assert_eq!(view.read_with(cx, |view, _| view.clicks), 1);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
    let tree = tree(cx);
    let nodes = tree["nodes"].as_object().unwrap();
    assert!(
        nodes
            .values()
            .any(|node| node["aria"]["role"] == "Navigation")
    );
    assert!(
        nodes
            .values()
            .any(|node| node["aria"]["label"] == "Breadcrumb" && node["aria"]["current"] == "Page")
    );
}
struct CalendarExample {
    value: CalendarValue,
}
impl Render for CalendarExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let today = CalendarDate::from_ymd_opt(2026, 11, 10).unwrap();
        let change = cx.listener(|this, value: &CalendarValue, _, cx| {
            this.value = *value;
            cx.notify();
        });
        calendar(
            "copied-calendar",
            self.value,
            today,
            today,
            window,
            cx,
        )
        .on_change(move |value, _, window, cx| change(&value, window, cx))
    }
}
#[gpui::test]
fn copied_calendar_updates_controlled_value_and_selected_day_ax(cx: &mut TestAppContext) {
    cx.update(|cx| crate::theme::load(include_str!("theme.toml"), "src/theme.toml").unwrap().apply(cx));
    let (view, cx) = cx.add_window_view(|_, _| CalendarExample {
        value: CalendarValue::Single(None),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    activate_named(cx, "Wednesday, November 11, 2026");
    assert_eq!(
        view.read_with(cx, |view, _| view.value),
        CalendarValue::Single(CalendarDate::from_ymd_opt(2026, 11, 11))
    );
    let tree = tree(cx);
    assert!(
        tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .any(|node| node["aria"]["role"] == "GridCell"
                && node["aria"]["label"] == "Wednesday, November 11, 2026"
                && node["aria"]["selected"] == true)
    );
}
struct CheckboxGroupExample {
    selected: Vec<u8>,
}
impl Render for CheckboxGroupExample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        checkbox_group("copied-fruits", self.selected.clone(), cx)
            .accessibility_label("Fruit")
            .item(checkbox_item("apples", 1_u8, "Apples", cx))
            .item(checkbox_item("bananas", 2_u8, "Bananas", cx))
            .on_change(cx.listener(|this, selected: &Vec<u8>, _, cx| {
                this.selected = selected.clone();
                cx.notify();
            }))
    }
}
#[gpui::test]
fn copied_checkbox_group_updates_controlled_selection_and_checked_ax(cx: &mut TestAppContext) {
    cx.update(|cx| crate::theme::load(include_str!("theme.toml"), "src/theme.toml").unwrap().apply(cx));
    let (view, cx) = cx.add_window_view(|_, _| CheckboxGroupExample {
        selected: Vec::new(),
    });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    activate_named(cx, "Apples");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected.clone()),
        vec![1_u8]
    );
    let tree = tree(cx);
    let nodes = tree["nodes"].as_object().unwrap();
    assert!(nodes.values().any(|node| node["aria"]["role"] == "CheckBox"
        && node["aria"]["label"] == "Apples"
        && node["aria"]["toggled"] == "True"));
    assert!(
        nodes
            .values()
            .any(|node| node["aria"]["label"] == "Bananas" && node["aria"]["toggled"] == "False")
    );
}
struct ProgressExample {
    value: Option<f64>,
}
impl Render for ProgressExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui::Styled as _;
        crate::ui::progress::Progress::new("copied-progress", kinu_ui::ProgressState::new(self.value, 20., 100.))
            .label("Upload progress").value_text("Uploading records").w(gpui::px(400.))
    }
}
#[gpui::test]
fn copied_progress_preserves_names_ranges_and_unknown_values(cx: &mut TestAppContext) {
    cx.update(|cx| crate::theme::load(include_str!("theme.toml"), "src/theme.toml").unwrap().apply(cx));
    let (view, cx) = cx.add_window_view(|_, _| ProgressExample { value: Some(60.) });
    cx.update(|window, _| window.simulate_a11y_activation().unwrap());
    for value in [Some(60.), None] {
        view.update(cx, |view, cx| { view.value = value; cx.notify(); });
        let snapshot = tree(cx);
        let target = snapshot["nodes"].as_object().unwrap().values()
            .find(|node| node["aria"]["label"] == "Upload progress").expect("Copied progress root");
        let id = gpui::accesskit::NodeId(target["accesskit_id"].as_str().unwrap().parse().unwrap());
        let node = cx.update(|window, _| window.debug_a11y_node(id).unwrap());
        assert_eq!(node.role(), gpui::Role::ProgressIndicator);
        assert_eq!(node.numeric_value(), value);
        assert_eq!(node.min_numeric_value(), Some(20.));
        assert_eq!(node.max_numeric_value(), Some(100.));
        assert_eq!(node.value(), Some("Uploading records"));
        assert!(!node.supports_action(gpui::accesskit::Action::Click));
        assert!(!node.supports_action(gpui::accesskit::Action::Focus));
    }
}


struct CopiedToggle { pressed: bool, disabled: bool, changes: usize }
impl Render for CopiedToggle {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::toggle::Toggle::new("copied-toggle", self.pressed)
            .accessibility_label("Bold").disabled(self.disabled)
            .on_change(cx.listener(|this, next: &bool, _, cx| {
                this.pressed = *next; this.changes += 1; cx.notify();
            }))
    }
}
#[gpui::test]
fn copied_toggle_keeps_controlled_activation_pressed_ax_and_disabled(cx: &mut TestAppContext) {
    cx.update(|cx| crate::theme::load(include_str!("theme.toml"), "src/theme.toml").unwrap().apply(cx));
    let (view,cx)=cx.add_window_view(|_,_|CopiedToggle {pressed:false,disabled:false,changes:0});
    cx.update(|window,_|window.simulate_a11y_activation().unwrap());
    activate_named(cx,"Bold");
    cx.update(|_, cx| assert!(view.read(cx).pressed));
    let snapshot=tree(cx);
    let target=snapshot["nodes"].as_object().unwrap().values()
        .find(|node|node["aria"]["label"]=="Bold").unwrap();
    let id=gpui::accesskit::NodeId(target["accesskit_id"].as_str().unwrap().parse().unwrap());
    let node=cx.update(|window,_|window.debug_a11y_node(id).unwrap());
    assert_eq!(node.role(),gpui::Role::Button);
    assert_eq!(node.toggled(),Some(gpui::Toggled::True));
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_key_press("space"); draw(cx);
    cx.update(|_, cx| assert!(!view.read(cx).pressed));
    view.update(cx,|view,cx|{view.disabled=true;cx.notify();});draw(cx);
    activate_named(cx,"Bold");
    cx.update(|_, cx| assert_eq!(view.read(cx).changes,2));
}


struct CopiedToggleGroup { selection: kinu_ui::Selection<u8> }
impl Render for CopiedToggleGroup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::toggle_group::ToggleGroup::new("copied-group",self.selection.clone())
            .accessibility_label("Formatting").spacing(0.)
            .item(crate::ui::toggle_group::ToggleGroupItem::new("bold",0).accessibility_label("Toggle bold"))
            .item(crate::ui::toggle_group::ToggleGroupItem::new("italic",1).accessibility_label("Toggle italic"))
            .on_change(cx.listener(|this,next: &kinu_ui::Selection<u8>,_,cx|{this.selection=next.clone();cx.notify();}))
    }
}
#[gpui::test]
fn copied_toggle_group_keeps_single_selection_clearing_and_pressed_ax(cx: &mut TestAppContext) {
    cx.update(|cx|crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx));
    let(view,cx)=cx.add_window_view(|_,_|CopiedToggleGroup {selection:kinu_ui::Selection::Single(Some(0))});
    cx.update(|window,_|window.simulate_a11y_activation().unwrap());
    activate_named(cx,"Toggle italic");
    cx.update(|_,cx|assert_eq!(view.read(cx).selection,kinu_ui::Selection::Single(Some(1))));
    let snapshot=tree(cx);
    for(label,pressed)in[("Toggle bold",false),("Toggle italic",true)] {
        let target=snapshot["nodes"].as_object().unwrap().values().find(|node|node["aria"]["label"]==label).unwrap();
        let id=gpui::accesskit::NodeId(target["accesskit_id"].as_str().unwrap().parse().unwrap());
        let node=cx.update(|window,_|window.debug_a11y_node(id).unwrap());
        assert_eq!(node.role(),gpui::Role::Button);assert_eq!(node.toggled(),Some(gpui::Toggled::from(pressed)));
    }
    activate_named(cx,"Toggle italic");
    cx.update(|_,cx|assert_eq!(view.read(cx).selection,kinu_ui::Selection::Single(None)));
}

struct CopiedCollapsible { open: bool }
impl Render for CopiedCollapsible {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::ParentElement;
        use crate::ui::collapsible::{Collapsible, CollapsiblePanel, PanelRetention};
        let trigger = crate::ui::button::Button::new("trigger").label("Toggle details").into_primitive(window,cx);
        Collapsible::new("details",self.open,trigger,
            CollapsiblePanel::new(PanelRetention::Unmount).child(Link::new("Address","https://example.com")))
            .persistent_content("Status: Shipped")
            .on_open_change(cx.listener(|this,open: &bool,_,cx|{this.open=*open;cx.notify();}))
    }
}
#[gpui::test]
fn copied_collapsible_keeps_controlled_disclosure_and_expanded_ax(cx: &mut TestAppContext) {
    cx.update(|cx|crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx));
    let(view,cx)=cx.add_window_view(|_,_|CopiedCollapsible {open:false});
    cx.update(|window,_|window.simulate_a11y_activation().unwrap());
    activate_named(cx,"Toggle details");
    cx.update(|_,cx|assert!(view.read(cx).open));
    let snapshot=tree(cx);
    let target=snapshot["nodes"].as_object().unwrap().values().find(|node|node["aria"]["label"]=="Toggle details").unwrap();
    let id=gpui::accesskit::NodeId(target["accesskit_id"].as_str().unwrap().parse().unwrap());
    let node=cx.update(|window,_|window.debug_a11y_node(id).unwrap());
    assert_eq!(node.role(),gpui::Role::Button);assert_eq!(node.is_expanded(),Some(true));
    cx.update(|window,cx|window.simulate_a11y_action(gpui::accesskit::ActionRequest { action:gpui::accesskit::Action::Focus,target_tree:gpui::accesskit::TreeId::ROOT,target_node:id,data:None },cx));
    cx.simulate_key_press("space");draw(cx);
    cx.update(|_,cx|assert!(!view.read(cx).open));
    let snapshot=tree(cx);
    assert!(!snapshot["nodes"].as_object().unwrap().values().any(|node|node["aria"]["label"]=="Address"));
}

struct CopiedPagination;
impl Render for CopiedPagination {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::ui::pagination::{Pagination,PageState,pagination_link,pagination_ellipsis};
        Pagination::new("pages").accessibility_label("Search results pages")
            .item(pagination_link("one","https://example.com/1","1",PageState::Other,window,cx))
            .item(pagination_link("two","https://example.com/2","2",PageState::Current,window,cx))
            .item(pagination_ellipsis(window,cx))
    }
}
#[gpui::test]
fn copied_pagination_keeps_native_url_keyboard_and_current_page_ax(cx: &mut TestAppContext) {
    cx.update(|cx|crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx));
    let(_,cx)=cx.add_window_view(|_,_|CopiedPagination);
    cx.update(|window,_|window.simulate_a11y_activation().unwrap());
    let snapshot=tree(cx);let nodes=snapshot["nodes"].as_object().unwrap();
    assert!(nodes.values().any(|node|node["aria"]["role"]=="Navigation"&&node["aria"]["label"]=="Search results pages"));
    let current=nodes.values().find(|node|node["aria"]["label"]=="2").unwrap();
    assert_eq!(current["aria"]["current"],"Page");assert_eq!(current["aria"]["role"],"Link");
    let id=gpui::accesskit::NodeId(current["accesskit_id"].as_str().unwrap().parse().unwrap());
    cx.update(|window,cx|window.simulate_a11y_action(gpui::accesskit::ActionRequest {action:gpui::accesskit::Action::Focus,target_tree:gpui::accesskit::TreeId::ROOT,target_node:id,data:None},cx));
    cx.simulate_keystrokes("enter");assert!(cx.opened_url().is_none());
    cx.simulate_event(gpui::KeyUpEvent {keystroke:gpui::Keystroke::parse("enter").unwrap()});cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(),Some("https://example.com/2"));
    activate_named(cx,"1");assert_eq!(cx.opened_url().as_deref(),Some("https://example.com/1"));
}

struct CopiedResizable { sizes: Vec<f32>, disabled: bool }
impl Render for CopiedResizable {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::Styled;
        use crate::ui::resizable::{ResizablePanel,ResizeChange,resizable};
        resizable("panels",self.sizes.clone(),window,cx).disabled(self.disabled).with_handle(true)
            .w(gpui::px(400.)).h(gpui::px(200.))
            .panel(ResizablePanel::new("One"))
            .panel(ResizablePanel::new("Two"))
            .on_change(cx.listener(|this,change:&ResizeChange,_,cx|{this.sizes=change.sizes.clone();cx.notify();}))
    }
}
#[gpui::test]
fn copied_resizable_keeps_controlled_keyboard_values_and_splitter_ax(cx: &mut TestAppContext) {
    cx.update(|cx|crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx));
    let(view,cx)=cx.add_window_view(|_,_|CopiedResizable {sizes:vec![50.,50.],disabled:false});
    cx.update(|window,_|window.simulate_a11y_activation().unwrap());
    let snapshot=tree(cx);let target=snapshot["nodes"].as_object().unwrap().values().find(|node|node["aria"]["label"]=="Resize panel 1").unwrap();
    assert_eq!(target["aria"]["role"],"Splitter");
    let id=gpui::accesskit::NodeId(target["accesskit_id"].as_str().unwrap().parse().unwrap());
    cx.update(|window,cx|window.simulate_a11y_action(gpui::accesskit::ActionRequest {action:gpui::accesskit::Action::Focus,target_tree:gpui::accesskit::TreeId::ROOT,target_node:id,data:None},cx));
    cx.simulate_key_press("right");draw(cx);
    cx.update(|window,cx|{assert_eq!(view.read(cx).sizes,vec![51.,49.]);assert_eq!(window.debug_a11y_node(id).unwrap().numeric_value(),Some(51.));});
    view.update(cx,|view,cx|{view.disabled=true;cx.notify();});draw(cx);
    cx.simulate_key_press("right");draw(cx);
    cx.update(|_,cx|assert_eq!(view.read(cx).sizes,vec![51.,49.]));
}

struct CopiedPopover { open: bool, clicks: usize, surface: std::rc::Rc<std::cell::Cell<bool>> }
impl Render for CopiedPopover {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::{ParentElement,Styled};
        use crate::ui::{button::Button,popover::Popover,utils::presentation::SurfaceLevel};
        let surface=self.surface.clone();
        let change=cx.listener(|this,open:&bool,_,cx|{this.open=*open;cx.notify();});
        Popover::new("details",self.open,Button::new("open").label("Open details"))
            .title("Dimensions").description("Set the dimensions for the layer.")
            .child(Button::new("inside").label("Inside popup").on_click(cx.listener(|this,_,_,cx|{this.clicks+=1;cx.notify();})))
            .child(gpui::canvas(move |_,window,_|surface.set(SurfaceLevel::current(window)==SurfaceLevel::Three),|_,_,_,_|{}).size(gpui::px(1.)))
            .on_open_change(move|open,_,window,cx|change(&open,window,cx))
    }
}
#[gpui::test]
fn copied_popover_keeps_dialog_relations_surface_context_and_controlled_escape(cx: &mut TestAppContext) {
    cx.update(|cx|{crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx);cx.set_reduce_motion(true);});
    let surface=std::rc::Rc::new(std::cell::Cell::new(false));
    let(view,cx)=cx.add_window_view({let surface=surface.clone();move|_,_|CopiedPopover {open:false,clicks:0,surface}});
    cx.update(|window,_|window.simulate_a11y_activation().unwrap());
    for iteration in 0..2 {
        activate_named(cx,"Open details");cx.update(|_,cx|assert!(view.read(cx).open));assert!(surface.get());
        let snapshot=tree(cx);let nodes=snapshot["nodes"].as_object().unwrap();
        let popup=nodes.values().find(|node|node["aria"]["role"]=="Dialog").unwrap();
        for(key,label)in[("labelled_by","Dimensions"),("described_by","Set the dimensions for the layer.")] {
            let ids=popup["aria"][key].as_array().unwrap();assert_eq!(ids.len(),1);
            assert!(nodes.values().any(|node|node["accesskit_id"]==ids[0]&&node["aria"]["label"]==label));
        }
        activate_named(cx,"Inside popup");cx.update(|_,cx|{assert_eq!(view.read(cx).clicks,iteration+1);assert!(view.read(cx).open);});
        cx.simulate_key_press("escape");draw(cx);cx.update(|_,cx|assert!(!view.read(cx).open));
        let snapshot=tree(cx);assert!(!snapshot["nodes"].as_object().unwrap().values().any(|node|node["aria"]["role"]=="Dialog"));
    }
}

struct CopiedHoverCard { open: bool, trigger: gpui::FocusHandle, surface: std::rc::Rc<std::cell::Cell<bool>> }
impl Render for CopiedHoverCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::{ParentElement,Styled};
        use crate::ui::{button::Button,hover_card::HoverCard,utils::presentation::SurfaceLevel};
        let surface=self.surface.clone();
        let change=cx.listener(|this,open:&bool,_,cx|{this.open=*open;cx.notify();});
        HoverCard::new("preview",self.open,Button::new("open").label("Hover preview").track_focus(&self.trigger))
            .open_delay(std::time::Duration::ZERO).close_delay(std::time::Duration::ZERO)
            .child("Supplementary preview")
            .child(gpui::canvas(move |_,window,_|surface.set(SurfaceLevel::current(window)==SurfaceLevel::Three),|_,_,_,_|{}).size(gpui::px(1.)))
            .on_open_change(move|open,_,window,cx|change(&open,window,cx))
    }
}
#[gpui::test]
fn copied_hover_card_keeps_passive_preview_surface_and_controlled_focus(cx: &mut TestAppContext) {
    cx.update(|cx|{crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx);cx.set_reduce_motion(true);});
    let surface=std::rc::Rc::new(std::cell::Cell::new(false));
    let(view,cx)=cx.add_window_view({let surface=surface.clone();move|_,cx|CopiedHoverCard {open:false,trigger:cx.focus_handle(),surface}});
    cx.update(|window,_|{window.activate_window();window.simulate_a11y_activation().unwrap();});draw(cx);
    cx.update(|window,cx|view.read(cx).trigger.clone().focus(window,cx));draw(cx);draw(cx);
    cx.update(|window,cx|{assert!(view.read(cx).open);assert!(view.read(cx).trigger.is_focused(window));});assert!(surface.get());
    let snapshot=tree(cx);assert!(!snapshot["nodes"].as_object().unwrap().values().any(|node|node["aria"]["role"]=="Dialog"));
    cx.simulate_key_press("escape");draw(cx);
    cx.update(|window,cx|{assert!(!view.read(cx).open);assert!(view.read(cx).trigger.is_focused(window));});
}

struct CopiedAlertDialog { open: bool, actions: kinu_ui::PopupActions, surface: std::rc::Rc<std::cell::Cell<bool>> }
impl Render for CopiedAlertDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::{ParentElement,Styled};
        use crate::ui::{button::Button,alert_dialog::AlertDialog,utils::presentation::SurfaceLevel};
        let surface=self.surface.clone();let cancel=self.actions.clone();
        let change=cx.listener(|this,open:&bool,_,cx|{this.open=*open;cx.notify();});
        AlertDialog::new("confirm",self.open,"Confirm action")
            .trigger(Button::new("open").label("Show confirmation"))
            .description("Review before continuing.").actions(self.actions.clone())
            .child(gpui::canvas(move |_,window,_|surface.set(SurfaceLevel::current(window)==SurfaceLevel::Five),|_,_,_,_|{}).size(gpui::px(1.)))
            .footer(Button::new("cancel").label("Cancel confirmation").on_click(move|_,window,cx|cancel.close(window,cx).expect("mounted alert")))
            .footer(Button::new("confirm").label("Confirm"))
            .on_open_change(move|open,_,window,cx|change(&open,window,cx))
    }
}
#[gpui::test]
fn copied_alert_keeps_modal_semantics_surface_and_deliberate_close(cx: &mut TestAppContext) {
    cx.update(|cx|{crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx);cx.set_reduce_motion(true);});
    let surface=std::rc::Rc::new(std::cell::Cell::new(false));
    let(view,cx)=cx.add_window_view({let surface=surface.clone();move|_,_|CopiedAlertDialog {open:false,actions:kinu_ui::PopupActions::new(),surface}});
    cx.update(|window,_|{window.activate_window();window.simulate_a11y_activation().unwrap();});draw(cx);
    activate_named(cx,"Show confirmation");assert!(surface.get());
    let snapshot=tree(cx);let nodes=snapshot["nodes"].as_object().unwrap();
    let alert=nodes.values().find(|node|node["aria"]["role"]=="AlertDialog").unwrap();assert_eq!(alert["aria"]["label"],"Confirm action");assert_eq!(alert["aria"]["description"],"Review before continuing.");
    assert!(!nodes.values().any(|node|node["aria"]["label"]=="Show confirmation"));
    activate_named(cx,"Cancel confirmation");draw(cx);cx.update(|_,cx|assert!(!view.read(cx).open));
    activate_named(cx,"Show confirmation");cx.simulate_key_press("escape");draw(cx);cx.update(|_,cx|assert!(!view.read(cx).open));
}

gpui::actions!(copied_group_focus, [NextGroupFocus, PreviousGroupFocus]);
struct CopiedButtonGroup { clicks: usize, first: gpui::FocusHandle, second: gpui::FocusHandle, outside: gpui::FocusHandle }
impl Render for CopiedButtonGroup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::{ParentElement,Styled,InteractiveElement};
        use crate::ui::{button::Button,button_group::{ButtonGroup,ButtonGroupSeparator}};
        gpui::div().flex().flex_col().key_context("CopiedGroupFocus")
            .on_action(|_: &NextGroupFocus,window,cx|window.focus_next(cx))
            .on_action(|_: &PreviousGroupFocus,window,cx|window.focus_prev(cx))
            .child(ButtonGroup::new("actions").accessibility_label("Actions")
                .child(Button::new("one").label("First action").track_focus(&self.first).on_click(cx.listener(|this,_,_,cx|{this.clicks+=1;cx.notify();})))
                .child(ButtonGroupSeparator::new("separator"))
                .child(Button::new("two").label("Second action").track_focus(&self.second)))
            .child(Button::new("outside").label("Outside group").track_focus(&self.outside))
    }
}
#[gpui::test]
fn copied_button_group_keeps_individual_activation_and_tab_stops(cx: &mut TestAppContext) {
    cx.update(|cx|{crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx);cx.set_reduce_motion(true);});
    cx.update(|cx|cx.bind_keys([gpui::KeyBinding::new("tab",NextGroupFocus,Some("CopiedGroupFocus")),gpui::KeyBinding::new("shift-tab",PreviousGroupFocus,Some("CopiedGroupFocus"))]));
    let(view,cx)=cx.add_window_view(|_,cx|CopiedButtonGroup {clicks:0,first:cx.focus_handle(),second:cx.focus_handle(),outside:cx.focus_handle()});
    cx.update(|window,_|window.simulate_a11y_activation().unwrap());
    let snapshot=tree(cx);assert!(snapshot["nodes"].as_object().unwrap().values().any(|node|node["aria"]["role"]=="Group"&&node["aria"]["label"]=="Actions"));
    activate_named(cx,"First action");cx.update(|_,cx|assert_eq!(view.read(cx).clicks,1));
    cx.update(|window,cx|view.read(cx).first.clone().focus(window,cx));draw(cx);
    cx.update(|window,cx|window.focus_next(cx));cx.update(|window,cx|assert!(view.read(cx).second.is_focused(window)));
    cx.update(|window,cx|window.focus_next(cx));cx.update(|window,cx|assert!(view.read(cx).outside.is_focused(window)));
    cx.simulate_key_press("shift-tab");draw(cx);cx.simulate_key_press("shift-tab");draw(cx);
    cx.update(|window,cx|assert!(view.read(cx).first.is_focused(window)));
    cx.simulate_key_press("tab");draw(cx);cx.update(|window,cx|assert!(view.read(cx).second.is_focused(window)));
}

struct CopiedOtp { value: gpui::SharedString, disabled: bool, read_only: bool }
impl Render for CopiedOtp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::input_otp::InputOtp::new("code",self.value.clone(),6)
            .accessibility_label("Verification code").disabled(self.disabled).read_only(self.read_only)
            .on_change(cx.listener(|this,value:&gpui::SharedString,_,cx|{this.value=value.clone();cx.notify();}))
    }
}
#[gpui::test]
fn copied_otp_keeps_one_numeric_document_and_blocks_disabled_and_read_only_edits(cx: &mut TestAppContext) {
    cx.update(|cx|{crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx);cx.set_reduce_motion(true);});
    let(view,cx)=cx.add_window_view(|_,_|CopiedOtp {value:"".into(),disabled:false,read_only:false});
    cx.update(|window,_|{window.activate_window();window.simulate_a11y_activation().unwrap();});
    let snapshot=tree(cx);let nodes=snapshot["nodes"].as_object().unwrap();
    let input=nodes.values().find(|node|node["aria"]["label"]=="Verification code").unwrap();
    let id=gpui::accesskit::NodeId(input["accesskit_id"].as_str().unwrap().parse().unwrap());
    cx.update(|window,cx|window.simulate_a11y_action(gpui::accesskit::ActionRequest {action:gpui::accesskit::Action::Focus,target_tree:gpui::accesskit::TreeId::ROOT,target_node:id,data:None},cx));draw(cx);
    cx.simulate_input("12a3456");draw(cx);cx.update(|_,cx|assert_eq!(view.read(cx).value,"123456"));
    cx.simulate_input("7");draw(cx);cx.update(|_,cx|assert_eq!(view.read(cx).value,"123457"));
    cx.simulate_key_press("backspace");draw(cx);cx.update(|_,cx|assert_eq!(view.read(cx).value,"12345"));
    view.update(cx,|view,cx|{view.read_only=true;cx.notify();});draw(cx);cx.simulate_input("9");draw(cx);cx.update(|_,cx|assert_eq!(view.read(cx).value,"12345"));
    view.update(cx,|view,cx|{view.read_only=false;view.disabled=true;cx.notify();});draw(cx);cx.simulate_input("8");draw(cx);cx.update(|_,cx|assert_eq!(view.read(cx).value,"12345"));
}

struct CopiedItem { clicks: usize }
impl Render for CopiedItem {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::ui::{item::{Item,ItemGroup},button::Button};
        ItemGroup::new("content-list")
            .item(Item::new("content","Content").description("Description")
                .actions(Button::new("action").label("Item action").on_click(cx.listener(|this,_,_,cx|{this.clicks+=1;cx.notify();}))))
            .separator("divider")
            .item(Item::new("documentation","Documentation").link("https://example.com/docs"))
    }
}
#[gpui::test]
fn copied_item_keeps_list_link_semantics_and_independent_actions(cx: &mut TestAppContext) {
    cx.update(|cx|crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx));
    let(view,cx)=cx.add_window_view(|_,_|CopiedItem {clicks:0});
    cx.update(|window,_|{window.activate_window();window.simulate_a11y_activation().unwrap();});
    activate_named(cx,"Item action");cx.update(|_,cx|assert_eq!(view.read(cx).clicks,1));
    let snapshot=tree(cx);let nodes=snapshot["nodes"].as_object().unwrap();
    assert!(nodes.values().any(|node|node["aria"]["role"]=="List"));
    assert_eq!(nodes.values().filter(|node|node["aria"]["role"]=="ListItem").count(),2);
    assert!(nodes.values().any(|node|node["aria"]["role"]=="Link" && node["aria"]["label"]=="Documentation"));
    assert!(nodes.values().any(|node|node["aria"]["role"]=="Splitter"));
}

struct CopiedContextMenu {open:bool,checked:bool,origin:gpui::FocusHandle}
impl Render for CopiedContextMenu {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement {
        use gpui::{ParentElement,Styled};
        use kinu_ui::{MenuItem,MenuChoices,MenuChoice,MenuGroup,Selection};
        let region=gpui::div().w(gpui::px(240.)).h(gpui::px(160.))
            .child(kinu_ui::Button::new("origin").track_focus(&self.origin).child("Origin"));
        let change=cx.listener(|this,open:&bool,_,cx|{this.open=*open;cx.notify();});
        crate::ui::context_menu::context_menu("context",self.open,region,window,cx)
            .item(MenuItem::new("copy",1u8,"Copy"))
            .choices(MenuChoices::new("settings",Selection::Multiple(if self.checked {vec![1u8,2]} else {vec![2u8]}))
                .item(MenuChoice::new("bookmarks",1u8,"Bookmarks"))
                .item(MenuChoice::new("full-urls",2u8,"Full URLs"))
                .on_value_change(cx.listener(|this,value:&Selection<u8>,_,cx|{this.checked=matches!(value, Selection::Multiple(values) if values.contains(&1));cx.notify();})))
            .separator(gpui::div())
            .group(MenuGroup::new("people").label("People").choices(MenuChoices::new("person",Selection::Single(Some(3u8))).item(MenuChoice::new("person-row",3u8,"Person"))))
            .on_open_change(move |open,_,window,cx|change(&open,window,cx))
    }
}
#[gpui::test]
fn copied_context_menu_reuses_setting_rows_keyboard_open_and_escape_restore(cx:&mut TestAppContext) {
    cx.update(|cx|{crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx);cx.set_reduce_motion(true);});
    let(view,cx)=cx.add_window_view(|_,cx|CopiedContextMenu {open:false,checked:false,origin:cx.focus_handle()});
    cx.update(|window,cx|{window.activate_window();window.simulate_a11y_activation().unwrap();view.read(cx).origin.clone().focus(window,cx);});draw(cx);
    cx.simulate_key_press("shift-f10");draw(cx);cx.update(|_,cx|assert!(view.read(cx).open));
    let snapshot=tree(cx);assert!(snapshot["nodes"].as_object().unwrap().values().any(|node|node["aria"]["role"]=="Menu"));
    activate_named(cx,"Bookmarks");draw(cx);cx.update(|_,cx|{assert!(view.read(cx).checked);assert!(view.read(cx).open);});
    cx.update(|window,cx| {
        use crate::ui::utils::presentation::{ComponentTheme,ThemeScheme};
        let scheme=if kinu_ui::ColorScheme::current(window,cx)==kinu_ui::ColorScheme::Dark {ThemeScheme::Dark} else {ThemeScheme::Light};
        let active=ComponentTheme::current(cx).extras(scheme).active();
        let quads=window.painted_quads();
        let blocks=quads.iter().filter(|q|q.background.as_solid()==Some(active)).collect::<Vec<_>>();
        assert_eq!(blocks.len(),2,"Two adjacent checkbox rows merge, while the radio after a group label has its own selected background");
        let mut heights=blocks.iter().map(|q|q.bounds.size.height.0/window.scale_factor()).collect::<Vec<_>>();heights.sort_by(f32::total_cmp);
        assert_eq!(heights,vec![36.,72.]);
    });
    cx.simulate_key_press("escape");draw(cx);cx.update(|window,cx|{assert!(!view.read(cx).open);assert!(view.read(cx).origin.is_focused(window));});
}

struct CopiedDrawer { open: bool }
impl Render for CopiedDrawer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::ParentElement;
        let actions = kinu_ui::PopupActions::new();
        let close = actions.clone();
        let change = cx.listener(|this, open: &bool, _, cx| { this.open = *open; cx.notify(); });
        crate::ui::drawer::drawer("drawer", self.open, kinu_ui::DrawerEdge::Bottom,
            kinu_ui::Button::new("origin").accessibility_label("Open drawer").child("Open drawer"),
            gpui::div().child(crate::ui::drawer::drawer_header("heading", "Preferences", "Edit preferences.", kinu_ui::DrawerEdge::Bottom, window, cx))
                .child(crate::ui::drawer::drawer_footer(window,cx).child(kinu_ui::Button::new("close").accessibility_label("Close drawer").child("Close drawer").on_click(move |_,window,cx| {close.close(window,cx).unwrap();}))),
            window,cx)
            .title("Preferences").description("Edit preferences.").actions(actions)
            .on_open_change(move |open,_,window,cx|change(&open,window,cx))
    }
}
#[gpui::test]
fn copied_drawer_retains_controlled_modal_name_close_and_reopen(cx: &mut TestAppContext) {
    cx.update(|cx| { crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx); cx.set_reduce_motion(true); });
    let(view,cx)=cx.add_window_view(|_,_|CopiedDrawer{open:false});
    cx.update(|window,_| {window.activate_window();window.simulate_a11y_activation().unwrap();});draw(cx);
    activate_named(cx,"Open drawer");draw(cx);cx.update(|_,cx|assert!(view.read(cx).open));
    assert!(tree(cx)["nodes"].as_object().unwrap().values().any(|node| node["aria"]["role"]=="Dialog" && node["aria"]["label"]=="Preferences"));
    activate_named(cx,"Close drawer");draw(cx);cx.update(|_,cx|assert!(!view.read(cx).open));
    activate_named(cx,"Open drawer");draw(cx);cx.simulate_key_press("escape");draw(cx);cx.update(|_,cx|assert!(!view.read(cx).open));
}

struct CopiedSheet { open: bool, surface: std::rc::Rc<std::cell::Cell<bool>> }
impl Render for CopiedSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::{ParentElement,Styled};
        use crate::ui::{sheet::Sheet,button::Button,utils::presentation::SurfaceLevel};
        let actions=kinu_ui::PopupActions::new();let close=actions.clone();let surface=self.surface.clone();
        let change=cx.listener(|this,open:&bool,_,cx|{this.open=*open;cx.notify();});
        Sheet::new("sheet",self.open,"Profile settings")
            .trigger(Button::new("open-sheet").label("Open sheet"))
            .description("Edit your profile.").actions(actions)
            .child(gpui::canvas(move|_,window,_|surface.set(SurfaceLevel::current(window)==SurfaceLevel::Three),|_,_,_,_|{}).size(gpui::px(1.)))
            .child(crate::ui::input::Input::new("name","Kinu").accessibility_label("Profile name"))
            .footer(Button::new("close-sheet").label("Close sheet").on_click(move|_,window,cx|close.close(window,cx).unwrap()))
            .on_open_change(move|open,_,window,cx|change(&open,window,cx))
    }
}
#[gpui::test]
fn copied_sheet_retains_native_form_ax_surface_and_controlled_dismissal(cx:&mut TestAppContext) {
    cx.update(|cx|{crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx);cx.set_reduce_motion(true);});
    let surface=std::rc::Rc::new(std::cell::Cell::new(false));
    let(view,cx)=cx.add_window_view({let surface=surface.clone();move|_,_|CopiedSheet{open:false,surface}});
    cx.update(|window,_|{window.activate_window();window.simulate_a11y_activation().unwrap();});draw(cx);
    activate_named(cx,"Open sheet");draw(cx);assert!(surface.get());
    let snapshot=tree(cx);let nodes=snapshot["nodes"].as_object().unwrap();
    assert!(nodes.values().any(|node|node["aria"]["role"]=="Dialog"&&node["aria"]["label"]=="Profile settings"&&node["aria"]["description"]=="Edit your profile."));
    assert!(nodes.values().any(|node|node["aria"]["label"]=="Profile name"));
    activate_named(cx,"Close sheet");draw(cx);cx.update(|_,cx|assert!(!view.read(cx).open));
    activate_named(cx,"Open sheet");draw(cx);cx.simulate_key_press("escape");draw(cx);cx.update(|_,cx|assert!(!view.read(cx).open));
}

struct CopiedToast { manager: gpui::Entity<kinu_ui::ToastManager>, calls: std::rc::Rc<std::cell::Cell<usize>> }
impl Render for CopiedToast {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement {
        use gpui::ParentElement;
        use crate::ui::{button::Button,toast::*};
        let manager=self.manager.clone();let calls=self.calls.clone();
        gpui::div().child(Button::new("show").label("Show notification").on_click(move|_,_,cx| {
            let calls=calls.clone();manager.update(cx,|manager,cx| {manager.add(ToastMessage::new("Saved",Some("Your changes are saved.".into()),ToastKind::Success,ToastTimeout::Persistent)
                .action(ToastAction::new("Undo saved change",ToastActionBehavior::Dismiss,move|_,_|calls.set(calls.get()+1))),cx);});
        })).child(toaster("notifications",self.manager.clone(),window,cx))
    }
}
#[gpui::test]
fn copied_toast_keeps_caller_queue_named_notification_and_independent_action(cx:&mut TestAppContext) {
    cx.update(|cx|{crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx);cx.set_reduce_motion(true);});
    let calls=std::rc::Rc::new(std::cell::Cell::new(0));
    let(view,cx)=cx.add_window_view({let calls=calls.clone();move|_,cx| {use gpui::AppContext; CopiedToast{manager:cx.new(|cx|kinu_ui::ToastManager::new(crate::ui::toast::toast_motion(cx))),calls}}});
    cx.update(|window,_|{window.activate_window();window.simulate_a11y_activation().unwrap();});draw(cx);
    activate_named(cx,"Show notification");draw(cx);
    cx.update(|_,cx|assert_eq!(view.read(cx).manager.read(cx).len(),1));
    assert!(tree(cx)["nodes"].as_object().unwrap().values().any(|node|node["aria"]["role"]=="Dialog" && node["aria"]["label"]=="Saved" && node["aria"]["description"]=="Your changes are saved."));
    activate_named(cx,"Undo saved change");draw(cx);assert_eq!(calls.get(),1);
}

struct CopiedBubble { calls: std::rc::Rc<std::cell::Cell<usize>> }
impl Render for CopiedBubble {
    fn render(&mut self,_:&mut Window,_:&mut Context<Self>)->impl IntoElement {
        use gpui::{ParentElement, Styled};
        use crate::ui::bubble::*;
        let calls=self.calls.clone();let reaction=self.calls.clone();
        BubbleGroup::new("thread").p(gpui::px(32.))
            .bubble(Bubble::new("message","A message.").align(BubbleAlign::End)
                .on_click("Open message",move|_,_,_|calls.set(calls.get()+1))
                .reactions(BubbleReactions::new("reactions").side(BubbleReactionSide::Top)
                    .button(kinu_ui::Button::new("like").accessibility_label("Like message")
                        .child("Like").on_click(move|_,_,_|reaction.set(reaction.get()+10)))))
            .bubble(Bubble::new("feedback","Saved.").variant(BubbleVariant::Muted)
                .reactions(BubbleReactions::new("feedback-reactions").accessibility_label("Reaction: thumbs up").child("👍")))
    }
}
#[gpui::test]
fn copied_bubble_preserves_native_message_action_reaction_and_accessible_feedback(cx:&mut TestAppContext) {
    cx.update(|cx|{crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx);cx.set_reduce_motion(true);});
    let calls=std::rc::Rc::new(std::cell::Cell::new(0));
    let(_,cx)=cx.add_window_view({let calls=calls.clone();move|_,_|CopiedBubble{calls}});
    cx.update(|window,_|{window.activate_window();window.simulate_a11y_activation().unwrap();});draw(cx);
    activate_named(cx,"Open message");draw(cx);assert_eq!(calls.get(),1);
    activate_named(cx,"Like message");draw(cx);assert_eq!(calls.get(),11);
    assert!(tree(cx)["nodes"].as_object().unwrap().values().any(|node|node["aria"]["label"]=="Reaction: thumbs up"));
}


struct CopiedDockPanel { focus: gpui::FocusHandle }
impl gpui::Focusable for CopiedDockPanel {
    fn focus_handle(&self, _: &gpui::App) -> gpui::FocusHandle { self.focus.clone() }
}
impl Render for CopiedDockPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui::Styled;
        gpui::div().size_full()
    }
}
struct CopiedDock { state: gpui::Entity<kinu_ui::DockState> }
impl Render for CopiedDock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::Styled;
        crate::ui::dock::dock(&self.state, window, cx).w(gpui::px(600.)).h(gpui::px(300.))
    }
}
#[gpui::test]
fn copied_dock_keeps_tab_ax_panel_identity_and_host_owned_close(cx: &mut TestAppContext) {
    use crate::ui::dock::{DockEvent,DockNode,DockNodeId,DockPanel,DockState};
    use gpui::AppContext;
    cx.update(|cx| { crate::theme::load(include_str!("theme.toml"),"src/theme.toml").unwrap().apply(cx); cx.set_reduce_motion(true); });
    let (view,cx)=cx.add_window_view(|_,cx| {
        let a=cx.new(|cx|CopiedDockPanel {focus:cx.focus_handle()});
        let b=cx.new(|cx|CopiedDockPanel {focus:cx.focus_handle()});
        let side=cx.new(|cx|CopiedDockPanel {focus:cx.focus_handle()});
        let panels=vec![DockPanel::new("a","Alpha",a,cx),DockPanel::new("b","Beta",b,cx),DockPanel::new("side","Side",side,cx).closable(false)];
        let root=DockNode::Split {id:DockNodeId(3),axis:kinu_ui::DockAxis::Horizontal,sizes:vec![75.,25.],children:vec![DockNode::tabs(DockNodeId(1),vec!["a".into(),"b".into()],Some("a".into())),DockNode::tabs(DockNodeId(2),vec!["side".into()],Some("side".into()))]};
        CopiedDock {state:cx.new(|_|DockState::new(root,panels).unwrap())}
    });
    cx.update(|window,_|window.simulate_a11y_activation().unwrap());
    let state=view.read_with(cx,|view,_|view.state.clone());
    let original=state.read_with(cx,|state,_|state.panel(&"a".into()).unwrap().entity_id());
    activate_named(cx,"Beta");
    let selected=state.read_with(cx,|state,_|state.region(DockNodeId(1)).unwrap().clone());
    assert!(matches!(selected,DockNode::Tabs {selected:Some(ref id),..} if id == &kinu_ui::DockPanelId::from("b")));
    assert_eq!(state.read_with(cx,|state,_|state.panel(&"a".into()).unwrap().entity_id()),original);
    cx.update(|window,cx|state.update(cx,|state,cx|state.set_collapsed(DockNodeId(1),true,window,cx).unwrap()));
    let hidden=tree(cx);assert!(!hidden["nodes"].as_object().unwrap().values().any(|node|node["aria"]["label"]=="Beta"));
    assert_eq!(state.read_with(cx,|state,_|state.region(DockNodeId(1)).unwrap().clone()),selected);
    cx.update(|window,cx|state.update(cx,|state,cx|state.set_collapsed(DockNodeId(1),false,window,cx).unwrap()));
    let shown=tree(cx);assert!(shown["nodes"].as_object().unwrap().values().any(|node|node["aria"]["label"]=="Beta"));
    assert_eq!(state.read_with(cx,|state,_|state.panel(&"a".into()).unwrap().entity_id()),original);
    let requests=std::rc::Rc::new(std::cell::Cell::new(0));
    let observed=requests.clone();
    let _subscription=cx.update(|_,cx|cx.subscribe(&state,move|_,event,_| {
        if matches!(event,DockEvent::CloseRequested(id) if id == &kinu_ui::DockPanelId::from("b")) {observed.set(observed.get()+1);}
    }));
    activate_named(cx,"Beta");
    activate_named(cx,"Close active panel");
    assert_eq!(requests.get(),1);
    assert_eq!(state.read_with(cx,|state,_|state.region(DockNodeId(1)).unwrap().clone()),selected,"The copied component must not approve closing on the host's behalf");
}

"##;

#[test]
fn flow_displayed_examples_and_anatomy_compile_from_cli_installed_sources() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    for item in [
        "component-button",
        "component-tabs",
        "component-radio-group",
        "component-accordion",
        "component-badge",
        "component-banner",
        "component-breadcrumb",
        "component-calendar",
        "component-date-picker",
        "component-combobox",
        "component-command",
        "component-color-picker",
        "component-dropdown",
        "component-tooltip",
        "component-card",
        "component-switch",
        "component-checkbox",
        "component-checkbox-group",
        "component-input",
        "component-slider",
        "component-textarea",
        "component-editor",
        "component-block-editor",
        "component-text-view",
        "component-code-block",
        "component-tree",
        "component-dialog",
        "component-field",
        "component-input-group",
        "component-scroll-area",
        "component-select",
        "component-sidebar",
        "component-table",
        "component-data-table",
        "component-separator",
        "component-aspect-ratio",
        "component-progress",
        "component-spinner",
        "component-skeleton",
        "component-label",
        "component-kbd",
        "component-marker",
        "component-avatar",
        "component-alert",
        "component-empty",
        "component-toggle",
        "component-toggle-group",
        "component-collapsible",
        "component-pagination",
        "component-resizable",
        "component-dock",
        "component-popover",
        "component-hover-card",
        "component-alert-dialog",
        "component-button-group",
        "component-input-otp",
        "component-item",
        "component-context-menu",
        "component-drawer",
        "component-sheet",
        "component-toast",
        "component-bubble",
        "utility-shimmer",
        "utility-scroll-fade",
    ] {
        let public = item.strip_prefix("component-")
            .or_else(|| item.strip_prefix("utility-")).unwrap();
        let public = if public == "dropdown" { "dropdown-menu" } else { public };
        let output = Command::new(env!("CARGO_BIN_EXE_cargo-kinu"))
            .args(["kinu", "add", public, "--project"])
            .arg(p.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{item} add: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let gallery = sdk().join("crates/kinu_gallery/src/components");
    let page = fs::read_to_string(gallery.join("mod.rs")).unwrap();
    let mut files = included_files(page.parse().unwrap())
        .into_iter()
        .filter(|(kind, path)| {
            kind == "include_str" && path.extension().is_some_and(|ext| ext == "rs")
        })
        .map(|(_, path)| path)
        .collect::<std::collections::BTreeSet<_>>();
    for document in ["sidebar_docs.rs", "utilities.rs"] {
        let source = fs::read_to_string(gallery.parent().unwrap().join(document)).unwrap();
        for (kind, path) in included_files(source.parse().unwrap()) {
            if kind == "include_str" && path.extension().is_some_and(|extension| extension == "rs") {
                if let Ok(relative) = path.strip_prefix("components") { files.insert(relative.to_path_buf()); }
            }
        }
    }
    assert!(files.contains(Path::new("editor.rs"))
        && files.contains(Path::new("editor_anatomy.rs"))
        && files.contains(Path::new("editor_language_services.rs")),
        "Editor displayed examples and Anatomy must participate in physical CLI copy verification");
    for utility in ["shimmer", "scroll_fade"] {
        assert!(files.contains(Path::new(&format!("{utility}.rs")))
            && files.contains(Path::new(&format!("{utility}_anatomy.rs"))),
            "Displayed utility examples and Anatomy must participate in physical CLI copy verification: {utility}");
    }
    assert!(files.contains(Path::new("sidebar.rs")) && files.contains(Path::new("sidebar_anatomy.rs")), "Sidebar displayed examples must participate in physical CLI copy verification");
    assert!(
        !files.is_empty(),
        "Flow pages must expose their compiled example sources"
    );
    let examples = p.path().join("src/examples");
    fs::create_dir(&examples).unwrap();
    let mut modules = String::new();
    let mut names = std::collections::BTreeSet::new();
    for file in &files {
        assert_ne!(
            file,
            Path::new("mod.rs"),
            "The gallery module is not a copyable example"
        );
        assert!(
            file.components()
                .all(|part| matches!(part, std::path::Component::Normal(_))),
            "Invalid displayed source path: {}",
            file.display()
        );
        let source = gallery.join(file);
        let target = examples.join(file);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(&source, &target).unwrap();
        assert_eq!(fs::read(&source).unwrap(), fs::read(&target).unwrap());
        let module = file.file_stem().unwrap().to_str().unwrap();
        syn::parse_str::<syn::Ident>(module).unwrap();
        assert!(
            names.insert(module.to_owned()),
            "Duplicate example module: {module}"
        );
        modules.push_str(&format!(
            "#[path = {:?}] pub mod {module};\n",
            file.to_str().unwrap()
        ));
        let source_text = fs::read_to_string(&source).unwrap();
        for (_, asset) in included_files(source_text.parse().unwrap()) {
            assert!(
                asset
                    .components()
                    .all(|part| matches!(part, std::path::Component::Normal(_))),
                "Invalid example asset path in {}: {}",
                file.display(),
                asset.display()
            );
            let original_asset = source.parent().unwrap().join(&asset);
            let copied_asset = target.parent().unwrap().join(&asset);
            fs::create_dir_all(copied_asset.parent().unwrap()).unwrap();
            fs::copy(&original_asset, &copied_asset).unwrap();
            assert_eq!(
                fs::read(&original_asset).unwrap(),
                fs::read(&copied_asset).unwrap()
            );
            assert!(
                !p.path().join("src/ui/flow").join(&asset).exists(),
                "Example asset leaked into installed components: {}",
                asset.display()
            );
        }
    }
    if files.contains(Path::new("code_block_syntax.rs")) {
        let manifest = p.path().join("Cargo.toml");
        let mut document = fs::read_to_string(&manifest).unwrap().parse::<toml_edit::DocumentMut>().unwrap();
        let mut features = match document["dependencies"]["kinu_ui"].get("features") {
            Some(features) => features.as_array().unwrap().clone(),
            None => toml_edit::Array::new(),
        };
        features.push("syntax-rust");
        document["dependencies"]["kinu_ui"]["features"] = toml_edit::value(features);
        fs::write(manifest, document.to_string()).unwrap();
    }
    fs::write(examples.join("mod.rs"), modules).unwrap();
    if files.contains(Path::new("sidebar_playground.rs")) {
        let manifest = p.path().join("Cargo.toml");
        let mut text = fs::read_to_string(&manifest).unwrap();
        text.push_str("\n[dependencies.rand]\nversion = \"0.9\"\ndefault-features = false\nfeatures = [\"std\", \"std_rng\", \"os_rng\"]\n");
        fs::write(manifest, text).unwrap();
    }
    let root = p.path().join("src/lib.rs");
    fs::write(
        &root,
        fs::read_to_string(&root).unwrap() + "\npub mod examples;\n",
    )
    .unwrap();
    assert!(!read(p.path(), "Cargo.toml").contains("test-support"));
    assert!(!read(p.path(), "Cargo.toml").contains("kinu_gallery"));
    let output = consumer_cargo()
        .args(["build", "--lib", "--offline", "--manifest-path"])
        .arg(p.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "CLI-installed Flow sources with {} displayed example/Anatomy files:\n{}\n{}",
        files.len(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    println!(
        "Compiled {} complete Flow example/Anatomy source files from the current page definitions",
        files.len()
    );
    use quote::ToTokens as _;
    let environment = kinu_cli::SourceEnvironment::new("neutral", "theme", "ui").unwrap();
    let copied_component_bytes = ["breadcrumb", "calendar", "checkbox_group", "progress", "toggle", "toggle_group", "collapsible", "pagination", "resizable", "popover", "hover_card", "alert_dialog", "button_group", "input_otp", "item", "context_menu", "drawer", "sheet", "toast", "bubble", "editor", "tree", "dock"].into_iter().map(|component| {
        let original = fs::read_to_string(sdk().join("registry").join(format!("{component}.rs"))).unwrap();
        let installed = fs::read_to_string(p.path().join("src/ui").join(format!("{component}.rs"))).unwrap();
        let projected = kinu_cli::project_example_source(&original, &environment).unwrap();
        assert_eq!(syn::parse_file(&projected).unwrap().to_token_stream().to_string(), syn::parse_file(&installed).unwrap().to_token_stream().to_string(), "Common-root install must preserve projected {component} Rust tokens");
        let rendered = kinu_cli::component_sources(&component.replace('_', "-"), &environment).unwrap();
        assert_eq!(rendered.len(), 1);
        assert_eq!(installed.as_bytes(), rendered[0].as_bytes(), "Installed {component} bytes must match the declared registry import transformation");
        (component, installed.into_bytes())
    }).collect::<Vec<_>>();
    let copied_utility_bytes = ["shimmer", "scroll-fade"].into_iter().map(|utility| {
        let path = PathBuf::from(format!("utils/{}.rs", utility.replace('-', "_")));
        let installed = fs::read(p.path().join("src/ui").join(&path)).unwrap();
        let emitted = kinu_cli::component_sources(utility, &environment).unwrap();
        assert_eq!(emitted.len(), 1);
        assert_eq!(installed.as_slice(), emitted[0].as_bytes(),
            "Installed utility bytes must match CLI-emitted source: {utility}");
        (path, installed)
    }).collect::<Vec<_>>();
    let verify_component_bytes = || {
        for (component, bytes) in &copied_component_bytes {
            assert_eq!(*bytes, fs::read(p.path().join("src/ui").join(format!("{component}.rs"))).unwrap(), "Runtime verification must preserve installed {component} bytes");
        }
        for (path, bytes) in &copied_utility_bytes {
            assert_eq!(*bytes, fs::read(p.path().join("src/ui").join(path)).unwrap(),
                "Runtime verification must preserve installed utility bytes: {}", path.display());
        }
    };
    verify_component_bytes();
    // The normal dependency build above finishes before test-only support is added.
    let manifest = p.path().join("Cargo.toml");
    let installed_manifest: toml_edit::DocumentMut = fs::read_to_string(&manifest).unwrap().parse().unwrap();
    let installed_gpui = installed_manifest["dependencies"]["gpui"]["path"].as_str().unwrap();
    let installed_crates = Path::new(installed_gpui).parent().unwrap();
    let support = format!(
        "\n[dev-dependencies]\ngpui = {{ path = {:?}, features = [\"test-support\"] }}\n\n[target.'cfg(target_os = \"macos\")'.dev-dependencies]\ngpui_apple = {{ path = {:?}, features = [\"font-kit\", \"test-support\"] }}\n\n[target.'cfg(target_os = \"linux\")'.dev-dependencies]\ngpui_wgpu = {{ path = {:?}, features = [\"test-support\"] }}\n",
        installed_gpui,
        installed_crates.join("gpui_apple").to_str().unwrap(),
        installed_crates.join("gpui_wgpu").to_str().unwrap(),
    );
    fs::write(&manifest, fs::read_to_string(&manifest).unwrap() + &support).unwrap();
    fs::write(&root, fs::read_to_string(&root).unwrap() + "\n#[cfg(test)] mod copied_flow_contract;\n").unwrap();
    let editor_contract = sdk().join("registry/tests/editor.rs");
    let copied_editor_contract = p.path().join("src/copied_editor_contract.rs");
    fs::copy(&editor_contract, &copied_editor_contract).unwrap();
    assert_eq!(fs::read(&editor_contract).unwrap(), fs::read(&copied_editor_contract).unwrap());
    let tree_contract = sdk().join("registry/tests/tree.rs");
    let copied_tree_contract = p.path().join("src/copied_tree_contract.rs");
    fs::copy(&tree_contract, &copied_tree_contract).unwrap();
    assert_eq!(fs::read(&tree_contract).unwrap(), fs::read(&copied_tree_contract).unwrap());
    fs::write(p.path().join("src/copied_flow_contract.rs"), format!(
        "{COPIED_FLOW_CONTRACT}\n#[path = \"copied_editor_contract.rs\"] mod editor;\n#[path = \"copied_tree_contract.rs\"] mod tree;\n",
    )).unwrap();
    let output = consumer_cargo()
        .args(["test", "--lib", "--offline", "--manifest-path"])
        .arg(&manifest)
        .args(["copied_flow_contract::", "--", "--test-threads=1"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Copied Breadcrumb, Calendar, Checkbox Group, Progress, Toggle, Toggle Group, Collapsible, Pagination, Resizable, Popover and Hover Card input/AX tests against the current local SDK:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("23 passed; 0 failed"), "All twenty-three copied component runtime contracts must execute: {}", String::from_utf8_lossy(&output.stdout));
    for file in &files {
        assert_eq!(fs::read(gallery.join(file)).unwrap(), fs::read(examples.join(file)).unwrap(), "Runtime verification must preserve copied example bytes: {}", file.display());
    }
    verify_component_bytes();
    assert_eq!(fs::read(&editor_contract).unwrap(), fs::read(&copied_editor_contract).unwrap());
    println!("Executed 23 copied component input/AX contracts against the current local SDK after the normal dependency build");

}

#[test]
fn flow_items_install_only_the_requested_module_and_shared_foundation() {
    for module in [
        "button",
        "tabs",
        "radio_group",
        "accordion",
        "badge",
        "banner",
        "breadcrumb",
        "calendar",
        "checkbox_group",
        "dropdown",
        "tooltip",
        "card",
        "switch",
        "checkbox",
        "input",
        "slider",
        "textarea",
        "dialog",
        "field",
        "input_group",
        "scroll_area",
        "select",
    ] {
        let p = project();
        kinu_cli::init(options(p.path())).unwrap();
        let item = if module == "dropdown" { "dropdown-menu".to_owned() } else { module.replace('_', "-") };
        let public_module = item.replace('-', "_");
        kinu_cli::add_with_policy(p.path(), &item, kinu_cli::ExistingSource::Preserve).unwrap();
        assert!(kinu_cli::add_with_policy(p.path(), &item, kinu_cli::ExistingSource::Preserve).unwrap().is_empty());
        assert!(kinu_cli::diff(p.path(), &item).unwrap().is_empty());
        let flow = p.path().join("src/ui");
        let utilities = flow.join("utils");
        assert!(!flow.join("flow").exists());
        let installed = fs::read_dir(&flow)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        let mut expected = [
            "utils".to_owned(),
            "mod.rs".to_owned(),
            format!("{public_module}.rs"),
        ]
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
        let mut expected_utilities = ["assets", "mod.rs", "presentation.rs", "motion.rs", "hover.rs"].into_iter().map(str::to_owned).collect::<std::collections::BTreeSet<_>>();
        if matches!(module, "radio_group" | "checkbox_group" | "select" | "dropdown") {
            expected_utilities.insert("selection.rs".to_owned());
        }
        if matches!(module, "breadcrumb" | "calendar") {
            expected.insert("tooltip.rs".to_owned());
        }
        if matches!(module, "tooltip" | "breadcrumb" | "calendar") {
            expected.insert("kbd.rs".to_owned());
        }
        if matches!(module, "input" | "textarea") {
            expected_utilities.insert("input_surface.rs".to_owned());
        }
        if matches!(module, "dialog" | "banner" | "dropdown") {
            expected.insert("button.rs".to_owned());
        }
        if matches!(module, "field" | "input_group") {
            expected.insert("checkbox.rs".to_owned());
        }
        if module == "input_group" {
            expected.insert("field.rs".to_owned());
        }
        if matches!(module, "select" | "dropdown") {
            expected.insert("scroll_area.rs".to_owned());
        }
        if matches!(module, "scroll_area" | "select" | "dropdown") {
            expected_utilities.insert("scroll_fade.rs".to_owned());
        }
        if matches!(module, "accordion" | "banner" | "breadcrumb" | "calendar" | "checkbox_group" | "card" | "dropdown" | "input" | "dialog" | "field" | "input_group" | "select") { expected.insert("icon.rs".to_owned()); expected.insert("assets".to_owned()); }
        let actual_utilities = fs::read_dir(&utilities).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(actual_utilities, expected_utilities, "{item}: shared utility closure");
        assert_eq!(
            installed, expected,
            "{item} must not install unrelated Flow components"
        );
        for source in ["presentation.rs", "motion.rs", "hover.rs"] {
            assert!(read(p.path(), &format!("src/ui/utils/{source}")).len() > 100);
        }
        for asset in ["InterVariable.ttf", "OFL.txt"] {
            assert_eq!(
                fs::read(utilities.join("assets").join(asset)).unwrap(),
                fs::read(sdk().join("registry/utils/assets").join(asset)).unwrap(),
                "{item}: {asset}"
            );
        }
        let declarations = read(p.path(), "src/ui/utils/mod.rs");
        for name in ["presentation", "motion", "hover"] {
            assert_eq!(declarations.matches(&format!("pub mod {name};")).count(), 1);
        }
        assert_eq!(
            p.path().join("src/ui/icon.rs").exists(),
            matches!(
                module,
                "accordion" | "banner" | "breadcrumb" | "calendar" | "checkbox_group" | "card" | "dropdown" | "input" | "dialog" | "field" | "input_group" | "select"
            ),
            "{item} must install only its declared icon dependency"
        );
    }
}

#[test]
fn flow_cli_installs_each_component_into_a_custom_ui_root_and_builds_it() {
    let examples = [
        ("button", "button::Button::new(\"save\").label(\"Save\")"),
        (
            "tabs",
            "tabs::Tabs::new(\"tabs\", Some(0_u8)).item(tabs::Tab::new(\"first\", 0, \"First\", gpui::div()))",
        ),
        (
            "radio_group",
            "radio_group::RadioGroup::new(\"delivery\", Some(0_u8)).item(radio_group::RadioItem::new(\"standard\", 0, \"Standard\"))",
        ),
        (
            "accordion",
            "accordion::Accordion::new(\"sections\", accordion::AccordionSelection::Single(Some(0_u8))).item(accordion::AccordionItem::new(\"first\", 0, \"First\", gpui::div()))",
        ),
        ("badge", "badge::Badge::new(\"Ready\")"),
        ("checkbox_group", "checkbox_group::checkbox_group(\"options\", vec![0_u8], cx).item(checkbox_group::checkbox_item(\"first\", 0, \"First\", cx))"),
        ("breadcrumb", "breadcrumb::Breadcrumb::new(\"trail\").step(breadcrumb::Step::current(\"page\", \"Current\"))"),
        (
            "calendar",
            "gpui::canvas(|_, _, _| (), move |_, (), window, cx| { let today = kinu_ui::CalendarDate::from_ymd_opt(2026, 11, 10).unwrap(); let _ = calendar::calendar(\"calendar\", kinu_ui::CalendarValue::Single(Some(today)), today, today, window, cx); })",
        ),
        (
            "dropdown",
            "gpui::canvas(|_, _, _| (), move |_, (), window, cx| { let _ = dropdown::dropdown_menu::<()>(\"menu\", false, design::controls::button::Button::new(\"open\").label(\"Open\"), dropdown::DropdownStyle::new(_tokens.clone()), window, cx); })",
        ),
        (
            "banner",
            "gpui::canvas(|_, _, _| (), move |_, (), window, cx| { let _ = banner::banner(\"notice\", true, banner::BannerStatus::Info, banner::BannerContrast::Low, kinu_ui::BannerPlacement::Inline, window, cx); })",
        ),
        (
            "tooltip",
            "tooltip::Tooltip::new(\"help\", false, kinu_ui::Button::new(\"help-trigger\"), \"Help\")",
        ),
        ("card", "card::Card::new(\"summary\", \"Summary\")"),
        ("switch", "switch::Switch::new(\"notifications\", false)"),
        (
            "input",
            "{ use gpui::ParentElement as _; gpui::div().child(input::Input::new(\"email\", \"\")).child(input::NumberInput::new(\"seats\", Some(1.0)).min(1.0).max(10.0).step(1.0)) }",
        ),
        (
            "slider",
            "slider::Slider::new(\"volume\", slider::SliderValue::Single(25.0), slider::SliderScale::new(0.0, 100.0, 1.0, 10.0)).compact()",
        ),
        (
            "textarea",
            "textarea::Textarea::new(\"message\", \"\").placeholder(\"Type your message here.\")",
        ),
        (
            "dialog",
            "gpui::canvas(|_, _, _| (), move |_, (), window, cx| { let _ = dialog::dialog(\"settings\", false, gpui::div(), dialog::DialogStyle::new(_tokens.clone()), window, cx); })",
        ),
        (
            "field",
            "gpui::canvas(|_, _, _| (), move |_, (), window, cx| { let _ = field::field(\"email-field\", kinu_ui::Input::new(\"email\", \"\"), field::FieldLayout::Vertical, window, cx); })",
        ),
        (
            "input_group",
            "input_group::InputGroup::new(\"profile\").field(input_group::InputField::new(\"name\", \"Name\", \"\"))",
        ),
        (
            "scroll_area",
            "gpui::canvas(|_, _, _| (), move |_, (), window, cx| { let _ = scroll_area::scroll_area(\"content\", kinu_ui::ScrollAreaViewport::new(), kinu_ui::ScrollAreaAxes::Both, window, cx); })",
        ),
        (
            "select",
            "gpui::canvas(|_, _, _| (), move |_, (), window, cx| { let _ = select::select(\"fruit\", kinu_ui::Selection::Single(None::<u8>), false, select::SelectStyle::new(_tokens.clone()), window, cx).placeholder(\"Select a fruit\").item(kinu_ui::SelectItem::new(\"apple\", 1_u8, \"Apple\")); })",
        ),
        (
            "checkbox",
            "checkbox::Checkbox::new(\"terms\", kinu_ui::CheckState::Unchecked)",
        ),
    ];
    for (module, expression) in examples {
        let p = project();
        let executable = env!("CARGO_BIN_EXE_cargo-kinu");
        let output = Command::new(executable)
            .args(["kinu", "init", "--project"])
            .arg(p.path())
            .arg("--kinu-path")
            .arg(sdk())
            .args(["--ui", "src/design/controls"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{module} init: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let item = if module == "dropdown" { "dropdown-menu".to_owned() } else { module.replace('_', "-") };
        let public_module = item.replace('-', "_");
        let output = Command::new(executable)
            .args(["kinu", "add", &item, "--project"])
            .arg(p.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{item} add: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let source = read(p.path(), &format!("src/design/controls/{public_module}.rs"));
        assert!(
            !source.contains("crate::ui::"),
            "{item} retains the default UI path"
        );
        assert!(!read(p.path(), "Cargo.toml").contains("test-support"));
        assert!(!p.path().join("src/ui").exists());
        let root = p.path().join("src/lib.rs");
        let import = format!("use design::controls::{public_module} as {module};");
        let usage = format!(
            "\npub fn flow_preview(cx: &mut gpui::App) -> impl gpui::IntoElement {{ let _tokens = design::controls::utils::presentation::ComponentTheme::current(cx); {import} {expression} }}\npub fn install_flow_fonts(cx: &mut gpui::App) {{ design::controls::utils::presentation::install_fonts(cx).expect(\"Installed Flow font must load\"); }}\n"
        );
        fs::write(&root, fs::read_to_string(&root).unwrap() + &usage).unwrap();
        let output = consumer_cargo()
            .args(["build", "--lib", "--offline", "--manifest-path"])
            .arg(p.path().join("Cargo.toml"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{item} generated consumer:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn init_and_add_are_idempotent_and_preserve_the_customized_theme() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    assert!(read(p.path(), "Cargo.toml").starts_with("# Keep manifest comments."));
    assert_eq!(
        read(p.path(), "src/lib.rs").matches("pub mod ui;").count(),
        1
    );
    assert_eq!(read(p.path(), "src/ui/mod.rs").matches("pub mod button;").count(), 1);
    assert!(read(p.path(), "src/ui/mod.rs").contains("pub mod utils;"));
    assert!(
        !p.path().join("src/ui/icon.rs").exists(),
        "Adding Button alone must not install icons"
    );
    let theme = read(p.path(), "src/theme.rs") + "\n// Application customization.\n";
    fs::write(p.path().join("src/theme.rs"), &theme).unwrap();
    assert!(kinu_cli::init(options(p.path())).unwrap().is_empty());
    assert!(kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap().is_empty());
    assert_eq!(read(p.path(), "src/theme.rs"), theme);
    assert!(kinu_cli::diff(p.path(), "button").unwrap().is_empty());
}
#[test]
fn custom_paths_rewrite_theme_imports_and_wire_nested_modules() {
    let p = project();
    let mut setup = options(p.path());
    setup.theme = "src/styles/palette.rs".into();
    setup.ui = "src/widgets/controls".into();
    kinu_cli::init(setup).unwrap();
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    assert!(read(p.path(), "src/lib.rs").contains("pub mod styles;\n"));
    assert_eq!(read(p.path(), "src/styles/mod.rs"), "pub mod palette;\n");
    assert_eq!(read(p.path(), "src/widgets/mod.rs"), "pub mod controls;\n");
    assert_eq!(
        read(p.path(), "src/widgets/controls/mod.rs").matches("pub mod button;").count(),
        1
    );
    assert!(
        read(p.path(), "src/widgets/controls/button.rs")
            .contains("use crate::styles::palette::Theme;")
    );
    for (item, module) in [
        ("radio-group", "radio_group"),
        ("toggle-group", "toggle_group"),
        ("input-otp", "input_otp"),
        ("tooltip", "tooltip"),
        ("popover", "popover"),
        ("dialog", "dialog"),
        ("alert-dialog", "alert_dialog"),
        ("hover-card", "hover_card"),
    ] {
        kinu_cli::add_with_policy(p.path(), item, kinu_cli::ExistingSource::Preserve).unwrap();
        assert!(
            read(p.path(), "src/widgets/controls/mod.rs").contains(&format!("pub mod {module};"))
        );
        assert!(
            p.path()
                .join(format!("src/widgets/controls/{module}.rs"))
                .exists()
        );
        assert!(kinu_cli::add_with_policy(p.path(), item, kinu_cli::ExistingSource::Preserve).unwrap().is_empty());
    }
    assert!(
        read(p.path(), "src/widgets/controls/toggle_group.rs")
            .contains("crate::widgets::controls::toggle")
    );
    assert!(
        read(p.path(), "src/widgets/controls/dialog.rs")
            .contains("crate::widgets::controls::button")
    );
    assert!(
        read(p.path(), "src/widgets/controls/alert_dialog.rs")
            .contains("crate::widgets::controls::dialog")
    );
}
#[test]
fn changed_component_is_reported_and_never_overwritten() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    let path = p.path().join("src/ui/button.rs");
    let local = read(p.path(), "src/ui/button.rs") + "\n// Local button behavior.\n";
    fs::write(&path, &local).unwrap();
    let error = kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap_err().to_string();
    assert!(error.contains("local changes"));
    assert_eq!(fs::read_to_string(&path).unwrap(), local);
    let diff = kinu_cli::diff(p.path(), "button").unwrap();
    assert!(diff.contains("--- installed/src/ui/button.rs"));
    assert!(diff.contains("-// Local button behavior."));
}
#[test]
fn invalid_paths_inline_modules_and_foreign_gpui_fail_before_writing() {
    let p = project();
    let original = read(p.path(), "Cargo.toml");
    let mut setup = options(p.path());
    setup.theme = "../theme.rs".into();
    assert!(kinu_cli::init(setup).is_err());
    assert_eq!(read(p.path(), "Cargo.toml"), original);
    assert!(!p.path().join("kinu.toml").exists());
    fs::write(p.path().join("src/lib.rs"), "mod ui {}\n").unwrap();
    kinu_cli::init(options(p.path())).unwrap();
    let root = read(p.path(), "src/lib.rs");
    assert!(
        kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve)
            .unwrap_err()
            .to_string()
            .contains("inline")
    );
    assert_eq!(read(p.path(), "src/lib.rs"), root);
    assert!(!p.path().join("src/ui/button.rs").exists());
    let other = project();
    fs::write(
        other.path().join("Cargo.toml"),
        original + "\n[dependencies]\ngpui = \"0.2\"\n",
    )
    .unwrap();
    assert!(
        kinu_cli::init(options(other.path()))
            .unwrap_err()
            .to_string()
            .contains("not the selected Kinu source")
    );
    assert!(!other.path().join("kinu.toml").exists());
}
#[test]
fn existing_flat_parent_module_and_unknown_registry_item_are_handled_explicitly() {
    let p = project();
    fs::write(p.path().join("src/lib.rs"), "pub mod ui;\n").unwrap();
    fs::write(p.path().join("src/ui.rs"), "// Existing UI module.\n").unwrap();
    kinu_cli::init(options(p.path())).unwrap();
    assert!(
        kinu_cli::add_with_policy(p.path(), "missing", kinu_cli::ExistingSource::Preserve)
            .unwrap_err()
            .to_string()
            .contains("Unknown component or utility missing")
    );
    assert_eq!(read(p.path(), "src/ui.rs"), "// Existing UI module.\n");
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    let module = read(p.path(), "src/ui.rs");
    assert!(module.starts_with("// Existing UI module.\n"));
    assert_eq!(module.matches("pub mod button;").count(), 1);
    assert_eq!(module.matches("pub mod utils;").count(), 1);
    assert!(!p.path().join("src/ui/mod.rs").exists());
}
#[test]
fn cargo_subcommand_installs_both_paths_and_builds_a_native_application() {
    for custom in [false, true] {
        let p = project();
        let executable = env!("CARGO_BIN_EXE_cargo-kinu");
        let mut init = Command::new(executable);
        init.arg("kinu")
            .arg("init")
            .arg("--project")
            .arg(p.path())
            .arg("--kinu-path")
            .arg(sdk());
        if custom {
            init.args([
                "--ui",
                "src/design/controls",
                "--theme",
                "src/design/palette.rs",
            ]);
        }
        let output = init.output().unwrap();
        assert!(
            output.status.success(),
            "init: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let output = Command::new(executable)
            .args(["kinu", "add", "button", "--project"])
            .arg(p.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "add: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let config: Config = toml::from_str(&read(p.path(), "kinu.toml")).unwrap();
        let usage = if custom {
            "pub fn button() -> impl gpui::IntoElement { use gpui::prelude::*; design::controls::button::Button::new(\"example\").child(\"Save\") }\n"
        } else {
            "pub fn button() -> impl gpui::IntoElement { use gpui::prelude::*; ui::button::Button::new(\"example\").child(\"Save\") }\n"
        };
        let root = p.path().join(config.root);
        fs::write(&root, fs::read_to_string(&root).unwrap() + usage).unwrap();
        let theme_module = if custom { "design::palette" } else { "theme" };
        let app_source = format!(
            r#"
use gpui::{{App, Context, IntoElement, Render, Window, WindowOptions, prelude::*}};
use kinu_installed_button_test as application;
struct Consumer;
impl Render for Consumer {{
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {{
        gpui::div().size_full().flex().items_center().justify_center().child(application::button())
    }}
}}
fn main() {{ gpui_platform::application().run(|cx: &mut App| {{
    application::{theme_module}::install(cx).expect("Installed theme and fonts must load");
    cx.open_window(WindowOptions::default(), |_,cx| cx.new(|_| Consumer)).expect("Installed native application must open");
    cx.activate(true);
}}); }}
"#
        );
        fs::write(p.path().join("src/main.rs"), app_source).unwrap();
        let output = consumer_cargo()
            .args(["build", "--offline", "--manifest-path"])
            .arg(p.path().join("Cargo.toml"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "generated consumer (custom={custom}):\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn single_design_embeds_editable_palettes_and_portable_sdk_paths() {
    for color in [kinu_cli::BaseColor::Neutral, kinu_cli::BaseColor::Stone, kinu_cli::BaseColor::Zinc,
        kinu_cli::BaseColor::Mauve, kinu_cli::BaseColor::Olive, kinu_cli::BaseColor::Mist, kinu_cli::BaseColor::Taupe] {
        let p = project();
        let mut setup = options(p.path());
        setup.base_color = color;
        kinu_cli::init(setup).unwrap();
        kinu_cli::add_with_policy(p.path(), "button-group", kinu_cli::ExistingSource::Preserve).unwrap();
        kinu_cli::add_with_policy(p.path(), "spinner", kinu_cli::ExistingSource::Preserve).unwrap();
        let button = read(p.path(), "src/ui/button.rs");
        let theme = read(p.path(), "src/theme.rs");
        let theme_data = read(p.path(), "src/theme.toml");
        assert!(!button.contains("include!"));
        assert!(!theme.contains("generated/"));
        assert!(theme_data.contains("font-sans = \"Inter\""));
        let expected = fs::read(sdk().join("registry/assets/fonts/inter/static/Inter-500.ttf")).unwrap();
        assert_eq!(
            fs::read(p.path().join("src/fonts/Sans-500.ttf")).unwrap(),
            expected
        );
        let manifest = read(p.path(), "Cargo.toml");
        let configuration = read(p.path(), "kinu.toml");
        assert!(manifest.contains("gpui_platform"));
        let manifest: toml::Value = toml::from_str(&manifest).unwrap();
        for name in ["gpui", "kinu_ui", "gpui_platform"] {
            assert!(
                !Path::new(manifest["dependencies"][name]["path"].as_str().unwrap())
                    .is_absolute()
            );
        }
        let config: Config = toml::from_str(&configuration).unwrap();
        let kinu_cli::SdkSource::Local { path } = config.sdk else {
            panic!("Expected local SDK");
        };
        assert!(!path.is_absolute());
        assert!(kinu_cli::diff(p.path(), "button-group").unwrap().is_empty());
        assert!(kinu_cli::diff(p.path(), "spinner").unwrap().is_empty());
        for path in [
            "src/ui/button.rs",
            "src/ui/button_group.rs",
            "src/ui/spinner.rs",
            "src/ui/icon.rs",
            "src/theme.rs",
        ] {
            syn::parse_file(&read(p.path(), path)).unwrap();
        }
    }
}
#[test]
fn installed_cli_requires_an_explicit_sdk_outside_the_checkout() {
    let p = project();
    let executable = p.path().join("cargo-kinu");
    fs::copy(env!("CARGO_BIN_EXE_cargo-kinu"), &executable).unwrap();
    let output = Command::new(&executable)
        .arg("init")
        .current_dir(p.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Select the Kinu SDK explicitly"));
    assert!(!p.path().join("kinu.toml").exists());
}

#[test]
fn icon_asset_inventory_matches_the_declared_registry_and_hashes() {
    use serde::Deserialize;
    use sha2::{Digest, Sha256};
    use std::collections::BTreeSet;
    #[derive(Deserialize)]
    struct Asset {
        file: String,
        sha256: String,
    }
    #[derive(Deserialize)]
    struct Manifest {
        files: Vec<Asset>,
        additional_files: Vec<Asset>,
    }
    let root = sdk().join("registry");
    let icons = root.join("assets/icons");
    let manifest: Manifest =
        serde_json::from_str(&fs::read_to_string(icons.join("manifest.json")).unwrap()).unwrap();
    let files = manifest
        .files
        .into_iter()
        .chain(manifest.additional_files)
        .collect::<Vec<_>>();
    let recorded = files
        .iter()
        .map(|f| f.file.clone())
        .collect::<BTreeSet<_>>();
    let actual = fs::read_dir(&icons)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name != "manifest.json")
        .collect::<BTreeSet<_>>();
    assert_eq!(
        recorded, actual,
        "Icon manifest must contain exactly the existing deployable assets"
    );
    let registry = fs::read_to_string(root.join("registry.toml")).unwrap();
    assert_eq!(
        files.len(),
        recorded.len(),
        "Icon assets must not be declared twice"
    );
    for asset in files {
        assert!(
            registry.contains(&format!("\"assets/icons/{}\"", asset.file)),
            "Undeclared icon asset: {}",
            asset.file
        );
        let bytes = fs::read(icons.join(&asset.file)).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(bytes)),
            asset.sha256,
            "Icon asset hash: {}",
            asset.file
        );
    }
}

#[test]
fn installed_named_icons_compile_without_a_theme_module() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    kinu_cli::add_with_policy(p.path(), "icon", kinu_cli::ExistingSource::Preserve).unwrap();
    let source = read(p.path(), "src/ui/icon.rs");
    assert!(!source.contains("crate::theme"));
    assert!(source.contains("use kinu_ui::IconSize;"));
    fs::write(
        p.path().join("src/lib.rs"),
        "pub mod ui;\npub fn named_icon() -> ui::icon::Icon { ui::icon::Icon::new(ui::icon::IconName::FolderCode) }\npub fn mail_icon() -> ui::icon::Icon { ui::icon::Icon::new(ui::icon::IconName::Mail) }\n",
    )
    .unwrap();
    for path in fs::read_dir(sdk().join("registry/assets/icons")).unwrap() {
        let path = path.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "svg") {
            assert_eq!(
                fs::read(&path).unwrap(),
                fs::read(
                    p.path()
                        .join("src/ui/assets/icons")
                        .join(path.file_name().unwrap())
                )
                .unwrap(),
                "Installed icon must preserve {}",
                path.display()
            );
        }
    }
    let output = consumer_cargo()
        .args(["check", "--offline", "--manifest-path"])
        .arg(p.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn edited_theme_toml_is_preserved_and_missing_requirements_fail_before_writes() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let original = read(p.path(), "src/theme.toml");
    let edited = original.replace("oklch(0.205 0 0)", "#123456") + "\n# App customization\n";
    fs::write(p.path().join("src/theme.toml"), &edited).unwrap();
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    assert_eq!(read(p.path(), "src/theme.toml"), edited);
    let diff = kinu_cli::diff(p.path(), "theme").unwrap();
    assert!(
        diff.contains("installed/src/theme.toml") && diff.contains("#123456"),
        "{diff}"
    );
    let missing = edited
        .lines()
        .filter(|line| !line.starts_with("foreground ="))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(p.path().join("src/theme.toml"), &missing).unwrap();
    let root = read(p.path(), "src/lib.rs");
    let error = kinu_cli::add_with_policy(p.path(), "bubble", kinu_cli::ExistingSource::Preserve)
        .unwrap_err()
        .to_string();
    for expected in ["theme.toml", "table=light", "table=dark", "foreground"] {
        assert!(error.contains(expected), "{error}");
    }
    assert_eq!(read(p.path(), "src/theme.toml"), missing);
    assert_eq!(read(p.path(), "src/lib.rs"), root);
    assert!(!p.path().join("src/ui/bubble.rs").exists());
}
#[test]
fn source_owned_custom_token_works_after_cli_add_in_an_independent_crate() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let theme_data = read(p.path(), "src/theme.toml")
        .replace("[light]", "[light]\napplication-success = \"#008844\"")
        .replace("[dark]", "[dark]\napplication-success = \"#44dd88\"");
    fs::write(p.path().join("src/theme.toml"), &theme_data).unwrap();
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    assert_eq!(read(p.path(), "src/theme.toml"), theme_data);
    let original_root = read(p.path(), "src/lib.rs");
    let rejected_test = "\n#[test] fn unknown_token_requires_a_typed_field() { let error=theme::load(include_str!(\"theme.toml\"),\"src/theme.toml\").unwrap_err().to_string(); assert!(error.contains(\"application-success\") && error.contains(\"theme.rs\"), \"{error}\"); }\n";
    fs::write(
        p.path().join("src/lib.rs"),
        original_root.clone() + rejected_test,
    )
    .unwrap();
    let output = consumer_cargo()
        .args(["test", "--offline", "--lib", "--manifest-path"])
        .arg(p.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Undeclared-token consumer: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let theme = read(p.path(), "src/theme.rs").replacen(
        "pub struct Theme {",
        "pub struct Theme {\n    pub application_success: ThemeColor,",
        1,
    );
    fs::write(p.path().join("src/theme.rs"), &theme).unwrap();
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    assert_eq!(read(p.path(), "src/theme.rs"), theme);
    let accepted_test = "\n#[test] fn typed_custom_token_loads() { let palette=theme::load(include_str!(\"theme.toml\"),\"src/theme.toml\").unwrap(); let light=gpui::Rgba::from(palette.light.application_success); let expected=gpui::rgb(0x008844); for (actual,expected) in [(light.r,expected.r),(light.g,expected.g),(light.b,expected.b)] { assert!((actual-expected).abs()<0.00001); } let dark=gpui::Rgba::from(palette.dark.application_success); assert!((dark.g-gpui::rgb(0x44dd88).g).abs()<0.00001); }\n";
    fs::write(p.path().join("src/lib.rs"), original_root + accepted_test).unwrap();
    let output = consumer_cargo()
        .args(["test", "--offline", "--lib", "--manifest-path"])
        .arg(p.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Custom-token consumer: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn separator_installs_editable_source_with_custom_theme_path_and_builds() {
    let project = project();
    let mut setup = options(project.path());
    setup.theme = "src/styles/palette.rs".into();
    setup.ui = "src/widgets/controls".into();
    kinu_cli::init(setup).unwrap();
    kinu_cli::add(project.path(), "separator").unwrap();
    let source = read(project.path(), "src/widgets/controls/separator.rs");
    assert!(source.contains("use crate::styles::palette::Theme;"));
    assert_eq!(
        read(project.path(), "src/widgets/controls/mod.rs"),
        "pub mod separator;\n"
    );
    assert!(
        kinu_cli::add(project.path(), "separator")
            .unwrap()
            .is_empty()
    );
    let layout = r#"
pub fn layout() -> impl gpui::IntoElement {
    use gpui::prelude::*;
    gpui::div().h(gpui::px(20.)).child(
        widgets::controls::separator::Separator::new("divider")
            .orientation(gpui::Orientation::Vertical)
            .kind(kinu_ui::SeparatorKind::Decorative)
            .bg(gpui::rgb(0x123456)),
    )
}
"#;
    let original = read(project.path(), "src/lib.rs");
    fs::write(project.path().join("src/lib.rs"), original + layout).unwrap();
    let output = consumer_cargo()
        .args(["build", "--offline", "--manifest-path"])
        .arg(project.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Installed Separator: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let edited = source + "\n// Application-owned separator.\n";
    fs::write(
        project.path().join("src/widgets/controls/separator.rs"),
        &edited,
    )
    .unwrap();
    let error = kinu_cli::add(project.path(), "separator")
        .unwrap_err()
        .to_string();
    assert!(error.contains("local changes"), "{error}");
    assert_eq!(
        read(project.path(), "src/widgets/controls/separator.rs"),
        edited
    );
}

#[test]
fn cli_routes_application_commands_to_a_shared_ui_crate() {
    let workspace = tempfile::tempdir().unwrap();
    fs::write(
        workspace.path().join("Cargo.toml"),
        "[workspace]\nmembers=['apps/desktop']\nresolver='2'\n",
    )
    .unwrap();
    let app = workspace.path().join("apps/desktop");
    fs::create_dir_all(app.join("src")).unwrap();
    fs::write(
        app.join("Cargo.toml"),
        "[package]\nname='desktop'\nversion='0.1.0'\nedition='2024'\n",
    )
    .unwrap();
    fs::write(app.join("src/main.rs"), "fn main() {}\n").unwrap();
    let executable = env!("CARGO_BIN_EXE_cargo-kinu");
    for arguments in [
        vec!["init", "--shared-ui", "crates/ui", "--sdk-version", "0.1.1"],
        vec!["add", "button"],
        vec!["diff", "button"],
    ] {
        let output = Command::new(executable)
            .arg("kinu")
            .args(arguments)
            .arg("--project")
            .arg(&app)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let shared = workspace.path().join("crates/ui");
    assert!(shared.join("src/ui/button.rs").is_file());
    assert!(!app.join("src/ui").exists());
    let sdk = Config::read(&shared).unwrap().sdk;
    assert_eq!(
        sdk,
        kinu_cli::SdkSource::Registry {
            version: "0.1.1".into()
        }
    );
    assert!(!read(&app, "Cargo.toml").contains("serde"));
    assert!(!read(&app, "Cargo.toml").contains("toml ="));
}





#[test]
fn copied_input_has_no_global_style_registry_or_gallery_dependency() {
    for name in [
        "neutral", "stone", "zinc", "mauve", "olive", "mist", "taupe",
    ] {
        let environment = kinu_cli::SourceEnvironment::new(name, "theme", "ui").unwrap();
        let sources = kinu_cli::component_sources("input", &environment).unwrap();
        assert_eq!(sources.len(), 1);
        for removed in [
            "InputStyle",
            "InputChrome",
            "InputBorder",
            "default_style",
            "component_catalog",
            "try_global",
            "set_global",
        ] {
            assert!(!sources[0].contains(removed), "{name}: {removed}");
        }
        assert!(sources[0].contains("impl RenderOnce for Input"));
    }
}

#[test]
fn styled_selection_controls_have_editable_sources_for_every_palette() {
    for name in [
        "neutral", "stone", "zinc", "mauve", "olive", "mist", "taupe",
    ] {
        let environment = kinu_cli::SourceEnvironment::new(name, "theme", "ui").unwrap();
        for component in ["checkbox", "switch", "toggle"] {
            let source = kinu_cli::component_sources(component, &environment).unwrap();
            assert_eq!(source.len(), 1);
            assert!(source[0].contains("impl RenderOnce"));
            for forbidden in [
                "component_catalog",
                "try_global",
                "set_global",
                "metrics[",
                "fn index(",
            ] {
                assert!(
                    !source[0].contains(forbidden),
                    "{name}/{component}: {forbidden}"
                );
            }
        }
    }
}



#[test]
fn cli_button_source_requires_explicit_replacement_and_protects_dependencies() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    kinu_cli::add(p.path(), "button").unwrap();
    let run = |replacement: &[&str]| Command::new(env!("CARGO_BIN_EXE_cargo-kinu"))
        .args(["kinu", "add", "button", "--project"]).arg(p.path()).args(replacement).output().unwrap();
    assert!(run(&[]).status.success());
    let path=p.path().join("src/ui/button.rs");
    let original=fs::read(&path).unwrap();
    let modified=String::from_utf8(original.clone()).unwrap()+"\n// Application-owned button.\n";
    fs::write(&path,&modified).unwrap();
    let refused=run(&[]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--overwrite"));
    assert_eq!(fs::read_to_string(&path).unwrap(),modified);
    assert!(run(&["--overwrite"]).status.success());
    assert_eq!(fs::read(&path).unwrap(),original);
    assert!(kinu_cli::diff(p.path(),"button").unwrap().is_empty());
    let motion_path=p.path().join("src/ui/utils/motion.rs");
    let edited=fs::read_to_string(&motion_path).unwrap()+"\n// Application-owned motion.\n";
    fs::write(&motion_path,&edited).unwrap();
    assert!(!run(&["--overwrite"]).status.success());
    assert_eq!(fs::read(&path).unwrap(),original);
    assert_eq!(fs::read_to_string(&motion_path).unwrap(),edited);
    assert!(!p.path().join("src/ui/flow").exists());
    assert!(!p.path().join("src/ui/components").exists());
}

#[test]
fn common_button_distribution_routes_to_shared_custom_ui_and_preserves_theme() {
    let workspace = tempfile::tempdir().unwrap();
    fs::write(
        workspace.path().join("Cargo.toml"),
        "[workspace]\nmembers=['apps/desktop']\nresolver='2'\n",
    )
    .unwrap();
    let app = workspace.path().join("apps/desktop");
    fs::create_dir_all(app.join("src")).unwrap();
    fs::write(
        app.join("Cargo.toml"),
        "[package]\nname='desktop'\nversion='0.0.0'\nedition='2024'\n",
    )
    .unwrap();
    fs::write(app.join("src/main.rs"), "fn main() {}\n").unwrap();
    let mut init = options(&app);
    init.ui = "src/design/controls".into();
    kinu_cli::init_shared(init, Path::new("crates/ui"), "ui").unwrap();
    let shared = workspace.path().join("crates/ui");
    let theme = read(&shared, "src/theme.toml") + "\n# Application-owned palette.\n";
    fs::write(shared.join("src/theme.toml"), &theme).unwrap();
    kinu_cli::add_with_policy(&app, "button", kinu_cli::ExistingSource::Preserve)
    .unwrap();
    let button = read(&shared, "src/design/controls/button.rs");
    let compact = button.split_whitespace().collect::<String>();
    assert!(compact.contains("crate::design::controls::utils::"));
    assert!(!compact.contains("crate::ui::"));
    assert!(!shared.join("src/design/controls/flow/button.rs").exists());
    assert!(!app.join("src/design").exists());
    assert!(
        kinu_cli::diff(&app, "button")
            .unwrap()
            .is_empty()
    );
    let root = shared.join("src/lib.rs");
    fs::write(&root, read(&shared, "src/lib.rs") + "\npub fn sample() -> impl gpui::IntoElement { button::Button::new(\"save\").label(\"Save\") }\n").unwrap();
    let build = || {
        let output = consumer_cargo()
            .args(["build", "--workspace", "--offline", "--manifest-path"])
            .arg(workspace.path().join("Cargo.toml"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    build();
    kinu_cli::add_with_policy(&app, "button", kinu_cli::ExistingSource::Overwrite)
    .unwrap();
    assert_eq!(theme, read(&shared, "src/theme.toml"));
    assert!(kinu_cli::diff(&app, "button").unwrap().is_empty());
    build();
    let button_path=shared.join("src/design/controls/button.rs");
    let edited=fs::read_to_string(&button_path).unwrap()+"\n// Consumer customization.\n";
    fs::write(&button_path,edited).unwrap();
    let before = fs::read(&button_path).unwrap();
    let error = kinu_cli::add_with_policy(&app, "dialog", kinu_cli::ExistingSource::Overwrite)
    .unwrap_err()
    .to_string();
    assert!(error.contains("local changes"), "{error}");
    assert_eq!(
        before,
        fs::read(shared.join("src/design/controls/button.rs")).unwrap()
    );
}

#[test]
fn all_registered_flow_components_share_public_modules_and_build_from_physical_copies() {
    let project = project();
    let mut init = options(project.path());
    init.ui = "src/design/controls".into();
    kinu_cli::init(init).unwrap();
    for name in [
        "button",
        "tabs",
        "radio-group",
        "accordion",
        "badge",
        "tooltip",
        "card",
        "switch",
        "checkbox",
        "input",
        "slider",
        "textarea",
        "editor",
        "dialog",
        "scroll-area",
        "field",
        "input-group",
        "select",
        "banner",
        "dropdown-menu",
        "calendar",
        "breadcrumb",
        "checkbox-group",
    ] {
        kinu_cli::add_with_policy(project.path(), name, kinu_cli::ExistingSource::Preserve)
        .unwrap();
        let module = name.replace('-', "_");
        assert!(
            project
                .path()
                .join(format!("src/design/controls/{module}.rs"))
                .is_file(),
            "Missing public {module}"
        );
        assert!(
            !project
                .path()
                .join(format!("src/design/controls/flow/{module}.rs"))
                .exists(),
            "Nested public component {module}"
        );
        let environment =
            kinu_cli::SourceEnvironment::new("neutral", "theme", "design::controls")
                .unwrap();
        let sources =
            kinu_cli::component_sources(name, &environment)
                .unwrap();
        assert_eq!(
            sources,
            [read(
                project.path(),
                &format!("src/design/controls/{module}.rs")
            )]
        );
        assert!(
            kinu_cli::diff(project.path(), name)
                .unwrap()
                .is_empty()
        );
    }
    for helper in ["presentation", "motion", "hover", "selection", "input_surface"] {
        assert!(
            project
                .path()
                .join(format!("src/design/controls/utils/{helper}.rs"))
                .is_file()
        );
    }
    let output = consumer_cargo()
        .args(["build", "--lib", "--offline", "--manifest-path"])
        .arg(project.path().join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "All common-path Flow copies: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let before = fs::read(project.path().join("src/design/controls/button.rs")).unwrap();
    assert!(
        kinu_cli::add_with_policy(project.path(), "button", kinu_cli::ExistingSource::Preserve)
        .unwrap().is_empty()
    );
    assert_eq!(
        before,
        fs::read(project.path().join("src/design/controls/button.rs")).unwrap()
    );
}

#[test]
fn flow_add_upgrades_owned_theme_schema_and_merges_only_missing_settings() {
    use quote::ToTokens;
    use syn::visit_mut::VisitMut;
    struct LegacySchema;
    impl VisitMut for LegacySchema {
        fn visit_fields_named_mut(&mut self, fields: &mut syn::FieldsNamed) {
            fields.named = fields.named.iter().filter(|f| !f.ident.as_ref().is_some_and(|n| n == "flow" || n == "motion" || n == "brand")).cloned().collect();
            syn::visit_mut::visit_fields_named_mut(self, fields);
        }
        fn visit_expr_struct_mut(&mut self, expr: &mut syn::ExprStruct) {
            if expr.path.is_ident("ThemePalette") || expr.path.is_ident("Self") {
                expr.fields = expr.fields.iter().filter(|f| !matches!(&f.member, syn::Member::Named(n) if n == "flow" || n == "motion" || n == "brand")).cloned().collect();
            }
            syn::visit_mut::visit_expr_struct_mut(self, expr);
        }
    }
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    let reader_path = p.path().join("src/ui/utils/presentation.rs");
    let reader = fs::read_to_string(&reader_path).unwrap();
    assert!(reader.contains("pub light_theme: Theme"));
    fs::write(&reader_path, reader.clone() + "\n// Application-owned color reader comment.\n").unwrap();
    let mut schema = syn::parse_file(&read(p.path(), "src/theme.rs")).unwrap();
    schema.items.retain(|item| {
        let name = match item {
            syn::Item::Struct(s) => s.ident.to_string(),
            syn::Item::Enum(e) => e.ident.to_string(),
            syn::Item::Impl(i) => i.self_ty.to_token_stream().to_string(),
            syn::Item::Fn(f) => f.sig.ident.to_string(),
            _ => return true,
        };
        !(name.starts_with("Flow") || name.starts_with("Motion") || ["ThemeShadowSettings", "ShadowRecipeCache", "AnimationProfiles", "AnimationSettings", "EasingSettings"].contains(&name.as_str())
            || ["deserialize_finite_number", "deserialize_nonnegative_number", "deserialize_positive_number", "deserialize_positive_millis", "deserialize_bounce", "deserialize_unit_number", "validate_component_settings"].contains(&name.as_str()))
    });
    LegacySchema.visit_file_mut(&mut schema);
    for item in &mut schema.items {
        if let syn::Item::Struct(s) = item {
            if s.ident == "Theme" {
                let syn::Fields::Named(fields) = &mut s.fields else { panic!("Named theme fields"); };
                let migrated = ["checker_a", "checker_b", "overlay", "tint", "tint_hover", "active", "destructive_light", "destructive_fill", "destructive_foreground", "radio_border", "selected", "hover", "thumb", "info", "success", "warning", "surfaces", "shadows", "hover_opacity", "active_opacity", "tint_opacity", "tint_hover_opacity"];
                fields.named = fields.named.iter().filter(|field| !field.ident.as_ref().is_some_and(|name| migrated.contains(&name.to_string().as_str()))).cloned().collect();
                fields.named.push(syn::parse_quote!(pub success: ThemeColor));
            }
        }
    }
    for item in &mut schema.items {
        if let syn::Item::Impl(block) = item {
            if block.self_ty.to_token_stream().to_string() == "Theme" {
                block.items.retain(|item| !matches!(item, syn::ImplItem::Fn(method) if ["hover", "active", "tint", "tint_hover"].contains(&method.sig.ident.to_string().as_str())));
            }
        }
    }
    let legacy = format!("{}\n// Application-owned extension.\npub fn application_marker() -> u8 {{ 7 }}\n", schema.into_token_stream());
    fs::write(p.path().join("src/theme.rs"), legacy).unwrap();
    let mut data = read(p.path(), "src/theme.toml").parse::<toml_edit::DocumentMut>().unwrap();
    data.remove("components");
    data.remove("motion");
    data["light"].as_table_like_mut().unwrap().remove("brand");
    data["dark"].as_table_like_mut().unwrap().remove("brand");
    data["light"]["success"] = toml_edit::value("#008844");
    data["dark"]["success"] = toml_edit::value("#44dd88");
    data["font-sans"] = toml_edit::value("Application Sans");
    let original: toml::Table = toml::from_str(&data.to_string()).unwrap();
    let original_light = original["light"].clone();
    let original_dark = original["dark"].clone();
    data["flow"] = toml_edit::Item::Table(toml_edit::Table::new());
    data["flow"]["shape"] = toml_edit::value("sharp");
    data["flow"]["light"] = toml_edit::Item::Table(toml_edit::Table::new());
    data["flow"]["dark"] = toml_edit::Item::Table(toml_edit::Table::new());
    for scheme in ["light", "dark"] {
        for state in ["hover", "active", "tint", "tint-hover"] {
            let key = format!("{state}-opacity");
            let opacity = data[scheme].as_table_like_mut().unwrap().remove(&key).unwrap().as_float().unwrap();
            let channel = if scheme == "light" { 0 } else { 255 };
            data[scheme][state] = toml_edit::value(format!("rgb({channel} {channel} {channel} / {opacity})"));
        }
    }
    for scheme in ["light", "dark"] {
        for key in ["checker-a", "checker-b", "overlay", "tint", "tint-hover", "active", "destructive-light", "destructive-fill", "destructive-foreground", "radio-border", "selected", "hover", "thumb", "info", "success", "warning", "surfaces", "shadows"] {
            let value = data[scheme].as_table_like_mut().unwrap().remove(key).unwrap();
            data["flow"][scheme][key] = value;
        }
    }
    data["flow"]["light"]["fluid-accent"] = toml_edit::value("#123456");
    data["motion"] = toml_edit::Item::Table(toml_edit::Table::new());
    data["motion"]["fast"] = toml_edit::Item::Table(toml_edit::Table::new());
    data["motion"]["fast"]["enter-ms"] = toml_edit::value(123);
    fs::write(p.path().join("src/theme.toml"), data.to_string()).unwrap();
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    let merged = read(p.path(), "src/theme.toml").parse::<toml_edit::DocumentMut>().unwrap();
    let values: toml::Table = toml::from_str(&merged.to_string()).unwrap();
    let mut light = values["light"].as_table().unwrap().clone();
    let mut dark = values["dark"].as_table().unwrap().clone();
    assert_eq!(light.remove("brand").unwrap().as_str(), Some("#123456"));
    assert_eq!(dark.remove("brand").unwrap().as_str(), Some("oklch(0.6925558269674825 0.16062150944543419 265.1898430224908 / 1)"));
    assert_eq!(toml::Value::Table(light), original_light);
    assert_eq!(toml::Value::Table(dark), original_dark);
    assert_eq!(merged["font-sans"].as_str(), Some("Application Sans"));
    assert_eq!(merged["components"]["shape"].as_str(), Some("sharp"));
    assert!(merged["components"].get("light").is_none());
    assert!(merged["components"].get("dark").is_none());
    assert_eq!(merged["motion"]["fast"]["enter-ms"].as_integer(), Some(123));
    assert!(read(p.path(), "src/theme.rs").contains("// Application-owned extension."));
    assert!(read(p.path(), "src/theme.rs").contains("pub success"));
    let migrated_reader = fs::read_to_string(&reader_path).unwrap();
    assert!(migrated_reader.contains("pub light_theme: Theme"));
    assert!(migrated_reader.contains("// Application-owned color reader comment."));
    let root = read(p.path(), "src/lib.rs") + r##"
#[test]
fn single_theme_drives_copied_flow_tokens() {
    let palette = theme::load(include_str!("theme.toml"), "src/theme.toml").unwrap();
    assert_eq!(theme::application_marker(), 7);
    let tokens = ui::utils::presentation::ComponentTheme::from_palette(&palette);
    assert_eq!(tokens.typography.family, palette.light.font_sans);
    assert_eq!(tokens.light_theme.foreground, palette.light.foreground);
    assert_eq!(tokens.dark_theme.background, palette.dark.background);
    assert_eq!(tokens.shape, ui::utils::presentation::Shape::Sharp);
    assert_eq!(tokens.motion.fast.enter, std::time::Duration::from_millis(123));
    let actual = gpui::Rgba::from(tokens.light_theme.brand);
    let expected = gpui::rgb(0x123456);
    for (actual, expected) in [(actual.r, expected.r), (actual.g, expected.g), (actual.b, expected.b), (actual.a, expected.a)] {
        assert!((actual - expected).abs() < 0.00001, "Configured accent must survive color conversion");
    }
}
"##;
    fs::write(p.path().join("src/lib.rs"), root).unwrap();
    let output = consumer_cargo().args(["test", "--lib", "--offline", "--manifest-path"])
        .arg(p.path().join("Cargo.toml")).output().unwrap();
    assert!(output.status.success(), "Migrated application theme: {}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    let files = ["src/theme.rs", "src/theme.toml", "src/ui/button.rs"].map(|name| (name, fs::read(p.path().join(name)).unwrap()));
    assert!(kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap().is_empty());
    for (name, bytes) in files { assert_eq!(bytes, fs::read(p.path().join(name)).unwrap(), "{name}"); }
}

#[test]
fn invalid_flow_settings_shape_fails_without_writing_components_or_theme() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let mut data = read(p.path(), "src/theme.toml").parse::<toml_edit::DocumentMut>().unwrap();
    data["components"] = toml_edit::value("invalid-table");
    fs::write(p.path().join("src/theme.toml"), data.to_string()).unwrap();
    let schema = fs::read(p.path().join("src/theme.rs")).unwrap();
    let palette = fs::read(p.path().join("src/theme.toml")).unwrap();
    let error = kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap_err().to_string();
    assert!(error.contains("components must be a table"), "{error}");
    assert_eq!(schema, fs::read(p.path().join("src/theme.rs")).unwrap());
    assert_eq!(palette, fs::read(p.path().join("src/theme.toml")).unwrap());
    assert!(!p.path().join("src/ui/button.rs").exists());
    assert!(!p.path().join("src/ui/flow").exists());
}

#[test]
fn sidebar_is_copied_to_the_public_module_and_compiles() {
    {
        let project = project();
        kinu_cli::init(options(project.path())).unwrap();
        kinu_cli::add_with_policy(project.path(), "sidebar", kinu_cli::ExistingSource::Preserve).unwrap();
        assert!(project.path().join("src/ui/sidebar.rs").is_file());
        assert!(!project.path().join("src/ui/flow/sidebar.rs").exists());
        let examples = sdk().join("crates/kinu_gallery/src/components");
        let mut declarations = String::new();
        let files: &[&str] = &["sidebar.rs", "sidebar_anatomy.rs"];
        for file in files {
            let module = format!("sidebar_{}", Path::new(file).file_stem().unwrap().to_str().unwrap());
            let original = examples.join(file);
            let target = project.path().join(format!("src/{module}.rs"));
            fs::copy(&original, &target).unwrap();
            let text = fs::read_to_string(&original).unwrap();
            for (_, asset) in included_files(text.parse().unwrap()) {
                assert!(asset.components().all(|part| matches!(part, std::path::Component::Normal(_))));
                let copied = target.parent().unwrap().join(&asset);
                fs::create_dir_all(copied.parent().unwrap()).unwrap();
                fs::copy(original.parent().unwrap().join(&asset), &copied).unwrap();
            }
            declarations.push_str(&format!("pub mod {module};\n"));
        }
        let root = project.path().join("src/lib.rs");
        fs::write(&root, fs::read_to_string(&root).unwrap() + &declarations).unwrap();
        assert!(!read(project.path(), "Cargo.toml").contains("test-support"));
        assert!(!read(project.path(), "Cargo.toml").contains("kinu_gallery"));
        let output = consumer_cargo().args(["build", "--lib", "--offline", "--manifest-path"]).arg(project.path().join("Cargo.toml")).output().unwrap();
        assert!(output.status.success(), "Installed Sidebar source:\n{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    }
}

#[test]
fn flow_table_and_data_table_have_separate_installation_entries() {
    let plain = project();
    kinu_cli::init(options(plain.path())).unwrap();
    kinu_cli::add_with_policy(plain.path(), "table", kinu_cli::ExistingSource::Preserve).unwrap();
    assert!(plain.path().join("src/ui/table.rs").is_file());
    assert!(!plain.path().join("src/ui/data_table.rs").exists());
    assert!(!read(plain.path(), "src/ui/table.rs").contains("pub fn data_table("));
    let edited = read(plain.path(), "src/ui/table.rs") + "\n// Application-owned table customization.\n";
    fs::write(plain.path().join("src/ui/table.rs"), &edited).unwrap();
    kinu_cli::add_with_policy(plain.path(), "data-table", kinu_cli::ExistingSource::Preserve).unwrap();
    assert_eq!(read(plain.path(), "src/ui/table.rs"), edited, "Installing DataTable must preserve the edited Table source");

    let virtualized = project();
    kinu_cli::init(options(virtualized.path())).unwrap();
    kinu_cli::add_with_policy(virtualized.path(), "data-table", kinu_cli::ExistingSource::Preserve).unwrap();
    assert!(virtualized.path().join("src/ui/utils/table_style.rs").is_file(), "DataTable must install its shared table presentation dependency");
    assert!(!virtualized.path().join("src/ui/table.rs").exists());
    assert!(virtualized.path().join("src/ui/data_table.rs").is_file());
    assert!(read(virtualized.path(), "src/ui/data_table.rs").contains("pub fn data_table("));
    assert!(!virtualized.path().join("src/ui/flow/data_table.rs").exists());
}

#[test]
fn conflicting_shared_and_legacy_brand_leave_application_files_unchanged() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let mut data = read(p.path(), "src/theme.toml").parse::<toml_edit::DocumentMut>().unwrap();
    data["light"]["brand"] = toml_edit::value("#8844cc");
    data["flow"]["light"]["fluid-accent"] = toml_edit::value("#123456");
    fs::write(p.path().join("src/theme.toml"), data.to_string()).unwrap();
    let before = ["src/theme.rs", "src/theme.toml", "src/lib.rs"]
        .map(|name| (name, fs::read(p.path().join(name)).unwrap()));
    let error = kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap_err();
    assert!(format!("{error:#}").contains("light.brand conflicts with flow.light.fluid-accent"));
    for (name, bytes) in before {
        assert_eq!(bytes, fs::read(p.path().join(name)).unwrap(), "{name}");
    }
    assert!(!p.path().join("src/ui/button.rs").exists());
}

#[test]
fn conflicting_shared_and_legacy_status_colors_leave_application_files_unchanged() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let mut data = read(p.path(), "src/theme.toml").parse::<toml_edit::DocumentMut>().unwrap();
    data["flow"]["light"]["info"] = toml_edit::value("#123456");
    fs::write(p.path().join("src/theme.toml"), data.to_string()).unwrap();
    let before = ["src/theme.rs", "src/theme.toml", "src/lib.rs"]
        .map(|name| (name, fs::read(p.path().join(name)).unwrap()));
    let error = kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap_err();
    assert!(format!("{error:#}").contains("light.info conflicts with flow.light.info"));
    for (name, bytes) in before {
        assert_eq!(bytes, fs::read(p.path().join(name)).unwrap(), "{name}");
    }
    assert!(!p.path().join("src/ui/button.rs").exists());
}

#[test]
fn overlay_recipe_migration_preserves_custom_alpha_and_is_idempotent() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let path = p.path().join("src/theme.toml");
    let mut data = read(p.path(), "src/theme.toml").parse::<toml_edit::DocumentMut>().unwrap();
    data["light"].as_table_like_mut().unwrap().remove("hover-opacity");
    data["light"]["hover"] = toml_edit::value("rgb(0 0 0 / 12%)");
    data["light"]["overlay"] = toml_edit::value("#2488cc");
    fs::write(&path, data.to_string()).unwrap();
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    let migrated = read(p.path(), "src/theme.toml").parse::<toml_edit::DocumentMut>().unwrap();
    assert_eq!(migrated["light"]["hover-opacity"].as_float(), Some(0.12));
    assert!(migrated["light"].get("hover").is_none());
    assert_eq!(migrated["light"]["overlay"].as_str(), Some("#2488cc"));
    let before = fs::read(&path).unwrap();
    assert!(kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap().is_empty());
    assert_eq!(before, fs::read(&path).unwrap());
}

#[test]
fn overlay_recipe_conflicts_and_custom_hues_fail_before_writing() {
    for old in ["rgb(10 20 30 / 8%)", "rgb(0 0 0 / 12%)", "rgb(0 0 0 / 120%)"] {
        let p = project();
        kinu_cli::init(options(p.path())).unwrap();
        let path = p.path().join("src/theme.toml");
        let mut data = read(p.path(), "src/theme.toml").parse::<toml_edit::DocumentMut>().unwrap();
        data["light"]["hover"] = toml_edit::value(old);
        fs::write(&path, data.to_string()).unwrap();
        let before = ["src/theme.toml", "src/theme.rs", "src/lib.rs", "Cargo.toml"].map(|name| (name, fs::read(p.path().join(name)).unwrap()));
        let error = kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap_err().to_string();
        assert!(error.contains("light.hover"), "{error}");
        for (name, bytes) in before { assert_eq!(bytes, fs::read(p.path().join(name)).unwrap(), "{name}"); }
        assert!(!p.path().join("src/ui/button.rs").exists());
    }
}

#[test]
fn border_recipe_upgrades_the_existing_loader_and_compiles_in_a_copied_consumer() {
    use quote::ToTokens;
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let path = p.path().join("src/theme.rs");
    let mut schema = syn::parse_file(&read(p.path(), "src/theme.rs")).unwrap();
    schema.items.retain(|item| match item {
        syn::Item::Fn(f) => f.sig.ident != "resolve_theme_border" && f.sig.ident != "resolve_theme_surface_references",
        syn::Item::Struct(s) => s.ident != "ThemeBorderRecipe" && s.ident != "ThemeSurfaceReference",
        syn::Item::Enum(e) => e.ident != "ThemeBorderSource" && e.ident != "ThemeSurfaceSource",
        _ => true,
    });
    for item in &mut schema.items {
        if let syn::Item::Fn(f) = item {
            if f.sig.ident == "decode_theme" { f.block.stmts.drain(..2); }
        }
    }
    fs::write(&path, schema.into_token_stream().to_string() + "\n// Application-owned loader comment.\n").unwrap();
    let mut data = read(p.path(), "src/theme.toml").parse::<toml_edit::DocumentMut>().unwrap();
    for scheme in ["light", "dark"] {
        let border = data[scheme]["border"].as_inline_table().unwrap();
        assert_eq!(border.get("from").and_then(toml_edit::Value::as_str), Some("foreground"));
        assert_eq!(border.get("opacity").and_then(toml_edit::Value::as_float), Some(0.12));
    }
    let mut recipe = toml_edit::InlineTable::new();
    recipe.insert("from", "foreground".into());
    recipe.insert("opacity", 0.12.into());
    data["light"]["border"] = toml_edit::value(recipe);
    data["light"]["foreground"] = toml_edit::value("oklch(0.65 0.17 245 / 0.5)");
    data["dark"]["border"] = toml_edit::value("#cc4488");
    let authored = data.to_string();
    fs::write(p.path().join("src/theme.toml"), &authored).unwrap();
    kinu_cli::add_with_policy(p.path(), "input", kinu_cli::ExistingSource::Preserve).unwrap();
    assert!(read(p.path(), "src/theme.rs").contains("// Application-owned loader comment."));
    assert_eq!(read(p.path(), "src/theme.toml"), authored);
    let root = read(p.path(), "src/lib.rs") + r##"
#[test]
fn copied_border_recipe_retains_oklch_and_multiplies_base_alpha() {
    let palette = theme::load(include_str!("theme.toml"), "src/theme.toml").unwrap();
    let expected = palette.light.foreground.0.opacity(0.12).components();
    for (actual, expected) in palette.light.border.0.components().into_iter().zip(expected) {
        assert!((actual - expected).abs() < 0.0000001);
    }
    let flow = ui::utils::presentation::ComponentTheme::from_palette(&palette);
    assert!((gpui::Hsla::from(flow.light_theme.border).a - 0.06).abs() < 0.000001);
    let mut document: toml::Table = toml::from_str(include_str!("theme.toml")).unwrap();
    document["dark"]["foreground"] = toml::Value::String("#2488cc".into());
    let changed = theme::load(&toml::to_string(&document).unwrap(), "theme.toml").unwrap();
    assert_eq!(changed.dark.border, palette.dark.border);
}
"##;
    fs::write(p.path().join("src/lib.rs"), root).unwrap();
    let output = consumer_cargo().args(["test", "--lib", "--offline", "--manifest-path"]).arg(p.path().join("Cargo.toml")).output().unwrap();
    assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    let before = fs::read(&path).unwrap();
    assert!(kinu_cli::add_with_policy(p.path(), "input", kinu_cli::ExistingSource::Preserve).unwrap().is_empty());
    assert_eq!(before, fs::read(&path).unwrap());
}

#[test]
fn surface_references_upgrade_a_border_only_loader_and_preserve_owned_colors() {
    use quote::ToTokens;
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let path = p.path().join("src/theme.rs");
    let mut schema = syn::parse_file(&read(p.path(), "src/theme.rs")).unwrap();
    schema.items.retain(|item| match item {
        syn::Item::Fn(f) => f.sig.ident != "resolve_theme_surface_references",
        syn::Item::Struct(s) => s.ident != "ThemeSurfaceReference",
        syn::Item::Enum(e) => e.ident != "ThemeSurfaceSource",
        _ => true,
    });
    for item in &mut schema.items {
        if let syn::Item::Fn(f) = item {
            if f.sig.ident == "decode_theme" { f.block.stmts.remove(0); }
        }
    }
    fs::write(&path, schema.into_token_stream().to_string() + "\n// Application-owned surface loader comment.\n").unwrap();
    let mut data = read(p.path(), "src/theme.toml").parse::<toml_edit::DocumentMut>().unwrap();
    for (token, expected) in [("background", "surfaces.one"), ("card", "surfaces.three")] {
        for scheme in ["light", "dark"] {
            assert_eq!(data[scheme][token]["from"].as_str(), Some(expected));
        }
    }
    data["light"]["surfaces"]["one"] = toml_edit::value("oklch(0.65 0.17 245 / 0.5)");
    data["dark"]["surfaces"]["three"] = toml_edit::value("oklch(0.45 0.14 35 / 0.75)");
    data["light"]["card"] = toml_edit::value("#cc4488");
    data["dark"]["background"] = toml_edit::value("#2488cc");
    let authored = data.to_string();
    fs::write(p.path().join("src/theme.toml"), &authored).unwrap();
    kinu_cli::add_with_policy(p.path(), "input", kinu_cli::ExistingSource::Preserve).unwrap();
    assert_eq!(read(p.path(), "src/theme.toml"), authored);
    assert!(read(p.path(), "src/theme.rs").contains("// Application-owned surface loader comment."));
    let root = read(p.path(), "src/lib.rs") + r##"
#[test]
fn copied_surface_references_retain_authored_colors_and_overrides() {
    let palette = theme::load(include_str!("theme.toml"), "src/theme.toml").unwrap();
    assert_eq!(palette.light.background, palette.light.surfaces.one);
    assert_eq!(palette.dark.card, palette.dark.surfaces.three);
    let mut document: toml::Table = toml::from_str(include_str!("theme.toml")).unwrap();
    document["light"]["surfaces"]["three"] = toml::Value::String("#112233".into());
    document["dark"]["surfaces"]["one"] = toml::Value::String("#445566".into());
    let changed = theme::load(&toml::to_string(&document).unwrap(), "theme.toml").unwrap();
    assert_eq!(changed.light.card, palette.light.card);
    assert_eq!(changed.dark.background, palette.dark.background);
    let flow = ui::utils::presentation::ComponentTheme::from_palette(&palette);
    assert_eq!(flow.light_theme.background, palette.light.background);
}
"##;
    fs::write(p.path().join("src/lib.rs"), root).unwrap();
    let output = consumer_cargo().args(["test", "--lib", "--offline", "--manifest-path"]).arg(p.path().join("Cargo.toml")).output().unwrap();
    assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    let before = fs::read(&path).unwrap();
    assert!(kinu_cli::add_with_policy(p.path(), "input", kinu_cli::ExistingSource::Preserve).unwrap().is_empty());
    assert_eq!(before, fs::read(&path).unwrap());
}

#[test]
fn removed_flow_color_snapshot_reader_fails_before_any_application_writes() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    kinu_cli::add_with_policy(p.path(), "button", kinu_cli::ExistingSource::Preserve).unwrap();
    let reader_path = p.path().join("src/ui/utils/presentation.rs");
    let legacy = "// Application-owned legacy reader.\npub struct FlowColors {}\npub struct ComponentTheme { pub light: FlowColors, pub dark: FlowColors }\n";
    fs::write(&reader_path, legacy).unwrap();
    let tracked = ["src/theme.rs", "src/theme.toml", "src/ui/utils/presentation.rs", "src/ui/button.rs", "src/ui/mod.rs", "Cargo.toml", "kinu.toml"]
        .map(|name| (name, fs::read(p.path().join(name)).unwrap()));
    let error = kinu_cli::add_with_policy(p.path(), "select", kinu_cli::ExistingSource::Preserve).unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains("removed FlowColors / ComponentTheme.light/dark API"), "{message}");
    for (name, bytes) in tracked { assert_eq!(fs::read(p.path().join(name)).unwrap(), bytes, "{name}"); }
    assert!(!p.path().join("src/ui/select.rs").exists());
}


#[test]
fn default_cli_button_uses_common_utilities_and_shared_theme_settings() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_cargo-kinu"))
        .args(["add", "button", "--project"])
        .arg(p.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "Default CLI installation: {}", String::from_utf8_lossy(&output.stderr));
    let library = project();
    kinu_cli::init(options(library.path())).unwrap();
    kinu_cli::add(library.path(), "button").unwrap();
    assert!(kinu_cli::add(library.path(), "icon").unwrap().iter().any(|path| path.ends_with("icon.rs")));
    assert!(kinu_cli::add(library.path(), "icon").unwrap().is_empty());
    assert!(kinu_cli::diff(library.path(), "icon").unwrap().is_empty());
    assert!(kinu_cli::diff(library.path(), "button").unwrap().is_empty());
    assert_eq!(read(library.path(), "src/ui/button.rs"), read(p.path(), "src/ui/button.rs"));
    let environment = kinu_cli::SourceEnvironment::new("neutral", "theme", "ui").unwrap();
    assert_eq!(kinu_cli::component_sources("button", &environment).unwrap(), vec![read(p.path(), "src/ui/button.rs")]);
    let button = read(p.path(), "src/ui/button.rs");
    assert!(button.contains("utils::presentation"));
    assert!(button.contains("ComponentTheme"));
    assert!(!button.contains("FlowTokens"));
    assert!(!p.path().join("src/ui/flow").exists());
    for file in ["presentation", "motion", "hover"] {
        assert!(p.path().join(format!("src/ui/utils/{file}.rs")).is_file());
    }
    let theme: toml::Table = toml::from_str(&read(p.path(), "src/theme.toml")).unwrap();
    assert!(theme.get("components").is_some());
    assert!(theme.get("flow").is_none());
    assert!(theme["motion"].get("animations").is_some());
    assert!(theme["motion"].get("standard").is_none());
    fs::write(p.path().join("src/lib.rs"), r#"pub mod theme; pub mod ui; pub fn button() -> ui::button::Button { ui::button::Button::new("example") }"#).unwrap();
    let result = consumer_cargo().args(["check", "--offline", "--manifest-path"])
        .arg(p.path().join("Cargo.toml")).output().unwrap();
    assert!(result.status.success(), "Default copied consumer: {}", String::from_utf8_lossy(&result.stderr));
}


#[test]
fn previous_motion_api_stops_before_rewriting_application_owned_files() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    kinu_cli::add(p.path(), "button").unwrap();
    let path = p.path().join("src/theme.toml");
    let current = fs::read_to_string(&path).unwrap();
    let legacy = current.replace("[components.timings]", "[components.transitions]");
    assert_ne!(legacy, current);
    fs::write(path, legacy).unwrap();
    let before = ["src/theme.toml", "src/theme.rs", "src/ui/button.rs", "src/ui/mod.rs", "src/lib.rs", "Cargo.toml"]
        .map(|name| (name, fs::read(p.path().join(name)).unwrap()));
    let error = kinu_cli::add(p.path(), "input").unwrap_err().to_string();
    assert!(error.contains("previous components.transitions/components.easings motion API"), "{error}");
    assert!(error.contains("theme.toml"), "{error}");
    for (name, content) in before {
        assert_eq!(fs::read(p.path().join(name)).unwrap(), content, "{name}");
    }
    assert!(!p.path().join("src/ui/input.rs").exists());
}

#[test]
fn aspect_ratio_installs_only_the_editable_native_layout_helper() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    kinu_cli::add(p.path(), "aspect-ratio").unwrap();
    assert_eq!(read(p.path(), "src/ui/mod.rs"), "pub mod aspect_ratio;\n");
    let source = read(p.path(), "src/ui/aspect_ratio.rs");
    assert!(source.contains("div().relative().aspect_ratio(ratio)"));
    assert!(!p.path().join("src/ui/utils").exists());
    assert!(kinu_cli::add(p.path(), "aspect-ratio").unwrap().is_empty());
    let original = read(p.path(), "src/lib.rs");
    fs::write(p.path().join("src/lib.rs"), original + r#"
pub fn ratio_content() -> impl gpui::IntoElement {
    use gpui::prelude::*;
    ui::aspect_ratio::aspect_ratio(16. / 9.)
        .w(gpui::px(320.))
        .child(gpui::div().absolute().inset_0())
}
"#).unwrap();
    let output = consumer_cargo().args(["check", "--offline", "--manifest-path"])
        .arg(p.path().join("Cargo.toml")).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn utilities_install_into_custom_shared_modules_without_changing_the_theme() {
    let p = project();
    let mut setup = options(p.path());
    setup.ui = "src/design/controls".into();
    kinu_cli::init(setup).unwrap();
    let theme = ["src/theme.rs", "src/theme.toml"].map(|path| (path, fs::read(p.path().join(path)).unwrap()));
    let environment = kinu_cli::SourceEnvironment::new("neutral", "theme", "design::controls").unwrap();
    for name in ["shimmer", "scroll-fade"] {
        let output = Command::new(env!("CARGO_BIN_EXE_cargo-kinu"))
            .args(["kinu", "add", name, "--project"]).arg(p.path()).output().unwrap();
        assert!(output.status.success(), "{name} add: {}", String::from_utf8_lossy(&output.stderr));
        let path = format!("src/design/controls/utils/{}.rs", name.replace('-', "_"));
        assert_eq!(kinu_cli::component_sources(name, &environment).unwrap(), [read(p.path(), &path)]);
        assert!(kinu_cli::diff(p.path(), name).unwrap().is_empty());
        assert!(kinu_cli::add(p.path(), name).unwrap().is_empty());
    }
    for (path, original) in theme { assert_eq!(fs::read(p.path().join(path)).unwrap(), original, "Utility installation must not change {path}"); }
    let utilities = p.path().join("src/design/controls/utils");
    let files = fs::read_dir(&utilities).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(files, ["mod.rs", "shimmer.rs", "scroll_fade.rs"].into_iter().map(str::to_owned).collect());
    assert!(!p.path().join("src/ui").exists());
    assert!(!p.path().join("src/design/controls/shimmer.rs").exists());
    assert!(!p.path().join("src/design/controls/scroll_fade.rs").exists());
    let path = utilities.join("scroll_fade.rs");
    let edited = fs::read_to_string(&path).unwrap()+"\n// Application-owned fade.\n";
    fs::write(&path, &edited).unwrap();
    assert!(kinu_cli::add(p.path(), "scroll-fade").is_err());
    assert!(kinu_cli::diff(p.path(), "scroll-fade").unwrap().contains("Application-owned fade"));
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    kinu_cli::add_with_policy(p.path(), "scroll-fade", kinu_cli::ExistingSource::Overwrite).unwrap();
    let root = p.path().join("src/lib.rs");
    fs::write(&root, fs::read_to_string(&root).unwrap()+r#"
pub fn faded_content() -> impl gpui::IntoElement {
    use gpui::{ParentElement, Styled};
    use design::controls::utils::scroll_fade::{ScrollFade, scroll_fade};
    let common = scroll_fade(gpui::Axis::Vertical);
    assert_eq!(common, ScrollFade::new(gpui::Axis::Vertical, gpui::px(48.)));
    kinu_ui::ScrollArea::new("content", kinu_ui::ScrollAreaViewport::new()
        .scroll_fade(common).child(gpui::div().h(gpui::px(512.))))
        .h(gpui::px(192.)).w(gpui::px(192.))
}
"#).unwrap();
    let output = consumer_cargo().args(["check", "--offline", "--lib", "--manifest-path"]).arg(p.path().join("Cargo.toml")).output().unwrap();
    assert!(output.status.success(), "Installed utility consumer: {}", String::from_utf8_lossy(&output.stderr));
    assert!(!read(p.path(), "Cargo.toml").contains("test-support"));
}

#[test]
fn native_editor_previews_compile_from_physical_copies_with_normal_dependencies() {
    let project = project();
    kinu_cli::init(options(project.path())).unwrap();
    kinu_cli::add(project.path(), "icon").unwrap();
    let config: Config = toml::from_str(&read(project.path(), "kinu.toml")).unwrap();
    let examples = sdk().join("crates/kinu_gallery/src/previews/editor");
    let mut declarations = String::new();
    for (file, module) in [
        ("basic.rs", "editor_basic"),
        ("anatomy.rs", "editor_anatomy"),
        ("long_document.rs", "editor_long_document"),
    ] {
        let original = examples.join(file);
        let target = project.path().join(format!("src/{module}.rs"));
        fs::copy(&original, &target).unwrap();
        let copied = fs::read_to_string(&target).unwrap();
        assert_eq!(fs::read(&original).unwrap(), fs::read(&target).unwrap());
        assert!(included_files(copied.parse().unwrap()).is_empty(),
            "Editor examples must not hide SDK-relative source or asset dependencies: {file}");
        assert!(!copied.contains("kinu_gallery") && !copied.contains("crate::ui::editor"),
            "Primitive examples must depend on the public native API and installed theme: {file}");
        declarations.push_str(&format!("pub mod {module};\n"));
    }
    declarations.push_str(r#"
// This consumer uses public native editing contracts without a registry wrapper.
pub fn editor_state(
    window: &mut gpui::Window,
    cx: &mut gpui::Context<kinu_ui::EditorState>,
) -> kinu_ui::EditorState {
    let mut state = kinu_ui::EditorState::new("A native editor\n日本語 and é", window, cx);
    state.set_accessibility_label("Consumer editor", cx);
    state.set_appearance(kinu_ui::EditorAppearance::default(), cx);
    state.set_read_only(false, window, cx);
    state.set_disabled(false, window, cx);
    state.set_text("Editable source\n🙂", window, cx);
    state.select(kinu_ui::InputSelection { range: 0..8, reversed: false }, window, cx);
    state.undo(window, cx);
    state.redo(window, cx);
    let _snapshot = state.text().clone();
    let _revision: u64 = state.revision();
    let _rows: usize = state.line_count();
    let _selection: kinu_ui::InputSelection = state.selection();
    let _scroll: gpui::ScrollHandle = state.scroll_handle();
    state
}

pub fn editor_element(state: &gpui::Entity<kinu_ui::EditorState>) -> impl gpui::IntoElement {
    use gpui::Styled;
    kinu_ui::Editor::new(state).w_full().h(gpui::px(240.))
}

pub fn displayed_editors(window: &mut gpui::Window, cx: &mut gpui::App) -> Vec<gpui::AnyElement> {
    use gpui::{AppContext as _, IntoElement as _};
    vec![
        cx.new(|cx| editor_basic::BasicEditor::new(window, cx)).into_any_element(),
        cx.new(|cx| editor_anatomy::EditorExample::new(window, cx)).into_any_element(),
        cx.new(|cx| editor_long_document::LongDocument::new(window, cx)).into_any_element(),
    ]
}
"#);
    let root = project.path().join(config.root);
    fs::write(&root, fs::read_to_string(&root).unwrap() + &declarations).unwrap();
    let manifest = project.path().join("Cargo.toml");
    let mut manifest_document: toml_edit::DocumentMut = fs::read_to_string(&manifest).unwrap().parse().unwrap();
    let mut features = toml_edit::Array::new();
    features.push("editor");
    features.push("syntax-rust");
    manifest_document["dependencies"]["kinu_ui"]["features"] = toml_edit::value(features);
    fs::write(&manifest, manifest_document.to_string()).unwrap();
    let manifest_text = fs::read_to_string(&manifest).unwrap();
    assert!(!manifest_text.contains("test-support"));
    assert!(!manifest_text.contains("kinu_gallery"));
    assert!(!project.path().join("src/ui/editor.rs").exists(),
        "The native Editor is provided by kinu_ui, not a copied registry component");

    if !project.path().join("Cargo.lock").exists() {
        let output = consumer_cargo()
            .args(["generate-lockfile", "--offline", "--manifest-path"])
            .arg(&manifest).output().unwrap();
        assert!(output.status.success(), "Editor consumer lockfile:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    }
    let lockfile = fs::read(project.path().join("Cargo.lock")).unwrap();
    let output = consumer_cargo()
        .args(["check", "--lib", "--offline", "--locked", "--manifest-path"])
        .arg(&manifest).output().unwrap();
    assert!(output.status.success(), "Copied native Editor previews and public API consumer:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert_eq!(fs::read(project.path().join("Cargo.lock")).unwrap(), lockfile);
}

#[test]
fn styled_editor_installs_into_custom_modules_and_preserves_consumer_ownership() {
    let project = project();
    let mut setup = options(project.path());
    setup.ui = "src/design/controls".into();
    setup.theme = "src/styles/palette.rs".into();
    kinu_cli::init(setup).unwrap();
    let before_theme = ["src/styles/palette.rs", "src/styles/theme.toml"]
        .map(|path| (path, fs::read(project.path().join(path)).unwrap()));
    kinu_cli::add(project.path(), "editor").unwrap();
    let source = read(project.path(), "src/design/controls/editor.rs");
    let environment = kinu_cli::SourceEnvironment::new(
        "neutral", "styles::palette", "design::controls",
    ).unwrap();
    assert_eq!(kinu_cli::component_sources("editor", &environment).unwrap(), [source.clone()]);
    assert!(!source.contains("crate::ui::") && !source.contains("crate::theme::"));
    assert!(source.contains("crate::styles::palette::Theme"));
    assert!(source.contains("crate::design::controls::context_menu::present_context_menu"));
    let context_menu = read(project.path(), "src/design/controls/context_menu.rs");
    assert!(context_menu.contains("pub fn present_context_menu"));
    assert!(!context_menu.contains("crate::ui::"));
    assert!(project.path().join("src/design/controls/dropdown_menu.rs").is_file());
    assert!(project.path().join("src/design/controls/menu.rs").is_file());
    assert!(!project.path().join("src/ui").exists());
    assert!(!project.path().join("src/design/controls/flow").exists());
    assert!(!project.path().join("src/design/controls/components").exists());
    assert!(project.path().join("src/design/controls/utils/presentation.rs").is_file());
    assert!(kinu_cli::diff(project.path(), "editor").unwrap().is_empty());
    assert!(kinu_cli::add(project.path(), "editor").unwrap().is_empty());
    for (path, before) in before_theme {
        assert_eq!(fs::read(project.path().join(path)).unwrap(), before,
            "Adding an editor must preserve the initialized project theme: {path}");
    }

    let root = project.path().join("src/lib.rs");
    fs::write(&root, fs::read_to_string(&root).unwrap() + r#"
pub fn editor(
    state: &gpui::Entity<kinu_ui::EditorState>,
) -> impl gpui::IntoElement {
    use gpui::Styled as _;
    design::controls::editor::Editor::new(state)
        .w_full().h(gpui::px(240.))
}
"#).unwrap();
    let manifest = project.path().join("Cargo.toml");
    let manifest_text = fs::read_to_string(&manifest).unwrap();
    for forbidden in ["test-support", "kinu_gallery", "gpui-component", "tree-sitter", "syntect"] {
        assert!(!manifest_text.contains(forbidden), "Unexpected direct consumer dependency: {forbidden}");
    }
    if !project.path().join("Cargo.lock").exists() {
        let output = consumer_cargo()
            .args(["generate-lockfile", "--offline", "--manifest-path"])
            .arg(&manifest).output().unwrap();
        assert!(output.status.success(), "Styled editor consumer lockfile:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    }
    let lock = fs::read(project.path().join("Cargo.lock")).unwrap();
    let output = consumer_cargo()
        .args(["check", "--lib", "--offline", "--locked", "--manifest-path"])
        .arg(&manifest).output().unwrap();
    assert!(output.status.success(), "Physically installed styled Editor consumer:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert_eq!(fs::read(project.path().join("Cargo.lock")).unwrap(), lock);

    let destination = project.path().join("src/design/controls/editor.rs");
    let edited = source + "\n// Application-owned editor customization.\n";
    fs::write(&destination, &edited).unwrap();
    assert!(kinu_cli::add(project.path(), "editor").is_err());
    assert_eq!(fs::read_to_string(&destination).unwrap(), edited);
    assert!(kinu_cli::diff(project.path(), "editor").unwrap().contains("Application-owned editor customization"));
    kinu_cli::add_with_policy(project.path(), "editor", kinu_cli::ExistingSource::Overwrite).unwrap();
    assert_eq!(kinu_cli::component_sources("editor", &environment).unwrap(),
        [fs::read_to_string(&destination).unwrap()]);
}

#[test]
fn editor_syntax_palette_migration_preserves_owned_colors_at_custom_paths() {
    let p = project();
    let mut setup = options(p.path());
    setup.ui = "src/design/controls".into();
    setup.theme = "src/styles/palette.rs".into();
    kinu_cli::init(setup).unwrap();
    let path = p.path().join("src/styles/theme.toml");
    let mut document: toml_edit::DocumentMut = fs::read_to_string(&path).unwrap().parse().unwrap();
    document["light"]["syntax"]["keyword"] = toml_edit::value("#123456");
    document["light"]["syntax"].as_table_like_mut().unwrap().remove("comment");
    document["dark"].as_table_like_mut().unwrap().remove("syntax");
    fs::write(&path, document.to_string()).unwrap();
    kinu_cli::add(p.path(), "editor").unwrap();
    let updated: toml_edit::DocumentMut = fs::read_to_string(&path).unwrap().parse().unwrap();
    assert_eq!(updated["light"]["syntax"]["keyword"].as_str(), Some("#123456"));
    assert!(updated["light"]["syntax"]["comment"].as_str().is_some());
    assert!(updated["dark"]["syntax"]["keyword"].as_str().is_some());
    let source = read(p.path(), "src/styles/palette.rs");
    assert!(source.contains("pub syntax: SyntaxPaletteSettings"));
    assert!(source.contains("pub fn syntax_highlights"));
    assert!(read(p.path(), "src/design/controls/editor.rs").contains("theme.syntax_highlights()"));
    let before = fs::read(&path).unwrap();
    assert!(kinu_cli::add(p.path(), "editor").unwrap().is_empty());
    assert_eq!(fs::read(&path).unwrap(), before);
    let mut invalid: toml_edit::DocumentMut = fs::read_to_string(&path).unwrap().parse().unwrap();
    invalid["light"]["syntax"]["keywrod"] = toml_edit::value("#123456");
    fs::write(&path, invalid.to_string()).unwrap();
    let invalid_before = fs::read(&path).unwrap();
    let source_before = fs::read(p.path().join("src/styles/palette.rs")).unwrap();
    let error = kinu_cli::add(p.path(), "editor").unwrap_err();
    assert!(format!("{error:#}").contains("light.syntax.keywrod"));
    assert_eq!(fs::read(&path).unwrap(), invalid_before);
    assert_eq!(fs::read(p.path().join("src/styles/palette.rs")).unwrap(), source_before);
}

#[test]
fn code_block_installs_into_custom_modules_without_forcing_syntax_dependencies() {
    let project = project();
    let mut setup = options(project.path());
    setup.ui = "src/design/controls".into();
    setup.theme = "src/styles/palette.rs".into();
    kinu_cli::init(setup).unwrap();
    let theme = ["src/styles/palette.rs", "src/styles/theme.toml"]
        .map(|path| (path, fs::read(project.path().join(path)).unwrap()));
    kinu_cli::add(project.path(), "code-block").unwrap();
    let path = "src/design/controls/code_block.rs";
    let source = read(project.path(), path);
    let environment = kinu_cli::SourceEnvironment::new("neutral", "styles::palette", "design::controls").unwrap();
    assert_eq!(kinu_cli::component_sources("code-block", &environment).unwrap(), [source.clone()]);
    assert!(source.contains("crate::styles::palette::Theme"));
    assert!(!source.contains("crate::ui::") && !source.contains("crate::theme::"));
    assert!(project.path().join("src/design/controls/button.rs").is_file());
    assert!(project.path().join("src/design/controls/icon.rs").is_file());
    assert!(project.path().join("src/design/controls/utils/presentation.rs").is_file());
    assert!(project.path().join("src/design/controls/utils/scroll_fade.rs").is_file());
    assert!(!project.path().join("src/ui").exists());
    assert!(!project.path().join("src/design/controls/components").exists());
    assert!(!project.path().join("src/design/controls/flow").exists());
    assert!(kinu_cli::diff(project.path(), "code-block").unwrap().is_empty());
    assert!(kinu_cli::add(project.path(), "code-block").unwrap().is_empty());
    for (path, original) in theme { assert_eq!(fs::read(project.path().join(path)).unwrap(), original, "Installing CodeBlock must preserve application theme: {path}"); }
    let root = project.path().join("src/lib.rs");
    fs::write(&root, fs::read_to_string(&root).unwrap() + r#"
pub fn make_code_block_state(cx: &mut gpui::Context<kinu_ui::CodeBlockState>) -> kinu_ui::CodeBlockState {
    kinu_ui::CodeBlockState::new("fn main() {\n    println!(\"Hello, Kinu!\");\n}\n", cx)
}
pub fn code_block(state: &gpui::Entity<kinu_ui::CodeBlockState>) -> impl gpui::IntoElement {
    use gpui::Styled as _;
    design::controls::code_block::CodeBlock::new(state).w_full().h(gpui::px(240.))
}
"#).unwrap();
    let manifest = project.path().join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    for forbidden in ["test-support", "kinu_gallery", "gpui-component", "tree-sitter", "syntect", "shiki"] {
        assert!(!text.contains(forbidden), "Unexpected CodeBlock consumer dependency: {forbidden}");
    }
    let parsed: toml_edit::DocumentMut = text.parse().unwrap();
    if let Some(features) = parsed["dependencies"]["kinu_ui"].get("features").and_then(toml_edit::Item::as_array) {
        assert!(features.iter().all(|feature| !feature.as_str().is_some_and(|name| name.starts_with("syntax"))),
            "Plain CodeBlock installation must not force syntax or grammar features");
    }
    if !project.path().join("Cargo.lock").exists() {
        let output = consumer_cargo().args(["generate-lockfile", "--offline", "--manifest-path"]).arg(&manifest).output().unwrap();
        assert!(output.status.success(), "CodeBlock consumer lockfile:\n{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    }
    let lock = fs::read(project.path().join("Cargo.lock")).unwrap();
    let output = consumer_cargo().args(["check", "--lib", "--offline", "--locked", "--manifest-path"]).arg(&manifest).output().unwrap();
    assert!(output.status.success(), "Physically installed CodeBlock consumer:\n{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert_eq!(fs::read(project.path().join("Cargo.lock")).unwrap(), lock);
    let authored = source + "\n// Application-owned CodeBlock customization.\n";
    fs::write(project.path().join(path), &authored).unwrap();
    assert!(kinu_cli::add(project.path(), "code-block").is_err());
    assert_eq!(read(project.path(), path), authored);
    assert!(kinu_cli::diff(project.path(), "code-block").unwrap().contains("Application-owned CodeBlock customization"));
    kinu_cli::add_with_policy(project.path(), "code-block", kinu_cli::ExistingSource::Overwrite).unwrap();
    assert_eq!(kinu_cli::component_sources("code-block", &environment).unwrap(), [read(project.path(), path)]);
}

#[test]
fn tree_installs_with_arbitrary_icon_elements_and_preserves_application_files() {
    let project = project();
    let mut setup = options(project.path());
    setup.ui = "src/design/controls".into();
    setup.theme = "src/styles/palette.rs".into();
    kinu_cli::init(setup).unwrap();
    let original_theme = fs::read(project.path().join("src/styles/theme.toml")).unwrap();
    kinu_cli::add(project.path(), "tree").unwrap();
    let file = "src/design/controls/tree.rs";
    let source = read(project.path(), file);
    assert!(source.contains("crate::styles::palette::Theme"));
    assert!(!source.contains("crate::ui::") && !source.contains("crate::theme::"));
    assert!(!project.path().join("src/ui").exists());
    assert!(!project.path().join("src/design/controls/flow").exists());
    assert_eq!(fs::read(project.path().join("src/styles/theme.toml")).unwrap(), original_theme);
    let lib = project.path().join("src/lib.rs");
    fs::write(&lib, fs::read_to_string(&lib).unwrap() + r#"
pub fn tree(state: &gpui::Entity<kinu_ui::TreeState>) -> impl gpui::IntoElement {
    use gpui::{IntoElement as _, ParentElement as _, Styled as _};
    design::controls::tree::Tree::new(state).icon(|entry, _, _| {
        gpui::div().child(entry.item().label.clone()).into_any_element()
    }).w_full().h(gpui::px(240.))
}
"#).unwrap();
    let manifest = project.path().join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    for forbidden in ["test-support", "kinu_gallery", "gpui-component", "G2V"] {
        assert!(!text.contains(forbidden), "Unexpected Tree runtime dependency: {forbidden}");
    }
    let output = consumer_cargo().args(["generate-lockfile", "--offline", "--manifest-path"]).arg(&manifest).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let output = consumer_cargo().args(["check", "--lib", "--offline", "--locked", "--manifest-path"]).arg(&manifest).output().unwrap();
    assert!(output.status.success(), "Copied custom-path Tree with arbitrary icon content:\n{}", String::from_utf8_lossy(&output.stderr));
    let edited = source + "\n// Application-owned tree icon styling.\n";
    fs::write(project.path().join(file), &edited).unwrap();
    assert!(kinu_cli::add(project.path(), "tree").is_err());
    assert_eq!(read(project.path(), file), edited);
}


#[test]
fn native_tree_previews_compile_from_physical_copies_with_normal_dependencies() {
    let project = project();
    kinu_cli::init(options(project.path())).unwrap();
    kinu_cli::add(project.path(), "icon").unwrap();
    let config: Config = toml::from_str(&read(project.path(), "kinu.toml")).unwrap();
    let examples = sdk().join("crates/kinu_gallery/src/previews/tree");
    let mut modules = String::new();
    for (file,module) in [("basic.rs","tree_basic"),("long_tree.rs","tree_long")] {
        fs::copy(examples.join(file),project.path().join(format!("src/{module}.rs"))).unwrap();
        modules.push_str(&format!("pub mod {module};\n"));
    }
    let lib = project.path().join(config.root);
    fs::write(&lib,fs::read_to_string(&lib).unwrap()+&modules).unwrap();
    let manifest = project.path().join("Cargo.toml");
    assert!(!fs::read_to_string(&manifest).unwrap().contains("test-support"));
    let output = consumer_cargo().args(["generate-lockfile","--offline","--manifest-path"]).arg(&manifest).output().unwrap();
    assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));
    let output = consumer_cargo().args(["check","--lib","--offline","--locked","--manifest-path"]).arg(&manifest).output().unwrap();
    assert!(output.status.success(),"Physically copied native Tree previews:\n{}",String::from_utf8_lossy(&output.stderr));
}

#[test]
fn text_view_installs_into_custom_modules_with_normal_dependencies() {
    let project = project();
    let mut setup = options(project.path());
    setup.ui = "src/design/controls".into();
    setup.theme = "src/styles/palette.rs".into();
    kinu_cli::init(setup).unwrap();
    let original_theme = fs::read(project.path().join("src/styles/theme.toml")).unwrap();
    kinu_cli::add(project.path(), "text-view").unwrap();
    let file = "src/design/controls/text_view.rs";
    let source = read(project.path(), file);
    assert!(source.contains("crate::styles::palette::Theme"));
    assert!(!source.contains("crate::ui::") && !source.contains("crate::theme::"));
    assert!(project.path().join("src/design/controls/code_block.rs").exists());
    for component in ["table", "separator", "checkbox"] {
        assert!(project.path().join(format!("src/design/controls/{component}.rs")).exists(), "Missing TextView component dependency: {component}");
    }
    assert!(source.contains("table_with_tokens(") && source.contains("Separator::new(") && source.contains("Checkbox::new("));
    assert!(!source.contains("appearance.table.") && !source.contains("IconName::Check") && !source.contains(".row_style(") && !source.contains("appearance.task_radius"), "TextView must compose distributed parts instead of styling their primitives");
    assert_eq!(fs::read(project.path().join("src/styles/theme.toml")).unwrap(), original_theme);
    let lib = project.path().join("src/lib.rs");
    fs::write(&lib, fs::read_to_string(&lib).unwrap() + r##"
pub fn text_view(state: &gpui::Entity<kinu_ui::TextViewState>) -> impl gpui::IntoElement {
    design::controls::text_view::TextView::new(state).viewport_height(gpui::px(240.))
}

pub fn markdown(cx: &mut gpui::Context<kinu_ui::TextViewState>) -> kinu_ui::TextViewState {
    kinu_ui::TextViewState::markdown("# Hello\n\nA **formatted** document.", cx)
}
"##).unwrap();
    let manifest = project.path().join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    for forbidden in ["test-support", "kinu_gallery", "gpui-component", "G2V"] {
        assert!(!text.contains(forbidden), "Unexpected TextView dependency: {forbidden}");
    }
    let output = consumer_cargo().args(["generate-lockfile", "--offline", "--manifest-path"]).arg(&manifest).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let output = consumer_cargo().args(["check", "--lib", "--offline", "--locked", "--manifest-path"]).arg(&manifest).output().unwrap();
    assert!(output.status.success(), "Physically copied TextView with custom paths:\n{}", String::from_utf8_lossy(&output.stderr));
    let edited = source + "\n// Application-owned typography.\n";
    fs::write(project.path().join(file), &edited).unwrap();
    assert!(kinu_cli::add(project.path(), "text-view").is_err());
    assert_eq!(read(project.path(), file), edited);
}

#[test]
fn text_view_examples_compile_from_physical_copies() {
    let project = project();
    kinu_cli::init(options(project.path())).unwrap();
    kinu_cli::add(project.path(), "text-view").unwrap();
    let examples = sdk().join("crates/kinu_gallery/src/components");
    let mut declarations = String::new();
    for module in ["text_view", "text_view_anatomy", "text_view_html", "text_view_compact", "text_view_long", "text_view_streaming", "text_view_custom", "text_view_images"] {
        let file = format!("{module}.rs");
        fs::copy(examples.join(&file), project.path().join("src").join(&file)).unwrap();
        declarations.push_str(&format!("pub mod {module};\n"));
    }
    fs::copy(sdk().join("crates/kinu_gallery/src/previews/text_view.rs"), project.path().join("src/native_text_view.rs")).unwrap();
    declarations.push_str("pub mod native_text_view;\n");
    fs::copy(sdk().join("crates/kinu_gallery/src/previews/text_view_anatomy.rs"), project.path().join("src/native_text_view_anatomy.rs")).unwrap();
    declarations.push_str("pub mod native_text_view_anatomy;\n");
    let config: Config = toml::from_str(&read(project.path(), "kinu.toml")).unwrap();
    let lib = project.path().join(config.root);
    fs::write(&lib, fs::read_to_string(&lib).unwrap() + &declarations).unwrap();
    let manifest = project.path().join("Cargo.toml");
    let mut document = fs::read_to_string(&manifest).unwrap().parse::<toml_edit::DocumentMut>().unwrap();
    document["dependencies"]["kinu_ui"]["features"].as_array_mut().unwrap().push("syntax-rust");
    fs::write(&manifest, document.to_string()).unwrap();
    assert!(!fs::read_to_string(&manifest).unwrap().contains("test-support"));
    let output = consumer_cargo().args(["generate-lockfile", "--offline", "--manifest-path"]).arg(&manifest).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let output = consumer_cargo().args(["check", "--lib", "--offline", "--locked", "--manifest-path"]).arg(&manifest).output().unwrap();
    assert!(output.status.success(), "Physically copied TextView examples:\n{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn single_design_initialization_has_no_style_selector() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    assert!(!read(p.path(), "kinu.toml").contains("style"));
    assert!(read(p.path(), "src/theme.toml").contains("font-sans = \"Inter\""));
    assert_eq!(fs::read(p.path().join("src/fonts/Sans-500.ttf")).unwrap(), fs::read(sdk().join("registry/assets/fonts/inter/static/Inter-500.ttf")).unwrap());
    let help = Command::new(env!("CARGO_BIN_EXE_cargo-kinu")).args(["init", "--help"]).output().unwrap();
    assert!(help.status.success());
    assert!(!String::from_utf8_lossy(&help.stdout).contains("--style"));
}

#[test]
fn legacy_style_migration_preserves_the_owned_theme() {
    let p = project(); kinu_cli::init(options(p.path())).unwrap();
    let configuration = read(p.path(), "kinu.toml");
    fs::write(p.path().join("kinu.toml"), format!("style = \"nova\"\n{configuration}")).unwrap();
    let theme = read(p.path(), "src/theme.toml").replace("font-sans = \"Inter\"", "font-sans = \"Application Sans\"");
    fs::write(p.path().join("src/theme.toml"), &theme).unwrap();
    kinu_cli::add(p.path(), "label").unwrap();
    assert!(!read(p.path(), "kinu.toml").contains("style"));
    assert_eq!(read(p.path(), "src/theme.toml"), theme);
}

#[test]
fn installing_components_enables_only_declared_sdk_features_and_preserves_existing_flags() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let manifest = || read(p.path(), "Cargo.toml").parse::<toml_edit::DocumentMut>().unwrap();
    assert_eq!(manifest()["dependencies"]["kinu_ui"]["default-features"].as_bool(), Some(false));
    kinu_cli::add(p.path(), "button").unwrap();
    assert!(manifest()["dependencies"]["kinu_ui"].get("features").is_none());
    kinu_cli::add(p.path(), "editor").unwrap();
    let features = |document: &toml_edit::DocumentMut| document["dependencies"]["kinu_ui"]["features"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_owned()).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(features(&manifest()), std::collections::BTreeSet::from(["editor".to_owned()]));
    let mut owned = manifest();
    owned["dependencies"]["kinu_ui"]["features"].as_array_mut().unwrap().push("syntax-rust");
    fs::write(p.path().join("Cargo.toml"), owned.to_string()).unwrap();
    kinu_cli::add(p.path(), "text-view").unwrap();
    kinu_cli::add(p.path(), "date-picker").unwrap();
    kinu_cli::add(p.path(), "block-editor").unwrap();
    assert_eq!(features(&manifest()), std::collections::BTreeSet::from(["editor", "syntax-rust", "text-view", "calendar", "block-editor"].map(str::to_owned)));
    let installed = read(p.path(), "Cargo.toml");
    kinu_cli::add(p.path(), "editor").unwrap();
    assert_eq!(read(p.path(), "Cargo.toml"), installed);
    assert!(p.path().join("src/ui/block_editor.rs").exists());
}

#[test]
fn sdk_feature_failure_does_not_install_files_or_change_the_manifest() {
    let p = project();
    kinu_cli::init(options(p.path())).unwrap();
    let mut manifest: toml_edit::DocumentMut = read(p.path(), "Cargo.toml").parse().unwrap();
    manifest["dependencies"]["kinu_ui"]["features"] = toml_edit::value(toml_edit::Array::from_iter([42]));
    let before = manifest.to_string();
    fs::write(p.path().join("Cargo.toml"), &before).unwrap();
    assert!(kinu_cli::add(p.path(), "editor").is_err());
    assert_eq!(read(p.path(), "Cargo.toml"), before);
    assert!(!p.path().join("src/ui/editor.rs").exists());
}

#[test]
fn optional_sdk_dependency_matrix_compiles_normal_consumers_without_feature_leakage() {
    for (component, required, forbidden, api) in [
        ("button", vec![], vec!["ropey", "sum_tree", "aho-corasick", "lsp-types", "markdown", "html5ever", "markup5ever_rcdom", "unicase", "chrono"], "pub fn primitive() { let _ = kinu_ui::Button::new(\"test\"); }"),
        ("editor", vec!["ropey", "sum_tree", "aho-corasick", "lsp-types"], vec!["markdown", "html5ever", "markup5ever_rcdom", "unicase", "chrono", "tree-sitter", "tree-sitter-rust"], "pub fn source(state: &gpui::Entity<kinu_ui::EditorState>) -> impl gpui::IntoElement { kinu_ui::Editor::new(state) }"),
        ("text-view", vec!["markdown", "html5ever", "markup5ever_rcdom", "unicase"], vec!["ropey", "sum_tree", "aho-corasick", "lsp-types", "chrono"], "pub fn parsed() { let _ = std::mem::size_of::<kinu_ui::TextViewState>(); }"),
        ("block-editor", vec!["ropey", "sum_tree", "aho-corasick", "lsp-types", "markdown", "html5ever"], vec!["chrono", "tree-sitter", "tree-sitter-rust"], "pub fn document() -> String { let doc = kinu_ui::block_editor::MarkdownDocument::new(\"# Source\"); doc.snapshot().text().to_string() }"),
        ("calendar", vec!["chrono"], vec!["ropey", "sum_tree", "aho-corasick", "lsp-types", "markdown", "html5ever"], "pub fn date() { let _ = kinu_ui::CalendarDate::from_ymd_opt(2026, 11, 16).unwrap(); }"),
    ] {
        let p = project();
        kinu_cli::init(options(p.path())).unwrap();
        kinu_cli::add(p.path(), component).unwrap();
        let manifest = p.path().join("Cargo.toml");
        let tree = consumer_cargo().args(["tree", "--offline", "--edges", "normal", "--prefix", "none", "--depth", "1", "-p", "kinu_ui", "--manifest-path"]).arg(&manifest).output().unwrap();
        assert!(tree.status.success(), "{component}: {}", String::from_utf8_lossy(&tree.stderr));
        let dependencies = String::from_utf8(tree.stdout).unwrap().lines().skip(1).filter_map(|line| line.split_whitespace().next()).map(str::to_owned).collect::<std::collections::BTreeSet<_>>();
        for name in required { assert!(dependencies.contains(name), "{component} missing {name}: {dependencies:?}"); }
        for name in forbidden { assert!(!dependencies.contains(name), "{component} pulled unrelated {name}: {dependencies:?}"); }
        let root = p.path().join("src/lib.rs");
        fs::write(&root, format!("{}\n{api}\n", fs::read_to_string(&root).unwrap())).unwrap();
        let output = consumer_cargo().args(["check", "--offline", "--locked", "--lib", "--manifest-path"]).arg(&manifest).output().unwrap();
        assert!(output.status.success(), "{component} normal consumer: {}", String::from_utf8_lossy(&output.stderr));
        assert!(!read(p.path(), "Cargo.toml").contains("test-support"));
    }
}

#[test]
fn block_editor_examples_compile_from_physical_copies_with_normal_dependencies() {
    let project=project();kinu_cli::init(options(project.path())).unwrap();kinu_cli::add(project.path(),"block-editor").unwrap();
    let manifest=project.path().join("Cargo.toml");
    let source=fs::read_to_string(&manifest).unwrap();assert!(source.contains("block-editor"));assert!(!source.contains("test-support"));
    // The Rust example opts into its grammar; installing BlockEditor alone remains syntax-free.
    let mut example_manifest=source.parse::<toml_edit::DocumentMut>().unwrap();
    example_manifest["dependencies"]["kinu_ui"]["features"].as_array_mut().unwrap().push("syntax-rust");
    fs::write(&manifest,example_manifest.to_string()).unwrap();
    let mut declarations=String::new();
    for module in ["block_editor","block_editor_compact","block_editor_anatomy"]{
        let filename=format!("{module}.rs");let original=sdk().join("crates/kinu_gallery/src/components").join(&filename);let target=project.path().join("src").join(&filename);fs::copy(&original,&target).unwrap();assert_eq!(fs::read(original).unwrap(),fs::read(target).unwrap());declarations.push_str(&format!("pub mod {module};\n"));
    }
    for (filename,module) in [("block_editor.rs","native_block_editor"),("block_editor_anatomy.rs","native_block_editor_anatomy")]{
        fs::copy(sdk().join("crates/kinu_gallery/src/previews").join(filename),project.path().join(format!("src/{module}.rs"))).unwrap();declarations.push_str(&format!("pub mod {module};\n"));
    }
    let config:Config=toml::from_str(&read(project.path(),"kinu.toml")).unwrap();let lib=project.path().join(config.root);fs::write(&lib,fs::read_to_string(&lib).unwrap()+&declarations).unwrap();
    let output=consumer_cargo().args(["generate-lockfile","--offline","--manifest-path"]).arg(&manifest).output().unwrap();assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));
    let output=consumer_cargo().args(["check","--lib","--offline","--locked","--manifest-path"]).arg(&manifest).output().unwrap();assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));
}
