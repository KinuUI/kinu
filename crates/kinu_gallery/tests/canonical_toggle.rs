pub use kinu_gallery_theme as theme;
use kinu_gallery_components::ui::toggle::{Toggle, ToggleSize, ToggleVariant};
use gpui::{Context, InteractiveElement, StatefulInteractiveElement, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px, Modifiers};
struct Harness { pressed: bool, disabled: bool, reject: bool, changes: usize, parent_clicks: usize }
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().id("parent").flex().items_start().tab_group()
            .on_click(cx.listener(|this, _, _, _| this.parent_clicks += 1))
            .child(div().flex().debug_selector(|| "toggle".into()).child(Toggle::new("toggle", self.pressed).variant(ToggleVariant::Outline)
                .disabled(self.disabled).accessibility_label("Bold")
                .child("Bold")
                .on_change(cx.listener(|this, value: &bool, _, cx| {
                    this.changes += 1;
                    if !this.reject { this.pressed = *value; }
                    cx.notify();
                }))))
    }
}
#[gpui::test]
fn canonical_presentation_retains_controlled_keyboard_pointer_and_disabled_input(cx: &mut TestAppContext) {
    cx.update(|cx| theme::install(cx).unwrap());
    let (view, cx) = cx.add_window_view(|_, _| Harness {pressed:false,disabled:false,reject:false,changes:0,parent_clicks:0});
    cx.update(|window,cx|window.draw(cx).clear(cx));
    let initial=cx.debug_bounds("toggle").unwrap();
    cx.simulate_click(initial.center(), Modifiers::default());
    cx.update(|window,cx|window.draw(cx).clear(cx));
    assert_eq!(initial, cx.debug_bounds("toggle").unwrap(), "Selection must not change geometry");
    cx.update(|_,cx| { assert!(view.read(cx).pressed, "bounds={initial:?}, changes={}, parent={}", view.read(cx).changes, view.read(cx).parent_clicks); assert_eq!(view.read(cx).changes,1); assert_eq!(view.read(cx).parent_clicks,0); });
    cx.simulate_key_press("space");
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx|assert!(!view.read(cx).pressed));
    cx.update(|_,cx|view.update(cx,|this,cx|{this.reject=true;cx.notify();}));
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.simulate_key_press("enter");
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx| {assert!(!view.read(cx).pressed);assert_eq!(view.read(cx).changes,3);});
    cx.update(|_,cx|view.update(cx,|this,cx|{this.disabled=true;cx.notify();}));
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.simulate_click(initial.center(), Modifiers::default());
    cx.simulate_key_press("space");
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx| {assert_eq!(view.read(cx).changes,3);assert_eq!(view.read(cx).parent_clicks,0);});
}
#[gpui::test]
fn toggle_density_icon_and_caller_geometry_stay_centered(cx: &mut TestAppContext) {
    struct Layout;
    impl Render for Layout {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().items_start().gap(px(8.))
                .child(div().flex().debug_selector(||"normal".into()).child(Toggle::new("normal",false).child("Bold")
                    .icon_start(div().size(px(12.)).debug_selector(||"glyph".into()))))
                .child(div().flex().debug_selector(||"small".into()).child(Toggle::new("small",true).size(ToggleSize::Sm).child("Bold")))
                .child(div().flex().debug_selector(||"custom".into()).child(Toggle::new("custom",true).h(px(44.)).w(px(120.)).child("Bold")))
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let (_,cx)=cx.add_window_view(|_,_|Layout);
    for (size,height) in [(theme::SizeSetting::Default,36.),(theme::SizeSetting::Compact,28.)] {
        cx.update(|_,cx|{let mut palette=theme::ThemePalette::current(cx).clone();std::sync::Arc::make_mut(palette.components.as_mut().unwrap()).size=size;palette.apply(cx);});
        cx.update(|window,cx|window.draw(cx).clear(cx));
        let normal=cx.debug_bounds("normal").unwrap();let glyph=cx.debug_bounds("glyph").unwrap();
        assert_eq!(normal.size.height,px(height));assert_eq!(normal.center().y,glyph.center().y);
        assert_eq!(cx.debug_bounds("small").unwrap().size.height,px(28.));
        assert_eq!(cx.debug_bounds("custom").unwrap().size,gpui::size(px(120.),px(44.)));
    }
}
