use gpui::{
    Bounds, Context, IntoElement, Pixels, Render, ScaledPixels, StyleRefinement, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px, size,
};
use kinu_gallery_components::ui::{
    card::{Card, CardGroup, CardHeaderStyle, CardOrientation, CardStack, CardStackItem},
    utils::presentation::{ControlSize, ComponentTheme},
    icon::{Icon, IconName},
};
use std::{cell::Cell, rc::Rc, time::Duration};
#[path = "support/view.rs"]
pub mod view;

#[derive(Clone, Copy, Debug)]
enum CardLayout {
    Stack,
    Column,
}
struct StackProbe {
    layout: CardLayout,
    visible: [bool; 3],
    bounds: Rc<Cell<Bounds<Pixels>>>,
}
fn tag(index: usize) -> gpui::Hsla {
    gpui::rgb([0xF00021, 0x00F023, 0x0021F0][index]).into()
}
impl Render for StackProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let mut compact = tokens.clone();
        compact.size = ControlSize::Compact;
        let mut pile = CardStack::new("probe-stack", px(64.), tokens.clone()).expand_on_hover(true);
        let mut column = div().flex().flex_col().gap(px(4.));
        for (index, title) in ["Sidebar is here", "500 stars", "Motion guidelines"]
            .into_iter()
            .enumerate()
        {
            let card = Card::new(("probe-card", index), title)
                .tokens(compact.clone())
                .description_content(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .child("Three spring tiers, one page"),
                )
                .header_style(CardHeaderStyle {
                    layout: StyleRefinement::default().py(px(12.)),
                    text: StyleRefinement::default().gap(px(2.)),
                    title: StyleRefinement::default().truncate().bg(tag(index)),
                })
                .media(
                    div()
                        .size(px(32.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(IconName::Play).size(18.)),
                )
                .href("https://fluidfunctionalism.com/docs/sidebar")
                .on_dismiss(|_, _| {})
                .min_h_0()
                .pl(px(10.))
                .rounded(px(12.))
                .overflow_hidden();
            let content = CardGroup::new(("probe-inline", index))
                .orientation(CardOrientation::Inline)
                .fluid_hover(false)
                .tokens(compact.clone())
                .w_full()
                .card(card)
                .into_any_element();
            match self.layout {
                CardLayout::Column => {
                    if self.visible[index] {
                        column = column.child(content);
                    }
                }
                CardLayout::Stack => {
                    pile = pile.item(CardStackItem::new(
                        ("probe-item", index),
                        self.visible[index],
                        content,
                    ));
                }
            }
        }
        let bounds = self.bounds.clone();
        let content = match self.layout {
            CardLayout::Column => column.into_any_element(),
            CardLayout::Stack => pile.into_any_element(),
        };
        div().p(px(40.)).w(px(320.)).child(
            div()
                .w(px(240.))
                .on_prepainted(move |rect, _, _| bounds.set(rect))
                .child(content),
        )
    }
}
fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}
fn title_bounds(window: &Window, index: usize) -> Bounds<ScaledPixels> {
    window
        .painted_quads()
        .iter()
        .filter(|quad| quad.background.as_solid() == Some(tag(index)))
        .min_by(|left, right| {
            (left.bounds.size.width.0 * left.bounds.size.height.0)
                .total_cmp(&(right.bounds.size.width.0 * right.bounds.size.height.0))
        })
        .map(|quad| quad.bounds.intersect(&quad.content_mask.bounds))
        .expect("title background must remain painted")
}
fn visible_glyphs(window: &Window, bounds: Bounds<ScaledPixels>) -> usize {
    window
        .painted_monochrome_sprites()
        .iter()
        .filter(|sprite| {
            !sprite
                .bounds
                .intersect(&sprite.content_mask.bounds)
                .intersect(&bounds)
                .is_empty()
        })
        .count()
        + window
            .painted_subpixel_sprites()
            .iter()
            .filter(|sprite| {
                !sprite
                    .bounds
                    .intersect(&sprite.content_mask.bounds)
                    .intersect(&bounds)
                    .is_empty()
            })
            .count()
}
fn probe_cards(layout: CardLayout, cx: &TestAppContext) {
    let mut raster = view::text_context(cx);
    raster.update(|cx| {
        view::install_theme(cx);
        cx.set_reduce_motion(false);
    });
    let (entity, cx) = raster.add_window_view(|_, _| StackProbe {
        layout,
        visible: [true; 3],
        bounds: Rc::new(Cell::new(Bounds::default())),
    });
    cx.simulate_resize(size(px(600.), px(700.)));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    entity.update(cx, |state, cx| {
        state.visible[0] = false;
        cx.notify();
    });
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(500));
    draw(cx);
    let hover_point = match layout {
        CardLayout::Stack => entity.read_with(cx, |state, _| state.bounds.get().center()),
        CardLayout::Column => cx.update(|window, _| {
            let point = title_bounds(window, 2).center();
            gpui::point(
                px(point.x.0 / window.scale_factor()),
                px(point.y.0 / window.scale_factor()),
            )
        }),
    };
    cx.simulate_mouse_move(hover_point, None, Default::default());
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(500));
    draw(cx);
    for phase in ["settled", "cached"] {
        cx.update(|window, _| {
            for index in [1, 2] {
                let bounds = title_bounds(window, index);
                assert!(
                    !bounds.is_empty(),
                    "{layout:?} {phase}: card {index} title is clipped"
                );
                assert!(
                    visible_glyphs(window, bounds) > 0,
                    "{layout:?} {phase}: card {index} title glyphs disappeared inside {bounds:?}"
                );
            }
        });
        draw(cx);
    }
}
#[gpui::test]
fn flow_card_stack_titles_after_front_removal_and_fan(cx: &mut TestAppContext) {
    probe_cards(CardLayout::Stack, cx);
}
#[gpui::test]
fn flow_card_column_titles_after_front_removal_and_title_hover(cx: &mut TestAppContext) {
    probe_cards(CardLayout::Column, cx);
}

