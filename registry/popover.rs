use crate::ui::utils::{motion::popup_motion, presentation::{ComponentTheme, ControlSize, SurfaceLevel, TextRole, ThemeScheme}};
use crate::theme::Theme;
use crate::ui::button::Button;
use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, Refineable, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, div, px,
};
use kinu_ui::{
    Popover as PopoverPrimitive, PopoverDescription, PopoverFocusTarget, PopoverOpenChangeReason,
    PopoverPopup, PopoverPositioner, PopoverTitle, PopoverTrigger, PopupAlign, PopupMotion,
    PopupSide, ColorScheme,
};
use std::rc::Rc;

pub(crate) struct Presentation {
    pub(crate) content: StyleRefinement,
    pub(crate) header: StyleRefinement,
    pub(crate) title: StyleRefinement,
    pub(crate) description: StyleRefinement,
}
pub(crate) fn presentation(window: &Window, cx: &App) -> Presentation {
    let theme = Theme::current(window, cx);
    let tokens = ComponentTheme::current(cx);
    let scheme = if ColorScheme::current(window, cx) == ColorScheme::Dark { ThemeScheme::Dark } else { ThemeScheme::Light };
    let compact = tokens.size == ControlSize::Compact;
    let body = TextRole::Body.metrics(tokens.size, &tokens);
    let subtitle = TextRole::Subtitle.metrics(tokens.size, &tokens);
    let content = StyleRefinement::default()
        .flex().flex_col().w(px(288.)).max_w_full()
        .gap(px(if compact { 12. } else { 16. }))
        .p(px(if compact { 12. } else { 16. }))
        .rounded(px(tokens.shape.popup().radii(&tokens).container))
        .bg(SurfaceLevel::Three.color(scheme, &tokens))
        .shadow(SurfaceLevel::Three.shadows(scheme, &tokens))
        .text_color(theme.foreground)
        .font_family(tokens.typography.family.clone())
        .font_variations(tokens.typography.normal.variations())
        .text_size(px(body.size)).line_height(px(body.line_height));
    Presentation {
        content,
        header: StyleRefinement::default().flex().flex_col().gap(px(if compact { 2. } else { 4. })),
        title: StyleRefinement::default().text_size(px(subtitle.size)).line_height(px(subtitle.line_height))
            .font_variations(tokens.typography.semibold.variations()),
        description: StyleRefinement::default().text_color(theme.muted_foreground),
    }
}

pub(crate) fn motion(cx: &App) -> PopupMotion {
    popup_motion(ComponentTheme::current(cx).motion.fast, px(4.))
}

type OpenChange = Rc<dyn Fn(bool, PopoverOpenChangeReason, &mut Window, &mut App)>;

/// An editable anchored surface; dismissal, focus, and accessibility belong to the primitive.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    open: bool,
    trigger: Button,
    positioner: PopoverPositioner,
    title: Option<SharedString>,
    description: Option<SharedString>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
    motion: Option<PopupMotion>,
    initial_focus: PopoverFocusTarget,
    final_focus: PopoverFocusTarget,
    on_open_change: Option<OpenChange>,
}
impl Popover {
    pub fn new(id: impl Into<ElementId>, open: bool, trigger: Button) -> Self {
        Self {
            id: id.into(),
            open,
            trigger,
            positioner: PopoverPositioner::new()
                .side(PopupSide::Bottom)
                .align(PopupAlign::Center)
                .side_offset(px(4.))
                .align_offset(px(0.)),
            title: None,
            description: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
            motion: None,
            initial_focus: PopoverFocusTarget::Default,
            final_focus: PopoverFocusTarget::Default,
            on_open_change: None,
        }
    }
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
    pub fn positioner(mut self, positioner: PopoverPositioner) -> Self {
        self.positioner = positioner;
        self
    }
    pub fn initial_focus(mut self, target: PopoverFocusTarget) -> Self {
        self.initial_focus = target;
        self
    }
    pub fn final_focus(mut self, target: PopoverFocusTarget) -> Self {
        self.final_focus = target;
        self
    }
    pub fn motion(mut self, motion: PopupMotion) -> Self {
        self.motion = Some(motion);
        self
    }
    pub fn on_open_change(
        mut self,
        change: impl Fn(bool, PopoverOpenChangeReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(change));
        self
    }
}
impl Styled for Popover {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl ParentElement for Popover {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}
impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let styles = presentation(window, cx);
        let mut popup = PopoverPopup::new((self.id.clone(), "content"))
            .initial_focus(self.initial_focus)
            .final_focus(self.final_focus);
        if self.title.is_some() || self.description.is_some() {
            let mut header = div();
            header.style().refine(&styles.header);
            if let Some(title) = self.title {
                let mut heading = PopoverTitle::new((self.id.clone(), "title"))
                    .accessibility_label(title.clone())
                    .child(title);
                heading.style().refine(&styles.title);
                header = header.child(heading);
            }
            if let Some(description) = self.description {
                let mut text = PopoverDescription::new((self.id.clone(), "description"))
                    .accessibility_label(description.clone())
                    .child(description);
                text.style().refine(&styles.description);
                header = header.child(text);
            }
            popup = popup.child(SurfaceLevel::Three.scope(header));
        }
        popup = popup.children(self.children.into_iter().map(|child| SurfaceLevel::Three.scope(child)));
        popup.style().refine(&styles.content);
        popup.style().refine(&self.style);
        let trigger = self
            .trigger
            .has_popup(Some(gpui::accesskit::HasPopup::Dialog))
            .expanded(self.open)
            .into_primitive(window, cx);
        let mut root = PopoverPrimitive::new(self.id, self.open)
            .motion(self.motion.unwrap_or_else(|| motion(cx)))
            .trigger(PopoverTrigger::from(trigger))
            .positioner(self.positioner)
            .popup(popup);
        if let Some(change) = self.on_open_change {
            root = root
                .on_open_change(move |open, reason, window, cx| change(open, reason, window, cx));
        }
        root
    }
}
