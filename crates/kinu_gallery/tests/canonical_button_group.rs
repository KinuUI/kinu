pub use kinu_gallery_theme as theme;
use kinu_gallery_components::ui::{button::{Button,ButtonVariant},button_group::ButtonGroup};
use gpui::{Context,IntoElement,ParentElement,Render,Styled,TestAppContext,Window,px};
struct Layout { vertical: bool }
impl Render for Layout {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let group=ButtonGroup::new("group");
        let group=if self.vertical {group.vertical()} else {group};
        group.child(Button::new("first").variant(ButtonVariant::Outline).label("First").w(px(100.)).bg(gpui::rgb(0x123456)))
            .child(Button::new("last").variant(ButtonVariant::Outline).label("Last").w(px(100.)).bg(gpui::rgb(0x654321)))
    }
}
#[gpui::test]
fn group_edges_join_once_in_both_orientations_and_densities(cx: &mut TestAppContext) {
    cx.update(|cx|{theme::install(cx).unwrap();cx.set_reduce_motion(true);});
    let(view,cx)=cx.add_window_view(|_,_|Layout {vertical:false});
    for density in [theme::SizeSetting::Default,theme::SizeSetting::Compact] {
        cx.update(|_,cx|{let mut palette=theme::ThemePalette::current(cx).clone();std::sync::Arc::make_mut(palette.components.as_mut().unwrap()).size=density;palette.apply(cx);});
        let height=if density==theme::SizeSetting::Default {36.} else {28.};
        for vertical in [false,true] {
            view.update(cx,|view,cx|{view.vertical=vertical;cx.notify();});
            cx.update(|window,cx|{
                window.draw(cx).clear(cx);
                let quads=window.painted_quads();
                let mut borders=quads.iter().filter(|q|q.border_widths.right.0>0.).collect::<Vec<_>>();
                borders.dedup_by(|a,b|a.bounds==b.bounds);
                assert_eq!(borders.len(),2,"Each grouped outlined surface has one explicit border");
                if vertical { assert_eq!(borders.iter().filter(|q|q.border_widths.top.0>0.).count(),1); } else { assert_eq!(borders.iter().filter(|q|q.border_widths.left.0>0.).count(),1); }
                let first=quads.iter().find(|q|q.background.as_solid()==Some(gpui::rgb(0x123456).into())).unwrap();
                let last=quads.iter().find(|q|q.background.as_solid()==Some(gpui::rgb(0x654321).into())).unwrap();
                let scale=window.scale_factor();
                assert_eq!(first.bounds.size.width.0/scale,100.);
                assert_eq!(first.bounds.size.height.0/scale,height);
                assert!(first.corner_radii.top_left.0>0.);
                assert!(last.corner_radii.bottom_right.0>0.);
                if vertical {
                    assert_eq!(last.bounds.origin.y.0/scale-first.bounds.origin.y.0/scale,height);
                    assert_eq!(first.corner_radii.bottom_left.0,0.);assert_eq!(first.corner_radii.bottom_right.0,0.);
                    assert_eq!(last.corner_radii.top_left.0,0.);assert_eq!(last.corner_radii.top_right.0,0.);
                } else {
                    assert_eq!(last.bounds.origin.x.0/scale-first.bounds.origin.x.0/scale,100.);
                    assert_eq!(first.corner_radii.top_right.0,0.);assert_eq!(first.corner_radii.bottom_right.0,0.);
                    assert_eq!(last.corner_radii.top_left.0,0.);assert_eq!(last.corner_radii.bottom_left.0,0.);
                }
            });
        }
    }
}