#[derive(Clone, Copy, Debug)]
enum TextTransform {
    Identity,
    Translated,
    ScaledAndTranslated,
    OutsideClip,
}
struct TranslatedTextProbe {
    transform: TextTransform,
}
impl Render for TranslatedTextProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (top, translation, scale) = match self.transform {
            TextTransform::Identity => (0., 0., 1.),
            TextTransform::Translated => (100., -100., 1.),
            TextTransform::ScaledAndTranslated => (100., -100., 0.5),
            TextTransform::OutsideClip => (240., 0., 1.),
        };
        div().p(px(40.)).child(
            div()
                .relative()
                .w(px(240.))
                .h(px(160.))
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top(px(top))
                        .translate_y(px(translation))
                        .scale(scale)
                        .w(px(200.))
                        .h(px(32.))
                        .overflow_hidden()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.))
                                .line_height(px(24.))
                                .text_color(gpui::white())
                                .bg(tag(2))
                                .child("Motion guidelines"),
                        ),
                ),
        )
    }
}
fn probe_transformed_text(transform: TextTransform, cx: &TestAppContext) {
    let mut raster = view::text_context(cx);
    raster.update(|cx| view::install_theme(cx));
    let (_, cx) = raster.add_window_view(|_, _| TranslatedTextProbe { transform });
    cx.simulate_resize(size(px(600.), px(700.)));
    draw(cx);
    cx.update(|window, _| match transform {
        TextTransform::OutsideClip => {
            assert!(
                window.painted_monochrome_sprites().is_empty(),
                "fully clipped glyphs must not be painted"
            );
            assert!(
                window.painted_subpixel_sprites().is_empty(),
                "fully clipped subpixel glyphs must not be painted"
            );
        }
        _ => {
            let bounds = title_bounds(window, 2);
            assert!(
                !bounds.is_empty(),
                "{transform:?}: title must intersect its clip"
            );
            assert!(
                visible_glyphs(window, bounds) > 0,
                "{transform:?}: visible title was culled at {bounds:?}"
            );
        }
    });
}
#[gpui::test]
fn text_clip_preserves_untransformed_glyphs(cx: &mut TestAppContext) {
    probe_transformed_text(TextTransform::Identity, cx);
}
#[gpui::test]
fn text_clip_preserves_translated_glyphs(cx: &mut TestAppContext) {
    probe_transformed_text(TextTransform::Translated, cx);
}
#[gpui::test]
fn text_clip_preserves_scaled_translated_glyphs(cx: &mut TestAppContext) {
    probe_transformed_text(TextTransform::ScaledAndTranslated, cx);
}
#[gpui::test]
fn text_clip_culls_fully_hidden_glyphs(cx: &mut TestAppContext) {
    probe_transformed_text(TextTransform::OutsideClip, cx);
}

