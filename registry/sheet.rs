use crate::ui::dialog::{self, DialogSize, DialogStyle};
use crate::ui::utils::{motion::popup_motion, presentation::{ComponentTheme, ControlSize, SurfaceLevel, TextRole, ThemeScheme}};
use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement,
    ParentElement, Refineable, RenderOnce, SharedString, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, div, px,
};
use kinu_ui::Dialog as SheetPrimitive;
pub use kinu_ui::{
    DialogOpenChangeReason as SheetOpenChangeReason, PopupActions, PopupBackdrop, PopupMotion,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetSide {
    Top,
    Right,
    Bottom,
    Left,
}

pub(crate) struct Presentation {
    pub content: StyleRefinement,
    pub header: StyleRefinement,
    pub footer: StyleRefinement,
    pub title: StyleRefinement,
    pub description: StyleRefinement,
    pub close: StyleRefinement,
    pub overlay: gpui::Hsla,
    pub blur_radius: f32,
}

pub(crate) fn presentation(side: SheetSide, window: &Window, cx: &App) -> Presentation {
    let tokens = ComponentTheme::current(cx);
    let viewport = window.viewport_size();
    let level = SurfaceLevel::current(window).elevated(2);
    let scheme = if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light };
    let colors = tokens.extras(scheme);
    let inset = if tokens.size == ControlSize::Compact { 12. } else { 16. };
    let title = TextRole::Title.metrics(tokens.size, &tokens);
    let body = TextRole::Body.metrics(tokens.size, &tokens);
    let mut style = DialogStyle::new(tokens.clone());
    style.surface = level;
    let mut panel = dialog::panel(style, window, cx).p(px(0.)).rounded(px(0.));
    let mut content = panel.style().clone();
    content = match side {
        SheetSide::Left | SheetSide::Right => content
            .w(dialog::dialog_width(DialogSize::Small, tokens.size, viewport.width)).h(viewport.height),
        SheetSide::Top | SheetSide::Bottom => content.w(viewport.width).h_auto().max_h(viewport.height),
    };
    let scrim = dialog::backdrop(window, cx);
    Presentation {
        content,
        header: StyleRefinement::default().flex().flex_col().flex_none().gap(px(6.)).p(px(inset)).pr(px(52.)),
        footer: StyleRefinement::default().mt_auto().flex().flex_col().flex_none().gap(px(8.)).p(px(inset)),
        title: StyleRefinement::default().text_size(px(title.size)).line_height(px(title.line_height))
            .font_weight(tokens.typography.semibold.weight).font_variations(tokens.typography.semibold.variations()),
        description: StyleRefinement::default().text_size(px(body.size)).line_height(px(body.line_height))
            .text_color(gpui::Hsla::from(colors.muted_foreground)),
        close: StyleRefinement::default().absolute().top(px(12.)).right(px(12.)),
        overlay: scrim.color,
        blur_radius: f32::from(scrim.blur_radius),
    }
}

pub(crate) fn surface_motion(cx: &App) -> PopupMotion {
    PopupMotion { initial_opacity: 1., initial_scale: 1.,
        ..popup_motion(ComponentTheme::current(cx).motion.moderate, px(0.)) }
}
pub(crate) fn backdrop_motion(cx: &App) -> kinu_ui::PopupFade {
    let profile = ComponentTheme::current(cx).motion.moderate;
    kinu_ui::PopupFade { enter: profile.entering(), exit: profile.exiting(), initial_opacity: 0. }
}
fn backdrop(color: gpui::Hsla, blur_radius: f32) -> PopupBackdrop {
    PopupBackdrop { color, blur_radius: px(blur_radius) }
}

