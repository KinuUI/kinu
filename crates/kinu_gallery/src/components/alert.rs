use crate::ui::alert::Alert;
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct BasicAlertExample;
impl BasicAlertExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicAlertExample {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(576.)).child(
            Alert::new("heads-up")
                .icon(Icon::new(IconName::Terminal))
                .title("Heads up!")
                .description("You can add components to your app using the CLI."),
        )
    }
}