struct ClickableSurfaceProbe {
    activations: Rc<Cell<usize>>,
}
impl Render for ClickableSurfaceProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let activations = self.activations.clone();
        div().p(px(40.)).child(
            Card::new("clickable-custom-surface", "Aurora 2 is here")
                .description("See what changed")
                .tokens(ComponentTheme::current(cx))
                .href("https://fluidfunctionalism.com/docs/sidebar")
                .on_click(move |_, _| activations.set(activations.get() + 1))
                .surface_style(kinu_gallery_components::ui::card::CardSurfaceStyle {
                    rest: StyleRefinement::default().bg(gpui::rgb(0x013579)),
                    hovered: StyleRefinement::default().bg(gpui::rgb(0x975310)),
                })
                .w(px(240.))
                .h(px(120.)),
        )
    }
}
#[gpui::test]
fn standalone_clickable_card_uses_one_custom_surface_hover(cx: &mut TestAppContext) {
    let mut raster = view::text_context(cx);
    raster.update(|cx| {
        view::install_theme(cx);
        cx.set_reduce_motion(true);
    });
    let activations = Rc::new(Cell::new(0));
    let (_, cx) = raster.add_window_view(|_, _| ClickableSurfaceProbe {
        activations: activations.clone(),
    });
    cx.simulate_resize(size(px(640.), px(400.)));
    cx.update(|window, _| window.activate_window());
    cx.simulate_mouse_move(
        gpui::point(px(500.), px(300.)),
        None,
        gpui::Modifiers::default(),
    );
    draw(cx);
    cx.update(|window, _| {
        assert!(
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.background.as_solid() == Some(gpui::rgb(0x013579).into())),
            "The explicit callout rest surface must be painted"
        )
    });
    cx.simulate_mouse_move(
        gpui::point(px(100.), px(80.)),
        None,
        gpui::Modifiers::default(),
    );
    draw(cx);
    draw(cx);
    cx.update(|window, _| {
        assert!(
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.background.as_solid() == Some(gpui::rgb(0x975310).into())),
            "The explicit callout hover surface must override generic clickable hover"
        );
    });
    cx.simulate_click(gpui::point(px(100.), px(80.)), gpui::Modifiers::default());
    draw(cx);
    assert_eq!(
        activations.get(),
        1,
        "The full-card native link must retain one activation"
    );
    cx.simulate_mouse_move(
        gpui::point(px(500.), px(300.)),
        None,
        gpui::Modifiers::default(),
    );
    draw(cx);
    draw(cx);
    cx.update(|window, _| {
        assert!(
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.background.as_solid() == Some(gpui::rgb(0x013579).into())),
            "Leaving restores the explicit rest surface"
        )
    });
}


#[gpui::test]
fn flow_card_stack_hover_motion_starts_after_idle_instead_of_consuming_it(cx: &mut TestAppContext) {
    let mut raster = view::text_context(cx);
    raster.update(|cx| { view::install_theme(cx); cx.set_reduce_motion(false); });
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let (_, cx) = raster.add_window_view(|_, _| StackProbe {
        layout: CardLayout::Stack, visible: [true; 3], bounds: bounds.clone(),
    });
    cx.simulate_resize(size(px(600.), px(700.)));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    draw(cx);
    cx.executor().advance_clock(Duration::from_secs(2));
    draw(cx);
    let collapsed = bounds.get().size.height;
    let expanded = (collapsed - px(24.)) * 3. + px(8.);
    cx.executor().advance_clock(Duration::from_secs(30));
    cx.simulate_mouse_move(bounds.get().center(), None, Default::default());
    draw(cx);
    assert!((bounds.get().size.height - collapsed).abs() < px(0.1),
        "Idle time must not advance a newly selected hover target: collapsed={collapsed:?}, actual={:?}", bounds.get());
    cx.executor().advance_clock(Duration::from_millis(40));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    draw(cx);
    assert!(bounds.get().size.height > collapsed && bounds.get().size.height < expanded,
        "40ms must show an intermediate expansion: collapsed={collapsed:?}, expanded={expanded:?}, actual={:?}", bounds.get());
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    draw(cx);
    assert!((bounds.get().size.height - expanded).abs() < px(0.1));
    cx.executor().advance_clock(Duration::from_secs(30));
    cx.simulate_mouse_move(gpui::point(px(5.), px(5.)), None, Default::default());
    draw(cx);
    assert!((bounds.get().size.height - expanded).abs() < px(0.1), "Leaving after idle must start from the expanded height");
    cx.executor().advance_clock(Duration::from_millis(40));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    draw(cx);
    assert!(bounds.get().size.height > collapsed && bounds.get().size.height < expanded);
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    draw(cx);
    assert!((bounds.get().size.height - collapsed).abs() < px(0.1));
}

