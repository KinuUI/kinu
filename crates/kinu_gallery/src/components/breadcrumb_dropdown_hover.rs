use crate::ui::breadcrumb::{Breadcrumb, Step};
use crate::ui::dropdown_menu::{DropdownStyle, dropdown_menu_with_trigger};
use gpui::{Context, IntoElement, Render, Styled, Window};
use kinu_ui::{MenuChoice, MenuChoices, Selection};

#[derive(Clone, PartialEq)]
enum Section {
    Components,
    Systems,
    Blocks,
}
impl Section {
    fn label(&self) -> &'static str {
        match self {
            Self::Components => "Components",
            Self::Systems => "Systems",
            Self::Blocks => "Blocks",
        }
    }
}
pub struct BreadcrumbDropdownHoverPreview {
    open: bool,
    section: Section,
}
impl BreadcrumbDropdownHoverPreview {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            section: Section::Components,
        }
    }
}
impl Render for BreadcrumbDropdownHoverPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.open;
        let section = self.section.clone();
        let change_open = cx.listener(|this, open: &bool, _, cx| {
            this.open = *open;
            cx.notify();
        });
        let select = cx.listener(|this, value: &Selection<Section>, _, cx| {
            match value {
                Selection::Single(Some(section)) => this.section = section.clone(),
                _ => unreachable!("section choice remains a single value"),
            }
            cx.notify();
        });
        Breadcrumb::new("section-trail")
            .step(Step::link("home", "https://example.com/", "Home"))
            .step(Step::menu(
                "section",
                self.section.label(),
                open,
                move |trigger, window, cx| {
                    let mut choices =
                        MenuChoices::new("sections", Selection::Single(Some(section)));
                    for section in [Section::Components, Section::Systems, Section::Blocks] {
                        choices = choices.item(
                            MenuChoice::new(section.label(), section.clone(), section.label())
                                .close_on_activate(true),
                        );
                    }
                    dropdown_menu_with_trigger::<()>(
                        "section-menu",
                        open,
                        trigger,
                        DropdownStyle::current(cx),
                        window,
                        cx,
                    )
                    .open_on_hover(true)
                    .content(gpui::div().w_auto().min_w(gpui::px(128.)))
                    .choices(
                        choices.on_value_change(move |value, window, cx| select(value, window, cx)),
                    )
                    .on_open_change(move |open, _, window, cx| change_open(&open, window, cx))
                },
            ))
            .step(Step::current("page", "Breadcrumb"))
    }
}
