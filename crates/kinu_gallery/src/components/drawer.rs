use crate::theme::Theme;
use crate::ui::utils::presentation::ComponentTheme;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::drawer::{DrawerEdge, PopupActions, drawer, drawer_footer, drawer_header};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct BasicDrawerExample {
    open: bool,
}
impl BasicDrawerExample {
    pub fn new() -> Self {
        Self { open: false }
    }
}
impl Render for BasicDrawerExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actions = PopupActions::new();
        let close = actions.clone();
        let view = cx.entity().downgrade();
        let edge = DrawerEdge::Bottom;
        let theme = Theme::current(window, cx);
        let tokens = ComponentTheme::current(cx);
        let trigger = Button::new("open-drawer")
            .variant(ButtonVariant::Secondary)
            .label("Open Drawer")
            .into_primitive(window, cx);
        let content = div()
            .child(drawer_header(
                "drawer-heading",
                "Drawer",
                "Drawer with a swipe handle.",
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
        drawer(
            "example-drawer",
            self.open,
            edge,
            trigger,
            content,
            window,
            cx,
        )
        .title("Drawer")
        .description("Drawer with a swipe handle.")
        .actions(actions)
        .on_open_change(move |open, _, _, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |this, cx| {
                    this.open = open;
                    cx.notify();
                });
            }
        })
    }
}
