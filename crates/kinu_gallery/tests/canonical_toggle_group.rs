pub use kinu_gallery_theme as theme;
use kinu_gallery_components::ui::toggle_group::{ToggleGroup, ToggleGroupItem};
use kinu_gallery_components::ui::toggle::ToggleVariant;
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, StatefulInteractiveElement, TestAppContext, Window, Orientation, Modifiers, div, px};
use kinu_ui::Selection;
struct Harness {
    selection: Selection<u8>, orientation: Orientation, disabled: bool, reject: bool, changes: usize, parent_clicks: usize,
}
impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut group=ToggleGroup::new("group",self.selection.clone()).accessibility_label("Formatting")
            .orientation(self.orientation).disabled(self.disabled).variant(ToggleVariant::Outline)
            .on_change(cx.listener(|this,next: &Selection<u8>,_,cx| {this.changes+=1;if !this.reject {this.selection=next.clone();}cx.notify();}));
        for value in 0..3u8 {
            group=group.item(ToggleGroupItem::new(("choice",value as usize),value)
                .accessibility_label(format!("Option {value}")).disabled(value==1)
                .child(div().size(px(8.)).debug_selector(move ||format!("choice-{value}"))));
        }
        div().id("parent").flex().items_start().tab_group()
            .on_click(cx.listener(|this,_,_,_|this.parent_clicks+=1)).child(group)
    }
}
fn state(selection: Selection<u8>, orientation: Orientation) -> Harness {
    Harness {selection,orientation,disabled:false,reject:false,changes:0,parent_clicks:0}
}
#[gpui::test]
fn group_reuses_toggle_surfaces_without_changing_single_selection_and_roving_focus(cx: &mut TestAppContext) {
    cx.update(|cx|theme::install(cx).unwrap());
    let(view,cx)=cx.add_window_view(|_,_|state(Selection::Single(Some(0)),Orientation::Horizontal));
    cx.update(|window,cx|window.draw(cx).clear(cx));
    let target = cx.debug_bounds("choice-0").unwrap().center();
    cx.simulate_click(target,Modifiers::default());
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx|assert_eq!(view.read(cx).selection,Selection::Single(None)));
    cx.simulate_key_press("right");
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx|assert_eq!(view.read(cx).changes,1));
    cx.simulate_key_press("space");
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx|assert_eq!(view.read(cx).selection,Selection::Single(Some(2))));
    cx.simulate_key_press("home");cx.simulate_key_press("enter");
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx|{assert_eq!(view.read(cx).selection,Selection::Single(Some(0)));view.update(cx,|this,cx|{this.reject=true;cx.notify();});});
    cx.update(|window,cx|window.draw(cx).clear(cx));
    let target = cx.debug_bounds("choice-2").unwrap().center();
    cx.simulate_click(target,Modifiers::default());
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx|{assert_eq!(view.read(cx).selection,Selection::Single(Some(0)));assert_eq!(view.read(cx).changes,4);assert_eq!(view.read(cx).parent_clicks,0);});
}
#[gpui::test]
fn group_multiple_vertical_and_disabled_keep_the_native_contract(cx: &mut TestAppContext) {
    cx.update(|cx|theme::install(cx).unwrap());
    let(view,cx)=cx.add_window_view(|_,_|state(Selection::Multiple(vec![0]),Orientation::Vertical));
    cx.update(|window,cx|window.draw(cx).clear(cx));
    let target = cx.debug_bounds("choice-2").unwrap().center();
    cx.simulate_click(target,Modifiers::default());
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx|assert_eq!(view.read(cx).selection,Selection::Multiple(vec![0,2])));
    cx.simulate_key_press("up");cx.simulate_key_press("space");
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx|{assert_eq!(view.read(cx).selection,Selection::Multiple(vec![2]));view.update(cx,|this,cx|{this.disabled=true;cx.notify();});});
    cx.update(|window,cx|window.draw(cx).clear(cx));
    let target = cx.debug_bounds("choice-0").unwrap().center();
    cx.simulate_click(target,Modifiers::default());
    cx.simulate_key_press("enter");
    cx.update(|window,cx|window.draw(cx).clear(cx));
    cx.update(|_,cx|{assert_eq!(view.read(cx).changes,2);assert_eq!(view.read(cx).parent_clicks,0);});
}
#[gpui::test]
fn group_density_and_zero_gap_do_not_add_unrequested_frames(cx: &mut TestAppContext) {
    struct Layout;
    impl Render for Layout {
        fn render(&mut self,_: &mut Window,_: &mut Context<Self>)->impl IntoElement {
            div().flex().items_start().gap(px(12.)).children([false,true].map(|joined| {
                div().flex().debug_selector(move||if joined {"joined".into()} else {"separated".into()})
                    .child(ToggleGroup::new(if joined {"join"} else {"separate"},Selection::Single(Some(0u8)))
                        .spacing(if joined {0.} else {2.}).variant(ToggleVariant::Outline)
                        .item(ToggleGroupItem::new("a",0).icon_only(true).child(div().size(px(8.)).debug_selector(move||if joined {"joined-glyph".into()} else {"normal-glyph".into()})))
                        .item(ToggleGroupItem::new("b",1).child("Two")))
            }))
        }
    }
    cx.update(|cx|theme::install(cx).unwrap());
    let(_,cx)=cx.add_window_view(|_,_|Layout);
    for(size,height)in[(theme::SizeSetting::Default,36.),(theme::SizeSetting::Compact,28.)] {
        cx.update(|_,cx|{let mut palette=theme::ThemePalette::current(cx).clone();std::sync::Arc::make_mut(palette.components.as_mut().unwrap()).size=size;palette.apply(cx);});
        cx.update(|window,cx|window.draw(cx).clear(cx));
        let separate=cx.debug_bounds("separated").unwrap();let joined=cx.debug_bounds("joined").unwrap();
        assert_eq!(separate.size.height,px(height));assert_eq!(joined.size.height,px(height));
        assert_eq!(separate.center().y,cx.debug_bounds("normal-glyph").unwrap().center().y);
        assert_eq!(joined.center().y,cx.debug_bounds("joined-glyph").unwrap().center().y);
    }
}

