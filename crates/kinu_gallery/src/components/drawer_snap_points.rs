use crate::theme::Theme;
use crate::ui::utils::presentation::ComponentTheme;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::drawer::{
    DrawerEdge, DrawerSnapPoint, PopupActions, drawer_footer, drawer_header, snapping_drawer,
};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct SnapPointsDrawerExample {
    open: bool,
    active: Option<DrawerSnapPoint>,
}
impl SnapPointsDrawerExample {
    pub fn new() -> Self {
        Self {
            open: false,
            active: Some(DrawerSnapPoint::Length(gpui::rems(31.).into())),
        }
    }
}
impl Render for SnapPointsDrawerExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actions = PopupActions::new();
        let close = actions.clone();
        let view = cx.entity().downgrade();
        let snap_view = view.clone();
        let edge = DrawerEdge::Bottom;
        let theme = Theme::current(window, cx);
        let tokens = ComponentTheme::current(cx);
        let trigger = Button::new("open-drawer")
            .variant(ButtonVariant::Outline)
            .label("Open Snap Drawer")
            .into_primitive(window, cx);
        let content = div()
            .child(drawer_header(
                "drawer-heading",
                "Snap points",
                "Drag the drawer to snap between a compact peek and a near full-height view.",
                edge,
                window,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .p(px(16.))
                    .child(div().h(px(320.)).w_full().rounded(px(tokens.shape.radii(&tokens).item)).bg(theme.hover())),
            )
            .child(
                drawer_footer(window, cx).child(
                    Button::new("close-drawer")
                        .label("Close")
                        .on_click(move |_, window, cx| {
                            close.close(window, cx).expect("Mounted drawer action");
                        }),
                ),
            );
        snapping_drawer(
            "example-drawer",
            self.open,
            edge,
            trigger,
            content,
            vec![
                DrawerSnapPoint::Length(gpui::rems(31.).into()),
                DrawerSnapPoint::Fraction(1.),
            ],
            self.active,
            window,
            cx,
        )
        .title("Snap points")
        .description("Drag the drawer to snap between a compact peek and a near full-height view.")
        .actions(actions)
        .on_snap_change(move |active, _, cx| {
            if let Some(view) = snap_view.upgrade() {
                view.update(cx, |this, cx| {
                    this.active = active;
                    cx.notify();
                });
            }
        })
        .on_open_change(move |open, _, _, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |this, cx| {
                    this.open = open;
                    if open && this.active.is_none() {
                        this.active = Some(DrawerSnapPoint::Length(gpui::rems(31.).into()));
                    }
                    cx.notify();
                });
            }
        })
    }
}
