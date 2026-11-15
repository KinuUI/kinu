pub use kinu_gallery_theme as theme;
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px};
#[gpui::test]
fn empty_slots_keep_visual_order_intrinsic_media_and_application_content(cx: &mut TestAppContext) {
    use kinu_gallery_components::ui::empty::{Empty, EmptyMediaVariant};
    struct Harness;
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty::new()
                .w(px(600.))
                .h(px(384.))
                .child(div().size(px(10.)).debug_selector(|| "empty-footer".into()))
                .content(
                    div()
                        .size(px(10.))
                        .debug_selector(|| "empty-content".into()),
                )
                .description(
                    div()
                        .size(px(10.))
                        .debug_selector(|| "empty-description".into()),
                )
                .title(div().size(px(10.)).debug_selector(|| "empty-title".into()))
                .media(
                    EmptyMediaVariant::Default,
                    div()
                        .w(px(80.))
                        .h(px(20.))
                        .debug_selector(|| "empty-media".into()),
                )
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Harness);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let media = cx.debug_bounds("empty-media").unwrap();
    let title = cx.debug_bounds("empty-title").unwrap();
    let description = cx.debug_bounds("empty-description").unwrap();
    let content = cx.debug_bounds("empty-content").unwrap();
    let footer = cx.debug_bounds("empty-footer").unwrap();
    assert_eq!(media.size.width, px(80.));
    for bounds in [media, title, description, content, footer] {
        assert_eq!(bounds.center().x, px(300.));
    }
    assert!(media.bottom() <= title.top());
    assert!(title.bottom() <= description.top());
    assert!(description.bottom() <= content.top());
    assert!(content.bottom() <= footer.top());
}

#[gpui::test]
fn empty_icon_density_and_caller_override_use_the_same_layout(cx: &mut TestAppContext) {
    use kinu_gallery_components::ui::empty::{Empty, EmptyMediaVariant};
    struct Icons;
    impl Render for Icons {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().w(px(640.)).h(px(384.))
                .child(Empty::new().media(EmptyMediaVariant::Icon,div().debug_selector(|| "default-icon".into())))
                .child(Empty::new().media(EmptyMediaVariant::Icon,div().size(px(18.)).debug_selector(|| "custom-icon".into())))
        }
    }
    cx.update(|cx| theme::install(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Icons);
    for (size, expected) in [(theme::SizeSetting::Default,20.),(theme::SizeSetting::Compact,16.)] {
        cx.update(|_,cx| {
            let mut palette=theme::ThemePalette::current(cx).clone();
            std::sync::Arc::make_mut(palette.components.as_mut().unwrap()).size=size;
            palette.apply(cx);
        });
        cx.update(|window,cx| window.draw(cx).clear(cx));
        let icon=cx.debug_bounds("default-icon").unwrap();
        assert_eq!(icon.size,gpui::size(px(expected),px(expected)));
        assert_eq!(cx.debug_bounds("custom-icon").unwrap().size,gpui::size(px(18.),px(18.)));
    }
}