#[gpui::test]
fn selection_text_color_is_independent_of_outline_and_follows_the_theme(cx: &mut TestAppContext) {
    use std::{cell::RefCell, rc::Rc};
    struct Colors(Rc<RefCell<[Option<gpui::Hsla>; 4]>>);
    impl Render for Colors {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().children([ToggleVariant::Default, ToggleVariant::Outline].into_iter().enumerate().map(|(variant_index,variant)| {
                let mut group = ToggleGroup::new(("colors",variant_index),Selection::Single(Some(1u8))).variant(variant);
                for value in 0..2u8 {
                    let observed = self.0.clone();
                    let index = variant_index * 2 + value as usize;
                    group = group.item(ToggleGroupItem::new(("color",index),value).child(
                        gpui::canvas(move |_,window,_| { observed.borrow_mut()[index] = Some(window.text_style().color); },|_,_,_,_|{}).size(px(8.))
                    ));
                }
                group
            }))
        }
    }
    cx.update(|cx|theme::install(cx).unwrap());
    let observed = Rc::new(RefCell::new([None;4]));
    let (_,cx) = cx.add_window_view({let observed=observed.clone();move |_,_|Colors(observed)});
    for scheme in [kinu_ui::ColorScheme::Light,kinu_ui::ColorScheme::Dark] {
        let expected = cx.update(|window,cx|{
            kinu_ui::ColorScheme::set_override(Some(scheme),cx);
            let colors=theme::Theme::current(window,cx);
            [Some(gpui::Hsla::from(colors.muted_foreground)),Some(gpui::Hsla::from(colors.foreground))]
        });
        cx.update(|window,cx|window.draw(cx).clear(cx));
        assert_eq!(*observed.borrow(),[expected[0],expected[1],expected[0],expected[1]]);
    }
}
