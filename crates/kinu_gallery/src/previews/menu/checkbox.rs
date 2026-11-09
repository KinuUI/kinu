use gpui::{
    Context, Div, Hsla, IntoElement, Oklcha, Render, StyleRefinement, Window, div, hsla,
    prelude::*, px, svg,
};
use kinu_ui::{
    Button, ColorScheme, Menu, MenuChoice, MenuChoiceState, MenuChoices, PopupAlign, Selection,
};

const CARET: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M12 6H4l4 4.5z"/></svg>"#;
const CHECK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor"><path d="m2.5 8.5 4 4 7-9"/></svg>"#;

#[derive(Clone, Copy, PartialEq)]
enum WorkspaceSetting {
    Minimap,
    Search,
    Sidebar,
}
pub struct CheckboxMenu {
    open: bool,
    selection: Selection<WorkspaceSetting>,
}
impl CheckboxMenu {
    pub fn new() -> Self {
        Self {
            open: false,
            selection: Selection::Multiple(vec![
                WorkspaceSetting::Minimap,
                WorkspaceSetting::Search,
            ]),
        }
    }
}
fn neutral(lightness: f64) -> Hsla {
    Oklcha::new(lightness, 0., 0., 1.).into()
}
fn row(
    state: MenuChoiceState,
    foreground: Hsla,
    background: Hsla,
    disabled: Hsla,
) -> StyleRefinement {
    let mut style = div()
        .mx(px(4.))
        .pl(px(6.))
        .pr(px(28.))
        .py(px(8.))
        .text_size(px(14.))
        .line_height(px(16.))
        .bg(if state.highlighted {
            foreground
        } else {
            background
        })
        .text_color(if state.disabled {
            disabled
        } else if state.highlighted {
            background
        } else {
            foreground
        });
    style.style().clone()
}
fn contents(state: MenuChoiceState, label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().size(px(16.)).flex_none().when(state.checked, |slot| {
            slot.child(svg().data(CHECK.as_bytes()).size(px(16.)))
        }))
        .child(label)
}
impl Render for CheckboxMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = ColorScheme::current(window, cx) == ColorScheme::Dark;
        let foreground = neutral(if dark { 1. } else { 0.145 });
        let background = neutral(if dark { 0.145 } else { 1. });
        let hover = neutral(if dark { 0.269 } else { 0.97 });
        let active = neutral(if dark { 0.371 } else { 0.922 });
        let disabled = neutral(if dark { 0.708 } else { 0.556 });
        let trigger = Button::new("workspace-settings-trigger")
            .accessibility_label("Workspace")
            .h(px(32.))
            .pl(px(12.))
            .pr(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .border_1()
            .border_color(foreground)
            .bg(if self.open { hover } else { background })
            .text_color(foreground)
            .text_size(px(14.))
            .font_weight(gpui::FontWeight::NORMAL)
            .line_height(gpui::relative(1.))
            .whitespace_nowrap()
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active))
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_offset(px(-1.))
                    .outline_color(foreground)
            })
            .child("Workspace")
            .child(svg().data(CARET.as_bytes()).size(px(16.)).flex_none());
        let panel = div()
            .flex()
            .flex_col()
            .py(px(4.))
            .border_1()
            .border_color(foreground)
            .bg(background)
            .text_color(foreground)
            .when(!dark, |panel| {
                panel.shadow(vec![gpui::BoxShadow::new(
                    px(4.),
                    px(4.),
                    hsla(0., 0., 0., 0.12),
                )])
            });
        let selection_view = cx.entity().downgrade();
        let mut choices = MenuChoices::new("workspace-settings-choices", self.selection.clone())
            .on_value_change(move |selection, _, cx| {
                let _ = selection_view.update(cx, |view, cx| {
                    view.selection = selection.clone();
                    cx.notify();
                });
            });
        for (index, (value, label)) in [
            (WorkspaceSetting::Minimap, "Minimap"),
            (WorkspaceSetting::Search, "Search"),
            (WorkspaceSetting::Sidebar, "Sidebar"),
        ]
        .into_iter()
        .enumerate()
        {
            choices = choices.item(
                MenuChoice::new(("choice", index), value, label)
                    .content_with_state(move |state| contents(state, label))
                    .state_style(move |state| row(state, foreground, background, disabled)),
            );
        }
        let open_view = cx.entity().downgrade();
        Menu::<()>::new("workspace-settings", self.open)
            .trigger(trigger)
            .content(panel)
            .align(PopupAlign::Start)
            .side_offset(px(8.))
            .choices(choices)
            .on_open_change(move |open, _, _, cx| {
                let _ = open_view.update(cx, |view, cx| {
                    view.open = open;
                    cx.notify();
                });
            })
    }
}
