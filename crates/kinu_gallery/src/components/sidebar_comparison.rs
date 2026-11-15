use crate::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::ui::utils::presentation::{ThemeScheme, SurfaceLevel, ComponentTheme};
use crate::ui::icon::{Icon, IconName};
use crate::ui::sidebar::sidebar_workspace_tile;
use gpui::prelude::*;
use gpui::{AnimationExt, AnyElement, Context, IntoElement, Render, SpringAnimation, Window, div, px};
use kinu_ui::{ColorScheme, PopupExit, PopupPhase, PopupPresence, PopupVisibility};
use std::time::{Duration, Instant};

const PHASE_MS: [u64; 6] = [900, 1600, 1600, 1600, 1600, 1500];
const ITEMS: [(IconName, &str); 6] = [(IconName::MessageCircle,"Chat"),(IconName::Brain,"Agents"),(IconName::SquareLibrary,"Knowledge"),(IconName::Play,"Runs"),(IconName::Star,"Evals"),(IconName::Settings,"Settings")];
fn icon_y(index: usize) -> f32 { if index < 3 { 56. + 36. * index as f32 } else { 177. + 36. * (index - 3) as f32 } }
struct TipLayer { serial: u64, index: usize, presence: PopupPresence }
pub struct SidebarComparisonPreview {
    phase: usize,
    paused: bool,
    in_view: bool,
    document_visible: bool,
    phase_started: Instant,
    timer: Option<gpui::Task<()>>,
    peek: PopupPresence,
    tips: Vec<TipLayer>,
    next_serial: u64,
}
impl SidebarComparisonPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { phase: 0, paused: false, in_view: false, document_visible: true, phase_started: cx.background_executor().now(), timer: None, peek: PopupPresence::new(PopupVisibility::Hidden), tips: Vec::new(), next_serial: 0 }
    }
    /// The embedding virtual document reports whether this row is mounted.
    /// The preview keeps ownership of its precise 35% clip threshold.
    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.document_visible == visible { return; }
        self.document_visible = visible;
        if !visible {
            self.in_view = false;
            self.timer = None;
        }
        cx.notify();
    }
    fn cursor(id: &'static str, x:f32, y:f32, tokens:&ComponentTheme) -> AnyElement {
        div().id(id).absolute().left_0().top_0().pointer_events(false)
            .child(Icon::new(IconName::MousePointer2).size(18.).stroke_width(1.5))
            .with_spring("x",SpringAnimation::new(tokens.motion.slow.spring).to(px(x)).from(px(x)),|el,x|el.translate_x(x))
            .with_spring("y",SpringAnimation::new(tokens.motion.slow.spring).to(px(y)).from(px(y)),|el,y|el.map_element(|el|el.translate_y(y)))
            .into_any_element()
    }
}
impl Render for SidebarComparisonPreview {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>) -> impl IntoElement {
        let tokens=ComponentTheme::current(cx);
        let scheme=match ColorScheme::current(window,cx){ColorScheme::Dark=>ThemeScheme::Dark,ColorScheme::Light=>ThemeScheme::Light};
        let colors=tokens.extras(scheme);
        let reduced=cx.reduce_motion();
        let now=cx.background_executor().now();
        if self.document_visible && self.in_view && !self.paused && !reduced {
            if self.timer.is_none() {
                let delay=Duration::from_millis(PHASE_MS[self.phase]);
                self.phase_started=now;
                self.timer=Some(cx.spawn(async move|this,cx| {
                    cx.background_executor().timer(delay).await;
                    let _=this.update(cx,|this,cx|{
                        this.timer=None;
                        if this.document_visible && this.in_view && !this.paused && !cx.reduce_motion() {
                            this.phase=(this.phase+1)%PHASE_MS.len();
                            cx.notify();
                        }
                    });
                }));
            }
        } else { self.timer=None; }
        let phase=if reduced{2}else{self.phase};
        let hovered=match phase{1..=4=>Some(phase-1),_=>None};
        let engaged=hovered.is_some();
        let exit=if reduced{PopupExit::Immediate}else{PopupExit::Timed(tokens.motion.moderate.exit)};
        self.peek=self.peek.with_visibility(if engaged{PopupVisibility::Visible}else{PopupVisibility::Hidden},exit,now);
        let ready=hovered.filter(|_|reduced||now.duration_since(self.phase_started)>=Duration::from_millis(500));
        if let Some(index)=ready {
            if !self.tips.iter().any(|layer|layer.index==index&&layer.presence.is_interactive()) {
                self.next_serial+=1;self.tips.push(TipLayer{serial:self.next_serial,index,presence:PopupPresence::new(PopupVisibility::Visible)});
            }
        }
        for layer in &mut self.tips {layer.presence=layer.presence.with_visibility(if ready==Some(layer.index){PopupVisibility::Visible}else{PopupVisibility::Hidden},if reduced{PopupExit::Immediate}else{PopupExit::Timed(tokens.motion.fast.exit)},now);}
        self.tips.retain(|layer|layer.presence.is_present());
        let pending=self.peek.phase()==PopupPhase::Closing || self.tips.iter().any(|layer|layer.presence.phase()==PopupPhase::Closing) || (hovered.is_some()&&ready.is_none());
        if pending && self.document_visible && self.in_view && !self.paused && !reduced {let view=cx.entity().downgrade();window.on_next_frame(move|_,cx|{if let Some(view)=view.upgrade(){view.update(cx,|_,cx|cx.notify());}});}
        let mut rail=div().absolute().top_0().bottom_0().left_0().w(px(44.)).flex().flex_col().items_center().gap(px(4.)).pt(px(8.)).border_r_1().border_color(gpui::Hsla::from(colors.border).opacity(0.6))
            .child(div().mb(px(4.)).child(sidebar_workspace_tile("A",window,cx).size(px(24.)).text_size(px(11.)).line_height(px(14.))));
        for (index,(icon,label)) in ITEMS.iter().enumerate() {
            if index==3{rail=rail.child(div().my(px(4.)).h(px(1.)).w(px(24.)).bg(gpui::Hsla::from(colors.border)));}
            rail=rail.child(div().size(px(32.)).flex().items_center().justify_center().rounded(px(8.)).bg(if hovered==Some(index){colors.hover()}else{gpui::transparent_black()}).text_color(if hovered==Some(index){gpui::Hsla::from(colors.foreground)}else{gpui::Hsla::from(colors.muted_foreground)}).child(Icon::new(*icon).size(16.).stroke_width(1.5)));
            let _=label;
        }
        let radius=px(tokens.shape.radii(&tokens).container);
        let mut left=div().relative().w_full().h(px(320.)).overflow_hidden().border_1().border_color(gpui::Hsla::from(colors.border)).rounded(radius).bg(gpui::Hsla::from(colors.background)).child(rail);
        for layer in &self.tips {
            let exiting=layer.presence.phase()==PopupPhase::Closing;
            let tip=div().id(("rail-tooltip",layer.serial)).absolute().left(px(52.)).top(px(icon_y(layer.index)-10.)).rounded(px(6.)).bg(gpui::Hsla::from(colors.foreground)).text_color(gpui::Hsla::from(colors.background)).px(px(8.)).py(px(4.)).text_size(px(11.)).line_height(px(11.)).child(ITEMS[layer.index].1);
            let tip=if reduced{tip.into_any_element()}else if exiting{tip.with_animation("exit",tokens.motion.fast.exiting(),|el,t|el.opacity(1.-t)).into_any_element()}else{
                tip.with_spring("enter",SpringAnimation::new(tokens.motion.fast.spring).to(1.0_f32).from(0.0_f32),|el,t|el.opacity(t.clamp(0.,1.)).translate_x(px(-4.*(1.-t)))).into_any_element()
            };
            left=left.child(tip);
        }
        if !reduced{left=left.child(Self::cursor("rail-cursor",if engaged{20.}else{210.},hovered.map(|i|icon_y(i)+2.).unwrap_or(260.),&tokens));}
        let mut right=div().relative().w_full().h(px(320.)).overflow_hidden().border_1().border_color(gpui::Hsla::from(colors.border)).rounded(radius).bg(gpui::Hsla::from(colors.background))
            .child(div().pl(px(14.)).pt(px(14.)).child(div().size(px(28.)).rounded(px(6.)).flex().items_center().justify_center().text_color(if phase==1{gpui::Hsla::from(colors.foreground)}else{gpui::Hsla::from(colors.muted_foreground)}).bg(if phase==1{colors.hover()}else{gpui::transparent_black()}).child(Icon::new(IconName::Panel).size(16.).stroke_width(1.5))));
        if self.peek.is_present() {
            let surface=SurfaceLevel::current(window).elevated(1);
            let mut card=div().id("comparison-peek").absolute().top(px(8.)).bottom(px(8.)).left(px(8.)).w(px(176.)).flex().flex_col().overflow_hidden().p(px(8.)).rounded(radius).bg(surface.color(scheme,&tokens)).shadow(SurfaceLevel::Three.shadows(scheme,&tokens))
                .child(div().flex().items_center().gap(px(8.)).px(px(4.)).pb(px(4.)).pt(px(2.)).child(sidebar_workspace_tile("A",window,cx)).child(div().text_size(px(12.)).font_weight(tokens.typography.semibold.weight).child("Aurora AI")));
            for (index,(icon,label)) in ITEMS.iter().enumerate() {
                if index%3==0{card=card.child(div().h(px(32.)).flex_none().flex().items_center().px(px(8.)).text_size(px(12.)).text_color(gpui::Hsla::from(colors.muted_foreground)).child(if index==0{"Workspace"}else{"Operations"}));}
                card=card.child(div().h(px(28.)).flex_none().flex().items_center().gap(px(8.)).rounded(px(8.)).px(px(8.)).bg(if index==0{colors.active()}else{gpui::transparent_black()})
                    .child(div().text_color(gpui::Hsla::from(colors.muted_foreground)).child(Icon::new(*icon).size(14.).stroke_width(1.5))).child(div().text_size(px(12.)).text_color(gpui::Hsla::from(colors.foreground)).child(*label))
                    .when(index==0,|row|row.child(div().ml_auto().text_color(gpui::Hsla::from(colors.muted_foreground)).child(Icon::new(IconName::MoreVertical).size(14.).stroke_width(1.5)))));
            }
            let draw=if reduced{card.into_any_element()}else if self.peek.phase()==PopupPhase::Closing{card.with_animation("exit",tokens.motion.moderate.exiting(),|el,t|el.translate_x(px(-190.08*t))).into_any_element()}else{card.with_spring("enter",SpringAnimation::new(tokens.motion.moderate.spring).to(px(0.)).from(px(-190.08)),|el,x|el.translate_x(x)).into_any_element()};
            right=right.child(draw);
        }
        if !reduced{right=right.child(Self::cursor("peek-cursor",if phase==1{26.}else if engaged{72.}else{210.},if phase==1{26.}else if engaged{90.}else{260.},&tokens));}
        let pause=Button::new("comparison-playback").accessibility_label(if self.paused{"Play"}else{"Pause"}).variant(ButtonVariant::Ghost).size(ButtonSize::IconCompact).tokens(tokens.clone()).icon_start(Icon::new(if self.paused{IconName::Play}else{IconName::Pause}).size(16.))
            .on_click(cx.listener(|this,_,_,cx|{this.paused=!this.paused;this.timer=None;cx.notify();}));
        let panels=div().flex().gap(px(24.)).when(window.viewport_size().width>=px(640.),|row|row.flex_row().items_start()).when(window.viewport_size().width<px(640.),|row|row.flex_col().items_center())
            .child(div().w_full().min_w_0().max_w(px(340.)).flex().flex_col().gap(px(8.)).child(left).child(div().text_size(px(12.)).text_color(gpui::Hsla::from(colors.muted_foreground)).text_center().child("❌ Icon rail: six glyphs, one tooltip at a time")))
            .child(div().w_full().min_w_0().max_w(px(340.)).flex().flex_col().gap(px(8.)).child(right).child(div().text_size(px(12.)).text_color(gpui::Hsla::from(colors.muted_foreground)).text_center().child("✅ Peek on hover: the whole sidebar, one hover")));
        let view=cx.entity().downgrade();
        div().id("comparison-frame").w_full().font_family(tokens.typography.family.clone()).font_weight(tokens.typography.normal.weight).flex().flex_col().gap(px(8.)).child(div().flex().justify_end().child(pause)).child(panels)
            .on_prepainted(move|bounds,window,cx|{let bounds=window.element_to_window(bounds);let clip=window.content_mask().bounds;let shown=bounds.intersect(&clip);let area=f32::from(bounds.size.width)*f32::from(bounds.size.height);let visible=area>0.&&f32::from(shown.size.width)*f32::from(shown.size.height)>=area*0.35;
                if let Some(view)=view.upgrade(){view.update(cx,|this,cx|{let visible = visible && this.document_visible; if this.in_view!=visible{this.in_view=visible;cx.notify();}});}})
    }
}