#[gpui::test]
fn flow_card_stack_front_removal_after_idle_preserves_the_starting_pose(cx: &mut TestAppContext) {
    let mut raster = view::text_context(cx);
    raster.update(|cx| { view::install_theme(cx); cx.set_reduce_motion(false); });
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let (entity, cx) = raster.add_window_view(|_, _| StackProbe {
        layout: CardLayout::Stack, visible: [true; 3], bounds: bounds.clone(),
    });
    cx.simulate_resize(size(px(600.), px(700.)));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    draw(cx);
    cx.executor().advance_clock(Duration::from_secs(2));
    draw(cx);
    let height = bounds.get().size.height;
    let rear = cx.update(|window, _| title_bounds(window, 2));
    cx.executor().advance_clock(Duration::from_secs(30));
    entity.update(cx, |state, cx| { state.visible[0] = false; cx.notify(); });
    draw(cx);
    assert!((bounds.get().size.height - height).abs() < px(0.1), "Dismissal must not consume preceding idle time");
    cx.update(|window, _| {
        let current = title_bounds(window, 2);
        assert!((current.center().y.0 - rear.center().y.0).abs() < 0.1,
            "Promoted cards must start from their previous pose: before={rear:?}, after={current:?}");
    });
    cx.executor().advance_clock(Duration::from_millis(40));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    draw(cx);
    assert!(bounds.get().size.height < height && bounds.get().size.height > height - px(12.));
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    draw(cx);
    assert!((bounds.get().size.height - (height - px(12.))).abs() < px(0.1));
}


struct BannerGeometryProbe { dismiss_on_hover: bool }
impl Render for BannerGeometryProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let card = Card::new("banner-geometry", "Banner")
            .tokens(tokens.clone()).w_full().min_h_0()
            .image_style(StyleRefinement::default().aspect_ratio(2.).max_h(px(112.)))
            .image(div().size_full().bg(tag(0)))
            .dismiss_on_hover(self.dismiss_on_hover).on_dismiss(|_, _| {});
        div().p(px(40.)).w(px(320.)).child(
            CardStack::new("banner-stack", px(180.), tokens)
                .item(CardStackItem::new("banner", true, card)),
        )
    }
}
#[gpui::test]
fn flow_sidebar_banner_image_fills_its_card_under_the_height_cap(cx: &mut TestAppContext) {
    cx.update(view::install_theme);
    let (_, cx) = cx.add_window_view(|_, _| BannerGeometryProbe { dismiss_on_hover: false });
    draw(cx); draw(cx);
    cx.update(|window, _| {
        let image = window.painted_quads().into_iter()
            .find(|quad| quad.background.as_solid() == Some(tag(0))).expect("Image background");
        let scale = window.scale_factor();
        assert!((image.bounds.size.width.0 / scale - 240.).abs() < 0.1, "Image must fill240px card: {:?}", image.bounds);
        assert!((image.bounds.size.height.0 / scale - 112.).abs() < 0.1, "Image height must be capped: {:?}", image.bounds);
    });
}
#[gpui::test]
fn flow_sidebar_banner_dismiss_background_uses_rounded_group_opacity(cx: &mut TestAppContext) {
    cx.update(view::install_theme);
    let (_, cx) = cx.add_window_view(|_, _| BannerGeometryProbe { dismiss_on_hover: true });
    draw(cx); draw(cx);
    cx.update(|window, _| {
        let fills = window.painted_quads_with_mask_depths();
        let (background, depth) = fills.iter().find(|(quad, _)| {
            quad.background.as_solid().is_some_and(|color| (color.a - 0.7).abs() < 0.001)
        }).expect("Dismiss fill must retain its color inside the group-opacity mask");
        assert!(*depth > 0, "Backdrop and fill must share the opacity group");
        assert!(background.corner_radii.top_left.0 > 0., "Dismiss background must use the same rounded shape as its blur");
    });
}
