use crate::theme::Theme;
use crate::ui::button::ButtonGroupPosition;
use gpui::{
    AnyElement, App, ElementContextScope, ElementId, IntoElement, Orientation, ParentElement,
    Refineable, RenderOnce, SharedString, StatefulInteractiveElement, StyleRefinement, Styled,
    Window, div, prelude::*, px,
};
use kinu_ui::{Separator as SeparatorPrimitive, SeparatorKind};

/// A visual group; each child retains its native activation and tab behavior.
#[derive(IntoElement)]
pub struct ButtonGroup {
    id: ElementId,
    children: Vec<AnyElement>,
    vertical: bool,
    label: Option<SharedString>,
    labelled_by: Option<SharedString>,
    style: StyleRefinement,
}
impl ButtonGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            children: Vec::new(),
            vertical: false,
            label: None,
            labelled_by: None,
            style: StyleRefinement::default(),
        }
    }
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn accessibility_labelled_by(mut self, id: impl Into<SharedString>) -> Self {
        self.labelled_by = Some(id.into());
        self
    }
}
impl Styled for ButtonGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl ParentElement for ButtonGroup {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}
impl RenderOnce for ButtonGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.children.len();
        let state =
            window.use_keyed_state(self.id.clone(), cx, |_, _| Vec::<gpui::FocusHandle>::new());
        let handles = state.update(cx, |handles, cx| {
            handles.resize_with(count, || cx.focus_handle().tab_stop(false));
            handles.clone()
        });
        let paint_handles = handles.clone();
        let mut root = div()
            .with_dynamic_paint_order(move |window, cx| {
                let mut order = (0..paint_handles.len()).collect::<Vec<_>>();
                order.sort_by_key(|index| {
                    window.last_input_was_keyboard()
                        && paint_handles[*index].contains_focused(window, cx)
                });
                order.into_iter().collect()
            })
            .id(self.id)
            .role(gpui::Role::Group)
            .tab_group()
            .flex()
            .flex_none()
            .items_stretch()
            .when(self.vertical, |element| element.flex_col())
            .when_some(self.label, |element, label| element.aria_label(label))
            .when_some(self.labelled_by, |element, id| element.aria_labelled_by(id))
            .children(self.children.into_iter().enumerate().map(|(index, child)| {
                div()
                    .id(("group-child", index))
                    .flex()
                    .flex_none()
                    .when(self.vertical, |element| element.flex_col())
                     .tab_group()
                    .tab_index(isize::try_from(index).expect("Button group child index exceeds the tab order range"))
                    .tab_stop(false)
                    .track_focus(&handles[index].clone().tab_stop(false))
                    .child(ElementContextScope::new(
                        ButtonGroupPosition {
                            first: index == 0,
                            last: index + 1 == count,
                            vertical: self.vertical,
                        },
                        child,
                    ))
            }));
        root.style().refine(&self.style);
        root
    }
}

pub(crate) fn separator_style(
    orientation: Orientation,
    window: &Window,
    cx: &App,
) -> StyleRefinement {
    let mut style = StyleRefinement::default()
        .relative()
        .flex_none()
        .self_stretch()
        .bg(Theme::current(window, cx).input);
    style = match orientation {
        Orientation::Vertical => style.w(px(1.)).h_auto().my(px(1.)),
        Orientation::Horizontal => style.h(px(1.)).w_auto().mx(px(1.)),
    };
    style
}

/// A visual boundary that stretches between the group's button edges.
#[derive(IntoElement)]
pub struct ButtonGroupSeparator {
    id: ElementId,
    orientation: Orientation,
    style: StyleRefinement,
}
impl ButtonGroupSeparator {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            orientation: Orientation::Vertical,
            style: StyleRefinement::default(),
        }
    }
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }
}
impl Styled for ButtonGroupSeparator {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for ButtonGroupSeparator {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut separator =
            SeparatorPrimitive::new(self.id, self.orientation, SeparatorKind::Semantic);
        separator
            .style()
            .refine(&separator_style(self.orientation, window, cx));
        separator.style().refine(&self.style);
        separator
    }
}
