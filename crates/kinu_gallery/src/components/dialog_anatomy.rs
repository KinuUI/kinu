use crate::ui::dialog::{DialogStyle, dialog, dialog_header};
use gpui::{Context, IntoElement, ParentElement, Render, Window, div};

pub struct FlowDialogAnatomy;
impl FlowDialogAnatomy {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}
impl Render for FlowDialogAnatomy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        dialog(
            "dialog",
            false,
            div().child(dialog_header(
                "Title",
                "Description",
                window,
                cx,
            )),
            DialogStyle::current(cx),
            window,
            cx,
        )
        .title("Title")
        .description("Description")
    }
}
