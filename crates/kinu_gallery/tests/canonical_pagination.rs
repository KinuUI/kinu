pub use kinu_gallery_theme as theme;
use kinu_gallery_components::ui::pagination::{Pagination, PageState, pagination_link, pagination_previous, pagination_next, pagination_ellipsis};
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px, size};
struct Layout;
impl Render for Layout {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let previous=pagination_previous("prev","https://example.com/1","Previous",window,cx).debug_selector(||"previous".into());
        let first=pagination_link("one","https://example.com/1","1",PageState::Other,window,cx).debug_selector(||"page".into());
        let current=pagination_link("two","https://example.com/2","2",PageState::Current,window,cx);
        let next=pagination_next("next","https://example.com/3","Next",window,cx).debug_selector(||"next".into());
        let ellipsis=pagination_ellipsis(window,cx).debug_selector(||"ellipsis".into());
        div().w_full().child(Pagination::new("pages").item(previous).item(first).item(current).item(ellipsis).item(next))
    }
}
#[gpui::test]
fn links_share_density_and_alignment_and_narrow_directional_links_remain_square(cx: &mut TestAppContext) {
    cx.update(|cx|theme::install(cx).unwrap());
    let(_,cx)=cx.add_window_view(|_,_|Layout);
    for density in [theme::SizeSetting::Default,theme::SizeSetting::Compact] {
        cx.update(|_,cx|{let mut palette=theme::ThemePalette::current(cx).clone();std::sync::Arc::make_mut(palette.components.as_mut().unwrap()).size=density;palette.apply(cx);});
        let height=if density==theme::SizeSetting::Default {36.} else {28.};
        for width in [1000.,480.] {
            cx.simulate_resize(size(px(width),px(500.)));
            cx.update(|window,cx|window.draw(cx).clear(cx));
            let page=cx.debug_bounds("page").unwrap();
            assert_eq!(page.size,size(px(height),px(height)));
            for name in ["previous","next","ellipsis"] {
                let bounds=cx.debug_bounds(name).unwrap();
                assert_eq!(bounds.size.height,px(height));assert_eq!(bounds.center().y,page.center().y);
                if width<640. || name=="ellipsis" {assert_eq!(bounds.size.width,px(height),"{name}: viewport {width}, density {density:?}");}
            }
        }
    }
}
