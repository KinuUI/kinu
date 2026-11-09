use crate::theme::IconSize;
use gpui::{App, IntoElement, RenderOnce, StyleRefinement, Styled, Window, px};

#[derive(Clone, Copy)]
pub enum IconName {
    ArrowUp,
    ArrowUpRight,
    CircleFadingArrowUp,
    GitBranch,
    GitFork,
    LoaderCircle,
}
impl IconName {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::ArrowUp => include_bytes!("assets/icons/arrow-up.svg"),
            Self::ArrowUpRight => include_bytes!("assets/icons/arrow-up-right.svg"),
            Self::CircleFadingArrowUp => include_bytes!("assets/icons/circle-fading-arrow-up.svg"),
            Self::GitBranch => include_bytes!("assets/icons/git-branch.svg"),
            Self::GitFork => include_bytes!("assets/icons/git-fork.svg"),
            Self::LoaderCircle => include_bytes!("assets/icons/loader-circle.svg"),
        }
    }
}
#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: Option<f32>,
    style: StyleRefinement,
    rotation: gpui::Radians,
}
impl Icon {
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: None,
            style: StyleRefinement::default(),
            rotation: gpui::radians(0.),
        }
    }
    pub fn rotate(mut self, rotation: gpui::Radians) -> Self {
        self.rotation = rotation;
        self
    }
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }
}
impl Styled for Icon {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Icon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        use gpui::Refineable;
        let size = self
            .size
            .unwrap_or_else(|| window.element_context::<IconSize>().map_or(16., |s| s.0));
        let mut icon = gpui::svg()
            .data(self.name.bytes())
            .with_transformation(gpui::Transformation::rotate(self.rotation))
            .size(px(size))
            .flex_none();
        icon.style().refine(&self.style);
        icon
    }
}
