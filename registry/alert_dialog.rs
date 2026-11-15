use crate::theme::Theme;
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, SurfaceLevel, TextRole};
use crate::ui::button::Button;
use crate::ui::dialog;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, Refineable,
    RenderOnce, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, px,
};
use kinu_ui::AlertDialog as AlertDialogPrimitive;
pub use kinu_ui::{DialogOpenChangeReason, PopupActions, PopupBackdrop, PopupMotion};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertDialogSize {
    #[default]
    Default,
    Sm,
}
pub(crate) struct Presentation {
    content: StyleRefinement,
    header: StyleRefinement,
    title: StyleRefinement,
    description: StyleRefinement,
    footer: StyleRefinement,
}
pub(crate) fn presentation(size: AlertDialogSize, window: &Window, cx: &App) -> Presentation {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let compact = tokens.size == ControlSize::Compact;
    let small = size == AlertDialogSize::Sm;
    let wide = f32::from(window.viewport_size().width) >= 640.;
    let title = TextRole::Title.metrics(tokens.size, &tokens);
    let body = TextRole::Body.metrics(tokens.size, &tokens);
    let mut style = dialog::DialogStyle::current(cx);
    style.show_close_button = false;
    style.size = if small { dialog::DialogSize::Small } else { dialog::DialogSize::Large };
    let mut panel = dialog::panel(style, window, cx);
    let content = panel.style().clone().gap(px(if compact { 12. } else { 16. }));
    let header = StyleRefinement::default().flex().flex_col().gap(px(if compact { 4. } else { 6. }));
    let header = if wide && !small { header.items_start().text_left() } else { header.items_center().text_center() };
    let mut footer = dialog::dialog_footer().style().clone();
    footer = if small { footer.grid().grid_cols(2) } else if wide { footer.flex_row() } else { footer.flex_col_reverse() };
    Presentation {
        content,
        header,
        title: StyleRefinement::default().text_size(px(title.size)).line_height(px(title.line_height))
            .font_variations(tokens.typography.semibold.variations()),
        description: StyleRefinement::default().text_size(px(body.size)).line_height(px(body.line_height))
            .text_color(theme.muted_foreground),
        footer,
    }
}

/// A controlled alert dialog with editable surface, header, and action layout.
#[derive(IntoElement)]
pub struct AlertDialog {
    primitive: AlertDialogPrimitive,
    id: ElementId,
    open: bool,
    title: SharedString,
    description: Option<SharedString>,
    trigger: Option<Button>,
    size: AlertDialogSize,
    children: Vec<AnyElement>,
    footer: Vec<AnyElement>,
    style: StyleRefinement,
    content_style: StyleRefinement,
    header_style: StyleRefinement,
    footer_style: StyleRefinement,
}
impl AlertDialog {
    pub fn new(id: impl Into<ElementId>, open: bool, title: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            primitive: AlertDialogPrimitive::new(id.clone(), open),
            id,
            open,
            title: title.into(),
            description: None,
            trigger: None,
            size: AlertDialogSize::Default,
            children: Vec::new(),
            footer: Vec::new(),
            style: StyleRefinement::default(),
            content_style: StyleRefinement::default(),
            header_style: StyleRefinement::default(),
            footer_style: StyleRefinement::default(),
        }
    }
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.trigger = Some(trigger);
        self
    }
    pub fn size(mut self, size: AlertDialogSize) -> Self {
        self.size = size;
        self
    }
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
    pub fn footer(mut self, content: impl IntoElement) -> Self {
        self.footer.push(content.into_any_element());
        self
    }
    pub fn actions(mut self, actions: PopupActions) -> Self {
        self.primitive = self.primitive.actions(actions);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, DialogOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primitive = self.primitive.on_open_change(change);
        self
    }
    pub fn content_style(mut self, style: StyleRefinement) -> Self {
        self.content_style = style;
        self
    }
    pub fn header_style(mut self, style: StyleRefinement) -> Self {
        self.header_style = style;
        self
    }
    pub fn footer_style(mut self, style: StyleRefinement) -> Self {
        self.footer_style = style;
        self
    }
}
impl Styled for AlertDialog {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl ParentElement for AlertDialog {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}
impl RenderOnce for AlertDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = presentation(self.size, window, cx);
        let trigger = self
            .trigger
            .expect("AlertDialog requires a trigger Button")
            .has_popup(Some(gpui::accesskit::HasPopup::Dialog))
            .expanded(self.open)
            .into_primitive(window, cx);
        let mut title = div()
            .id((self.id, "title"))
            .role(gpui::Role::Heading)
            .aria_level(2)
            .aria_label(self.title.clone())
            .child(self.title.clone());
        title.style().refine(&p.title);
        let mut header = div().child(title);
        header.style().refine(&p.header);
        header.style().refine(&self.header_style);
        if let Some(description) = &self.description {
            let mut text = div().child(description.clone());
            text.style().refine(&p.description);
            header = header.child(text);
        }
        let mut content = div().child(SurfaceLevel::Five.scope(header)).children(self.children.into_iter().map(|child| SurfaceLevel::Five.scope(child)));
        content.style().refine(&p.content);
        content.style().refine(&self.content_style);
        if !self.footer.is_empty() {
            let mut footer = div().children(self.footer);
            footer.style().refine(&p.footer);
            footer.style().refine(&self.footer_style);
            content = content.child(SurfaceLevel::Five.scope(footer));
        }
        let motion = dialog::motion(ComponentTheme::current(cx));
        let mut root = self
            .primitive
            .trigger(trigger)
            .title(self.title)
            .content(content)
            .backdrop_motion(dialog::backdrop_fade(&motion))
            .motion(motion)
            .backdrop(dialog::backdrop(window, cx));
        if let Some(description) = self.description {
            root = root.description(description);
        }
        root.style().refine(&self.style);
        root
    }
}