/// An editable modal presentation with application-owned open state.
#[derive(IntoElement)]
pub struct Sheet {
    primitive: SheetPrimitive,
    side: SheetSide,
    id: ElementId,
    trigger: Option<Button>,
    title: SharedString,
    open: bool,
    motion: Option<PopupMotion>,
    backdrop: Option<PopupBackdrop>,
    description: Option<SharedString>,
    header: Option<AnyElement>,
    children: Vec<AnyElement>,
    footer: Vec<AnyElement>,
    actions: PopupActions,
    show_close: bool,
    style: StyleRefinement,
    content_style: StyleRefinement,
    header_style: StyleRefinement,
    footer_style: StyleRefinement,
}
impl Sheet {
    pub fn new(id: impl Into<ElementId>, open: bool, title: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            primitive: SheetPrimitive::new(id.clone(), open),
            side: SheetSide::Right,
            id,
            trigger: None,
            title: title.into(),
            open,
            motion: None,
            backdrop: None,
            description: None,
            header: None,
            children: Vec::new(),
            footer: Vec::new(),
            actions: PopupActions::new(),
            show_close: true,
            style: StyleRefinement::default(),
            content_style: StyleRefinement::default(),
            header_style: StyleRefinement::default(),
            footer_style: StyleRefinement::default(),
        }
    }
    pub fn side(mut self, side: SheetSide) -> Self {
        self.side = side;
        self
    }
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.trigger = Some(trigger);
        self
    }
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.motion = Some(motion);
        self
    }
    pub fn backdrop(mut self, backdrop: PopupBackdrop) -> Self {
        self.backdrop = Some(backdrop);
        self
    }
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
    /// Replaces the visual header while preserving the explicit accessible title and description.
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer.push(footer.into_any_element());
        self
    }
    pub fn actions(mut self, actions: PopupActions) -> Self {
        self.actions = actions;
        self
    }
    pub fn show_close_button(mut self, show: bool) -> Self {
        self.show_close = show;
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
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, SheetOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primitive = self.primitive.on_open_change(change);
        self
    }
}
impl Styled for Sheet {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl ParentElement for Sheet {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}
impl RenderOnce for Sheet {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = presentation(self.side, window, cx);
        let level = SurfaceLevel::current(window).elevated(2);
        let trigger = self
            .trigger
            .expect("Sheet requires a trigger Button")
            .has_popup(Some(gpui::accesskit::HasPopup::Dialog))
            .expanded(self.open)
            .into_primitive(window, cx);
        let mut title = div()
            .id((self.id.clone(), "title"))
            .role(gpui::Role::Heading)
            .aria_level(2)
            .aria_label(self.title.clone())
            .child(self.title.clone());
        title.style().refine(&p.title);
        let mut header = div().child(title);
        header.style().refine(&p.header);
        header.style().refine(&self.header_style);
        if let Some(description) = &self.description {
            let mut element = div().child(description.clone());
            element.style().refine(&p.description);
            header = header.child(element);
        }
        let header = self
            .header
            .map_or_else(|| header.into_any_element(), |header| header);
        let mut content = div().child(level.scope(header)).children(self.children.into_iter().map(|child| level.scope(child)));
        content.style().refine(&p.content);
        content.style().refine(&self.content_style);
        if !self.footer.is_empty() {
            let mut footer = div().children(self.footer);
            footer.style().refine(&p.footer);
            footer.style().refine(&self.footer_style);
            content = content.child(level.scope(footer));
        }
        if self.show_close {
            let close_action = self.actions.clone();
            let icon = Icon::new(IconName::X).size(14.).stroke_width(1.5);
            let mut close = Button::new((self.id, "close"))
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::IconSm)
                .accessibility_label("Close")
                .child(icon)
                .on_click(move |_, window, cx| {
                    close_action
                        .close(window, cx)
                        .expect("mounted dialog action")
                });
            close.style().refine(&p.close);
            content = content.child(close);
        }
        let default_motion = self.motion.is_none();
        let motion = self.motion.unwrap_or_else(|| surface_motion(cx));
        let backdrop = self
            .backdrop
            .unwrap_or_else(|| backdrop(p.overlay, p.blur_radius));
        let mut root = self
            .primitive
            .edge(match self.side {
                SheetSide::Top => kinu_ui::PopupEdge::Top,
                SheetSide::Right => kinu_ui::PopupEdge::Right,
                SheetSide::Bottom => kinu_ui::PopupEdge::Bottom,
                SheetSide::Left => kinu_ui::PopupEdge::Left,
            })
            .trigger(trigger)
            .title(self.title)
            .actions(self.actions)
            .motion(motion)
            .backdrop_motion(backdrop_motion(cx))
            .backdrop(backdrop)
            .content(content);
        if default_motion {
            root = root.motion_distance(gpui::TranslationLength { absolute: px(0.).into(), fraction: 1. },
                gpui::TranslationLength { absolute: px(0.).into(), fraction: 1. });
        }
        if let Some(description) = self.description {
            root = root.description(description);
        }
        root.style().refine(&self.style);
        root
    }
}
