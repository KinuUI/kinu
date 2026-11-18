use crate::theme::Theme;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::command::{CommandStyle, command, command_item};
use crate::ui::icon::{Icon, IconName};
use crate::ui::text_view::TextView;
use crate::ui::scroll_area::ScrollbarPlacement;
use crate::ui::utils::motion::{MotionProfile, TimedValue};
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, SurfaceLevel, TextRole};
use gpui::{
    App, Entity, IntoElement, Pixels, Refineable, RenderOnce, StyleRefinement, Window, prelude::*,
};
use kinu_ui::block_editor::{BlockEditor as Primitive, BlockEditorState};

struct HandleReveal {
    spring: gpui::SpringState,
    exit: TimedValue,
    visible: bool,
    last: std::time::Instant,
}
impl HandleReveal {
    fn new(now: std::time::Instant) -> Self {
        Self { spring: gpui::SpringState { position: 0., velocity: 0. }, exit: TimedValue::new(0.,now), visible:false, last:now }
    }
    fn snap(&mut self, visible: bool, now: std::time::Instant) -> (f32,bool) {
            self.spring=gpui::SpringState{position:if visible {1.} else {0.},velocity:0.};
            self.exit=TimedValue::new(self.spring.position,now);self.visible=visible;self.last=now;
            (self.spring.position,true)
    }
    fn sample(&mut self, visible: bool, now: std::time::Instant, profile: MotionProfile) -> (f32,bool) {
        if self.visible {
            self.spring=profile.spring.step(self.spring,1.,now.duration_since(self.last).as_secs_f32());
        } else {
            self.spring.position=self.exit.sample(now,profile.exit_easing.curve()).0;
            self.spring.velocity=0.;
        }
        self.last=now;
        if self.visible!=visible {
            self.visible=visible;
            if !visible {
                self.exit=TimedValue::new(self.spring.position,now);
                self.exit.retarget(0.,now,profile.exit,profile.exit_easing.curve());
            }
        }
        let settled=if visible {profile.spring.is_settled(self.spring,1.,0.001)} else {self.exit.sample(now,profile.exit_easing.curve()).1};
        (self.spring.position.clamp(0.,1.),settled)
    }
}

/// Edits a shared Markdown document with the application's TextView components.
#[derive(IntoElement)]
pub struct BlockEditor {
    state: Entity<BlockEditorState>,
    size: Option<ControlSize>,
    height: Option<Pixels>,
    placeholder: gpui::SharedString,
    style: StyleRefinement,
}
impl BlockEditor {
    pub fn new(state: &Entity<BlockEditorState>) -> Self {
        Self {
            state: state.clone(),
            size: None,
            height: None,
            placeholder: "Type something...".into(),
            style: StyleRefinement::default(),
        }
    }
    pub fn placeholder(mut self, text: impl Into<gpui::SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }
    pub fn viewport_height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }
}
impl Styled for BlockEditor {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for BlockEditor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::current(window, cx);
        let density = self.size;
        let height = self.height;
        let mut tokens = ComponentTheme::current(cx);
        if let Some(size) = density {
            tokens.size = size;
        }
        let handle_size = gpui::px(TextRole::Body.metrics(tokens.size, &tokens).line_height);
        let handle_tokens = tokens.clone();
        let menu_tokens = tokens.clone();
        let mut editor = Primitive::new(&self.state)
            .block_gutter(handle_size + gpui::px(8.))
            .placeholder(
                self.placeholder,
                gpui::Hsla::from(theme.muted_foreground).opacity(0.65),
            )
            .placeholder_for(kinu_ui::block_editor::MarkdownBlockKind::BulletList, "List", gpui::Hsla::from(theme.muted_foreground).opacity(0.65))
            .placeholder_for(kinu_ui::block_editor::MarkdownBlockKind::NumberedList, "List", gpui::Hsla::from(theme.muted_foreground).opacity(0.65))
            .placeholder_for(kinu_ui::block_editor::MarkdownBlockKind::TaskList, "To-do", gpui::Hsla::from(theme.muted_foreground).opacity(0.65))
            .drop_indicator_color(theme.brand.into())
            .animated_drag_handle(move |facts, window, cx| {
                let now = cx.background_executor().now();
                let state = window.use_keyed_state((facts.id.clone(), "handle-reveal"), cx, |_, _| HandleReveal::new(now));
                let reduced=cx.reduce_motion();
                let (opacity, settled) = state.update(cx, |phase, _| if reduced {phase.snap(facts.visible,now)} else {phase.sample(facts.visible,now,handle_tokens.motion.moderate)});
                if !settled { window.request_animation_frame(); }
                gpui::div().opacity(opacity).child(Button::new(facts.id.clone())
                    .variant(ButtonVariant::Ghost)
                    .tokens(handle_tokens.clone())
                    .icon_only(true)
                    .track_focus(&facts.focus)
                    .label(format!("Move {}", facts.label))
                    .icon_start(Icon::new(IconName::GripVertical))
                    .w(handle_size)
                    .h(handle_size)
                    .cursor(gpui::CursorStyle::OpenHand)
                    .p_0()).into_any_element()
            })
            .drag_preview(move |facts, _, _| {
                Button::new((facts.id.clone(), "preview"))
                    .variant(ButtonVariant::Secondary)
                    .label(facts.label.clone())
                    .into_any_element()
            })
            .slash_menu(move |facts, window, cx| {
                let mut style = CommandStyle::new(menu_tokens.clone(), SurfaceLevel::Three);
                style.max_height = gpui::px(280.);
                facts.present(
                    command(
                        facts.id.clone(),
                        facts.query.clone(),
                        style.clone(),
                        window,
                        cx,
                    ),
                    |entry| {
                        command_item(
                            entry.id.clone(),
                            entry.id.clone(),
                            entry.label.clone(),
                            IconName::Plus,
                            style.clone(),
                        )
                    },
                )
            })
            .selection_color(gpui::Hsla::from(theme.brand).opacity(0.25))
            .caret_color(theme.foreground.into())
            .document_renderer(move |state, host, handler, _, _| {
                let mut document = TextView::new(state).list_marker_style(kinu_ui::text_view::ListMarkerStyle::Hierarchical).scrollbar_placement(ScrollbarPlacement::Edge).document_host(host);
                if let Some(handler) = handler {
                    document = document.on_task_toggle(move |node, value, window, cx| {
                        (handler.0)(node, value, window, cx)
                    });
                }
                if let Some(size) = density {
                    document = document.size(size);
                }
                if let Some(height) = height {
                    document = document.viewport_height(height);
                }
                document.into_any_element()
            });
        editor.style().refine(&self.style);
        editor
    }
}
