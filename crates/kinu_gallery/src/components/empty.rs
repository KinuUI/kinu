use crate::theme::Theme;
use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::empty::{Empty, EmptyMediaVariant};
use crate::ui::icon::{Icon, IconName};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

pub struct BasicEmptyExample;
impl BasicEmptyExample {
    pub fn new() -> Self {
        Self
    }
}
impl Render for BasicEmptyExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        div().w_full().h(px(384.)).flex().child(
            Empty::new()
                .media(EmptyMediaVariant::Icon, Icon::new(IconName::FolderCode))
                .title("No Projects Yet")
                .description("You haven't created any projects yet. Get started by creating your first project.")
                .content(div().flex().items_center().justify_center().gap(px(8.))
                    .child(Button::new("create-project").label("Create Project"))
                    .child(Button::new("import-project").variant(ButtonVariant::Outline).label("Import Project")))
                .child(Button::new("learn-more").variant(ButtonVariant::Link).size(ButtonSize::Sm).text_color(theme.muted_foreground)
                    .label("Learn More").icon_end(Icon::new(IconName::ArrowUpRight)))
        )
    }
}
