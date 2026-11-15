pub use kinu_gallery_theme as theme;
use gpui::{AppContext, InteractiveElement, IntoElement, ParentElement, Render, Context, Window, TestAppContext, div, px, Styled};
use kinu_gallery_components::collapsible::BasicCollapsibleExample;

#[gpui::test]
fn order_demo_preserves_the_original_content_and_controlled_disclosure(cx: &mut TestAppContext) {
    cx.update(|cx|theme::install(cx).unwrap());
    let(_,cx)=cx.add_window_view(|_,_|BasicCollapsibleExample::new());
    cx.update(|window,_|window.simulate_a11y_activation().unwrap());
    cx.update(|window,cx|window.draw(cx).clear(cx));
    let tree=cx.update(|window,_|window.debug_a11y_tree_json().unwrap());
    assert!(tree.contains("Toggle details"));
    let tree:gpui::private::serde_json::Value=gpui::private::serde_json::from_str(&tree).unwrap();
    let trigger=tree["nodes"].as_object().unwrap().values().find(|n|n["aria"]["label"]=="Toggle details").unwrap();
    let id=gpui::accesskit::NodeId(trigger["accesskit_id"].as_str().unwrap().parse().unwrap());
    cx.update(|window,cx|{
        let node=window.debug_a11y_node(id).unwrap();assert_eq!(node.is_expanded(),Some(false));
        window.simulate_a11y_action(gpui::accesskit::ActionRequest {action:gpui::accesskit::Action::Click,target_tree:gpui::accesskit::TreeId::ROOT,target_node:id,data:None},cx);
    });
    cx.run_until_parked();
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|window,_|assert_eq!(window.debug_a11y_node(id).unwrap().is_expanded(),Some(true)));
    cx.update(|window,cx|window.simulate_a11y_action(gpui::accesskit::ActionRequest {action:gpui::accesskit::Action::Focus,target_tree:gpui::accesskit::TreeId::ROOT,target_node:id,data:None},cx));
    cx.simulate_key_press("space");
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|window,_|assert_eq!(window.debug_a11y_node(id).unwrap().is_expanded(),Some(false)));
}

#[gpui::test]
fn original_order_width_is_preserved_under_both_common_densities(cx: &mut TestAppContext) {
    struct Layout;
    impl Render for Layout {
        fn render(&mut self,_:&mut Window,cx:&mut Context<Self>)->impl IntoElement {
            let example=cx.new(|_|BasicCollapsibleExample::new());
            div().flex().items_start().child(div().flex().debug_selector(||"order".into()).child(example))
        }
    }
    cx.update(|cx|theme::install(cx).unwrap());
    let(_,cx)=cx.add_window_view(|_,_|Layout);
    for size in [theme::SizeSetting::Default,theme::SizeSetting::Compact] {
        cx.update(|_,cx|{let mut palette=theme::ThemePalette::current(cx).clone();std::sync::Arc::make_mut(palette.components.as_mut().unwrap()).size=size;palette.apply(cx);});
        cx.update(|window,cx|window.draw(cx).clear(cx));
        assert_eq!(cx.debug_bounds("order").unwrap().size.width,px(350.));
    }
}
