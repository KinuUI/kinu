use crate::theme::Theme;
use crate::ui::icon::{Icon, IconName};
use crate::ui::scroll_area::scrollbar;
use crate::ui::utils::selection::choice_label;
use crate::ui::utils::hover::{HoverMotion, HoverHighlight, HoverAxis, HoverItem, HoverTarget, HoverOverlayTarget, HoverSnapshot, nearest_enabled};
use crate::ui::utils::presentation::{ComponentTheme, ControlSize, Shape, ThemeScheme};
use gpui::{prelude::*, AnyElement, App, Div, Entity, IntoElement, Refineable, RenderOnce, StyleRefinement, Window, div, px};
use kinu_ui::{Tree as Primitive, TreeState, TreeEntry, TreeRowFacts, TreeListFacts};
use std::rc::Rc;
type IconRenderer = Rc<dyn Fn(&TreeEntry, &mut Window, &mut App) -> AnyElement>;
type RowDecorator = Rc<dyn Fn(gpui::Stateful<Div>, &TreeEntry, TreeRowFacts, &mut Window, &mut App) -> AnyElement>;
struct TreeLayers { hover: HoverMotion, selected: HoverMotion, hover_target: HoverOverlayTarget, selected_target: HoverOverlayTarget, focus_target: HoverOverlayTarget }
impl TreeLayers {fn new()->Self {Self{hover:HoverMotion::new(),selected:HoverMotion::new(),hover_target:HoverOverlayTarget::new(),selected_target:HoverOverlayTarget::new(),focus_target:HoverOverlayTarget::new()}}}
fn items(facts:&TreeListFacts)->Vec<HoverItem>{facts.rows.iter().map(|row|HoverItem{id:row.id.clone(),bounds:row.bounds,enabled:row.enabled}).collect()}
fn layers(id:gpui::ElementId,facts:&TreeListFacts,settings:ComponentTheme,theme:&Theme,window:&mut Window,cx:&mut App)->AnyElement {
    let runtime=window.use_keyed_state((id.clone(),"tree-layers"),cx,|_,_|TreeLayers::new());
    let (hover,selected)=runtime.update(cx,|state,_|{
        if let Some(pointer)=facts.pointer_position {state.hover.update(pointer,items(facts),HoverAxis::Vertical,HoverTarget::Nearest);}else{state.hover.clear();}
        let selected=facts.selected.as_ref().and_then(|id|facts.rows.iter().find(|row|&row.id==id));
        if let Some(row)=selected {state.selected.update(row.bounds.center(),std::iter::once(HoverItem{id:row.id.clone(),bounds:row.bounds,enabled:true}),HoverAxis::Vertical,HoverTarget::Containing);}else{state.selected.clear();}
        let hover=state.hover.snapshot();let selected=state.selected.snapshot();
        let local=|snapshot:&HoverSnapshot|snapshot.bounds.map(|bounds|gpui::Bounds::new(bounds.origin-facts.bounds.origin,bounds.size));
        state.hover_target.retarget(hover.active.clone(),local(&hover),hover.session);
        state.selected_target.retarget(selected.active.clone(),local(&selected),0);
        let focus=if facts.focus_visible{selected.active.clone()}else{None};
        state.focus_target.retarget(focus,local(&selected),0);
        (
            HoverHighlight::new((id.clone(),"hover"),state.hover_target.snapshot.clone(),theme.hover(),px(settings.shape.radii(&settings).item),settings.motion.fast).geometry_playback(state.hover_target.playback()).into_any_element(),
            HoverHighlight::new((id.clone(),"selected"),state.selected_target.snapshot.clone(),theme.active(),px(settings.shape.radii(&settings).item),settings.motion.moderate).geometry_playback(state.selected_target.playback()).into_any_element(),
        )
    });
    div().relative().size_full().child(selected).child(hover).into_any_element()
}
fn focus_layer(id:gpui::ElementId,settings:ComponentTheme,theme:&Theme,window:&mut Window,cx:&mut App)->AnyElement {
    let runtime=window.use_keyed_state((id.clone(),"tree-layers"),cx,|_,_|TreeLayers::new());let state=runtime.read(cx);
    HoverHighlight::new((id,"focus"),state.focus_target.snapshot.clone(),gpui::transparent_black(),px(settings.shape.radii(&settings).focus),settings.motion.fast)
        .outline(px(1.),theme.brand.into()).geometry_playback(state.focus_target.playback()).into_any_element()
}
/// Editable tree presentation. Hierarchy, virtualization, selection and key handling remain native.
#[derive(IntoElement)]
pub struct Tree {
    state: Entity<TreeState>, size: Option<ControlSize>, shape: Option<Shape>,
    icon: Option<IconRenderer>, suffix: Option<IconRenderer>, decorate: Option<RowDecorator>,
    disabled: bool, label: gpui::SharedString, style: StyleRefinement,
}
impl Tree {
    pub fn new(state:&Entity<TreeState>)->Self {Self{state:state.clone(),size:None,shape:None,icon:None,suffix:None,decorate:None,disabled:false,label:"Tree".into(),style:StyleRefinement::default()}}
    /// Replaces every file/folder glyph with an arbitrary application-owned GPUI element.
    pub fn icon(mut self,render:impl Fn(&TreeEntry,&mut Window,&mut App)->AnyElement+'static)->Self{self.icon=Some(Rc::new(render));self}
    pub fn suffix(mut self,render:impl Fn(&TreeEntry,&mut Window,&mut App)->AnyElement+'static)->Self{self.suffix=Some(Rc::new(render));self}
    /// Composes existing controls such as ContextMenu around the styled row.
    pub fn decorate_row(mut self,render:impl Fn(gpui::Stateful<Div>,&TreeEntry,TreeRowFacts,&mut Window,&mut App)->AnyElement+'static)->Self{self.decorate=Some(Rc::new(render));self}
    pub fn size(mut self,size:ControlSize)->Self{self.size=Some(size);self}
    pub fn shape(mut self,shape:Shape)->Self{self.shape=Some(shape);self}
    pub fn disabled(mut self,disabled:bool)->Self{self.disabled=disabled;self}
    pub fn accessibility_label(mut self,label:impl Into<gpui::SharedString>)->Self{self.label=label.into();self}
}
impl Styled for Tree {fn style(&mut self)->&mut StyleRefinement{&mut self.style}}
impl RenderOnce for Tree {
    fn render(self,window:&mut Window,cx:&mut App)->impl IntoElement {
        let mut settings=ComponentTheme::current(cx);if let Some(size)=self.size{settings.size=size;}if let Some(shape)=self.shape{settings.shape=shape;}
        let metrics=settings.size.metrics(&settings);let theme=Theme::current(window,cx);let scheme=if kinu_ui::ColorScheme::current(window,cx)==kinu_ui::ColorScheme::Dark{ThemeScheme::Dark}else{ThemeScheme::Light};
        let icon=self.icon;let suffix=self.suffix;let decorate=self.decorate;let row_settings=settings.clone();let disabled=self.disabled;let layer_id=gpui::ElementId::from(("tree-layers", self.state.entity_id()));let layer_theme=theme.clone();let layer_settings=settings.clone();let focus_theme=theme.clone();let focus_settings=settings.clone();let focus_id=layer_id.clone();
        let profile=settings.motion.moderate;let curve=profile.exit_easing;
        let mut native=Primitive::new(&self.state)
            .branch_transition(kinu_ui::PanelTransition::Spring(profile.spring))
            .branch_exit_transition(kinu_ui::PanelTransition::CubicBezier(profile.exit,[curve.x1,curve.y1,curve.x2,curve.y2]))
            .branch_fade(kinu_ui::PopupFade{enter:profile.entering(),exit:profile.exiting(),initial_opacity:0.})
            .row_height(px(metrics.control_height)).disabled(disabled).accessibility_label(self.label)
            .decorative_active_row(|facts|facts.pointer_position.and_then(|pointer|nearest_enabled(pointer,&items(facts),HoverAxis::Vertical)))
            .list_background(move|facts,window,cx|layers(layer_id.clone(),facts,layer_settings.clone(),&layer_theme,window,cx))
            .list_foreground(move|_,window,cx|focus_layer(focus_id.clone(),focus_settings.clone(),&focus_theme,window,cx))
            .item(move|_,entry,facts,window,cx|{
                let icon_size=if row_settings.size==ControlSize::Compact{14.}else{16.};
                let icon=match &icon{Some(render)=>render(entry,window,cx),None=>Icon::new(if entry.is_folder(){if entry.is_expanded(){IconName::FolderOpen}else{IconName::Folder}}else{IconName::File}).size(icon_size).into_any_element()};
                let mut row=div().id((gpui::ElementId::from(entry.item().id.clone()),"presentation")).relative().w_full().h(px(metrics.control_height)).min_w_0().flex().items_center().gap(px(metrics.gap))
                    .pl(px(metrics.horizontal_padding+entry.depth() as f32*icon_size)).pr(px(metrics.horizontal_padding))
                    .rounded(px(row_settings.shape.radii(&row_settings).item)).border_1().border_color(gpui::transparent_black()).text_size(px(metrics.text_size)).line_height(px(metrics.line_height))
                    .text_color(theme.foreground).bg(gpui::transparent_black())
                    .transition(gpui::StyleTransition::colors(row_settings.motion.animations.color.animation()))
                    .child(div().flex_none().size(px(icon_size)).flex().items_center().justify_center().text_color(theme.muted_foreground).child(icon))
                    .child(choice_label(entry.item().label.clone(),facts.selected,facts.hovered,row_settings.clone(),window,cx));
                if entry.is_disabled()||disabled{row=row.opacity(0.5);}else{row=row.cursor_pointer();}
                if let Some(render)=&suffix{row=row.child(div().flex_none().child(render(entry,window,cx)));}
                match &decorate{Some(render)=>render(row,entry,facts,window,cx),None=>row.into_any_element()}
            })
            .scrollbar({let settings=settings.clone();move|_,_|scrollbar(gpui::Axis::Vertical,settings.clone(),scheme)})
            .font_family(settings.typography.family.clone()).font_weight(settings.typography.normal.weight).font_variations(settings.typography.normal.variations()).w_full().min_w_0();
        native.style().refine(&self.style);native
    }
}
