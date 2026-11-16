use crate::ui::button::{Button, ButtonVariant};
use crate::ui::dock::{
    DockAxis, DockEvent, DockNode, DockNodeId, DockPanel, DockSnapshot, DockState, dock,
};
use crate::ui::icon::{Icon, IconName};
use crate::ui::toggle::Toggle;
use crate::ui::utils::presentation::{ComponentTheme, ControlSize};
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, Render, Subscription, Window, div, prelude::*, px,
};

pub struct DockExample {
    state: Entity<DockState>,
    saved: DockSnapshot,
    _events: Subscription,
}
impl DockExample {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut panels = Vec::new();
        for (id, title) in [
            ("notes", "Notes"),
            ("preview", "Preview"),
            ("activity", "Activity"),
            ("outline", "Outline"),
            ("output", "Output"),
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
            sizes: vec![25., 50., 25.],
            children: vec![
                DockNode::tabs(
                    DockNodeId(4),
                    vec!["outline".into()],
                    Some("outline".into()),
                ),
                DockNode::Split {
                    id: DockNodeId(5),
                    axis: DockAxis::Vertical,
                    sizes: vec![60., 40.],
                    children: vec![
                        DockNode::tabs(
                            DockNodeId(1),
                            vec!["notes".into(), "preview".into()],
                            Some("notes".into()),
                        ),
                        DockNode::tabs(DockNodeId(6), vec!["output".into()], Some("output".into())),
                    ],
                },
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
    fn panel_toggle(
        &self,
        id: &'static str,
        node: DockNodeId,
        label: &'static str,
        icon: Icon,
        cx: &mut Context<Self>,
    ) -> Toggle {
        let state = self.state.read(cx);
        let available = state.can_collapse(node);
        Toggle::new(id, available && !state.is_collapsed(node))
            .disabled(!available)
            .icon_only(true)
            .accessibility_label(label)
            .icon_start(icon)
            .on_change(cx.listener(move |this, open: &bool, window, cx| {
                this.state.update(cx, |state, cx| {
                    state
                        .set_collapsed(node, !*open, window, cx)
                        .expect("Placed resizable region")
                });
            }))
    }
}
impl Render for DockExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let left_toggle = self.panel_toggle(
            "toggle-left-panel",
            DockNodeId(4),
            "Toggle left panel",
            Icon::new(IconName::Panel),
            cx,
        );
        let bottom_toggle = self.panel_toggle(
            "toggle-bottom-panel",
            DockNodeId(6),
            "Toggle bottom panel",
            Icon::new(IconName::Panel).rotate(gpui::radians(-std::f32::consts::FRAC_PI_2)),
            cx,
        );
        let right_toggle = self.panel_toggle(
            "toggle-right-panel",
            DockNodeId(2),
            "Toggle right panel",
            Icon::new(IconName::Panel).rotate(gpui::radians(std::f32::consts::PI)),
            cx,
        );
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .w_full()
                    .gap(px(12.))
                    .child(
                        Button::new("save-dock-layout")
                            .variant(ButtonVariant::Secondary)
                            .accessibility_label("Save layout")
                            .child("Save layout")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.saved = this.state.read(cx).snapshot();
                            })),
                    )
                    .child(
                        Button::new("restore-dock-layout")
                            .variant(ButtonVariant::Tertiary)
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
                    )
                    .child(div().flex_1())
                    .child(left_toggle)
                    .child(bottom_toggle)
                    .child(right_toggle),
            )
            .child(dock(&self.state, window, cx).h(px(520.)))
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = ComponentTheme::current(cx);
        let compact = tokens.size == ControlSize::Compact;
        div()
            .id("content")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(if compact { 8. } else { 12. }))
            .p(px(if compact { 12. } else { 16. }))
            .child(self.title)
            .child(format!("Count: {}", self.count))
            .child(
                Button::new("increment-panel")
                    .accessibility_label("Increment")
                    .variant(ButtonVariant::Secondary)
                    .child("Increment")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.count += 1;
                        cx.notify();
                    })),
            )
    }
}
