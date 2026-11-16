use crate::theme::Theme;
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, Render, Subscription, Window, div, prelude::*, px,
};
use kinu_ui::{
    Button, Dock, DockAppearance, DockAxis, DockEvent, DockNode, DockNodeId, DockPanel,
    DockSnapshot, DockState,
};

pub struct BasicDock {
    state: Entity<DockState>,
    saved: DockSnapshot,
    _events: Subscription,
}
impl BasicDock {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut panels = Vec::new();
        for (id, title) in [
            ("notes", "Notes"),
            ("preview", "Preview"),
            ("activity", "Activity"),
        ] {
            let panel = cx.new(|cx| ExamplePanel {
                title,
                count: 0,
                focus: cx.focus_handle(),
            });
            panels.push(DockPanel::new(id, title, panel, cx));
        }
        let root = DockNode::Split {
            id: DockNodeId(3),
            axis: DockAxis::Horizontal,
            sizes: vec![65., 35.],
            children: vec![
                DockNode::tabs(
                    DockNodeId(1),
                    vec!["notes".into(), "preview".into()],
                    Some("notes".into()),
                ),
                DockNode::tabs(
                    DockNodeId(2),
                    vec!["activity".into()],
                    Some("activity".into()),
                ),
            ],
        };
        let state = cx.new(|_| {
            DockState::new(root, panels).expect("Unique registered panels and valid dock layout")
        });
        let saved = state.read(cx).snapshot();
        let events = cx.subscribe_in(&state, window, |_, state, event, window, cx| {
            if let DockEvent::CloseRequested(panel) = event {
                state.update(cx, |state, cx| {
                    state
                        .close_panel(panel, window, cx)
                        .expect("An open example panel can be closed")
                });
            }
        });
        Self {
            state,
            saved,
            _events: events,
        }
    }
}
impl Render for BasicDock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let appearance = DockAppearance {
            tab: div()
                .flex_none()
                .px(px(12.))
                .py(px(8.))
                .text_size(px(14.))
                .line_height(px(20.))
                .style()
                .clone(),
            selected_tab: div().bg(theme.tint()).style().clone(),
            tab_bar: div()
                .border_b_1()
                .border_color(theme.border)
                .style()
                .clone(),
            close_button: div().text_color(theme.foreground).style().clone(),
            panel: div().bg(theme.background).style().clone(),
            drop_indicator: div().bg(theme.brand.opacity(0.15)).style().clone(),
            resize: kinu_ui::ResizableAppearance {
                handle: div().bg(theme.border).style().clone(),
                ..Default::default()
            },
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_color(theme.foreground)
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(
                        Button::new("save-dock-layout")
                            .accessibility_label("Save layout")
                            .child("Save layout")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.saved = this.state.read(cx).snapshot();
                            })),
                    )
                    .child(
                        Button::new("restore-dock-layout")
                            .accessibility_label("Restore layout")
                            .child("Restore layout")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let snapshot = this.saved.clone();
                                this.state.update(cx, |state, cx| {
                                    state
                                        .restore(snapshot, cx)
                                        .expect("Registered panels remain available")
                                });
                            })),
                    ),
            )
            .child(
                Dock::new(&self.state)
                    .appearance(appearance)
                    .h(px(340.))
                    .border_1()
                    .border_color(theme.border),
            )
    }
}

struct ExamplePanel {
    title: &'static str,
    count: usize,
    focus: FocusHandle,
}
impl Focusable for ExamplePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Render for ExamplePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        div()
            .id("content")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.))
            .p(px(16.))
            .child(self.title)
            .child(format!("Count: {}", self.count))
            .child(
                Button::new("increment-panel")
                    .accessibility_label("Increment")
                    .px(px(12.))
                    .py(px(8.))
                    .bg(theme.tint())
                    .child("Increment")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.count += 1;
                        cx.notify();
                    })),
            )
    }
}
