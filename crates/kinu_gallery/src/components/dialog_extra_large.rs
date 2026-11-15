use crate::ui::button::{Button, ButtonVariant};
use crate::ui::dialog::{DialogSize, DialogStyle, dialog, dialog_footer, dialog_header_with_tokens as dialog_header};
use crate::ui::utils::presentation::{ControlSize, ComponentTheme};
use gpui::{Context, IntoElement, ParentElement, Render, Window, div};

pub struct ExtraLargeDialogPreview {
    open: bool,
}
impl ExtraLargeDialogPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { open: false }
    }
}
impl Render for ExtraLargeDialogPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tokens = ComponentTheme::current(cx);
        tokens.size = ControlSize::Default;
        let mut style = DialogStyle::new(tokens.clone());
        style.size = DialogSize::ExtraLarge;
        let trigger = Button::new("open-dialog")
            .tokens(tokens.clone())
            .variant(ButtonVariant::Tertiary)
            .label("Open dialog")
            .into_primitive(window, cx);
        let content = div()
            .child(dialog_header(
                "Create teamspace",
                "Add a new teamspace to organize your projects and collaborate with your team.",
                tokens.clone(),
                window,
                cx,
            ))
            .child(
                dialog_footer()
                    .child(
                        Button::new("cancel")
                            .tokens(tokens.clone())
                            .variant(ButtonVariant::Ghost)
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("create")
                            .tokens(tokens.clone())
                            .label("Create")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open = false;
                                cx.notify();
                            })),
                    ),
            );
        let owner = cx.entity().downgrade();
        dialog(
            "teamspace-dialog",
            self.open,
            content,
            style.clone(),
            window,
            cx,
        )
        .trigger(trigger)
        .title("Create teamspace")
        .description(
            "Add a new teamspace to organize your projects and collaborate with your team.",
        )
        .on_open_change(move |open, _, _, cx| {
            if let Some(owner) = owner.upgrade() {
                owner.update(cx, |this, cx| {
                    this.open = open;
                    cx.notify();
                });
            }
        })
    }
}
